//! Real official Xray StatsService counters; no synthetic samples or node probes.
use ai_free_vpn_model::traffic::{PolicyUse, Sample, Session, Traffic};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
static SAMPLE_EPOCH: AtomicU64 = AtomicU64::new(0);
#[cfg(test)]
#[path = "traffic_stats_tests.rs"]
mod integration_tests;
struct Store {
    traffic: Traffic,
    active: bool,
    key: u64,
    previous: Option<(u64, u64, Instant)>,
    lines: HashMap<String, u64>,
    /// Samples since the line in use was last decided.
    since_line: u8,
    /// Last reading of each way out, and what it carried during this connection.
    outbounds: HashMap<String, u64>,
    carried: HashMap<String, u64>,
}
#[derive(Clone)]
pub struct Source {
    pub port: Option<u16>,
    pub generation: u64,
    pub state: String,
    /// Line tags and node names of a running automatic selection; empty for any other node.
    pub lines: Vec<(String, String)>,
    /// Tags of the ways out shown per policy.
    pub policies: Vec<String>,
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
fn end(s: &mut Store) {
    s.active = false;
    s.previous = None;
    s.lines.clear();
    s.since_line = 0;
    s.outbounds.clear();
    s.carried.clear();
    s.traffic = Traffic::default();
}
pub fn finish() {
    SAMPLE_EPOCH.fetch_add(1, Ordering::SeqCst);
    crate::insights::clear();
    if let Some(s) = STORE.get() {
        if let Ok(mut s) = s.lock() {
            end(&mut s);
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
    for counted in [
        "statsInboundUplink",
        "statsInboundDownlink",
        "statsOutboundUplink",
        "statsOutboundDownlink",
    ] {
        config["policy"]["system"][counted] = json!(true);
    }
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
/// Bytes per counter since the core started, read once for everything shown.
fn counters(source: &Source) -> Result<Vec<(String, u64)>, String> {
    tauri::async_runtime::block_on(grpc::query(
        source.port.ok_or("核心未启用统计")?,
        ">>>traffic>>>",
    ))
}
#[path = "stats_grpc.rs"]
mod grpc;
/// Bytes each automatic-selection line has carried since the core started.
#[cfg(test)]
pub(crate) fn line_totals(source: &Source) -> Result<HashMap<String, u64>, String> {
    Ok(per_outbound(&counters(source)?, |tag| {
        source.lines.iter().any(|(line, _)| line == tag)
    }))
}
/// What the running connection did so far.
pub fn session() -> Session {
    let Some((available, policies)) = STORE.get().and_then(|s| s.lock().ok()).map(|s| {
        let mut policies: Vec<PolicyUse> = s
            .carried
            .iter()
            .filter(|(_, bytes)| **bytes > 0)
            .map(|(name, bytes)| PolicyUse {
                name: name.clone(),
                bytes: *bytes,
            })
            .collect();
        policies.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
        (s.active, policies)
    }) else {
        return Session::default();
    };
    if available {
        crate::insights::session(policies)
    } else {
        Session::default()
    }
}
/// Upload and download of one way out count together; other counters are ignored.
fn per_outbound(stats: &[(String, u64)], wanted: impl Fn(&str) -> bool) -> HashMap<String, u64> {
    let mut totals = HashMap::new();
    for (name, value) in stats {
        let mut parts = name.split(">>>");
        if let (Some("outbound"), Some(tag), Some("traffic"), Some("uplink" | "downlink"), None) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) {
            if wanted(tag) {
                let total: &mut u64 = totals.entry(tag.to_owned()).or_default();
                *total = total.saturating_add(*value);
            }
        }
    }
    totals
}
/// Upload and download of the entrances applications use.
fn entrances(stats: &[(String, u64)]) -> (u64, u64) {
    let (mut up, mut down) = (0u64, 0u64);
    for (name, value) in stats {
        match name.as_str() {
            "inbound>>>vpn-in>>>traffic>>>uplink" | "inbound>>>proxy-in>>>traffic>>>uplink" => {
                up = up.saturating_add(*value)
            }
            "inbound>>>vpn-in>>>traffic>>>downlink" | "inbound>>>proxy-in>>>traffic>>>downlink" => {
                down = down.saturating_add(*value)
            }
            _ => (),
        }
    }
    (up, down)
}
/// Growth since the last reading. A replaced core counts from zero again.
fn growth(before: u64, now: u64) -> u64 {
    if now >= before { now - before } else { now }
}
/// The periodic line checks move a few kilobytes over every line. A line counts as the one in
/// use only when it clearly carried the traffic since the last sample.
const BUSY: u64 = 32 * 1024;
const INTERVAL: Duration = Duration::from_secs(2);
/// Three minutes of the chart.
const SAMPLES: usize = 90;
/// The line in use is decided over six seconds of traffic.
const LINE_SAMPLES: u8 = 3;
fn busiest(previous: &HashMap<String, u64>, current: &HashMap<String, u64>) -> Option<String> {
    let mut grown: Vec<(u64, &String)> = current
        .iter()
        .map(|(tag, total)| {
            let before = previous.get(tag).copied().unwrap_or(0);
            (growth(before, *total), tag)
        })
        .collect();
    grown.sort_unstable_by(|a, b| b.cmp(a));
    let (most, tag) = grown.first()?;
    let next = grown.get(1).map_or(0, |(bytes, _)| *bytes);
    (*most >= BUSY && *most / 2 >= next).then(|| (*tag).clone())
}
pub(crate) fn active_line(
    lines: &[(String, String)],
    previous: &HashMap<String, u64>,
    current: &HashMap<String, u64>,
) -> Option<String> {
    let tag = busiest(previous, current)?;
    lines
        .iter()
        .find(|(line, _)| *line == tag)
        .map(|(_, name)| name.clone())
}
pub fn start(root: PathBuf, engine: Arc<Mutex<crate::engine::Engine>>) -> Result<(), String> {
    crate::privacy::purge_legacy(&root)?;
    STORE
        .set(Mutex::new(Store {
            traffic: Traffic::default(),
            active: false,
            key: 0,
            previous: None,
            lines: HashMap::new(),
            since_line: 0,
            outbounds: HashMap::new(),
            carried: HashMap::new(),
        }))
        .map_err(|_| "统计已经初始化")?;
    std::thread::spawn(move || {
        loop {
            let epoch = SAMPLE_EPOCH.load(Ordering::SeqCst);
            let source = engine.lock().ok().map(|mut e| e.traffic_source());
            if let Some(src) = source {
                if src.state == "connected" {
                    let result = counters(&src);
                    // Never hold STORE while acquiring Engine: stop holds Engine then STORE.
                    let same = engine
                        .lock()
                        .ok()
                        .map(|mut e| e.traffic_source())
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
                        if s.key != src.generation || !s.active {
                            end(&mut s);
                            s.key = src.generation;
                            s.traffic = Traffic::default();
                            s.active = true;
                        }
                        match result {
                            Ok(stats) => {
                                let (up, down) = entrances(&stats);
                                let stamp = Instant::now();
                                let (du, dd, dt) = s
                                    .previous
                                    .map(|(pu, pd, at)| {
                                        (
                                            growth(pu, up),
                                            growth(pd, down),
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
                                let outbounds = per_outbound(&stats, |tag| {
                                    src.policies.iter().any(|policy| policy == tag)
                                });
                                for (tag, bytes) in &outbounds {
                                    let more =
                                        growth(s.outbounds.get(tag).copied().unwrap_or(0), *bytes);
                                    // An automatic line is shown under the name of its node.
                                    let name = src
                                        .lines
                                        .iter()
                                        .find(|(line, _)| line == tag)
                                        .map_or(tag, |(_, name)| name);
                                    let carried = s.carried.entry(name.clone()).or_default();
                                    *carried = carried.saturating_add(more);
                                }
                                s.outbounds = outbounds;
                                s.since_line += 1;
                                if !src.lines.is_empty() && s.since_line >= LINE_SAMPLES {
                                    s.since_line = 0;
                                    let lines = per_outbound(&stats, |tag| {
                                        src.lines.iter().any(|(line, _)| line == tag)
                                    });
                                    // Light traffic names no line. Keep the last answer of this
                                    // connection until another line clearly carries the traffic.
                                    if let Some(line) = active_line(&src.lines, &s.lines, &lines) {
                                        s.traffic.active_line = Some(line);
                                    }
                                    s.lines = lines;
                                }
                                let point = Sample {
                                    time: now(),
                                    upload_bps: s.traffic.upload_bps,
                                    download_bps: s.traffic.download_bps,
                                };
                                s.traffic.samples.push(point);
                                if s.traffic.samples.len() > SAMPLES {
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
                    }
                } else if let Ok(mut s) = STORE.get().unwrap().lock() {
                    s.traffic.available = false;
                    s.traffic.upload_bps = 0.;
                    s.traffic.download_bps = 0.;
                    if !["connecting", "reconnecting", "blocked"].contains(&src.state.as_str()) {
                        // Also when no sample was taken yet: a short connection leaves nothing.
                        crate::insights::clear();
                        end(&mut s);
                    }
                }
            }
            std::thread::sleep(INTERVAL);
        }
    });
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn stats(entries: &[(&str, u64)]) -> Vec<(String, u64)> {
        entries
            .iter()
            .map(|(name, bytes)| ((*name).to_owned(), *bytes))
            .collect()
    }
    #[test]
    fn exact_integers_and_only_app_inbound() {
        let (u, d) = entrances(&stats(&[
            ("inbound>>>vpn-in>>>traffic>>>uplink", 9007199254740993),
            ("inbound>>>proxy-in>>>traffic>>>uplink", 7),
            ("inbound>>>vpn-in>>>traffic>>>downlink", 17),
            ("inbound>>>proxy-in>>>traffic>>>downlink", 11),
            ("inbound>>>ai-free-vpn-stats-in>>>traffic>>>downlink", 1000),
            ("outbound>>>proxy>>>traffic>>>downlink", 1000),
        ]));
        assert_eq!(u, 9007199254741000);
        assert_eq!(d, 28);
        assert_eq!((growth(5, 9), growth(9, 5)), (4, 5));
    }
    #[test]
    fn line_in_use_needs_clear_traffic_on_one_known_line() {
        let lines = vec![
            ("line-000".to_owned(), "First".to_owned()),
            ("line-001".to_owned(), "Second".to_owned()),
        ];
        let stats = stats(&[
            ("outbound>>>line-000>>>traffic>>>uplink", 1000),
            ("outbound>>>line-000>>>traffic>>>downlink", 70000),
            ("outbound>>>line-001>>>traffic>>>downlink", 4000),
            ("outbound>>>line-009>>>traffic>>>downlink", 900000),
            ("outbound>>>direct>>>traffic>>>downlink", 900000),
            ("inbound>>>vpn-in>>>traffic>>>downlink", 900000),
            ("outbound>>>line-000>>>traffic>>>downlink>>>x", 900000),
        ]);
        // Only the lines of this connection count; both directions add up.
        let first = per_outbound(&stats, |tag| lines.iter().any(|(line, _)| line == tag));
        assert_eq!(
            first,
            HashMap::from([
                ("line-000".to_owned(), 71000),
                ("line-001".to_owned(), 4000)
            ])
        );
        assert_eq!(
            busiest(&HashMap::new(), &first).as_deref(),
            Some("line-000")
        );
        let grow = |a: u64, b: u64| {
            HashMap::from([
                ("line-000".to_owned(), 71000 + a),
                ("line-001".to_owned(), 4000 + b),
            ])
        };
        // The periodic checks alone, or two lines sharing the traffic, decide nothing.
        assert_eq!(busiest(&first, &grow(6000, 6000)), None);
        assert_eq!(busiest(&first, &grow(40000, 30000)), None);
        assert_eq!(busiest(&first, &grow(0, 0)), None);
        assert_eq!(
            busiest(&first, &grow(6000, 90000)).as_deref(),
            Some("line-001")
        );
        // The displayed name follows the winner, and no clear winner clears an old name.
        assert_eq!(
            active_line(&lines, &first, &grow(6000, 90000)).as_deref(),
            Some("Second")
        );
        assert_eq!(active_line(&lines, &first, &grow(6000, 6000)), None);
        // A restarted core counts from zero again.
        let restarted = HashMap::from([("line-001".to_owned(), 50000)]);
        assert_eq!(
            busiest(&grow(0, 900000), &restarted).as_deref(),
            Some("line-001")
        );
        assert_eq!(busiest(&first, &HashMap::new()), None);
    }
}
