//! Same-user Unix control for native acceptance and local automation. No TCP listener or shell execution.
use crate::{
    AppState,
    connection_control::{Controller, Desired},
    engine::Engine,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    os::unix::{
        fs::{FileTypeExt, MetadataExt, PermissionsExt},
        io::AsRawFd,
        net::{UnixListener, UnixStream},
    },
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tauri::Manager;
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Status {},
    Profiles {},
    Connect {},
    Disconnect {},
    Reconnect {},
    Activate { id: String },
    Verify {},
    Probes { ids: Vec<String> },
    SetAutoReconnect { enabled: bool },
}
fn root() -> Result<std::path::PathBuf, String> {
    Ok(directories::BaseDirs::new()
        .ok_or("E_DATA_DIR")?
        .home_dir()
        .join("Library/Application Support/ai.opengod.freevpn"))
}
fn path() -> Result<std::path::PathBuf, String> {
    Ok(root()?.join("runtime/control.sock"))
}
fn same_user(stream: &UnixStream) -> bool {
    let (mut uid, mut gid) = (0, 0);
    unsafe {
        libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) == 0 && uid == libc::geteuid()
    }
}
fn read_request(stream: &mut UnixStream) -> Result<Request, String> {
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .map_err(|_| "E_CONTROL_IO")?;
    let mut line = String::new();
    BufReader::new(stream)
        .take(8193)
        .read_line(&mut line)
        .map_err(|_| "E_CONTROL_IO")?;
    if line.len() > 8192 {
        return Err("E_CONTROL_SIZE".into());
    }
    serde_json::from_str(&line).map_err(|_| "E_CONTROL_REQUEST".into())
}
fn summary(s: ai_free_vpn_model::Snapshot) -> Value {
    json!({"state":s.state,"selectedId":s.selected_id,"mode":s.mode,"guardActive":s.guard_active,"recoveryPending":s.recovery_pending,"operation":s.operation,"error":s.error,"traffic":s.traffic,"autoReconnect":s.network.auto_reconnect})
}
/// One stored setting, saved through the same checks as the settings page.
fn set_auto_reconnect(engine: &Mutex<Engine>, enabled: bool) -> Result<(), String> {
    let mut engine = engine.lock().map_err(|_| "E_STATE_BUSY")?;
    let mut settings = engine.snapshot().network;
    settings.auto_reconnect = enabled;
    engine.save_network(settings)
}
async fn dispatch(app: tauri::AppHandle, request: Request) -> Result<Value, String> {
    let controller = app.state::<Arc<Controller>>().inner().clone();
    let engine = app.state::<AppState>().0.clone();
    Ok(match request {
        Request::Status {} => summary(controller.snapshot()),
        Request::Profiles {} => {
            serde_json::to_value(controller.snapshot().profiles).map_err(|_| "E_CONTROL_JSON")?
        }
        Request::Connect {} | Request::Reconnect {} | Request::Activate { .. } => {
            crate::desktop::allow_connect(&app)?;
            let desired = match request {
                Request::Activate { id } => Desired::Connect(Some(id)),
                Request::Reconnect {} => Desired::Reconnect(None),
                _ => Desired::Connect(None),
            };
            summary(controller.submit(desired)?)
        }
        Request::Disconnect {} => summary(controller.submit(Desired::Disconnect)?),
        Request::Verify {} => {
            serde_json::to_value(crate::diagnostics::verify_connection(engine).await?)
                .map_err(|_| "E_CONTROL_JSON")?
        }
        Request::Probes { ids } => {
            let profiles = controller.snapshot().profiles;
            if ids.is_empty() || ids.iter().any(|id| !profiles.iter().any(|p| &p.id == id)) {
                return Err("E_NODE_NOT_FOUND".into());
            }
            let mut rows = vec![];
            for id in ids {
                rows.push(crate::node_probe::measure(engine.clone(), id, || false).await);
            }
            serde_json::to_value(rows).map_err(|_| "E_CONTROL_JSON")?
        }
        Request::SetAutoReconnect { enabled } => {
            set_auto_reconnect(&engine, enabled)?;
            summary(controller.snapshot())
        }
    })
}
pub fn install(app: tauri::AppHandle) -> Result<(), String> {
    let path = path()?;
    let parent = path.parent().ok_or("E_DATA_DIR")?;
    std::fs::create_dir_all(parent).map_err(|_| "E_CONTROL_STORAGE")?;
    let metadata = std::fs::symlink_metadata(parent).map_err(|_| "E_CONTROL_PATH")?;
    if !metadata.is_dir()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.mode() & 0o077 != 0
    {
        return Err("E_CONTROL_PERMISSIONS".into());
    }
    if let Ok(meta) = std::fs::symlink_metadata(&path) {
        if !meta.file_type().is_socket() || meta.uid() != unsafe { libc::geteuid() } {
            return Err("E_CONTROL_PATH".into());
        }
        if UnixStream::connect(&path).is_ok() {
            return Err("E_CONTROL_ACTIVE".into());
        }
        std::fs::remove_file(&path).map_err(|_| "E_CONTROL_STORAGE")?;
    }
    let listener = UnixListener::bind(&path).map_err(|_| "E_CONTROL_BIND")?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
        .map_err(|_| "E_CONTROL_PERMISSIONS")?;
    let count = Arc::new(AtomicUsize::new(0));
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else {
                continue;
            };
            if !same_user(&stream) {
                continue;
            }
            if count.fetch_add(1, Ordering::AcqRel) >= 8 {
                count.fetch_sub(1, Ordering::AcqRel);
                continue;
            }
            let app = app.clone();
            let count = count.clone();
            std::thread::spawn(move || {
                let result = read_request(&mut stream)
                    .and_then(|request| tauri::async_runtime::block_on(dispatch(app, request)));
                let response = match result {
                    Ok(value) => json!({"ok":true,"value":value}),
                    Err(error) => {
                        json!({"ok":false,"error":crate::connection_control::code(&error)})
                    }
                };
                let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
                let _ = writeln!(stream, "{response}");
                count.fetch_sub(1, Ordering::AcqRel);
            });
        }
    });
    Ok(())
}
/// `--vpn-storage-check`: confirms that this build can open every stored file. It changes nothing
/// and stays silent. With `ask` the system may put its question about the storage key, so a new
/// build can be allowed while the installed one still keeps the connection.
fn storage_check() -> bool {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let ask = match args[..] {
        ["--vpn-storage-check"] => false,
        ["--vpn-storage-check", "ask"] => true,
        _ => return false,
    };
    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        fn SecKeychainSetUserInteractionAllowed(state: u8) -> i32;
    }
    let result = (|| {
        if !ask && unsafe { SecKeychainSetUserInteractionAllowed(0) } != 0 {
            return Err("E_STORE_KEY_SERVICE".to_owned());
        }
        crate::secure_store::check(&root()?).map_err(|error| error.to_string())
    })();
    match result {
        Ok(()) => println!("{}", json!({"ok":true})),
        Err(error) => {
            eprintln!("{}", crate::connection_control::code(&error));
            std::process::exit(1);
        }
    }
    true
}
pub fn entry() -> bool {
    if storage_check() {
        return true;
    }
    if std::env::args().nth(1).as_deref() != Some("--vpn-control") {
        return false;
    }
    let result = (|| -> Result<(), String> {
        let mut request = String::new();
        std::io::stdin()
            .take(8193)
            .read_to_string(&mut request)
            .map_err(|_| "E_CONTROL_IO")?;
        if request.len() > 8192 {
            return Err("E_CONTROL_SIZE".into());
        }
        let _: Request = serde_json::from_str(&request).map_err(|_| "E_CONTROL_REQUEST")?;
        let mut stream = UnixStream::connect(path()?).map_err(|_| "E_CONTROL_UNAVAILABLE")?;
        stream
            .set_read_timeout(Some(Duration::from_secs(600)))
            .map_err(|_| "E_CONTROL_IO")?;
        writeln!(stream, "{request}").map_err(|_| "E_CONTROL_IO")?;
        let mut response = String::new();
        BufReader::new(stream)
            .take(4_194_305)
            .read_line(&mut response)
            .map_err(|_| "E_CONTROL_IO")?;
        if response.len() > 4_194_304 {
            return Err("E_CONTROL_SIZE".into());
        }
        print!("{response}");
        Ok(())
    })();
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_only_typed_non_shell_control_requests() {
        assert!(serde_json::from_str::<Request>(r#"{"action":"activate","id":"a"}"#).is_ok());
        for text in [
            r#"{"action":"exec","command":"anything"}"#,
            r#"{"action":"status","path":"/private"}"#,
            r#"{"action":"assistant","text":"repair","language":"en"}"#,
            r#"{"action":"chat","text":"hello","language":"en"}"#,
            r#"{"action":"set_auto_reconnect"}"#,
            r#"{"action":"set_auto_reconnect","enabled":"yes"}"#,
            r#"{"action":"set_auto_reconnect","enabled":true,"killSwitch":true}"#,
        ] {
            assert!(serde_json::from_str::<Request>(text).is_err());
        }
    }
    #[test]
    fn automatic_reconnection_is_saved_alone_and_survives_a_restart() {
        let root = std::env::temp_dir().join(format!("freevpn-reconnect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let engine = Mutex::new(Engine::new(Default::default(), root.clone()).unwrap());
        let before = engine.lock().unwrap().snapshot().network;
        assert!(!before.auto_reconnect);
        set_auto_reconnect(&engine, true).unwrap();
        drop(engine);
        let mut engine = Engine::new(Default::default(), root.clone()).unwrap();
        let mut after = engine.snapshot().network;
        assert!(after.auto_reconnect);
        assert_eq!(summary(engine.snapshot())["autoReconnect"], true);
        // Nothing else moved.
        after.auto_reconnect = false;
        assert_eq!(after, before);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn same_user_control_socket_is_identified() {
        let (a, b) = UnixStream::pair().unwrap();
        assert!(same_user(&a));
        assert!(same_user(&b));
    }
}
