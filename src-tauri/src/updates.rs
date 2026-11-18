//! Scheduled official core/data updates. No running file is ever overwritten.
use crate::{
    AppState,
    engine::{Engine, private_dir, private_write},
    subscriptions::{Cadence, next_update},
    upstream,
};
use ai_free_vpn_model::updates::{Component, Updates};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{Manager, State};
static OPERATION: Mutex<()> = Mutex::new(());
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Selection {
    current: Option<String>,
    previous: Option<String>,
    rollback: bool,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Store {
    core: Component,
    data: Component,
    core_anchor: u64,
    data_anchor: u64,
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn read<T: serde::de::DeserializeOwned + Default>(path: &Path) -> Result<T, String> {
    if !path.exists() {
        return Ok(T::default());
    }
    let bytes = std::fs::read(path).map_err(|_| "无法读取更新设置")?;
    if bytes.len() > 65536 {
        return Err("更新设置过大".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "更新设置损坏，未覆盖原文件".into())
}
fn write<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    private_write(
        path,
        &serde_json::to_vec(value).map_err(|_| "更新设置编码失败")?,
    )
    .map_err(|_| "更新设置保存失败".into())
}
fn bundle(root: &Path, name: &str) -> Result<PathBuf, String> {
    if !name.starts_with("bundle-")
        || name.len() > 100
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err("更新组件路径无效".into());
    }
    let path = root.join("components").join(name);
    let m = std::fs::symlink_metadata(&path).map_err(|_| "更新组件不存在")?;
    if !m.is_dir() || m.file_type().is_symlink() {
        return Err("更新组件路径无效".into());
    }
    Ok(path)
}
pub(crate) fn selected(root: &Path) -> Result<Option<PathBuf>, String> {
    let selection: Selection = read(&root.join("active-components.json"))?;
    selection
        .current
        .map(|name| {
            bundle(root, &name).map(|p| p.join(if cfg!(windows) { "xray.exe" } else { "xray" }))
        })
        .transpose()
}
fn manifest(core: &Path) -> Result<Value, String> {
    let bytes =
        std::fs::read(core.with_file_name("manifest.json")).map_err(|_| "无法读取官方核心清单")?;
    if bytes.len() > 16384 {
        return Err("官方核心清单过大".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "官方核心清单无效".into())
}
fn cadence(value: &str) -> Result<Cadence, String> {
    match value {
        "manual" | "" => Ok(Cadence::Manual),
        "daily" => Ok(Cadence::Daily),
        "weekly" => Ok(Cadence::Weekly),
        "monthly" => Ok(Cadence::Monthly),
        "yearly" => Ok(Cadence::Yearly),
        _ => Err("更新周期无效".into()),
    }
}
fn data_version(meta: &Value) -> String {
    // Bundled rule files have no independent release tag in the core manifest.
    // Never present the executable version as the rule-data version.
    meta["dataRelease"]
        .as_str()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or("bundled")
        .to_owned()
}
fn status(root: &Path, engine: &Arc<Mutex<Engine>>) -> Result<Updates, String> {
    let mut store: Store = read(&root.join("updates.json"))?;
    let core = selected(root)?.unwrap_or_else(|| {
        engine
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .core_identity()
            .0
    });
    let meta = manifest(&core)?;
    store.core.installed = meta["version"].as_str().unwrap_or("unknown").into();
    store.data.installed = data_version(&meta);
    for job in [&mut store.core, &mut store.data] {
        if job.cadence.is_empty() {
            job.cadence = "manual".into();
        }
    }
    let selection: Selection = read(&root.join("active-components.json"))?;
    Ok(Updates {
        core: store.core,
        data: store.data,
        rollback_available: selection.rollback,
        app_version: env!("CARGO_PKG_VERSION").into(),
    })
}
fn changed(
    root: &Path,
    engine: &Arc<Mutex<Engine>>,
    name: &str,
    path: &Path,
) -> Result<(), String> {
    let mut selection: Selection = read(&root.join("active-components.json"))?;
    let mut guard = engine.lock().map_err(|_| "状态锁不可用")?;
    guard.update_gate()?;
    let previous = guard.core_identity();
    guard.activate_core(path.to_path_buf())?;
    selection.previous = selection.current.take();
    selection.current = Some(name.into());
    selection.rollback = true;
    if let Err(error) = write(&root.join("active-components.json"), &selection) {
        guard.restore_core_identity(previous);
        return Err(error);
    }
    Ok(())
}
fn apply(root: &Path, engine: &Arc<Mutex<Engine>>, kind: &str) -> Result<(), String> {
    if !["core", "data"].contains(&kind) {
        return Err("更新组件无效".into());
    }
    let current = engine.lock().map_err(|_| "状态锁不可用")?.update_gate()?;
    let old = manifest(&current)?;
    let release = upstream::release(
        if kind == "core" {
            upstream::CORE
        } else {
            upstream::DATA
        },
        None,
        None,
    )?;
    let mut store: Store = read(&root.join("updates.json"))?;
    let job = if kind == "core" {
        &mut store.core
    } else {
        &mut store.data
    };
    job.last_check = Some(now());
    job.latest = Some(release.tag.clone());
    job.error = None;
    let installed = if kind == "core" {
        old["version"].as_str().map(|v| format!("v{v}"))
    } else {
        old["dataRelease"].as_str().map(str::to_owned)
    };
    if installed.as_deref() == Some(release.tag.as_str()) {
        job.last_success = Some(now());
        return write(&root.join("updates.json"), &store);
    }
    private_dir(&root.join("components")).map_err(|_| "无法创建更新目录")?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let name = format!("bundle-{nonce}");
    let directory = root.join("components").join(&name);
    private_dir(&directory).map_err(|_| "无法创建更新目录")?;
    let operation = (|| {
        let mut meta = old.clone();
        let mut files = std::collections::BTreeMap::new();
        if kind == "core" {
            let asset = upstream::select(&release, upstream::CORE, upstream::core_asset()?)?;
            let bytes = upstream::download(asset, None, 268435456)?;
            files = upstream::unpack(&bytes)?;
            meta = json!({"organization":"XTLS","repository":"Xray-core","version":release.tag.trim_start_matches('v'),"asset":asset.name,"archiveSha256":upstream::digest(asset)?,"sha256":upstream::hash(&files[if cfg!(windows){"xray.exe"}else{"xray"}]),"platform":std::env::consts::OS,"arch":std::env::consts::ARCH});
            private_write(&directory.join("release.zip"), &bytes)
                .map_err(|_| "无法保存官方发布快照")?;
            if cfg!(windows) {
                let dll = std::fs::read(current.with_file_name("wintun.dll"))
                    .map_err(|_| "无法保留官方 Wintun")?;
                meta["wintunSha256"] = json!(upstream::hash(&dll));
                files.insert("wintun.dll".into(), dll);
            }
            if let Some(data) = old["dataRelease"].as_str() {
                meta["dataRelease"] = json!(data);
                for file in ["geoip.dat", "geosite.dat"] {
                    files.insert(
                        file.into(),
                        std::fs::read(current.with_file_name(file))
                            .map_err(|_| "无法保留已验证的规则数据")?,
                    );
                }
            }
        } else {
            for file in [
                if cfg!(windows) { "xray.exe" } else { "xray" },
                "wintun.dll",
                "release.zip",
            ] {
                let source = current.with_file_name(file);
                if source.exists() {
                    let bytes = std::fs::read(source).map_err(|_| "无法复制当前官方组件")?;
                    if bytes.len() > 268435456 {
                        return Err("当前官方组件过大".into());
                    }
                    files.insert(file.into(), bytes);
                }
            }
            for (source, target) in [
                ("geoip-lite.dat", "geoip.dat"),
                ("geosite.dat", "geosite.dat"),
            ] {
                let asset = upstream::select(&release, upstream::DATA, source)?;
                files.insert(target.into(), upstream::download(asset, None, 67108864)?);
            }
            meta["dataRelease"] = json!(release.tag);
        }
        for (file, bytes) in files {
            private_write(&directory.join(&file), &bytes).map_err(|_| "无法保存官方更新组件")?;
        }
        for file in ["geoip.dat", "geosite.dat"] {
            let bytes = std::fs::read(directory.join(file)).map_err(|_| "更新缺少规则数据")?;
            meta[if file == "geoip.dat" {
                "geoipSha256"
            } else {
                "geositeSha256"
            }] = json!(upstream::hash(&bytes));
        }
        write(&directory.join("manifest.json"), &meta)?;
        let binary = directory.join(if cfg!(windows) { "xray.exe" } else { "xray" });
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o700))
                .map_err(|_| "无法设置核心执行权限")?;
        }
        changed(root, engine, &name, &binary)?;
        Ok::<(), String>(())
    })();
    if operation.is_err() {
        if let Ok(guard) = engine.lock() {
            if guard.core_identity().0.parent() != Some(directory.as_path()) {
                if let Ok(selection) = read::<Selection>(&root.join("active-components.json")) {
                    if selection.current.as_deref() != Some(&name)
                        && selection.previous.as_deref() != Some(&name)
                    {
                        let _ = std::fs::remove_dir_all(&directory);
                    }
                }
            }
        }
    }
    operation?;
    let job = if kind == "core" {
        &mut store.core
    } else {
        &mut store.data
    };
    job.last_success = Some(now());
    write(&root.join("updates.json"), &store)
}
fn perform(root: &Path, engine: &Arc<Mutex<Engine>>, kind: &str) -> Result<Updates, String> {
    let _guard = OPERATION.try_lock().map_err(|_| "更新任务正在运行")?;
    let result = apply(root, engine, kind);
    let mut store: Store = read(&root.join("updates.json"))?;
    let now = now();
    let anchor = if kind == "core" {
        store.core_anchor
    } else {
        store.data_anchor
    };
    let job = if kind == "core" {
        &mut store.core
    } else {
        &mut store.data
    };
    job.last_check = Some(now);
    job.error = result.as_ref().err().cloned();
    job.next_update = next_update(cadence(&job.cadence)?, anchor.max(1), now);
    if result.is_err() && job.next_update.is_some() {
        job.next_update = Some(now + 900);
    }
    write(&root.join("updates.json"), &store)?;
    result?;
    status(root, engine)
}
#[tauri::command]
pub fn get_updates(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<Updates, String> {
    status(
        &app.path().app_data_dir().map_err(|_| "无法读取应用目录")?,
        &state.0,
    )
}
#[tauri::command]
pub fn set_update_schedule(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    component: String,
    schedule: String,
) -> Result<Updates, String> {
    let _guard = OPERATION.try_lock().map_err(|_| "更新任务正在运行")?;
    let cadence = cadence(&schedule)?;
    if !["core", "data"].contains(&component.as_str()) {
        return Err("更新组件无效".into());
    }
    let root = app.path().app_data_dir().map_err(|_| "无法读取应用目录")?;
    let mut store: Store = read(&root.join("updates.json"))?;
    let stamp = now();
    let job = if component == "core" {
        store.core_anchor = stamp;
        &mut store.core
    } else {
        store.data_anchor = stamp;
        &mut store.data
    };
    job.cadence = schedule;
    job.next_update = next_update(cadence, stamp, stamp);
    write(&root.join("updates.json"), &store)?;
    status(&root, &state.0)
}
#[tauri::command]
pub async fn update_component(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    component: String,
) -> Result<Updates, String> {
    let root = app.path().app_data_dir().map_err(|_| "无法读取应用目录")?;
    let engine = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || perform(&root, &engine, &component))
        .await
        .map_err(|_| "更新任务失败")?
}
#[tauri::command]
pub async fn rollback_components(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Updates, String> {
    let root = app.path().app_data_dir().map_err(|_| "无法读取应用目录")?;
    let bundled = app
        .path()
        .resource_dir()
        .map_err(|_| "无法读取应用目录")?
        .join("xray")
        .join(if cfg!(windows) { "xray.exe" } else { "xray" });
    let engine = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = OPERATION.try_lock().map_err(|_| "更新任务正在运行")?;
        let mut selection: Selection = read(&root.join("active-components.json"))?;
        if !selection.rollback {
            return Err("暂无可回退的组件".into());
        }
        let target = selection
            .previous
            .as_ref()
            .map(|n| {
                bundle(&root, n).map(|p| p.join(if cfg!(windows) { "xray.exe" } else { "xray" }))
            })
            .transpose()?
            .unwrap_or(bundled);
        let mut e = engine.lock().map_err(|_| "状态锁不可用")?;
        e.update_gate()?;
        let previous = e.core_identity();
        e.activate_core(target)?;
        std::mem::swap(&mut selection.current, &mut selection.previous);
        if let Err(error) = write(&root.join("active-components.json"), &selection) {
            e.restore_core_identity(previous);
            return Err(error);
        }
        drop(e);
        status(&root, &engine)
    })
    .await
    .map_err(|_| "组件回退失败")?
}
pub fn start(root: PathBuf, engine: Arc<Mutex<Engine>>) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(60));
            let allowed = engine
                .try_lock()
                .ok()
                .is_some_and(|mut e| e.update_gate().is_ok());
            if !allowed {
                continue;
            }
            let Ok(store) = read::<Store>(&root.join("updates.json")) else {
                continue;
            };
            for (kind, job) in [("core", store.core), ("data", store.data)] {
                if job.next_update.is_some_and(|due| due <= now()) && job.cadence != "manual" {
                    let _ = perform(&root, &engine, kind);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rule_version_requires_independent_release_provenance() {
        assert_eq!(data_version(&json!({"version":"26.11.9"})), "bundled");
        assert_eq!(data_version(&json!({"dataRelease":""})), "bundled");
        assert_eq!(
            data_version(&json!({"version":"26.11.9","dataRelease":"20261118"})),
            "20261118"
        );
    }
    #[test]
    fn selection_paths_cannot_escape_component_directory() {
        let root = std::env::temp_dir();
        assert!(bundle(&root, "../x").is_err());
        assert!(bundle(&root, "bundle-../../x").is_err());
        assert!(cadence("sometimes").is_err());
    }
    #[test]
    #[ignore = "Fetches official XTLS GeoIP/GeoSite into a temporary app store; no node connections or OS networking changes"]
    fn official_data_update_selects_new_immutable_bundle_and_keeps_previous() {
        let root =
            std::env::temp_dir().join(format!("aifreevpn-update-fixture-{}", std::process::id()));
        private_dir(&root).unwrap();
        private_write(
            &root.join("profiles.json"),
            br#"{"profiles":[],"selected":null,"mode":"socks"}"#,
        )
        .unwrap();
        let resource = root.join("resources");
        let assets = resource.join("xray");
        private_dir(&assets).unwrap();
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("artifacts/core");
        for name in [
            if cfg!(windows) { "xray.exe" } else { "xray" },
            "manifest.json",
            "geoip.dat",
            "geosite.dat",
        ] {
            std::fs::copy(source.join(name), assets.join(name)).unwrap();
        }
        let engine = Arc::new(Mutex::new(Engine::new(resource, root.clone()).unwrap()));
        let before = engine.lock().unwrap().core_identity().0;
        let result = perform(&root, &engine, "data").unwrap();
        assert!(result.rollback_available);
        let after = selected(&root).unwrap().unwrap();
        assert_ne!(after, before);
        assert_eq!(
            upstream::hash(&std::fs::read(&after).unwrap()),
            upstream::hash(&std::fs::read(&before).unwrap())
        );
        let meta = manifest(&after).unwrap();
        assert!(upstream::tag(meta["dataRelease"].as_str().unwrap()));
        assert!(before.exists());
        drop(engine);
        std::fs::remove_dir_all(root).unwrap();
    }
}
