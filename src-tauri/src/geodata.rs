//! Downloads of imported routing data, one at a time, with progress in memory.
use crate::{
    routing_assets::Source,
    transfer::{self, Failure},
};
use ai_free_vpn_model::{
    NetworkSettings, RoutingAsset,
    geodata::{GeoData, Item, Progress},
};
use std::{
    path::PathBuf,
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const SILENCE: Duration = Duration::from_secs(20);
/// Long enough for the largest file on a slow line; the person can stop it at any time.
const DEADLINE: Duration = Duration::from_secs(900);
/// The speed is the average of this last stretch.
const STRETCH: Duration = Duration::from_secs(2);

static TURN: Mutex<()> = Mutex::new(());
static CANCELLED: AtomicBool = AtomicBool::new(false);
static PROGRESS: Mutex<Option<Progress>> = Mutex::new(None);

fn progress() -> MutexGuard<'static, Option<Progress>> {
    PROGRESS.lock().unwrap_or_else(|lock| lock.into_inner())
}
pub fn cancel() {
    CANCELLED.store(true, Ordering::Release);
}

/// The turn to download. Progress is gone as soon as this is.
pub struct Download {
    _turn: MutexGuard<'static, ()>,
}
impl Download {
    pub fn begin() -> Result<Self, String> {
        let _turn = TURN.try_lock().map_err(|_| "E_STATE_BUSY")?;
        CANCELLED.store(false, Ordering::Release);
        *progress() = Some(Progress::default());
        Ok(Self { _turn })
    }
}
impl Drop for Download {
    fn drop(&mut self) {
        *progress() = None;
    }
}
impl Source for Download {
    fn expect(&self, files: usize) {
        if let Some(progress) = progress().as_mut() {
            // Data that has just arrived is not counted a second time.
            if files > 0 {
                (progress.file, progress.files) = (0, files);
            }
        }
    }
    fn fetch(&self, url: &str) -> Result<Vec<u8>, String> {
        if let Some(progress) = progress().as_mut() {
            *progress = Progress {
                phase: "download".into(),
                file: progress.file + 1,
                files: progress.files,
                ..Default::default()
            };
        }
        let request = transfer::Request {
            url: url.into(),
            user_agent: None,
            allow_insecure: false,
            allow_http: false,
            limit: ai_free_vpn_parser::routing::MAX_ASSET,
            silence: SILENCE,
            deadline: DEADLINE,
        };
        let reply = transfer::get(request, Meter::default()).map_err(|failure| match failure {
            Failure::Network => "E_ROUTE_ASSET_DOWNLOAD",
            Failure::Size => "E_ROUTE_ASSET_SIZE",
            Failure::Cancelled => "E_CANCELLED",
        })?;
        if !(200..300).contains(&reply.status) {
            return Err("E_ROUTE_ASSET_HTTP".into());
        }
        // The next file sets this back; after the last one the core checks the result.
        if let Some(progress) = progress().as_mut() {
            progress.phase = "verify".into();
        }
        Ok(reply.body)
    }
}

/// Publishes the bytes of one file.
#[derive(Default)]
struct Meter(Mutex<Vec<(Instant, u64)>>);
impl transfer::Watch for Meter {
    fn received(&self, bytes: u64, total: Option<u64>) {
        let now = Instant::now();
        let mut marks = self.0.lock().unwrap_or_else(|lock| lock.into_inner());
        marks.push((now, bytes));
        while marks.len() > 2 && now.duration_since(marks[1].0) >= STRETCH {
            marks.remove(0);
        }
        let (since, before) = marks[0];
        let elapsed = now.duration_since(since).as_secs_f64();
        if let Some(progress) = progress().as_mut().filter(|p| p.phase == "download") {
            progress.received = bytes;
            progress.total = total;
            // The first moments say nothing about the speed.
            if elapsed >= 0.25 {
                progress.bytes_per_second = (bytes - before) as f64 / elapsed;
            }
        }
    }
    fn cancelled(&self) -> bool {
        CANCELLED.load(Ordering::Acquire)
    }
}

/// `file.dat` and the host that serves it.
fn described(asset: &RoutingAsset) -> (String, String) {
    let Ok(url) = url::Url::parse(&asset.url) else {
        return (asset.file.clone(), String::new());
    };
    let name = url
        .path_segments()
        .and_then(|mut parts| parts.next_back())
        .filter(|name| !name.is_empty())
        .unwrap_or(&asset.file)
        .to_owned();
    (name, url.host_str().unwrap_or_default().to_owned())
}

/// What the interface shows. `known` is missing while the engine is busy.
pub fn state(known: Option<(PathBuf, NetworkSettings)>) -> GeoData {
    static LAST: Mutex<(Vec<Item>, Vec<usize>)> = Mutex::new((vec![], vec![]));
    let mut last = LAST.lock().unwrap_or_else(|lock| lock.into_inner());
    if let Some((root, settings)) = known {
        last.1 = crate::routing_assets::waiting(&root, &settings);
        last.0 = settings
            .routing_assets
            .iter()
            .map(|asset| {
                let (name, host) = described(asset);
                Item {
                    name,
                    host,
                    bytes: crate::routing_assets::present(&root, asset),
                }
            })
            .collect();
    }
    GeoData {
        items: last.0.clone(),
        waiting: last.1.clone(),
        progress: progress().clone().unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transfer::Watch;

    #[test]
    fn progress_exists_only_during_a_download_and_only_one_runs() {
        let download = Download::begin().unwrap();
        assert!(Download::begin().is_err());
        assert_eq!(state(None).progress, Progress::default());
        download.expect(2);
        // An address that needs no server: plain HTTP is refused before anything is sent.
        let meter = Meter::default();
        *progress() = Some(Progress {
            phase: "download".into(),
            file: 1,
            files: 2,
            ..Default::default()
        });
        meter.received(0, Some(4096));
        std::thread::sleep(Duration::from_millis(300));
        meter.received(1024, Some(4096));
        let shown = state(None).progress;
        assert_eq!((shown.received, shown.total), (1024, Some(4096)));
        assert!(shown.bytes_per_second > 1000. && shown.bytes_per_second < 4096.);
        assert!(!meter.cancelled());
        cancel();
        assert!(meter.cancelled());
        drop(download);
        assert_eq!(state(None).progress, Progress::default());
        // The next download does not inherit the request to stop.
        let _again = Download::begin().unwrap();
        assert!(!meter.cancelled());
    }

    #[test]
    fn a_file_is_named_after_its_address_without_its_query() {
        let asset = |url: &str| RoutingAsset {
            file: "route-0.dat".into(),
            sha256: "0".into(),
            url: url.into(),
        };
        let shown = |url: &str| described(&asset(url));
        assert_eq!(
            shown("https://data.example.invalid/a/geosite.dat?token=x"),
            ("geosite.dat".into(), "data.example.invalid".into())
        );
        assert_eq!(shown("https://data.example.invalid/").0, "route-0.dat");
    }
}
