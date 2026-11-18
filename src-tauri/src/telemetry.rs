//! Real official Xray StatsService counters; no synthetic samples or node probes.
use ai_free_vpn_model::traffic::{Sample, Session, Traffic};
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
static SAMPLE_EPOCH: AtomicU64 = AtomicU64::new(0);
#[cfg(test)]
#[path = "telemetry_tests.rs"]
mod integration_tests;
struct Store {
    root: PathBuf,
    traffic: Traffic,
    history: Vec<Session>,
    current: Option<Session>,
    key: u64,
    previous: Option<(u64, u64, Instant)>,
    checkpoint: Instant,
    write_error: Option<String>,
}
#[derive(Clone)]
pub struct Source {
    pub core: PathBuf,
    pub port: Option<u16>,
    pub generation: u64,
    pub state: String,
    pub name: String,
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn snapshot() -> Traffic {
    STORE
        .get()
        .and_then(|s| s.lock().ok())
        .map(|s| s.traffic.clone())
        .unwrap_or_default()
}
pub fn history() -> Result<Vec<Session>, String> {
    STORE
        .get()
        .ok_or("统计尚未初始化")?
        .lock()
        .map(|s| s.history.clone())
        .map_err(|_| "统计不可用".into())
}
fn end(s: &mut Store) -> Result<(), String> {
    if let Some(mut row) = s.current.take() {
        row.ended = now();
        row.uploaded = s.traffic.uploaded;
        row.downloaded = s.traffic.downloaded;
        s.history.push(row);
        if s.history.len() > 1000 {
            s.history.drain(..s.history.len() - 1000);
        }
        crate::engine::private_write(
            &s.root.join("traffic-history.json"),
            &serde_json::to_vec(&s.history).map_err(|_| "统计记录编码失败")?,
        )
        .map_err(|_| "统计记录保存失败")?;
    }
    let path = s.root.join("traffic-active.json");
    if path.exists() {
        std::fs::remove_file(path).map_err(|_| "统计记录保存失败")?;
    }
    s.previous = None;
    s.traffic.upload_bps = 0.;
    s.traffic.download_bps = 0.;
    s.traffic.available = false;
    Ok(())
}
fn checkpoint(s: &mut Store) -> Result<(), String> {
    if let Some(mut row) = s.current.clone() {
        row.ended = now();
        row.uploaded = s.traffic.uploaded;
        row.downloaded = s.traffic.downloaded;
        crate::engine::private_write(
            &s.root.join("traffic-active.json"),
            &serde_json::to_vec(&row).map_err(|_| "统计记录编码失败")?,
        )
        .map_err(|_| "统计记录保存失败")?;
    }
    s.checkpoint = Instant::now();
    Ok(())
}
pub fn finish() {
    SAMPLE_EPOCH.fetch_add(1, Ordering::SeqCst);
    if let Some(s) = STORE.get() {
        if let Ok(mut s) = s.lock() {
            if let Err(e) = end(&mut s) {
                s.traffic.error = Some(e);
            }
        }
    }
}
pub fn configure(config: &mut Value) -> Result<u16, String> {
    crate::full_config::validate_security_keys(config)?;
    if config["api"]["listen"]
        .as_str()
        .is_some_and(|s| !s.is_empty())
    {
        return Err("不允许独立 API 监听，统计仅使用应用本机入口".into());
    }
    if let Some(a) = config["api"]["services"].as_array() {
        if a.iter().any(|s| s.as_str() != Some("StatsService")) {
            return Err("完整配置的管理 API 不能通过权限助手公开，仅支持 StatsService".into());
        }
    }
    let listener =
        std::net::TcpListener::bind("127.0.0.1:0").map_err(|_| "无法分配本机统计端口")?;
    let port = listener
        .local_addr()
        .map_err(|_| "无法分配本机统计端口")?
        .port();
    if !config["api"].is_object() {
        config["api"] = json!({"tag":"ai-free-vpn-stats","services":["StatsService"]});
    }
    let tag = config["api"]["tag"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("统计 API 标签无效")?
        .to_owned();
    if config["outbounds"]
        .as_array()
        .is_some_and(|a| a.iter().any(|o| o["tag"] == tag))
    {
        return Err("统计 API 标签与出站标签冲突".into());
    }
    config["api"]["services"] = json!(["StatsService"]);
    if !config["stats"].is_object() {
        config["stats"] = json!({});
    }
    if !config["policy"].is_object() {
        config["policy"] = json!({});
    }
    if !config["policy"]["system"].is_object() {
        config["policy"]["system"] = json!({});
    }
    config["policy"]["system"]["statsInboundUplink"] = json!(true);
    config["policy"]["system"]["statsInboundDownlink"] = json!(true);
    config["inbounds"].as_array_mut().ok_or("统计缺少应用入站")?.push(json!({"tag":"ai-free-vpn-stats-in","listen":"127.0.0.1","port":port,"protocol":"dokodemo-door","settings":{"address":"127.0.0.1","network":"tcp"}}));
    if !config["routing"].is_object() {
        config["routing"] = json!({});
    }
    if config["routing"]["rules"].is_null() {
        config["routing"]["rules"] = json!([]);
    }
    config["routing"]["rules"]
        .as_array_mut()
        .ok_or("统计路由规则格式无效")?
        .insert(
            0,
            json!({"type":"field","inboundTag":["ai-free-vpn-stats-in"],"outboundTag":tag}),
        );
    Ok(port)
}
fn counters(source: &Source) -> Result<(u64, u64), String> {
    #[cfg(target_os = "android")]
    return tauri::async_runtime::block_on(grpc::counters(source.port.ok_or("核心未启用统计")?));
    #[cfg(not(target_os = "android"))]
    counters_cli(source)
}
#[path = "stats_grpc.rs"]
mod grpc;
#[cfg(not(target_os = "android"))]
fn counters_cli(source: &Source) -> Result<(u64, u64), String> {
    let port = source.port.ok_or("核心未启用统计")?;
    let output = Command::new(&source.core)
        .args([
            "api",
            "statsquery",
            &format!("--server=127.0.0.1:{port}"),
            "--timeout=1",
            "-pattern",
            "inbound>>>",
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|_| "无法读取核心统计")?;
    if !output.status.success() || output.stdout.len() > 65536 {
        return Err("核心统计暂不可用".into());
    }
    parse(&output.stdout)
}
fn parse(bytes: &[u8]) -> Result<(u64, u64), String> {
    let value: Value = serde_json::from_slice(bytes).map_err(|_| "核心统计格式无效")?;
    let mut up = 0u64;
    let mut down = 0u64;
    if value.is_object() && value["stat"].is_null() {
        return Ok((0, 0));
    }
    for s in value["stat"].as_array().ok_or("核心统计格式无效")? {
        let n = s["value"]
            .as_u64()
            .or_else(|| s["value"].as_str().and_then(|s| s.parse().ok()))
            .ok_or("核心统计值无效")?;
        match s["name"].as_str() {
            Some(
                "inbound>>>vpn-in>>>traffic>>>uplink" | "inbound>>>proxy-in>>>traffic>>>uplink",
            ) => up = up.saturating_add(n),
            Some(
                "inbound>>>vpn-in>>>traffic>>>downlink" | "inbound>>>proxy-in>>>traffic>>>downlink",
            ) => down = down.saturating_add(n),
            _ => (),
        }
    }
    Ok((up, down))
}
pub fn start(root: PathBuf, engine: Arc<Mutex<crate::engine::Engine>>) -> Result<(), String> {
    let path = root.join("traffic-history.json");
    let mut history = if path.exists() {
        let b = std::fs::read(&path).map_err(|_| "无法读取统计历史")?;
        if b.len() > 1048576 {
            return Err("统计历史过大".into());
        }
        let rows: Vec<Session> = serde_json::from_slice(&b).map_err(|_| "统计历史格式无效")?;
        if rows.len() > 1000 {
            return Err("统计历史过大".into());
        }
        rows
    } else {
        vec![]
    };
    let active = root.join("traffic-active.json");
    if active.exists() {
        let b = std::fs::read(&active).map_err(|_| "无法读取统计历史")?;
        if b.len() > 16384 {
            return Err("统计历史过大".into());
        }
        let row: Session = serde_json::from_slice(&b).map_err(|_| "统计历史格式无效")?;
        if !row.id.is_empty() && !history.iter().any(|r| r.id == row.id) {
            history.push(row);
            if history.len() > 1000 {
                history.remove(0);
            }
            crate::engine::private_write(
                &path,
                &serde_json::to_vec(&history).map_err(|_| "统计记录编码失败")?,
            )
            .map_err(|_| "统计记录保存失败")?;
        }
        std::fs::remove_file(active).map_err(|_| "统计记录保存失败")?;
    }
    STORE
        .set(Mutex::new(Store {
            root,
            traffic: Traffic::default(),
            history,
            current: None,
            key: 0,
            previous: None,
            checkpoint: Instant::now(),
            write_error: None,
        }))
        .map_err(|_| "统计已经初始化")?;
    std::thread::spawn(move || {
        loop {
            let epoch = SAMPLE_EPOCH.load(Ordering::SeqCst);
            let source = engine.lock().ok().map(|mut e| e.telemetry_source());
            if let Some(src) = source {
                if src.state == "connected" {
                    let result = counters(&src);
                    // Never hold STORE while acquiring Engine: stop holds Engine then STORE.
                    let same = engine
                        .lock()
                        .ok()
                        .map(|mut e| e.telemetry_source())
                        .is_some_and(|current| {
                            current.state == "connected"
                                && current.generation == src.generation
                                && current.port == src.port
                        });
                    if !same || SAMPLE_EPOCH.load(Ordering::SeqCst) != epoch {
                        std::thread::sleep(Duration::from_secs(1));
                        continue;
                    }
                    if let Ok(mut s) = STORE.get().unwrap().lock() {
                        if SAMPLE_EPOCH.load(Ordering::SeqCst) != epoch {
                            continue;
                        }
                        if s.key != src.generation || s.current.is_none() {
                            s.write_error = end(&mut s).err();
                            s.key = src.generation;
                            s.traffic = Traffic::default();
                            s.traffic.error = s.write_error.clone();
                            s.current = Some(Session {
                                id: format!(
                                    "{}-{}-{}",
                                    std::process::id(),
                                    src.generation,
                                    SystemTime::now()
                                        .duration_since(UNIX_EPOCH)
                                        .unwrap_or_default()
                                        .as_nanos()
                                ),
                                profile_name: src.name,
                                started: now(),
                                ..Default::default()
                            });
                            s.checkpoint = Instant::now() - Duration::from_secs(15);
                        }
                        match result {
                            Ok((up, down)) => {
                                let stamp = Instant::now();
                                let (du, dd, dt) = s
                                    .previous
                                    .map(|(pu, pd, at)| {
                                        (
                                            if up >= pu { up - pu } else { up },
                                            if down >= pd { down - pd } else { down },
                                            stamp.duration_since(at).as_secs_f64(),
                                        )
                                    })
                                    .unwrap_or((up, down, 0.));
                                s.previous = Some((up, down, stamp));
                                s.traffic.uploaded = s.traffic.uploaded.saturating_add(du);
                                s.traffic.downloaded = s.traffic.downloaded.saturating_add(dd);
                                s.traffic.upload_bps = if dt > 0. { du as f64 / dt } else { 0. };
                                s.traffic.download_bps = if dt > 0. { dd as f64 / dt } else { 0. };
                                s.traffic.available = true;
                                s.traffic.error = None;
                                let point = Sample {
                                    time: now(),
                                    upload_bps: s.traffic.upload_bps,
                                    download_bps: s.traffic.download_bps,
                                };
                                s.traffic.samples.push(point);
                                if s.traffic.samples.len() > 60 {
                                    s.traffic.samples.remove(0);
                                }
                            }
                            Err(e) => {
                                s.traffic.available = false;
                                s.traffic.error = Some(e);
                                s.traffic.upload_bps = 0.;
                                s.traffic.download_bps = 0.;
                            }
                        }
                        if s.checkpoint.elapsed() >= Duration::from_secs(15) {
                            if let Err(e) = checkpoint(&mut s) {
                                s.write_error = Some(e);
                            }
                        }
                        if s.write_error.is_some() {
                            s.traffic.error = s.write_error.clone();
                        }
                    }
                } else if let Ok(mut s) = STORE.get().unwrap().lock() {
                    s.traffic.available = false;
                    s.traffic.upload_bps = 0.;
                    s.traffic.download_bps = 0.;
                    if !["connecting", "reconnecting", "blocked"].contains(&src.state.as_str()) {
                        if let Err(e) = end(&mut s) {
                            s.write_error = Some(e.clone());
                            s.traffic.error = Some(e);
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(6));
        }
    });
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_integers_and_only_app_inbound() {
        let (u,d)=parse(br#"{"stat":[{"name":"inbound>>>vpn-in>>>traffic>>>uplink","value":"9007199254740993"},{"name":"inbound>>>proxy-in>>>traffic>>>uplink","value":7},{"name":"inbound>>>vpn-in>>>traffic>>>downlink","value":17},{"name":"inbound>>>proxy-in>>>traffic>>>downlink","value":11},{"name":"inbound>>>ai-free-vpn-stats-in>>>traffic>>>downlink","value":1000}]}"#).unwrap();
        assert_eq!(u, 9007199254741000);
        assert_eq!(d, 28);
    }
    #[test]
    fn rejects_negative_counter() {
        assert!(parse(br#"{"stat":[{"name":"x","value":-1}]}"#).is_err());
    }
}
