//! Read-only measurements through isolated official cores; no TUN or profile selection changes.
use crate::{
    AppState,
    engine::{Engine, private_write},
};
use ai_free_vpn_model::connection::NodeProbe;
use std::{
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use tauri::State;
static GENERATION: AtomicU64 = AtomicU64::new(0);
static NEXT: AtomicU64 = AtomicU64::new(1);
struct Core {
    child: Child,
    directory: PathBuf,
    managed: bool,
}
impl Drop for Core {
    fn drop(&mut self) {
        if self.managed {
            let _ = private_write(&self.directory.join("stop"), b"stop");
            let deadline = Instant::now() + Duration::from_secs(2);
            while self.child.try_wait().ok().flatten().is_none() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}
#[cfg(target_os = "macos")]
fn route_interface(text: &str) -> Option<String> {
    text.lines()
        .find_map(|line| line.trim().strip_prefix("interface:").map(str::trim))
        .filter(|name| {
            name.len() < 16
                && name
                    .strip_prefix("en")
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
        .map(str::to_owned)
}
#[cfg(target_os = "macos")]
fn physical_interface() -> Result<String, String> {
    let output = Command::new("/sbin/route")
        .args(["-n", "get", "default"])
        .output()
        .map_err(|_| "E_NETWORK_ROUTE")?;
    if output.status.success() {
        if let Some(name) = route_interface(&String::from_utf8_lossy(&output.stdout)) {
            return Ok(name);
        }
    }
    // Another VPN may own the unscoped default. Find an active physical
    // interface's scoped default without changing any routes or VPN state.
    let mut names = std::collections::BTreeSet::new();
    let mut list = std::ptr::null_mut();
    unsafe {
        if libc::getifaddrs(&mut list) != 0 {
            return Err("E_NETWORK_ROUTE".into());
        }
        let mut cursor = list;
        while !cursor.is_null() {
            let entry = &*cursor;
            if !entry.ifa_name.is_null()
                && !entry.ifa_addr.is_null()
                && entry.ifa_flags & libc::IFF_UP as u32 != 0
                && entry.ifa_flags & libc::IFF_RUNNING as u32 != 0
                && matches!(
                    (*entry.ifa_addr).sa_family as i32,
                    libc::AF_INET | libc::AF_INET6
                )
            {
                let name = std::ffi::CStr::from_ptr(entry.ifa_name).to_string_lossy();
                if route_interface(&format!("interface: {name}")).is_some() {
                    names.insert(name.into_owned());
                }
            }
            cursor = entry.ifa_next;
        }
        libc::freeifaddrs(list);
    }
    for name in names {
        for family in ["-inet", "-inet6"] {
            if let Ok(output) = Command::new("/sbin/route")
                .args(["-n", "get", family, "-ifscope", &name, "default"])
                .output()
            {
                if output.status.success()
                    && route_interface(&String::from_utf8_lossy(&output.stdout)).as_deref()
                        == Some(name.as_str())
                {
                    return Ok(name);
                }
            }
        }
    }
    Err("E_NETWORK_ROUTE".into())
}
#[cfg(target_os = "macos")]
fn bind_physical(config: &mut serde_json::Value) -> Result<(), String> {
    let interface = physical_interface()?;
    for outbound in config["outbounds"].as_array_mut().ok_or("E_PROBE_CONFIG")? {
        if matches!(
            outbound["protocol"].as_str(),
            Some(
                "vless"
                    | "vmess"
                    | "trojan"
                    | "shadowsocks"
                    | "socks"
                    | "http"
                    | "freedom"
                    | "wireguard"
            )
        ) && outbound["streamSettings"]["sockopt"]["interface"]
            .as_str()
            .is_none()
        {
            outbound["streamSettings"]["sockopt"]["interface"] = serde_json::json!(interface);
        }
    }
    Ok(())
}
pub fn cancel() {
    GENERATION.fetch_add(1, Ordering::AcqRel);
}
pub async fn measure(
    engine: Arc<Mutex<Engine>>,
    id: String,
    cancelled: impl Fn() -> bool,
) -> NodeProbe {
    // The running connection measures the selected node, unless an exit stands behind it: then
    // it measures both hops, and the node is dialled alone like every other.
    let active = engine.lock().ok().is_some_and(|mut e| {
        let snapshot = e.snapshot();
        snapshot.state == "connected"
            && snapshot.selected_id.as_deref() == Some(id.as_str())
            && !snapshot.final_exit.is_some_and(|exit| exit.behind)
    });
    if active && !cancelled() {
        match crate::diagnostics::latency(engine.clone()).await {
            Ok(reading) if !cancelled() && reading.profile_id == id => {
                return NodeProbe {
                    id,
                    latency_ms: reading.latency_ms,
                    error_code: reading.error_code,
                    measured_at_ms: reading.measured_at_ms,
                    method: reading.method,
                };
            }
            Ok(_) => {
                return NodeProbe {
                    id,
                    latency_ms: None,
                    error_code: Some("E_CHANGED".into()),
                    measured_at_ms: crate::http_latency::now_ms(),
                    method: crate::http_latency::METHOD.into(),
                };
            }
            Err(code) => {
                return NodeProbe {
                    id,
                    latency_ms: None,
                    error_code: Some(code),
                    measured_at_ms: crate::http_latency::now_ms(),
                    method: crate::http_latency::METHOD.into(),
                };
            }
        }
    }
    let result = sample(engine, &id, cancelled).await;
    match result {
        Ok(ms) => NodeProbe {
            measured_at_ms: crate::http_latency::now_ms(),
            method: crate::http_latency::METHOD.into(),
            id,
            latency_ms: Some(ms),
            error_code: None,
        },
        Err(e) => NodeProbe {
            measured_at_ms: crate::http_latency::now_ms(),
            method: crate::http_latency::METHOD.into(),
            id,
            latency_ms: None,
            error_code: Some(if e.starts_with("E_") {
                e
            } else {
                "E_NODE_PROBE".into()
            }),
        },
    }
}
fn managed_ready(directory: &std::path::Path) -> bool {
    std::fs::read(directory.join("ready.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .is_some_and(|status| status["ready"] == true && status["state"] == "connected")
}

async fn sample(
    engine: Arc<Mutex<Engine>>,
    id: &str,
    cancelled: impl Fn() -> bool,
) -> Result<f64, String> {
    if cancelled() {
        return Err("E_CANCELLED".into());
    }
    let port = std::net::TcpListener::bind(("127.0.0.1", 0))
        .map_err(|_| "E_PROXY_PORT")?
        .local_addr()
        .map_err(|_| "E_PROXY_PORT")?
        .port();
    let (core, base, mut config, revision, source, guarded) = {
        let e = engine.lock().map_err(|_| "E_STATE_BUSY")?;
        let (c, b, v) = e.probe_spec(id, port)?;
        (
            c,
            b,
            v,
            e.connection_revision(),
            e.probe_identity(id)?,
            e.probe_must_keep_guard(),
        )
    };
    let pool = crate::engine::is_pool(&config);
    #[cfg(target_os = "macos")]
    if !guarded {
        bind_physical(&mut config)?;
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (guarded, &mut config);
    let changed = || {
        engine.try_lock().ok().is_some_and(|e| {
            e.connection_revision() != revision
                || e.probe_identity(id).ok().as_deref() != Some(source.as_str())
        })
    };
    let directory = base.join(format!(
        "{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::AcqRel)
    ));
    // Never reuse a status file left by a previous process with the same PID.
    std::fs::create_dir_all(&base).map_err(|_| "E_PROBE_STORAGE")?;
    std::fs::create_dir(&directory).map_err(|_| "E_PROBE_STORAGE")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700))
            .map_err(|_| "E_PROBE_STORAGE")?;
    }
    let assets = match crate::routing_assets::prepare(
        base.parent().ok_or("E_PROBE_STORAGE")?,
        &core,
        &config,
        &directory,
    ) {
        Ok(value) => value,
        Err(code) => {
            let _ = std::fs::remove_dir_all(&directory);
            return Err(code);
        }
    };
    let path = directory.join("config.json");
    if private_write(
        &path,
        &serde_json::to_vec(&config).map_err(|_| "E_PROBE_CONFIG")?,
    )
    .is_err()
    {
        let _ = std::fs::remove_dir_all(&directory);
        return Err("E_PROBE_STORAGE".into());
    }
    let managed = cfg!(all(target_os = "macos", not(test)));
    let mut command = if managed {
        let mut cmd = Command::new(std::env::current_exe().map_err(|_| "E_CORE")?);
        cmd.arg("--proxy-helper")
            .arg(&directory)
            .arg(&core)
            .arg(std::process::id().to_string());
        cmd
    } else {
        let mut cmd = Command::new(&core);
        cmd.args(["run", "-config", "stdin:"]);
        cmd
    };
    let input = crate::privacy::take_input(&path).map_err(|_| {
        let _ = std::fs::remove_dir_all(&directory);
        "E_PROBE_STORAGE"
    })?;
    let child = command
        .env("XRAY_LOCATION_ASSET", assets)
        .stdin(Stdio::from(input))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let mut running = match child {
        Ok(child) => Core {
            child,
            directory,
            managed,
        },
        Err(_) => {
            let _ = std::fs::remove_dir_all(directory);
            return Err("E_CORE_START".into());
        }
    };
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        if cancelled() {
            return Err("E_CANCELLED".into());
        }
        if changed() {
            return Err("E_CHANGED".into());
        }
        if running
            .child
            .try_wait()
            .map_err(|_| "E_CORE_STATE")?
            .is_some()
        {
            return Err("E_CORE_EXIT".into());
        }
        let ready = if running.managed {
            managed_ready(&running.directory)
        } else {
            std::net::TcpStream::connect_timeout(
                &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
                Duration::from_millis(30),
            )
            .is_ok()
        };
        if ready {
            break;
        }
        if Instant::now() >= deadline {
            return Err("E_CORE_TIMEOUT".into());
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    let operation = async {
        // A pool starts on its fallback line. Measure after its first round of checks, and once
        // more on a new connection if that one still met a line that does not answer.
        let mut measured = Err("E_TIMEOUT".to_owned());
        for _ in 0..if pool { 2 } else { 1 } {
            if pool {
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            let client = reqwest::Client::builder()
                .no_proxy()
                .proxy(
                    reqwest::Proxy::all(format!("socks5h://127.0.0.1:{port}"))
                        .map_err(|_| "E_PROXY")?,
                )
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(8))
                .build()
                .map_err(|_| "E_PROXY")?;
            measured = tokio::time::timeout(
                Duration::from_secs(8),
                crate::http_latency::measure(&client),
            )
            .await
            .unwrap_or_else(|_| Err("E_TIMEOUT".into()));
            if measured.is_ok() {
                break;
            }
        }
        measured
    };
    tokio::pin!(operation);
    loop {
        tokio::select! {r=&mut operation=>{if cancelled(){return Err("E_CANCELLED".into());}if changed(){return Err("E_CHANGED".into());}return r;},_=tokio::time::sleep(Duration::from_millis(100))=>{if cancelled(){return Err("E_CANCELLED".into());}if changed(){return Err("E_CHANGED".into());}}}
    }
}
#[tauri::command]
pub async fn probe_profiles(state: State<'_, AppState>) -> Result<Vec<NodeProbe>, String> {
    let epoch = GENERATION.fetch_add(1, Ordering::AcqRel) + 1;
    let revision = state
        .0
        .lock()
        .map_err(|_| "E_STATE_BUSY")?
        .connection_revision();
    let ids = state
        .0
        .lock()
        .map_err(|_| "E_STATE_BUSY")?
        .snapshot()
        .profiles
        .into_iter()
        .map(|p| p.id)
        .collect::<Vec<_>>();
    use futures_util::{StreamExt, stream};
    let engine = state.0.clone();
    let rows = stream::iter(ids)
        .map(|id| {
            let engine = engine.clone();
            async move { measure(engine, id, || GENERATION.load(Ordering::Acquire) != epoch).await }
        })
        .buffered(2)
        .collect::<Vec<_>>()
        .await;
    if GENERATION.load(Ordering::Acquire) != epoch {
        return Err("E_CANCELLED".into());
    }
    if engine
        .lock()
        .map_err(|_| "E_STATE_BUSY")?
        .connection_revision()
        != revision
    {
        return Err("E_CHANGED".into());
    }
    Ok(rows)
}
#[tauri::command]
pub fn cancel_node_probes() {
    cancel();
}

#[cfg(test)]
mod tests {
    #[test]
    fn managed_probe_requires_the_supervisor_handshake_result() {
        let dir = std::env::temp_dir().join(format!("freevpn-status-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let status = dir.join("ready.json");
        assert!(!managed_ready(&dir));
        for bytes in [
            r#"{"#,
            r#"{"state":"connected","ready":false}"#,
            r#"{"state":"error","ready":true}"#,
        ] {
            std::fs::write(&status, bytes).unwrap();
            assert!(!managed_ready(&dir));
        }
        std::fs::write(&status, r#"{"state":"connected","ready":true,"corePid":5}"#).unwrap();
        assert!(managed_ready(&dir));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn scoped_probe_routes_accept_only_physical_interfaces() {
        assert_eq!(
            super::route_interface("gateway: 192.0.2.1\n interface: en0\n"),
            Some("en0".into())
        );
        assert_eq!(
            super::route_interface(" interface: en12\n"),
            Some("en12".into())
        );
        for name in ["utun8", "lo0", "en", "en0;id", "en0/../utun8"] {
            assert_eq!(super::route_interface(&format!("interface: {name}")), None);
        }
    }
    use super::*;
    #[tokio::test]
    #[ignore = "Explicit AKL/IAD-only real probes; isolated cores, no TUN or user configuration changes"]
    async fn authorized_saved_nodes_probe_without_changing_current_tunnel() {
        assert_eq!(
            std::env::var("AI_FREE_VPN_LIVE_PROBE").ok().as_deref(),
            Some("AKL,IAD")
        );
        let original = directories::BaseDirs::new()
            .unwrap()
            .home_dir()
            .join("Library/Application Support/ai.opengod.freevpn");
        let bytes = std::fs::read(original.join("profiles.json")).unwrap();
        let mut store: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let rows = store["profiles"].as_array_mut().unwrap();
        rows.retain(|p| {
            p["summary"]["name"]
                .as_str()
                .is_some_and(|n| n.contains("AKL") || n.contains("IAD"))
        });
        assert_eq!(rows.len(), 2);
        let ids = rows
            .iter()
            .map(|p| p["summary"]["id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        store["selected"] = serde_json::json!(ids[0]);
        let root = std::env::temp_dir().join(format!("aifree-probe-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        private_write(
            &root.join("profiles.json"),
            &serde_json::to_vec(&store).unwrap(),
        )
        .unwrap();
        if let Ok(network) = std::fs::read(original.join("network.json")) {
            private_write(&root.join("network.json"), &network).unwrap();
        }
        let engine = Arc::new(Mutex::new(
            Engine::new(
                PathBuf::from("/Applications/OpenGodAI FreeVPN.app/Contents/Resources"),
                root.clone(),
            )
            .unwrap(),
        ));
        let selected = engine.lock().unwrap().snapshot().selected_id;
        let mut results = vec![];
        for id in ids {
            results.push(measure(engine.clone(), id, || false).await);
        }
        assert_eq!(engine.lock().unwrap().snapshot().selected_id, selected);
        assert_eq!(
            std::fs::read(original.join("profiles.json")).unwrap(),
            bytes
        );
        assert_eq!(
            std::fs::read_dir(root.join("probes")).unwrap().count(),
            0,
            "probe child/configuration must be cleaned up"
        );
        std::fs::write(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap()
                .join("audit/mac-2026-11-19-live-probes.json"),
            serde_json::to_vec_pretty(&results).unwrap(),
        )
        .unwrap();
        std::fs::remove_dir_all(root).unwrap();
        assert!(
            results
                .iter()
                .all(|r| r.latency_ms.is_some() && r.error_code.is_none()),
            "probe codes: {:?}",
            results.iter().map(|r| &r.error_code).collect::<Vec<_>>()
        );
    }
}
