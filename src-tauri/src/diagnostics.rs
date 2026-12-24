//! On-demand diagnostics restricted to this application's current active connection.
//! Official services: Cloudflare speedtest /cdn-cgi/trace, /__down, /__up;
//! proxycheck.io stable v3. Missing provider fields remain None.
use crate::engine::Engine;
use ai_free_vpn_model::{
    Snapshot,
    diagnostics::{IpInfo, LatencyReading, SpeedProgress, SpeedResult},
};
use reqwest::{Client, Response};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    future::Future,
    net::IpAddr,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const EDGE: &str = "https://speed.cloudflare.com";
const IP_SOURCE: &str = "Cloudflare trace";
const RISK_SOURCE: &str = "Proxycheck.io v3";
static NEXT_JOB: AtomicU64 = AtomicU64::new(1);
static JOB: Mutex<Option<Arc<Job>>> = Mutex::new(None);
static IP_BUSY: AtomicBool = AtomicBool::new(false);
static LATENCY_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static LATENCY_CACHE: Mutex<Option<(Connection, LatencyReading, Instant)>> = Mutex::new(None);
static LATENCY_CLIENT: Mutex<Option<(Connection, Client)>> = Mutex::new(None);
type RiskCache = BTreeMap<String, (u64, Value)>;
static RISK_CACHE: OnceLock<Mutex<RiskCache>> = OnceLock::new();

struct Job {
    active: AtomicBool,
    cancelled: AtomicBool,
    started: Instant,
    progress: Mutex<SpeedProgress>,
}
impl Job {
    fn phase(&self, phase: &str) {
        if let Ok(mut progress) = self.progress.lock() {
            progress.phase = phase.into();
            progress.current_mbps = None;
        }
    }
    fn transfer(&self, completed: u64, total: u64, segment: u64, elapsed: Duration) {
        if let Ok(mut progress) = self.progress.lock() {
            progress.completed_bytes = completed.min(total);
            progress.total_bytes = total;
            // Upload body polling reports submitted bytes, not network ACKs.
            // Only show a live rate for bytes actually received during download.
            progress.current_mbps = (progress.phase == "download").then(|| mbps(segment, elapsed));
            progress.elapsed_ms = self.started.elapsed().as_millis() as u64;
        }
    }
}
struct ActiveGuard(Arc<Job>);
impl Drop for ActiveGuard {
    fn drop(&mut self) {
        self.0.active.store(false, Ordering::Release);
    }
}
struct IpGuard;
impl Drop for IpGuard {
    fn drop(&mut self) {
        IP_BUSY.store(false, Ordering::Release);
    }
}
// One current zero-byte HTTP round trip through the active SOCKS listener. No bulk
// speed test, system proxy, external DNS resolution or direct-route fallback.
use crate::http_latency::sample as latency_sample;
pub async fn verify_connection(engine: Arc<Mutex<Engine>>) -> Result<LatencyReading, String> {
    let connection = Connection::capture(&engine).map_err(|_| "E_NOT_CONNECTED")?;
    let client = connection.latency_client().map_err(|_| "E_PROXY")?;
    // Automatic selection starts on its fallback line and moves to the fastest line when the
    // first round of line checks has answered. Judge the connection after that round, and once
    // more if the first measurement still met a line that does not answer.
    let pool = engine.lock().map_err(|_| "E_STATE_BUSY")?.automatic_pool();
    let mut measured = Err("E_TIMEOUT".to_owned());
    for _ in 0..if pool { 2 } else { 1 } {
        if pool {
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
        measured = tokio::time::timeout(
            Duration::from_secs(8),
            guarded(
                &engine,
                &connection,
                None,
                crate::http_latency::measure(&client),
            ),
        )
        .await
        .unwrap_or_else(|_| Err("E_TIMEOUT".into()));
        if measured.is_ok() {
            break;
        }
    }
    let ms = measured?;
    let reading = LatencyReading {
        measured_at_ms: crate::http_latency::now_ms(),
        method: crate::http_latency::METHOD.into(),
        profile_id: connection.profile_id.clone(),
        connection_mode: connection.mode.clone(),
        latency_ms: Some(ms),
        error_code: None,
    };
    *LATENCY_CACHE.lock().map_err(|_| "E_STATE_BUSY")? =
        Some((connection, reading.clone(), Instant::now()));
    Ok(reading)
}

/// Whether anything answers through the running connection. A second, unrelated service that the
/// application already uses for updates is asked before a line is called silent, so that an
/// outage of one service never restarts a working tunnel.
pub async fn line_answers(engine: Arc<Mutex<Engine>>) -> Result<bool, String> {
    let connection = Connection::capture(&engine).map_err(|_| "E_NOT_CONNECTED")?;
    let client = connection.latency_client().map_err(|_| "E_PROXY")?;
    for url in [
        "https://speed.cloudflare.com/__down?bytes=0",
        "https://github.com/",
    ] {
        // Any HTTP status is an answer; the body is never read.
        let request = client.head(url).timeout(Duration::from_secs(6)).send();
        if request.await.is_ok() {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn cached_latency(engine: Arc<Mutex<Engine>>) -> Result<LatencyReading, String> {
    let connection = Connection::capture(&engine).map_err(|_| "E_NOT_CONNECTED")?;
    if let Some((scope, reading, sampled)) =
        LATENCY_CACHE.lock().map_err(|_| "E_STATE_BUSY")?.as_ref()
    {
        if scope == &connection && sampled.elapsed() < Duration::from_secs(30) {
            return Ok(reading.clone());
        }
    }
    Ok(LatencyReading {
        profile_id: connection.profile_id,
        connection_mode: connection.mode,
        ..Default::default()
    })
}

pub async fn latency(engine: Arc<Mutex<Engine>>) -> Result<LatencyReading, String> {
    let requested = Instant::now();
    let _serial = LATENCY_LOCK.lock().await;
    let connection = Connection::capture(&engine).map_err(|_| "E_NOT_CONNECTED")?;
    if let Some((scope, reading, sampled)) =
        LATENCY_CACHE.lock().map_err(|_| "E_STATE_BUSY")?.as_ref()
    {
        if scope == &connection && *sampled >= requested {
            return Ok(reading.clone());
        }
    }
    let mut result = LatencyReading {
        measured_at_ms: crate::http_latency::now_ms(),
        method: crate::http_latency::METHOD.into(),
        profile_id: connection.profile_id.clone(),
        connection_mode: connection.mode.clone(),
        ..Default::default()
    };
    let client = connection.latency_client().map_err(|_| "E_PROXY")?;
    let probe = guarded(
        &engine,
        &connection,
        None,
        crate::http_latency::measure(&client),
    );
    match tokio::time::timeout(Duration::from_secs(8), probe).await {
        Ok(Ok(ms)) => result.latency_ms = Some(ms),
        Ok(Err(code)) => {
            result.error_code = Some(if code.starts_with("E_") {
                code
            } else {
                "E_CHANGED".into()
            })
        }
        Err(_) => result.error_code = Some("E_TIMEOUT".into()),
    }
    let valid = connection.verify(&engine);
    if result.error_code.is_some() || valid.is_err() {
        if let Ok(mut pool) = LATENCY_CLIENT.lock() {
            *pool = None;
        }
    }
    valid.map_err(|_| "E_CHANGED")?;
    result.measured_at_ms = crate::http_latency::now_ms();
    *LATENCY_CACHE.lock().map_err(|_| "E_STATE_BUSY")? =
        Some((connection, result.clone(), Instant::now()));
    Ok(result)
}

#[derive(Clone, PartialEq)]
struct Connection {
    mode: String,
    profile_id: String,
    port: u16,
    generation: u64,
}
impl Connection {
    fn from_snapshot(snapshot: &Snapshot) -> Result<Self, String> {
        if snapshot.state != "connected" {
            return Err("请先连接 OpenGodAI FreeVPN，再运行网络诊断".into());
        }
        if !["tun", "socks"].contains(&snapshot.mode.as_str()) {
            return Err("当前连接模式不支持诊断".into());
        }
        let profile_id = snapshot.selected_id.clone().ok_or("当前连接没有选中节点")?;
        if snapshot.network.socks_port == 0 {
            return Err("本地代理端口无效".into());
        }
        Ok(Self {
            mode: snapshot.mode.clone(),
            profile_id,
            port: snapshot.network.socks_port,
            generation: 0,
        })
    }
    fn capture(engine: &Arc<Mutex<Engine>>) -> Result<Self, String> {
        let mut engine = engine.lock().map_err(|_| "连接状态不可用")?;
        let (snapshot, generation) = engine.active_snapshot();
        let mut connection = Self::from_snapshot(&snapshot)?;
        connection.generation = generation
            .wrapping_mul(1_000_003)
            .wrapping_add(engine.connection_revision());
        Ok(connection)
    }
    fn verify(&self, engine: &Arc<Mutex<Engine>>) -> Result<(), String> {
        if Self::capture(engine)? != *self {
            return Err("连接或节点已变化，诊断已停止".into());
        }
        Ok(())
    }
    fn client(&self) -> Result<Client, String> {
        let builder = Client::builder()
            .no_proxy()
            .referer(false)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(120))
            .no_gzip()
            .no_brotli()
            .no_deflate()
            .no_zstd()
            .user_agent("AI-Free-VPN/0.1 diagnostics");
        // Both TUN and proxy mode expose the application's strict loopback SOCKS
        // listener. Remote DNS stays inside that connection, and a stopped core
        // produces a proxy error rather than a physical-interface fallback.
        let builder = builder.proxy(
            reqwest::Proxy::all(format!("socks5h://127.0.0.1:{}", self.port))
                .map_err(|_| "无法配置本地代理通道")?,
        );
        builder.build().map_err(|_| "无法创建受限诊断连接".into())
    }
    fn latency_client(&self) -> Result<Client, String> {
        let mut pool = LATENCY_CLIENT.lock().map_err(|_| "延迟连接状态不可用")?;
        if let Some((connection, client)) = pool.as_ref() {
            if connection == self {
                return Ok(client.clone());
            }
        }
        let client = self.client()?;
        *pool = Some((self.clone(), client.clone()));
        Ok(client)
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn mbps(bytes: u64, elapsed: Duration) -> f64 {
    bytes as f64 * 8.0 / 1_000_000.0 / elapsed.as_secs_f64().max(0.000001)
}

async fn guarded<T, F>(
    engine: &Arc<Mutex<Engine>>,
    connection: &Connection,
    job: Option<&Arc<Job>>,
    future: F,
) -> Result<T, String>
where
    F: Future<Output = Result<T, String>>,
{
    connection.verify(engine)?;
    if job.is_some_and(|job| job.cancelled.load(Ordering::Acquire)) {
        return Err("测速已取消".into());
    }
    tokio::pin!(future);
    let mut interval = tokio::time::interval(Duration::from_millis(200));
    loop {
        tokio::select! {
            _=interval.tick()=>{
                if job.is_some_and(|job|job.cancelled.load(Ordering::Acquire)){return Err("测速已取消".into());}
                connection.verify(engine)?;
            }
            result=&mut future=>{
                connection.verify(engine)?;
                if job.is_some_and(|job|job.cancelled.load(Ordering::Acquire)){return Err("测速已取消".into());}
                return result;
            }
        }
    }
}

fn status_response(response: Response) -> Result<Response, String> {
    match response.status().as_u16() {
        200..=299 => Ok(response),
        429 => Err("数据源请求配额已用完，请稍后重试".into()),
        _ => Err("诊断数据源返回错误状态".into()),
    }
}
async fn bounded(mut response: Response, limit: usize) -> Result<Vec<u8>, String> {
    if response
        .content_length()
        .is_some_and(|size| size > limit as u64)
    {
        return Err("诊断响应超过大小限制".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "诊断数据读取失败")? {
        if bytes.len().saturating_add(chunk.len()) > limit {
            return Err("诊断响应超过大小限制".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}
async fn request_bytes(client: &Client, url: &str, limit: usize) -> Result<Vec<u8>, String> {
    let response = client
        .get(url)
        .timeout(Duration::from_secs(15))
        .header(reqwest::header::CACHE_CONTROL, "no-cache")
        .header(reqwest::header::ACCEPT_ENCODING, "identity")
        .send()
        .await
        .map_err(|_| "诊断请求失败或连接超时")?;
    bounded(status_response(response)?, limit).await
}

fn trace_info(text: &str, connection: &Connection) -> Result<IpInfo, String> {
    let fields: BTreeMap<_, _> = text
        .lines()
        .filter_map(|line| line.split_once('='))
        .collect();
    let ip: IpAddr = fields
        .get("ip")
        .ok_or("IP 数据源没有返回出口地址")?
        .parse()
        .map_err(|_| "IP 数据源返回了无效地址")?;
    Ok(IpInfo {
        ip: ip.to_string(),
        family: if ip.is_ipv4() { "IPv4" } else { "IPv6" }.into(),
        country_code: fields
            .get("loc")
            .filter(|v| v.len() == 2)
            .map(|v| v.to_string()),
        cloudflare_edge: fields
            .get("colo")
            .filter(|v| v.len() <= 8)
            .map(|v| v.to_string()),
        observed_at: now(),
        ip_source: IP_SOURCE.into(),
        risk_source: RISK_SOURCE.into(),
        connection_mode: connection.mode.clone(),
        profile_id: connection.profile_id.clone(),
        ..IpInfo::default()
    })
}
fn text(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(|s| {
            s.chars()
                .filter(|c| !c.is_control())
                .take(200)
                .collect::<String>()
        })
        .filter(|s| !s.is_empty())
}
fn enrich(info: &mut IpInfo, value: &Value, timestamp: u64, cached: bool) -> Result<(), String> {
    if !matches!(value["status"].as_str(), Some("ok" | "warning")) {
        return Err("IP 风险数据源暂时不可用或已达到匿名配额".into());
    }
    let record = &value[&info.ip];
    if !record.is_object() {
        return Err("IP 风险数据源未返回此地址的信息".into());
    }
    let network = &record["network"];
    let location = &record["location"];
    let detections = &record["detections"];
    info.asn = text(&network["asn"]);
    info.isp = text(&network["provider"]);
    info.organisation = text(&network["organisation"]);
    info.network_type = text(&network["type"]);
    info.hostname = text(&network["hostname"]);
    info.country = text(&location["country"]);
    info.country_code = text(&location["isocode"]).or_else(|| info.country_code.clone());
    info.region = text(&location["region"]);
    info.city = text(&location["city"]);
    info.hosting = detections["hosting"].as_bool();
    info.proxy = detections["proxy"].as_bool();
    info.vpn = detections["vpn"].as_bool();
    info.tor = detections["tor"].as_bool();
    info.compromised = detections["compromised"].as_bool();
    info.anonymous = detections["anonymous"].as_bool();
    info.risk_score = record["risk"]
        .as_u64()
        .filter(|n| *n <= 100)
        .map(|n| n as u8);
    info.confidence = detections["confidence"]
        .as_u64()
        .filter(|n| *n <= 100)
        .map(|n| n as u8);
    info.provider_updated_at = text(&record["last_updated"]);
    info.risk_queried_at = Some(timestamp);
    info.risk_cached = cached;
    if value["status"] == "warning" {
        info.warning = Some("数据源返回配额或服务提示；仅显示已提供的字段".into());
    }
    Ok(())
}

pub async fn ip_info(engine: Arc<Mutex<Engine>>) -> Result<IpInfo, String> {
    {
        let current = JOB.lock().map_err(|_| "测速状态不可用")?;
        if current
            .as_ref()
            .is_some_and(|j| j.active.load(Ordering::Acquire))
        {
            return Err("测速期间请稍后查询 IP，避免影响测量".into());
        }
        if IP_BUSY
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err("IP 信息正在查询".into());
        }
    }
    let _guard = IpGuard;
    let connection = Connection::capture(&engine)?;
    let client = connection.client()?;
    let bytes = guarded(
        &engine,
        &connection,
        None,
        request_bytes(&client, &format!("{EDGE}/cdn-cgi/trace"), 8192),
    )
    .await?;
    let mut info = trace_info(
        std::str::from_utf8(&bytes).map_err(|_| "IP 响应格式无效")?,
        &connection,
    )?;
    let cached = RISK_CACHE
        .get_or_init(Mutex::default)
        .lock()
        .ok()
        .and_then(|cache| cache.get(&info.ip).cloned())
        .filter(|(at, _)| now().saturating_sub(*at) < 600);
    if let Some((at, value)) = cached {
        enrich(&mut info, &value, at, true)?;
        return Ok(info);
    }
    let url = format!(
        "https://proxycheck.io/v3/{}?ver=24-June-2026&tag=0&p=0",
        info.ip
    );
    let response = guarded(
        &engine,
        &connection,
        None,
        request_bytes(&client, &url, 262144),
    )
    .await;
    // A connection failure is not a partial success: never label direct traffic as VPN data.
    connection.verify(&engine)?;
    match response.and_then(|bytes| {
        serde_json::from_slice::<Value>(&bytes).map_err(|_| "IP 风险响应格式无效".into())
    }) {
        Ok(value) => {
            let timestamp = now();
            match enrich(&mut info, &value, timestamp, false) {
                Ok(()) => {
                    if let Ok(mut cache) = RISK_CACHE.get_or_init(Mutex::default).lock() {
                        if cache.len() >= 64 {
                            cache.clear();
                        }
                        cache.insert(info.ip.clone(), (timestamp, value));
                    }
                }
                Err(error) => info.warning = Some(error),
            }
        }
        Err(error) => info.warning = Some(error),
    }
    Ok(info)
}

pub fn speed_status() -> SpeedProgress {
    JOB.lock()
        .ok()
        .and_then(|job| {
            job.as_ref().and_then(|job| {
                job.progress.lock().ok().map(|p| {
                    let mut p = p.clone();
                    if job.active.load(Ordering::Acquire) {
                        p.elapsed_ms = job.started.elapsed().as_millis() as u64;
                    }
                    p
                })
            })
        })
        .unwrap_or_default()
}
pub fn cancel() -> SpeedProgress {
    if let Ok(current) = JOB.lock() {
        if let Some(job) = current.as_ref() {
            if job.active.load(Ordering::Acquire) {
                job.cancelled.store(true, Ordering::Release);
                job.phase("cancelling");
            }
        }
    }
    speed_status()
}

pub async fn speed_test(engine: Arc<Mutex<Engine>>, size_mb: u32) -> Result<SpeedResult, String> {
    if ![5, 20, 50].contains(&size_mb) {
        return Err("测速流量请选择 5、20 或 50 MB".into());
    }
    if IP_BUSY.load(Ordering::Acquire) {
        return Err("请等待 IP 查询完成后测速".into());
    }
    let connection = Connection::capture(&engine)?;
    let job = Arc::new(Job {
        active: AtomicBool::new(true),
        cancelled: AtomicBool::new(false),
        started: Instant::now(),
        progress: Mutex::new(SpeedProgress {
            id: NEXT_JOB.fetch_add(1, Ordering::Relaxed),
            phase: "latency".into(),
            total_bytes: size_mb as u64 * 2_000_000,
            ..SpeedProgress::default()
        }),
    });
    {
        let mut current = JOB.lock().map_err(|_| "测速状态不可用")?;
        if IP_BUSY.load(Ordering::Acquire) {
            return Err("请等待 IP 查询完成后测速".into());
        }
        if current
            .as_ref()
            .is_some_and(|j| j.active.load(Ordering::Acquire))
        {
            return Err("已有测速正在进行".into());
        }
        *current = Some(job.clone());
    }
    let _active = ActiveGuard(job.clone());
    let result = run(&engine, &connection, &job, size_mb).await;
    if let Ok(mut progress) = job.progress.lock() {
        progress.elapsed_ms = job.started.elapsed().as_millis() as u64;
        match &result {
            Ok(result) => {
                progress.phase = "completed".into();
                progress.completed_bytes = progress.total_bytes;
                progress.result = Some(result.clone());
            }
            Err(error) => {
                progress.phase = if job.cancelled.load(Ordering::Acquire) {
                    "cancelled"
                } else {
                    "error"
                }
                .into();
                progress.error = Some(error.clone());
            }
        }
    }
    result
}

async fn run(
    engine: &Arc<Mutex<Engine>>,
    connection: &Connection,
    job: &Arc<Job>,
    size_mb: u32,
) -> Result<SpeedResult, String> {
    let client = connection.client()?;
    let started_at = now();
    let bytes = size_mb as u64 * 1_000_000;
    guarded(
        engine,
        connection,
        Some(job),
        latency_sample(&client, crate::http_latency::ENDPOINT),
    )
    .await?;
    let mut samples = Vec::new();
    for _ in 0..3 {
        samples.push(
            guarded(
                engine,
                connection,
                Some(job),
                latency_sample(&client, crate::http_latency::ENDPOINT),
            )
            .await?,
        );
    }
    let jitter = samples
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .sum::<f64>()
        / 2.0;
    samples.sort_by(f64::total_cmp);
    let latency = samples[1];
    job.phase("download");
    let download_start = Instant::now();
    let download = async {
        let response = client
            .get(format!("{EDGE}/__down?bytes={bytes}&r={started_at}"))
            .header(reqwest::header::ACCEPT_ENCODING, "identity")
            .header(reqwest::header::CACHE_CONTROL, "no-cache")
            .send()
            .await
            .map_err(|_| "下载测速失败或超时")?;
        let mut response = status_response(response)?;
        let mut received = 0_u64;
        while let Some(chunk) = response.chunk().await.map_err(|_| "下载测速中断")? {
            received = received.saturating_add(chunk.len() as u64);
            if received > bytes {
                return Err("测速服务返回的数据量超过请求大小".into());
            }
            job.transfer(received, bytes * 2, received, download_start.elapsed());
        }
        if received != bytes {
            return Err("下载数据未完整接收，未生成速度结果".into());
        }
        Ok(received)
    };
    let downloaded = guarded(engine, connection, Some(job), download).await?;
    let download_mbps = mbps(downloaded, download_start.elapsed());
    job.phase("upload");
    let upload_start = Instant::now();
    let stream_job = job.clone();
    let body = futures_util::stream::unfold((0_u64, stream_job), move |(sent, job)| async move {
        if sent >= bytes {
            return None;
        }
        if job.cancelled.load(Ordering::Acquire) {
            return Some((
                Err(std::io::Error::new(
                    std::io::ErrorKind::Interrupted,
                    "cancelled",
                )),
                (bytes, job),
            ));
        }
        let len = (bytes - sent).min(65536) as usize;
        let chunk = vec![0xa5_u8; len];
        let sent = sent + len as u64;
        job.transfer(bytes + sent, bytes * 2, sent, upload_start.elapsed());
        Some((Ok(chunk), (sent, job)))
    });
    let upload = async {
        let response = client
            .post(format!("{EDGE}/__up?bytes={bytes}"))
            .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
            .header(reqwest::header::CONTENT_LENGTH, bytes)
            .body(reqwest::Body::wrap_stream(body))
            .send()
            .await
            .map_err(|_| "上传测速失败或超时")?;
        bounded(status_response(response)?, 65536).await?;
        Ok(())
    };
    guarded(engine, connection, Some(job), upload).await?;
    Ok(SpeedResult {
        download_mbps,
        upload_mbps: mbps(bytes, upload_start.elapsed()),
        latency_ms: latency,
        jitter_ms: jitter,
        download_bytes: bytes,
        upload_bytes: bytes,
        requested_mb: size_mb,
        started_at,
        completed_at: now(),
        source: "Cloudflare speedtest · 单连接 HTTPS".into(),
        connection_mode: connection.mode.clone(),
        profile_id: connection.profile_id.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn latency_uses_socks_remote_dns_and_zero_byte_requests() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut hello = [0; 2];
            socket.read_exact(&mut hello).unwrap();
            assert_eq!(hello[0], 5);
            let mut methods = vec![0; hello[1] as usize];
            socket.read_exact(&mut methods).unwrap();
            socket.write_all(&[5, 0]).unwrap();
            let mut head = [0; 4];
            socket.read_exact(&mut head).unwrap();
            assert_eq!(head, [5, 1, 0, 3]);
            let mut size = [0];
            socket.read_exact(&mut size).unwrap();
            let mut host = vec![0; size[0] as usize];
            socket.read_exact(&mut host).unwrap();
            assert_eq!(host, b"latency.invalid");
            let mut target_port = [0; 2];
            socket.read_exact(&mut target_port).unwrap();
            assert_eq!(u16::from_be_bytes(target_port), 80);
            socket.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 0]).unwrap();
            for delay in [12, 80] {
                let mut request = vec![];
                while !request.ends_with(b"\r\n\r\n") {
                    let mut b = [0];
                    socket.read_exact(&mut b).unwrap();
                    request.push(b[0]);
                    assert!(request.len() < 8192);
                }
                assert!(String::from_utf8_lossy(&request).starts_with("GET /__down?bytes=0&"));
                std::thread::sleep(Duration::from_millis(delay));
                socket
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: keep-alive\r\n\r\n",
                    )
                    .unwrap();
                socket.flush().unwrap();
            }
        });
        let client = Connection {
            mode: "socks".into(),
            profile_id: "fixture".into(),
            port,
            generation: 0,
        }
        .client()
        .unwrap();
        let ms = latency_sample(&client, "http://latency.invalid/__down")
            .await
            .unwrap();
        assert!(ms >= 10. && ms < 2000.);
        let changed = latency_sample(&client, "http://latency.invalid/__down")
            .await
            .unwrap();
        assert!(
            changed >= 70. && changed < 2000.,
            "New round trip must replace the earlier sample: {changed}"
        );
        server.join().unwrap();
    }
    #[tokio::test]
    #[ignore = "Contacts Cloudflare HTTPS through isolated official Xray SOCKS; no TUN or saved profile changes"]
    async fn live_https_latency_through_isolated_xray() {
        struct Core(std::process::Child, std::path::PathBuf);
        impl Drop for Core {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
                let _ = std::fs::remove_dir_all(&self.1);
            }
        }
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let root = std::env::temp_dir().join(format!(
            "ai-free-vpn-live-latency-{}-{}",
            std::process::id(),
            now()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let config = root.join("config.json");
        std::fs::write(&config, serde_json::to_vec(&serde_json::json!({
            "log":{"loglevel":"warning"},
            "inbounds":[{"listen":"127.0.0.1","port":port,"protocol":"socks","settings":{"auth":"noauth","udp":false}}],
            "outbounds":[{"protocol":"freedom"}]
        })).unwrap()).unwrap();
        let binary =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../artifacts/core/xray");
        drop(listener);
        let mut core = Core(
            std::process::Command::new(binary)
                .args(["run", "-config"])
                .arg(config)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap(),
            root,
        );
        let started = Instant::now();
        while std::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port)).is_err() {
            assert!(
                core.0.try_wait().unwrap().is_none(),
                "Official Xray exited before SOCKS was ready"
            );
            assert!(started.elapsed() < Duration::from_secs(5));
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        let connection = Connection {
            mode: "socks".into(),
            profile_id: "isolated-live-check".into(),
            port,
            generation: 0,
        };
        for _ in 0..3 {
            let client = connection.latency_client().unwrap();
            let ms = latency_sample(&client, &format!("{EDGE}/__down"))
                .await
                .unwrap();
            assert!(ms.is_finite() && ms > 0. && ms < 8000.);
            println!("Official Xray SOCKS → Cloudflare HTTPS actual RTT: {ms:.2} ms");
        }
        core.0.kill().unwrap();
        core.0.wait().unwrap();
        let client = connection.latency_client().unwrap();
        let error = latency_sample(&client, &format!("{EDGE}/__down"))
            .await
            .unwrap_err();
        assert!(
            error.starts_with("E_"),
            "Stopped proxy must fail without a direct fallback: {error}"
        );
    }
    #[tokio::test]
    async fn latency_reports_http_status_as_short_code() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = [0; 4096];
            assert!(s.read(&mut buf).unwrap() > 0);
            s.write_all(
                b"HTTP/1.1 503 Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .unwrap();
        });
        let client = Client::builder().no_proxy().build().unwrap();
        assert_eq!(
            latency_sample(&client, &format!("http://127.0.0.1:{port}/__down"))
                .await
                .unwrap_err(),
            "E_HTTP_503"
        );
        server.join().unwrap();
    }
    #[test]
    fn disconnected_diagnostics_are_rejected_without_network() {
        assert!(Connection::from_snapshot(&Snapshot::default()).is_err());
    }
    #[test]
    fn provider_null_is_unknown_not_false_and_zero_risk_is_preserved() {
        let connection = Connection {
            mode: "socks".into(),
            profile_id: "mock".into(),
            port: 10808,
            generation: 0,
        };
        let mut info = trace_info("ip=203.0.113.9\nloc=NZ\ncolo=AKL\n", &connection).unwrap();
        enrich(&mut info,&serde_json::json!({"status":"ok","203.0.113.9":{"risk":0,"network":{"asn":"AS64500","provider":"Example ISP","type":"Hosting"},"location":{"country":"New Zealand","city":null},"detections":{"vpn":false,"hosting":true,"proxy":null}}}),123,false).unwrap();
        assert_eq!(info.risk_score, Some(0));
        assert_eq!(info.proxy, None);
        assert_eq!(info.tor, None);
        assert_eq!(info.vpn, Some(false));
        assert_eq!(info.hosting, Some(true));
        assert_eq!(info.city, None);
        assert_eq!(info.risk_queried_at, Some(123));
        assert_eq!(info.cloudflare_edge.as_deref(), Some("AKL"));
    }
    #[test]
    fn bounded_speed_math_uses_bits_and_decimal_megabits() {
        assert!((mbps(5_000_000, Duration::from_secs(2)) - 20.0).abs() < 0.00001);
    }
    #[test]
    fn invalid_risk_and_ip_values_are_not_reported() {
        let connection = Connection {
            mode: "tun".into(),
            profile_id: "mock".into(),
            port: 10808,
            generation: 0,
        };
        assert!(trace_info("ip=not-an-ip", &connection).is_err());
        let mut info = trace_info("ip=2001:db8::1", &connection).unwrap();
        enrich(&mut info,&serde_json::json!({"status":"ok","2001:db8::1":{"risk":101,"detections":{"confidence":-1,"tor":"yes"}}}),1,false).unwrap();
        assert!(info.risk_score.is_none() && info.confidence.is_none() && info.tor.is_none());
    }
}
