//! Private subscription sources; never expose URLs in public summaries or diagnostics.
use serde::{Deserialize, Serialize};

#[cfg(not(target_os = "ios"))]
pub fn source_id(url: &str) -> Result<String, String> {
    let url = crate::importer::subscription_url(url)?;
    Ok(crate::digest::hash(url.as_bytes())[..24].to_owned())
}

#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RequestOptions {
    pub user_agent: String,
    pub allow_insecure: bool,
}
impl RequestOptions {
    pub fn validate(&self) -> Result<(), String> {
        if self.user_agent.len() > 512
            || !self.user_agent.is_ascii()
            || self.user_agent.bytes().any(|byte| byte.is_ascii_control())
        {
            return Err("User-Agent 必须为不超过 512 字节的可打印 ASCII 文本".into());
        }
        Ok(())
    }
    pub fn user_agent(&self) -> &str {
        if self.user_agent.trim().is_empty() {
            concat!("OpenGodAI-FreeVPN/", env!("CARGO_PKG_VERSION"))
        } else {
            self.user_agent.trim()
        }
    }
}

#[tauri::command]
pub async fn set_subscription_options(
    app: tauri::AppHandle,
    id: String,
    options: RequestOptions,
) -> Result<Vec<SubscriptionSummary>, String> {
    #[cfg(target_os = "ios")]
    {
        let _ = (app, id, options);
        Err("订阅管理当前先支持桌面".into())
    }
    #[cfg(not(target_os = "ios"))]
    {
        use tauri::Manager;
        let root = app
            .path()
            .app_data_dir()
            .map_err(|_| "无法定位私有订阅目录")?;
        tauri::async_runtime::spawn_blocking(move || desktop::options(&root, &id, options))
            .await
            .map_err(|_| "订阅请求选项保存失败")?
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cadence {
    #[default]
    Manual,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Traffic {
    pub upload: Option<u64>,
    pub download: Option<u64>,
    pub total: Option<u64>,
    /// Provider expiration as Unix seconds. None means unspecified (including zero).
    pub expire: Option<u64>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionSummary {
    #[serde(default)]
    pub request_options: RequestOptions,
    pub id: String,
    pub name: String,
    pub count: usize,
    pub last_updated: Option<u64>,
    pub error: Option<String>,
    pub traffic: Traffic,
    /// Provider recommendation only; the user's cadence controls actual scheduling.
    pub update_interval_hours: Option<u32>,
    #[serde(default)]
    pub cadence: Cadence,
    #[serde(default)]
    pub next_update: Option<u64>,
}

#[cfg(not(target_os = "ios"))]
mod desktop {
    use super::*;
    use crate::{engine::Engine, importer};
    use base64::{Engine as _, engine::general_purpose};
    use jiff::{
        Span, Timestamp,
        civil::DateTime,
        tz::{AmbiguousOffset, TimeZone},
    };
    use reqwest::header::HeaderMap;
    use std::{
        path::Path,
        sync::{Arc, Mutex},
        time::{SystemTime, UNIX_EPOCH},
    };

    const MAX_SOURCES: usize = 128;
    const MAX_STORE: u64 = 4 * 1024 * 1024;
    // Operations serialize while network I/O runs, but the Engine mutex is acquired only
    // for the final commit. Listing reads the atomically replaced file without this lock.
    static OPERATION: Mutex<()> = Mutex::new(());

    #[derive(Clone, Serialize, Deserialize)]
    struct Source {
        url: String,
        custom_name: bool,
        summary: SubscriptionSummary,
        #[serde(default)]
        schedule_anchor: Option<u64>,
        #[serde(default)]
        failures: u32,
    }

    #[derive(Default, Serialize, Deserialize)]
    struct Store {
        #[serde(default)]
        sources: Vec<Source>,
    }

    impl Store {
        fn load(root: &Path) -> Result<Self, String> {
            let Some(record) = crate::secure_store::read(root, "sources.json", MAX_STORE as usize)
                .map_err(|e| e.to_string())?
            else {
                return Ok(Self::default());
            };
            let store: Self =
                serde_json::from_slice(&record.bytes).map_err(|_| "订阅文件损坏；未覆盖原文件")?;
            if store.sources.len() > MAX_SOURCES {
                return Err("订阅数量超过限制".into());
            }
            crate::secure_store::migrate(root, "sources.json", &record)
                .map_err(|e| e.to_string())?;
            Ok(store)
        }

        fn save(&self, root: &Path) -> Result<(), String> {
            let bytes = serde_json::to_vec(self).map_err(|_| "无法保存订阅信息")?;
            if bytes.len() > MAX_STORE as usize {
                return Err("订阅文件超过大小限制".into());
            }
            crate::secure_store::write(root, "sources.json", &bytes).map_err(|e| e.to_string())
        }

        fn list(&self) -> Vec<SubscriptionSummary> {
            self.sources
                .iter()
                .map(|source| source.summary.clone())
                .collect()
        }
    }

    pub fn list(root: &Path) -> Result<Vec<SubscriptionSummary>, String> {
        Ok(Store::load(root)?.list())
    }

    pub(super) fn migrate(root: &Path) -> Result<(), String> {
        Store::load(root).map(|_| ())
    }

    /// Keeps updates away while a backup is written or restored.
    pub fn pause() -> Result<std::sync::MutexGuard<'static, ()>, String> {
        OPERATION.lock().map_err(|_| "订阅操作锁不可用".into())
    }
    /// The private sources with their addresses, for the encrypted backup only.
    pub fn sources(root: &Path) -> Result<serde_json::Value, String> {
        serde_json::to_value(Store::load(root)?).map_err(|_| "无法保存订阅信息".into())
    }
    /// Sources from a backup in the stored form, and how many there are. An address the
    /// application would not accept is refused with the whole backup.
    pub fn checked(sources: serde_json::Value) -> Option<(Vec<u8>, usize)> {
        let store: Store = serde_json::from_value(sources).ok()?;
        let mut ids = std::collections::BTreeSet::new();
        let sound = store.sources.iter().all(|source| {
            importer::subscription_url(&source.url).as_ref() == Ok(&source.url)
                && source.summary.request_options.validate().is_ok()
                && !source.summary.id.is_empty()
                && ids.insert(source.summary.id.clone())
        });
        let bytes = serde_json::to_vec(&store).ok()?;
        (sound && store.sources.len() <= MAX_SOURCES && bytes.len() <= MAX_STORE as usize)
            .then_some((bytes, store.sources.len()))
    }

    pub fn options(
        root: &Path,
        id: &str,
        options: RequestOptions,
    ) -> Result<Vec<SubscriptionSummary>, String> {
        options.validate()?;
        let _operation = OPERATION.lock().map_err(|_| "订阅操作锁不可用")?;
        let mut store = Store::load(root)?;
        let source = store
            .sources
            .iter_mut()
            .find(|source| source.summary.id == id)
            .ok_or("订阅不存在")?;
        source.summary.request_options = options;
        store.save(root)?;
        Ok(store.list())
    }

    pub fn add(
        root: &Path,
        engine: &Arc<Mutex<Engine>>,
        url: &str,
        name: &str,
    ) -> Result<Vec<SubscriptionSummary>, String> {
        let url = importer::subscription_url(url)?;
        let _operation = OPERATION.lock().map_err(|_| "订阅操作锁不可用")?;
        let mut store = Store::load(root)?;
        if let Some(index) = store.sources.iter().position(|source| source.url == url) {
            // Importing the same URL is an explicit refresh, including retrying a failed first fetch.
            // Keep its identity, user name, schedule, options and existing nodes on failure.
            update(&mut store, index, engine, root)?;
            return Ok(store.list());
        }
        if store.sources.len() >= MAX_SOURCES {
            return Err("最多保存 128 个订阅".into());
        }
        let id = crate::digest::hash(url.as_bytes())[..24].to_string();
        let custom_name = !name.trim().is_empty();
        let name = clean_name(name).unwrap_or_else(|| "我的订阅".into());
        store.sources.push(Source {
            url,
            custom_name,
            schedule_anchor: None,
            failures: 0,
            summary: SubscriptionSummary {
                request_options: RequestOptions::default(),
                id,
                name,
                count: 0,
                last_updated: None,
                error: None,
                traffic: Traffic::default(),
                update_interval_hours: None,
                cadence: Cadence::Manual,
                next_update: None,
            },
        });
        // Save the private source before attempting a download so failures can be retried.
        store.save(root)?;
        let index = store.sources.len() - 1;
        update(&mut store, index, engine, root)?;
        Ok(store.list())
    }

    pub fn refresh(
        root: &Path,
        engine: &Arc<Mutex<Engine>>,
        id: &str,
    ) -> Result<Vec<SubscriptionSummary>, String> {
        let _operation = OPERATION.lock().map_err(|_| "订阅操作锁不可用")?;
        let mut store = Store::load(root)?;
        let index = store
            .sources
            .iter()
            .position(|source| source.summary.id == id)
            .ok_or("订阅不存在")?;
        update(&mut store, index, engine, root)?;
        Ok(store.list())
    }

    fn update(
        store: &mut Store,
        index: usize,
        engine: &Arc<Mutex<Engine>>,
        root: &Path,
    ) -> Result<(), String> {
        let source = &mut store.sources[index];
        let downloaded =
            match importer::download_subscription(&source.url, &source.summary.request_options) {
                Ok(downloaded) => downloaded,
                Err(error) => {
                    source.summary.error = Some(error);
                    retry(source, now());
                    return store.save(root);
                }
            };
        let metadata = headers(&downloaded.headers);
        let name = if source.custom_name {
            source.summary.name.clone()
        } else {
            metadata
                .title
                .clone()
                .unwrap_or_else(|| source.summary.name.clone())
        };
        let mut engine = engine
            .lock()
            .map_err(|_| "状态锁不可用；原有订阅节点已保留")?;
        engine.source_transaction(|engine| {
            let source = &mut store.sources[index];
            let count = match engine.import_subscription(&downloaded.config, &name, &source.summary.id) {
                    Ok(count) => count,
                    Err(_) => {
                        source.summary.error = Some("订阅节点未更新；请先断开连接并确认订阅包含有效的官方 Xray 节点。原有节点已保留".into());
                        retry(source, now());
                        return store.save(root);
                    }
                };
        source.summary.name = name;
        source.summary.count = count;
        source.summary.last_updated = Some(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        );
        source.summary.error = None;
        source.summary.traffic = metadata.traffic;
        source.summary.update_interval_hours = metadata.interval;
        source.failures = 0;
        source.summary.next_update = next_due(
            source.summary.cadence,
            source.schedule_anchor.unwrap_or_else(now),
            now(),
        );
        store.save(root)
        })
    }

    pub fn remove(
        root: &Path,
        engine: &Arc<Mutex<Engine>>,
        id: &str,
        remove_nodes: bool,
    ) -> Result<Vec<SubscriptionSummary>, String> {
        let _operation = OPERATION.lock().map_err(|_| "订阅操作锁不可用")?;
        let mut store = Store::load(root)?;
        let index = store
            .sources
            .iter()
            .position(|source| source.summary.id == id)
            .ok_or("订阅不存在")?;
        let mut engine = engine.lock().map_err(|_| "状态锁不可用")?;
        engine.source_transaction(|engine| {
            if remove_nodes {
                engine.remove_subscription_nodes(id)?;
            } else {
                engine.detach_subscription(id)?;
            }
            store.sources.remove(index);
            store.save(root)?;
            Ok(store.list())
        })
    }

    fn now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }

    fn retry(source: &mut Source, timestamp: u64) {
        source.failures = source.failures.saturating_add(1);
        let delay = (300_u64.saturating_mul(1_u64 << source.failures.saturating_sub(1).min(8)))
            .min(6 * 3600);
        source.summary.next_update =
            (source.summary.cadence != Cadence::Manual).then_some(timestamp.saturating_add(delay));
    }

    fn next_calendar(cadence: Cadence, anchor: DateTime, after: DateTime) -> Option<DateTime> {
        let months = (i32::from(after.year()) - i32::from(anchor.year())) * 12
            + i32::from(after.month())
            - i32::from(anchor.month());
        let days = anchor.date().until(after.date()).ok()?.get_days().max(0) as i64;
        let mut steps = match cadence {
            Cadence::Manual => return None,
            Cadence::Daily => days,
            Cadence::Weekly => days / 7,
            Cadence::Monthly => i64::from(months.max(0)),
            Cadence::Yearly => i64::from(months.max(0)) / 12,
        };
        // Recalculate from the original anchor each time, preserving Jan 31 / Feb 29
        // anniversaries across a shorter month or a non-leap year.
        for _ in 0..3 {
            let candidate = match cadence {
                Cadence::Daily => anchor.checked_add(Span::new().days(steps)),
                Cadence::Weekly => anchor.checked_add(Span::new().days(steps.checked_mul(7)?)),
                Cadence::Monthly => anchor.checked_add(Span::new().months(steps)),
                Cadence::Yearly => anchor.checked_add(Span::new().years(steps)),
                Cadence::Manual => return None,
            }
            .ok()?;
            if candidate > after {
                return Some(candidate);
            }
            steps = steps.checked_add(1)?;
        }
        None
    }

    pub(super) fn next_due(cadence: Cadence, anchor: u64, after: u64) -> Option<u64> {
        next_due_in_zone(cadence, anchor, after, TimeZone::system())
    }

    fn next_due_in_zone(cadence: Cadence, anchor: u64, after: u64, zone: TimeZone) -> Option<u64> {
        let anchor = Timestamp::from_second(i64::try_from(anchor).ok()?)
            .ok()?
            .to_zoned_datetime(zone.clone());
        let after_time = Timestamp::from_second(i64::try_from(after).ok()?)
            .ok()?
            .to_zoned_datetime(zone.clone());
        let candidate = next_calendar(cadence, anchor.datetime(), after_time.datetime())?;
        // A spring DST gap may skip the scheduled wall time. Use the first valid
        // minute after it; ambiguous fall times use the first occurrence.
        for minute in 0..=180 {
            let adjusted = candidate.checked_add(Span::new().minutes(minute)).ok()?;
            let ambiguous = zone.to_ambiguous_zoned_datetime(adjusted);
            if matches!(ambiguous.offset(), AmbiguousOffset::Gap { .. }) {
                continue;
            }
            let seconds = u64::try_from(ambiguous.earlier().ok()?.timestamp().as_second()).ok()?;
            if seconds > after {
                return Some(seconds);
            }
        }
        None
    }

    pub fn schedule(
        root: &Path,
        id: &str,
        cadence: Cadence,
    ) -> Result<Vec<SubscriptionSummary>, String> {
        let _operation = OPERATION.lock().map_err(|_| "订阅操作锁不可用")?;
        let mut store = Store::load(root)?;
        let source = store
            .sources
            .iter_mut()
            .find(|source| source.summary.id == id)
            .ok_or("订阅不存在")?;
        let timestamp = now();
        source.schedule_anchor = Some(timestamp);
        source.failures = 0;
        source.summary.cadence = cadence;
        source.summary.next_update = next_due(cadence, timestamp, timestamp);
        store.save(root)?;
        Ok(store.list())
    }

    fn tick(root: &Path, engine: &Arc<Mutex<Engine>>) {
        #[cfg(target_os = "android")]
        if !crate::android::active() {
            return;
        }
        // Do not queue work behind a manual download and never switch an active VPN.
        let Ok(_operation) = OPERATION.try_lock() else {
            return;
        };
        let Ok(mut store) = Store::load(root) else {
            return;
        };
        let timestamp = now();
        for index in 0..store.sources.len() {
            let summary = &store.sources[index].summary;
            if summary.cadence == Cadence::Manual
                || !summary.next_update.is_some_and(|due| due <= timestamp)
            {
                continue;
            }
            let idle = engine.try_lock().is_ok_and(|mut engine| {
                matches!(engine.snapshot().state.as_str(), "disconnected" | "error")
            });
            if !idle {
                break;
            }
            // update() releases the Engine during HTTP I/O; its commit still goes
            // through Engine.ensure_stopped if a connection starts in the meantime.
            let _ = update(&mut store, index, engine, root);
            // One source per tick prevents a large due list from monopolizing the
            // operation lock and delaying the user's manual refresh/delete actions.
            break;
        }
    }

    pub fn start(root: std::path::PathBuf, engine: &Arc<Mutex<Engine>>) -> Result<(), String> {
        let engine = Arc::downgrade(engine);
        std::thread::Builder::new()
            .name("subscription-scheduler".into())
            .spawn(move || {
                loop {
                    let Some(engine) = engine.upgrade() else {
                        break;
                    };
                    tick(&root, &engine);
                    drop(engine);
                    std::thread::sleep(std::time::Duration::from_secs(60));
                }
            })
            .map(|_| ())
            .map_err(|_| "无法启动订阅更新调度".into())
    }

    #[derive(Default)]
    struct Metadata {
        title: Option<String>,
        traffic: Traffic,
        interval: Option<u32>,
    }

    fn clean_name(value: &str) -> Option<String> {
        let name: String = value
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(120)
            .collect();
        if name.is_empty() { None } else { Some(name) }
    }

    fn headers(headers: &HeaderMap) -> Metadata {
        let value = |key: &str| {
            headers
                .get(key)
                .and_then(|v| v.to_str().ok())
                .filter(|v| v.len() <= 4096)
        };
        let title = value("profile-title").and_then(|title| {
            let decoded = if let Some(encoded) = title.strip_prefix("base64:") {
                let bytes = general_purpose::STANDARD
                    .decode(encoded)
                    .or_else(|_| general_purpose::STANDARD_NO_PAD.decode(encoded))
                    .or_else(|_| general_purpose::URL_SAFE_NO_PAD.decode(encoded))
                    .ok()?;
                String::from_utf8(bytes).ok()?
            } else {
                percent_encoding::percent_decode_str(title)
                    .decode_utf8()
                    .ok()?
                    .into_owned()
            };
            clean_name(&decoded)
        });
        let mut traffic = Traffic::default();
        if let Some(info) = value("subscription-userinfo") {
            for pair in info.split(';') {
                let Some((key, value)) = pair.trim().split_once('=') else {
                    continue;
                };
                let Ok(number) = value.trim().parse::<u64>() else {
                    continue;
                };
                match key.trim() {
                    "upload" => traffic.upload = Some(number),
                    "download" => traffic.download = Some(number),
                    "total" => traffic.total = Some(number),
                    "expire" => traffic.expire = (number > 0).then_some(number),
                    _ => (),
                }
            }
        }
        let interval = value("profile-update-interval")
            .and_then(|v| v.trim().parse::<u32>().ok())
            .filter(|hours| *hours > 0 && *hours <= 8760);
        Metadata {
            title,
            traffic,
            interval,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn provider_headers_parse_without_network() {
            let mut mock = HeaderMap::new();
            mock.insert("profile-title", "base64:5oiR55qE6K6i6ZiF".parse().unwrap());
            mock.insert(
                "subscription-userinfo",
                "upload=120; download=340; total=4096; expire=1893456000"
                    .parse()
                    .unwrap(),
            );
            mock.insert("profile-update-interval", "24".parse().unwrap());
            let parsed = headers(&mock);
            assert_eq!(parsed.title.as_deref(), Some("我的订阅"));
            assert_eq!(parsed.traffic.upload, Some(120));
            assert_eq!(parsed.traffic.download, Some(340));
            assert_eq!(parsed.traffic.total, Some(4096));
            assert_eq!(parsed.traffic.expire, Some(1893456000));
            assert_eq!(parsed.interval, Some(24));
        }
        #[test]
        fn malformed_metadata_is_ignored_without_guessing() {
            let mut mock = HeaderMap::new();
            mock.insert("profile-title", "base64:%%invalid".parse().unwrap());
            mock.insert(
                "subscription-userinfo",
                "upload=-1;download=oops;expire=0;total=18446744073709551616"
                    .parse()
                    .unwrap(),
            );
            mock.insert("profile-update-interval", "0".parse().unwrap());
            let parsed = headers(&mock);
            assert!(
                parsed.title.is_none()
                    && parsed.traffic.upload.is_none()
                    && parsed.traffic.download.is_none()
            );
            assert!(
                parsed.traffic.total.is_none()
                    && parsed.traffic.expire.is_none()
                    && parsed.interval.is_none()
            );
        }
        #[test]
        fn public_summary_never_serializes_source_url() {
            let source = Source {
                url: "https://example.invalid/private-token".into(),
                custom_name: false,
                schedule_anchor: None,
                failures: 0,
                summary: SubscriptionSummary {
                    request_options: RequestOptions::default(),
                    id: "safe-id".into(),
                    name: "Example".into(),
                    count: 3,
                    last_updated: None,
                    error: None,
                    traffic: Traffic::default(),
                    update_interval_hours: Some(24),
                    cadence: Cadence::Manual,
                    next_update: None,
                },
            };
            let summary = serde_json::to_string(
                &Store {
                    sources: vec![source],
                }
                .list(),
            )
            .unwrap();
            assert!(
                !summary.contains("private-token")
                    && !summary.contains("example.invalid")
                    && !summary.contains("\"url\"")
            );
            assert!(summary.contains("lastUpdated") && summary.contains("updateIntervalHours"));
        }

        #[test]
        fn calendar_months_and_years_preserve_anniversaries() {
            let date = |s: &str| s.parse::<DateTime>().unwrap();
            let jan = date("2027-01-31 10:15");
            assert_eq!(
                next_calendar(Cadence::Monthly, jan, jan),
                Some(date("2027-02-28 10:15"))
            );
            assert_eq!(
                next_calendar(Cadence::Monthly, jan, date("2027-02-28 10:15")),
                Some(date("2027-03-31 10:15"))
            );
            let leap = date("2024-02-29 09:00");
            assert_eq!(
                next_calendar(Cadence::Yearly, leap, leap),
                Some(date("2025-02-28 09:00"))
            );
            assert_eq!(
                next_calendar(Cadence::Yearly, leap, date("2027-03-01 09:00")),
                Some(date("2028-02-29 09:00"))
            );
            assert_eq!(
                next_calendar(Cadence::Daily, jan, jan),
                Some(date("2027-02-01 10:15"))
            );
            assert_eq!(
                next_calendar(Cadence::Weekly, jan, jan),
                Some(date("2027-02-07 10:15"))
            );
            assert!(next_calendar(Cadence::Manual, jan, jan).is_none());
        }

        #[test]
        fn calendar_dst_gap_and_fold_keep_wall_time_policy() {
            let zone = TimeZone::get("America/New_York").unwrap();
            let epoch = |text: &str| {
                text.parse::<jiff::ZonedDateTime>()
                    .unwrap()
                    .timestamp()
                    .as_second() as u64
            };
            let spring = epoch("2027-03-13T02:30-05:00[America/New_York]");
            assert_eq!(
                next_due_in_zone(Cadence::Daily, spring, spring, zone.clone()),
                Some(epoch("2027-03-14T03:00-04:00[America/New_York]"))
            );
            let fall = epoch("2027-11-06T01:30-04:00[America/New_York]");
            assert_eq!(
                next_due_in_zone(Cadence::Daily, fall, fall, zone),
                Some(epoch("2027-11-07T01:30-04:00[America/New_York]"))
            );
        }

        /// A provider that keeps sending without an end. The update gives up in time, says so, and
        /// the other subscription operations are free again.
        #[test]
        fn an_endless_answer_neither_holds_the_update_nor_the_other_operations() {
            use std::{
                io::{Read, Write},
                time::{Duration, Instant},
            };
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let _ = stream.read(&mut [0; 2048]);
                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 50\r\n\r\n");
                // Every single byte is in time, so a limit for each read alone never ends this.
                for _ in 0..50 {
                    std::thread::sleep(Duration::from_millis(200));
                    let _ = stream.write_all(b" ");
                }
            });
            let root = std::env::temp_dir().join(format!("freevpn-endless-{}", std::process::id()));
            let engine = Arc::new(Mutex::new(
                Engine::new(root.join("no-resource"), root.clone()).unwrap(),
            ));
            let started = Instant::now();
            let sources = add(&root, &engine, &format!("http://{address}/sub"), "").unwrap();
            let taken = started.elapsed();
            assert!(taken < Duration::from_secs(5), "the update took {taken:?}");
            assert_eq!(
                sources[0].error.as_deref(),
                Some("订阅下载失败，请检查网址和网络")
            );
            assert!(schedule(&root, &sources[0].id, Cadence::Manual).is_ok());
            assert!(started.elapsed() - taken < Duration::from_secs(1));
            std::fs::remove_dir_all(root).unwrap();
        }

        #[test]
        fn old_sources_default_to_manual_and_failed_refresh_backs_off() {
            let mut source: Source = serde_json::from_value(serde_json::json!({
                "url":"https://example.invalid/sub", "custom_name":false,
                "summary":{"id":"mock", "name":"Mock", "count":3,"lastUpdated":100,"error":null,
                    "traffic":{"upload":null,"download":null,"total":null,"expire":null},"updateIntervalHours":24}
            })).unwrap();
            assert!(
                source.summary.cadence == Cadence::Manual && source.summary.next_update.is_none()
            );
            assert_eq!(source.summary.request_options, RequestOptions::default());
            source.summary.request_options = RequestOptions {
                user_agent: "Local-Test/2".into(),
                allow_insecure: true,
            };
            let roundtrip: Source =
                serde_json::from_slice(&serde_json::to_vec(&source).unwrap()).unwrap();
            assert_eq!(
                roundtrip.summary.request_options,
                source.summary.request_options
            );
            source.summary.cadence = Cadence::Daily;
            retry(&mut source, 1000);
            assert_eq!(source.summary.next_update, Some(1300));
            retry(&mut source, 1300);
            assert_eq!(source.summary.next_update, Some(1900));
            assert_eq!(source.summary.count, 3);
            assert_eq!(source.summary.last_updated, Some(100));
        }
    }
}

#[cfg(not(target_os = "ios"))]
pub use desktop::{add, checked, list, pause, refresh, remove, schedule, sources, start};

#[cfg(not(target_os = "ios"))]
pub(crate) fn migrate(root: &std::path::Path) -> Result<(), String> {
    desktop::migrate(root)
}

#[cfg(test)]
mod option_tests {
    use super::*;
    #[test]
    fn tls_verification_is_default_and_user_agent_cannot_inject_headers() {
        let defaults: RequestOptions = serde_json::from_str("{}").unwrap();
        assert!(!defaults.allow_insecure);
        assert_eq!(
            defaults.user_agent(),
            concat!("OpenGodAI-FreeVPN/", env!("CARGO_PKG_VERSION"))
        );
        for value in [
            "Client\r\nAuthorization: injected".to_owned(),
            "bad\0value".into(),
            "x".repeat(513),
            "客户端".into(),
        ] {
            assert!(
                RequestOptions {
                    user_agent: value,
                    allow_insecure: false
                }
                .validate()
                .is_err()
            );
        }
        assert!(
            RequestOptions {
                user_agent: "Custom Client/1.0 (Xray)".into(),
                allow_insecure: true
            }
            .validate()
            .is_ok()
        );
    }
}
