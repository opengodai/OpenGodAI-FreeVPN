//! Same-user Unix control for native acceptance and local automation. No TCP listener or shell execution.
use crate::{
    AppState,
    connection_control::{Controller, Desired},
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
        Arc,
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
}
fn path() -> Result<std::path::PathBuf, String> {
    Ok(directories::BaseDirs::new()
        .ok_or("E_DATA_DIR")?
        .home_dir()
        .join("Library/Application Support/ai.opengod.freevpn/runtime/control.sock"))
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
    json!({"state":s.state,"selectedId":s.selected_id,"mode":s.mode,"guardActive":s.guard_active,"recoveryPending":s.recovery_pending,"operation":s.operation,"error":s.error,"traffic":s.traffic})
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
pub fn entry() -> bool {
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
        ] {
            assert!(serde_json::from_str::<Request>(text).is_err());
        }
    }
    #[test]
    fn same_user_control_socket_is_identified() {
        let (a, b) = UnixStream::pair().unwrap();
        assert!(same_user(&a));
        assert!(same_user(&b));
    }
}
