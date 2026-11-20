#[cfg(target_os = "android")]
mod android;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod application_menu;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod connection_control;
#[cfg(not(target_os = "ios"))]
mod diagnostics;
mod engine;
mod full_config;
mod helper;
#[cfg(not(target_os = "ios"))]
mod importer;
#[cfg(target_os = "macos")]
mod local_control;
#[cfg(target_os = "macos")]
mod macos_privilege;
#[cfg(target_os = "macos")]
mod native_lifecycle;
mod network;
#[cfg(target_os = "macos")]
mod network_guard;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod node_probe;
mod preferences;
mod privacy;
mod private_fs;
#[cfg(not(target_os = "ios"))]
mod route_presets;
mod secure_store;
mod storage;
mod subscriptions;
mod telemetry;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod upstream;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod virtual_browser;
#[cfg(target_os = "android")]
#[path = "android_virtual.rs"]
mod virtual_browser;
#[cfg(windows)]
mod windows_secrets;

use ai_free_vpn_model::Snapshot;
use engine::Engine;
use std::sync::{Arc, Mutex};
use tauri::{Manager, State};

#[tauri::command]
async fn system_vpn_settings(app: tauri::AppHandle) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        mobile_call(app, "systemVpnSettings", serde_json::json!({})).await?;
        Ok(())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("此功能需要 Android".into())
    }
}

struct AppState(Arc<Mutex<Engine>>);

#[tauri::command]
async fn open_releases(app: tauri::AppHandle) -> Result<(), String> {
    open_project_page(app, true).await
}
#[tauri::command]
async fn open_repository(app: tauri::AppHandle) -> Result<(), String> {
    open_project_page(app, false).await
}
async fn open_project_page(app: tauri::AppHandle, releases: bool) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        mobile_call(
            app,
            if releases {
                "openReleases"
            } else {
                "openRepository"
            },
            serde_json::json!({}),
        )
        .await?;
        Ok(())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        let url = if releases {
            "https://github.com/opengodai/OpenGodAI-FreeVPN/releases"
        } else {
            "https://github.com/opengodai/OpenGodAI-FreeVPN"
        };
        #[cfg(target_os = "macos")]
        let result = std::process::Command::new("/usr/bin/open")
            .arg(url)
            .status();
        #[cfg(target_os = "windows")]
        let result = std::process::Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", url])
            .status();
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let result = std::process::Command::new("xdg-open").arg(url).status();
        match result {
            Ok(s) if s.success() => Ok(()),
            _ => Err("E_REPOSITORY_OPEN".into()),
        }
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[tauri::command]
fn activate_profile(
    app: tauri::AppHandle,
    id: String,
    controller: State<'_, Arc<connection_control::Controller>>,
) -> Result<Snapshot, String> {
    desktop::allow_connect(&app)?;
    controller
        .inner()
        .submit(connection_control::Desired::Connect(Some(id)))
}

#[tauri::command]
async fn batch_profiles(
    state: State<'_, AppState>,
    ids: Vec<String>,
    group: Option<String>,
    remove: bool,
) -> Result<Snapshot, String> {
    let engine = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut engine = engine.lock().map_err(|_| "状态锁不可用")?;
        engine.batch_profiles(&ids, group.as_deref(), remove)?;
        Ok(engine.snapshot())
    })
    .await
    .map_err(|_| "批量操作未完成")?
}

#[tauri::command]
fn get_traffic_history() -> Result<Vec<ai_free_vpn_model::traffic::Session>, String> {
    telemetry::history()
}

#[tauri::command]
fn get_app_language() -> Option<String> {
    preferences::saved_language()
}
#[tauri::command]
async fn set_app_language(app: tauri::AppHandle, language: String) -> Result<(), String> {
    preferences::save(
        &app.path().app_data_dir().map_err(|_| "无法读取应用目录")?,
        &language,
    )?;
    #[cfg(target_os = "android")]
    mobile_call(
        app.clone(),
        "setLanguage",
        serde_json::json!({"text":language}),
    )
    .await?;
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    desktop::refresh_language(&app)?;
    Ok(())
}

#[tauri::command]
async fn get_ip_info(
    state: State<'_, AppState>,
) -> Result<ai_free_vpn_model::diagnostics::IpInfo, String> {
    #[cfg(target_os = "ios")]
    {
        let _ = state;
        Err("网络诊断当前先支持桌面".into())
    }
    #[cfg(not(target_os = "ios"))]
    {
        diagnostics::ip_info(state.0.clone()).await
    }
}

#[tauri::command]
async fn run_speed_test(
    size_mb: u32,
    state: State<'_, AppState>,
) -> Result<ai_free_vpn_model::diagnostics::SpeedResult, String> {
    #[cfg(target_os = "ios")]
    {
        let _ = (size_mb, state);
        Err("测速当前先支持桌面".into())
    }
    #[cfg(not(target_os = "ios"))]
    {
        diagnostics::speed_test(state.0.clone(), size_mb).await
    }
}

#[tauri::command]
fn cancel_speed_test() -> ai_free_vpn_model::diagnostics::SpeedProgress {
    #[cfg(target_os = "ios")]
    {
        ai_free_vpn_model::diagnostics::SpeedProgress::default()
    }
    #[cfg(not(target_os = "ios"))]
    {
        diagnostics::cancel()
    }
}

#[tauri::command]
fn get_speed_status() -> ai_free_vpn_model::diagnostics::SpeedProgress {
    #[cfg(target_os = "ios")]
    {
        ai_free_vpn_model::diagnostics::SpeedProgress::default()
    }
    #[cfg(not(target_os = "ios"))]
    {
        diagnostics::speed_status()
    }
}

#[tauri::command]
async fn get_latency(
    state: State<'_, AppState>,
) -> Result<ai_free_vpn_model::diagnostics::LatencyReading, String> {
    #[cfg(target_os = "ios")]
    {
        let _ = state;
        Err("E_UNSUPPORTED".into())
    }
    #[cfg(not(target_os = "ios"))]
    {
        diagnostics::latency(state.0.clone()).await
    }
}

#[tauri::command]
async fn save_network(
    settings: ai_free_vpn_model::NetworkSettings,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let engine = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut engine = engine.lock().map_err(|_| "状态锁不可用")?;
        engine.save_network(settings)?;
        Ok(engine.snapshot())
    })
    .await
    .map_err(|_| "网络设置保存任务未完成")?
}

#[tauri::command]
async fn get_profile_config(id: String, state: State<'_, AppState>) -> Result<String, String> {
    let engine = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        engine
            .lock()
            .map_err(|_| "状态锁不可用")?
            .profile_config(&id)
    })
    .await
    .map_err(|_| "读取节点任务未完成")?
}

#[tauri::command]
async fn update_profile_config(
    id: String,
    config_json: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let engine = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut engine = engine.lock().map_err(|_| "状态锁不可用")?;
        engine.update_profile_config(&id, &config_json, &name)?;
        Ok(engine.snapshot())
    })
    .await
    .map_err(|_| "节点编辑任务未完成")?
}

#[tauri::command]
async fn export_profile(
    app: tauri::AppHandle,
    id: String,
    format: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    #[cfg(not(target_os = "android"))]
    let _ = app;
    #[cfg(target_os = "android")]
    {
        let config = state
            .0
            .lock()
            .map_err(|_| "状态锁不可用")?
            .profile_config(&id)?;
        let (text, kind) = importer::export_text(&config, &format)?;
        mobile_call(app, "writeClipboard", serde_json::json!({"text":text})).await?;
        return Ok(format!("已复制{kind}"));
    }
    #[cfg(target_os = "ios")]
    {
        let _ = (id, format, state);
        Err("剪贴板导出当前先支持桌面".into())
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let engine = state.0.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let config = engine
                .lock()
                .map_err(|_| "状态锁不可用")?
                .profile_config(&id)?;
            importer::export(&config, &format)
        })
        .await
        .map_err(|_| "节点导出任务未完成")?
    }
}

#[tauri::command]
async fn import_file(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    #[cfg(target_os = "android")]
    {
        let result = mobile_call(app.clone(), "pickFile", serde_json::json!({})).await?;
        let text = result["text"].as_str().ok_or("导入内容为空")?.to_owned();
        return import_any(app, state.0.clone(), text, String::new()).await;
    }
    #[cfg(target_os = "ios")]
    {
        let _ = (app, state);
        Err("文件导入当前先支持桌面".into())
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let text = importer::file().await?;
        import_any(app, state.0.clone(), text, String::new()).await
    }
}

#[tauri::command]
async fn get_subscriptions(
    app: tauri::AppHandle,
) -> Result<Vec<subscriptions::SubscriptionSummary>, String> {
    #[cfg(target_os = "ios")]
    {
        let _ = app;
        Err("订阅管理当前先支持桌面".into())
    }
    #[cfg(not(target_os = "ios"))]
    {
        let root = app
            .path()
            .app_data_dir()
            .map_err(|_| "无法定位私有订阅目录")?;
        tauri::async_runtime::spawn_blocking(move || subscriptions::list(&root))
            .await
            .map_err(|_| "读取订阅任务未完成")?
    }
}

#[tauri::command]
async fn set_subscription_schedule(
    app: tauri::AppHandle,
    id: String,
    cadence: subscriptions::Cadence,
) -> Result<Vec<subscriptions::SubscriptionSummary>, String> {
    #[cfg(target_os = "ios")]
    {
        let _ = (app, id, cadence);
        Err("订阅调度当前先支持桌面".into())
    }
    #[cfg(not(target_os = "ios"))]
    {
        let root = app
            .path()
            .app_data_dir()
            .map_err(|_| "无法定位私有订阅目录")?;
        tauri::async_runtime::spawn_blocking(move || subscriptions::schedule(&root, &id, cadence))
            .await
            .map_err(|_| "保存订阅更新计划未完成")?
    }
}

#[tauri::command]
async fn add_subscription(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    url: String,
    name: String,
) -> Result<Vec<subscriptions::SubscriptionSummary>, String> {
    #[cfg(target_os = "ios")]
    {
        let _ = (app, state, url, name);
        Err("订阅管理当前先支持桌面".into())
    }
    #[cfg(not(target_os = "ios"))]
    {
        let root = app
            .path()
            .app_data_dir()
            .map_err(|_| "无法定位私有订阅目录")?;
        let engine = state.0.clone();
        tauri::async_runtime::spawn_blocking(move || {
            subscriptions::add(&root, &engine, &url, &name)
        })
        .await
        .map_err(|_| "添加订阅任务未完成")?
    }
}

#[tauri::command]
async fn refresh_subscription(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<subscriptions::SubscriptionSummary>, String> {
    #[cfg(target_os = "ios")]
    {
        let _ = (app, state, id);
        Err("订阅管理当前先支持桌面".into())
    }
    #[cfg(not(target_os = "ios"))]
    {
        let root = app
            .path()
            .app_data_dir()
            .map_err(|_| "无法定位私有订阅目录")?;
        let engine = state.0.clone();
        tauri::async_runtime::spawn_blocking(move || subscriptions::refresh(&root, &engine, &id))
            .await
            .map_err(|_| "刷新订阅任务未完成")?
    }
}

#[tauri::command]
async fn remove_subscription(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
    remove_nodes: bool,
) -> Result<Vec<subscriptions::SubscriptionSummary>, String> {
    #[cfg(target_os = "ios")]
    {
        let _ = (app, state, id, remove_nodes);
        Err("订阅管理当前先支持桌面".into())
    }
    #[cfg(not(target_os = "ios"))]
    {
        let root = app
            .path()
            .app_data_dir()
            .map_err(|_| "无法定位私有订阅目录")?;
        let engine = state.0.clone();
        tauri::async_runtime::spawn_blocking(move || {
            subscriptions::remove(&root, &engine, &id, remove_nodes)
        })
        .await
        .map_err(|_| "删除订阅任务未完成")?
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[tauri::command]
async fn get_snapshot(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let _ = state;
    let controller = app
        .state::<Arc<connection_control::Controller>>()
        .inner()
        .clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut snapshot = controller.snapshot();
        if let Some(control) = app.try_state::<desktop::Control>() {
            if let Ok(error) = control.error.lock() {
                if error.is_some() {
                    snapshot.error = error.clone();
                }
            }
        }
        Ok(snapshot)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn rename_profile(
    id: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let mut engine = state.0.lock().map_err(|_| "状态锁不可用")?;
    engine.rename(&id, &name)?;
    Ok(engine.snapshot())
}

#[tauri::command]
fn remove_profile(id: String, state: State<'_, AppState>) -> Result<Snapshot, String> {
    let mut engine = state.0.lock().map_err(|_| "状态锁不可用")?;
    engine.remove(&id)?;
    Ok(engine.snapshot())
}

#[tauri::command]
fn clear_logs(state: State<'_, AppState>) -> Result<Snapshot, String> {
    let mut engine = state.0.lock().map_err(|_| "状态锁不可用")?;
    engine.clear_logs();
    Ok(engine.snapshot())
}

#[tauri::command]
fn select_profile(id: String, state: State<'_, AppState>) -> Result<Snapshot, String> {
    let mut engine = state.0.lock().map_err(|_| "状态锁不可用")?;
    engine.select(&id)?;
    Ok(engine.snapshot())
}

#[tauri::command]
fn set_mode(mode: String, state: State<'_, AppState>) -> Result<Snapshot, String> {
    let mut engine = state.0.lock().map_err(|_| "状态锁不可用")?;
    engine.set_mode(&mode)?;
    Ok(engine.snapshot())
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[tauri::command]
async fn connect(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<Snapshot, String> {
    let _ = state;
    desktop::allow_connect(&app)?;
    app.state::<Arc<connection_control::Controller>>()
        .inner()
        .submit(connection_control::Desired::Connect(None))
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[tauri::command]
async fn disconnect(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<Snapshot, String> {
    let _ = state;
    desktop::clear_error(&app);
    app.state::<Arc<connection_control::Controller>>()
        .inner()
        .submit(connection_control::Desired::Disconnect)
}

#[tauri::command]
async fn import_config(
    app: tauri::AppHandle,
    config_json: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    import_any(app, state.0.clone(), config_json, name).await
}

async fn import_any(
    app: tauri::AppHandle,
    engine: Arc<Mutex<Engine>>,
    config_json: String,
    name: String,
) -> Result<Snapshot, String> {
    #[cfg(not(target_os = "ios"))]
    let root = app
        .path()
        .app_data_dir()
        .map_err(|_| "无法定位私有订阅目录")?;
    #[cfg(target_os = "ios")]
    let _ = app;
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(not(target_os = "ios"))]
        if let Some(url) = importer::subscription_candidate(&config_json)? {
            let sources = subscriptions::add(&root, &engine, &url, &name)?;
            let id = subscriptions::source_id(&url)?;
            if let Some(error) = sources
                .iter()
                .find(|source| source.id == id)
                .and_then(|source| source.error.clone())
            {
                return Err(error);
            }
            return Ok(engine.lock().map_err(|_| "状态锁不可用")?.snapshot());
        }
        #[cfg(not(target_os = "ios"))]
        let config_json = importer::normalize(&config_json)?;
        let mut engine = engine.lock().map_err(|_| "状态锁不可用")?;
        engine.import(&config_json, &name)?;
        Ok(engine.snapshot())
    })
    .await
    .map_err(|_| "导入任务未完成")?
}

#[tauri::command]
async fn import_link(
    app: tauri::AppHandle,
    link: String,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    import_config(app, link, String::new(), state).await
}

#[tauri::command]
async fn import_clipboard(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    #[cfg(target_os = "android")]
    {
        let result = mobile_call(app.clone(), "clipboard", serde_json::json!({})).await?;
        let text = result["text"].as_str().ok_or("导入内容为空")?.to_owned();
        return import_any(app, state.0.clone(), text, String::new()).await;
    }
    #[cfg(target_os = "ios")]
    {
        let _ = (app, state);
        Err("当前平台请粘贴链接导入".into())
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let text = tauri::async_runtime::spawn_blocking(importer::clipboard)
            .await
            .map_err(|_| "剪贴板读取任务未完成")??;
        import_any(app, state.0.clone(), text, String::new()).await
    }
}

#[tauri::command]
async fn import_qr(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<Snapshot, String> {
    #[cfg(target_os = "android")]
    {
        let result = mobile_call(app.clone(), "scanQr", serde_json::json!({})).await?;
        let text = result["text"].as_str().ok_or("导入内容为空")?.to_owned();
        return import_any(app, state.0.clone(), text, String::new()).await;
    }
    #[cfg(target_os = "ios")]
    {
        let _ = (app, state);
        Err("二维码图片导入当前先支持桌面".into())
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let text = importer::qr_image().await?;
        import_any(app, state.0.clone(), text, String::new()).await
    }
}

pub fn helper_entry() -> bool {
    #[cfg(target_os = "macos")]
    if macos_privilege::entry() || local_control::entry() {
        return true;
    }
    engine::proxy_helper_entry() || helper::entry()
}

#[cfg(any(target_os = "android", target_os = "ios"))]
async fn mobile_call(
    app: tauri::AppHandle,
    command: &'static str,
    payload: serde_json::Value,
) -> Result<serde_json::Value, String> {
    use tauri_plugin_vpn::VpnExt;
    app.vpn()
        .handle()
        .run_mobile_plugin_async(command, payload)
        .await
        .map_err(|e| e.to_string())
}
#[cfg(any(target_os = "android", target_os = "ios"))]
#[tauri::command]
async fn get_snapshot(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    #[cfg(target_os = "android")]
    android::set_active(true);
    let status = mobile_call(app.clone(), "status", serde_json::json!({})).await?;
    let version = mobile_call(app, "version", serde_json::json!({})).await?;
    let mut engine = state.0.lock().map_err(|_| "状态锁不可用")?;
    engine.mobile_state(status);
    if let Some(value) = version["version"].as_str() {
        engine.mobile_version(value);
    }
    Ok(engine.snapshot())
}
#[cfg(any(target_os = "android", target_os = "ios"))]
#[tauri::command]
async fn connect(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<Snapshot, String> {
    let (config, name, options) = {
        let mut engine = state.0.lock().map_err(|_| "状态锁不可用")?;
        let (config, name) = engine.mobile_config()?;
        (
            config,
            name,
            serde_json::to_string(&engine.snapshot().network).map_err(|_| "配置生成失败")?,
        )
    };
    let status = mobile_call(
        app,
        "start",
        serde_json::json!({"configJson":config,"profileName":name,"networkOptions":options}),
    )
    .await?;
    let mut engine = state.0.lock().map_err(|_| "状态锁不可用")?;
    engine.mobile_state(status);
    Ok(engine.snapshot())
}
#[cfg(any(target_os = "android", target_os = "ios"))]
#[tauri::command]
async fn disconnect(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<Snapshot, String> {
    let status = mobile_call(app, "stop", serde_json::json!({})).await?;
    let mut engine = state.0.lock().map_err(|_| "状态锁不可用")?;
    engine.mobile_state(status);
    Ok(engine.snapshot())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // Register first: a second GUI must never open the shared runtime/configuration.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
        desktop::show(app)
    }));
    let app = builder
        .plugin(tauri_plugin_vpn::init())
        .setup(|app| {
            let resource = app.path().resource_dir()?;
            let root = app.path().app_data_dir()?;
            #[cfg(target_os = "android")]
            android::initialize(app.handle().clone())?;
            let engine = Arc::new(Mutex::new(Engine::new(resource, root.clone())?));
            app.manage(AppState(engine.clone()));
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            app.manage(connection_control::Controller::new(engine.clone()));
            preferences::initialize(&root).map_err(std::io::Error::other)?;
            #[cfg(not(target_os = "ios"))]
            telemetry::start(root.clone(), engine.clone()).map_err(std::io::Error::other)?;
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            desktop::install(app)?;
            #[cfg(target_os = "macos")]
            local_control::install(app.handle().clone()).map_err(std::io::Error::other)?;
            #[cfg(target_os = "macos")]
            native_lifecycle::install(app.handle().clone());
            #[cfg(not(target_os = "ios"))]
            subscriptions::start(root.clone(), &engine).map_err(std::io::Error::other)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_repository,
            open_releases,
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            activate_profile,
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            node_probe::probe_profiles,
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            node_probe::cancel_node_probes,
            #[cfg(not(target_os = "ios"))]
            route_presets::get_route_presets,
            #[cfg(not(target_os = "ios"))]
            route_presets::save_route_preset,
            #[cfg(not(target_os = "ios"))]
            route_presets::remove_route_preset,
            #[cfg(not(target_os = "ios"))]
            route_presets::apply_route_preset,
            #[cfg(not(target_os = "ios"))]
            route_presets::import_routes_clipboard,
            #[cfg(not(target_os = "ios"))]
            route_presets::export_routes_clipboard,
            system_vpn_settings,
            get_app_language,
            set_app_language,
            get_snapshot,
            batch_profiles,
            get_traffic_history,
            get_ip_info,
            run_speed_test,
            cancel_speed_test,
            get_speed_status,
            get_latency,
            #[cfg(not(target_os = "ios"))]
            virtual_browser::get_virtual_profile,
            #[cfg(not(target_os = "ios"))]
            virtual_browser::save_virtual_profile,
            #[cfg(not(target_os = "ios"))]
            virtual_browser::launch_virtual_browser,
            #[cfg(not(target_os = "ios"))]
            virtual_browser::close_virtual_browser,
            save_network,
            get_profile_config,
            update_profile_config,
            export_profile,
            import_file,
            select_profile,
            set_mode,
            connect,
            disconnect,
            import_config,
            import_link,
            import_clipboard,
            import_qr,
            get_subscriptions,
            subscriptions::set_subscription_options,
            set_subscription_schedule,
            add_subscription,
            refresh_subscription,
            remove_subscription,
            rename_profile,
            remove_profile,
            clear_logs
        ])
        .build(tauri::generate_context!())
        .expect("OpenGodAI FreeVPN 无法初始化");
    app.run(|app, event| {
        #[cfg(target_os = "android")]
        match &event {
            tauri::RunEvent::WindowEvent {
                event: tauri::WindowEvent::Destroyed | tauri::WindowEvent::Suspended,
                ..
            } => android::set_active(false),
            tauri::RunEvent::WindowEvent {
                event: tauri::WindowEvent::Resumed | tauri::WindowEvent::Focused(true),
                ..
            } => android::set_active(true),
            _ => (),
        }
        #[cfg(target_os = "android")]
        if let tauri::RunEvent::ExitRequested { api, .. } = &event {
            // Android owns the process lifetime; closing the UI must not kill VpnService.
            api.prevent_exit();
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        desktop::event(app, event);
    });
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod desktop {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use tauri::{
        menu::{IconMenuItem, Menu, MenuItem, PredefinedMenuItem},
        tray::TrayIconBuilder,
    };

    mod flag_icons {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../native/flags/icons.rs"
        ));
    }
    pub struct Control {
        menu: Menu<tauri::Wry>,
        nodes: Mutex<Vec<IconMenuItem<tauri::Wry>>>,
        nodes_key: Mutex<Option<Vec<(String, String, String, bool, bool, bool)>>>,
        status: MenuItem<tauri::Wry>,
        show: MenuItem<tauri::Wry>,
        status_key: Mutex<String>,
        connect: MenuItem<tauri::Wry>,
        disconnect: MenuItem<tauri::Wry>,
        quit: MenuItem<tauri::Wry>,
        busy: AtomicBool,
        quitting: AtomicBool,
        exit_ready: AtomicBool,
        pub error: Mutex<Option<String>>,
    }

    pub fn refresh_language(app: &tauri::AppHandle) -> Result<(), String> {
        crate::application_menu::install(app).map_err(|_| "原生菜单语言更新失败")?;
        if let Some(control) = app.try_state::<Control>() {
            let status = control
                .status_key
                .lock()
                .map_err(|_| "语言设置不可用")?
                .clone();
            let result = (|| -> tauri::Result<()> {
                control.show.set_text(preferences::tr("显示主窗口"))?;
                control.connect.set_text(preferences::tr("还没有节点"))?;
                control
                    .disconnect
                    .set_text(preferences::tr(if status == "正在连接" {
                        "取消连接"
                    } else {
                        "断开连接"
                    }))?;
                control.quit.set_text(preferences::tr("断开并退出"))?;
                control
                    .status
                    .set_text(format!("OpenGodAI FreeVPN · {}", preferences::tr(&status)))?;
                Ok(())
            })();
            result.map_err(|_| "原生菜单语言更新失败")?;
        }
        Ok(())
    }
    pub fn show(app: &tauri::AppHandle) {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
    }

    pub fn clear_error(app: &tauri::AppHandle) {
        if let Some(control) = app.try_state::<Control>() {
            if let Ok(mut error) = control.error.lock() {
                *error = None;
            }
        }
    }

    pub fn allow_connect(app: &tauri::AppHandle) -> Result<(), String> {
        if app
            .try_state::<Control>()
            .is_some_and(|c| c.quitting.load(Ordering::Acquire))
        {
            return Err("正在断开并退出，请稍候".into());
        }
        clear_error(app);
        Ok(())
    }

    fn report(app: &tauri::AppHandle, message: String) {
        if let Some(control) = app.try_state::<Control>() {
            if let Ok(mut error) = control.error.lock() {
                *error = Some(message);
            }
        }
        show(app);
    }

    fn refresh_nodes(app: &tauri::AppHandle, snapshot: &Snapshot, enabled: bool) {
        let control = app.state::<Control>();
        let key = snapshot
            .profiles
            .iter()
            .map(|p| {
                (
                    p.id.clone(),
                    p.name.clone(),
                    p.country.clone(),
                    snapshot.selected_id.as_ref() == Some(&p.id),
                    enabled,
                    verified_connection(snapshot),
                )
            })
            .collect::<Vec<_>>();
        let Ok(mut previous) = control.nodes_key.lock() else {
            return;
        };
        if previous.as_ref() == Some(&key) {
            return;
        }
        let Ok(mut rows) = control.nodes.lock() else {
            return;
        };
        // Build before mutating the native menu so a failed item keeps the old list.
        let mut next = Vec::new();
        for (id, name, country, selected, enabled, verified) in &key {
            let label = format!(
                "{}{}",
                if *selected && *verified {
                    "🟢 "
                } else if *selected {
                    "✓ "
                } else {
                    ""
                },
                name.replace('&', "&&")
            );
            let Ok(item) = IconMenuItem::with_id(
                app,
                format!("vpn-node:{id}"),
                label,
                *enabled,
                flag_icons::icon(country),
                None::<&str>,
            ) else {
                return;
            };
            next.push(item);
        }
        for row in rows.iter() {
            let _ = control.menu.remove(row);
        }
        let _ = control.menu.remove(&control.connect);
        if next.is_empty() {
            let _ = control.menu.insert(&control.connect, 5);
        } else {
            for (index, row) in next.iter().enumerate() {
                let _ = control.menu.insert(row, 5 + index);
            }
        }
        *rows = next;
        *previous = Some(key);
    }
    fn verified_connection(snapshot: &Snapshot) -> bool {
        snapshot.state == "connected"
            && snapshot.operation.verified
            && snapshot.operation.phase == "ready"
            && snapshot.operation.error_code.is_none()
            && snapshot.error.is_none()
            && snapshot.selected_id.is_some()
            && snapshot.selected_id == snapshot.operation.target_id
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn green_tray_requires_verified_current_connection() {
            let mut snapshot = Snapshot::default();
            snapshot.state = "connected".into();
            snapshot.selected_id = Some("a".into());
            snapshot.operation.target_id = Some("a".into());
            snapshot.operation.phase = "ready".into();
            assert!(!verified_connection(&snapshot));
            snapshot.operation.verified = true;
            assert!(verified_connection(&snapshot));
            snapshot.operation.target_id = Some("b".into());
            assert!(!verified_connection(&snapshot));
            snapshot.operation.target_id = Some("a".into());
            snapshot.error = Some("E_TIMEOUT".into());
            assert!(!verified_connection(&snapshot));
            snapshot.error = None;
            snapshot.state = "disconnected".into();
            assert!(!verified_connection(&snapshot));
        }
    }
    fn operate(app: &tauri::AppHandle, connect: bool, profile: Option<String>) {
        let control = app.state::<Control>();
        if control.quitting.load(Ordering::Acquire) || control.busy.swap(true, Ordering::AcqRel) {
            return;
        }
        clear_error(app);
        let app = app.clone();
        let controller = app
            .state::<Arc<connection_control::Controller>>()
            .inner()
            .clone();
        tauri::async_runtime::spawn_blocking(move || {
            let result = if connect {
                allow_connect(&app).and_then(|_| {
                    controller
                        .submit(connection_control::Desired::Connect(profile))
                        .map(|_| ())
                })
            } else {
                controller
                    .submit(connection_control::Desired::Disconnect)
                    .map(|_| ())
            };
            app.state::<Control>().busy.store(false, Ordering::Release);
            if let Err(error) = result {
                report(&app, error);
            }
        });
    }

    fn quit(app: &tauri::AppHandle) {
        let control = app.state::<Control>();
        if control.quitting.swap(true, Ordering::AcqRel) {
            return;
        }
        clear_error(app);
        let app = app.clone();
        let controller = app
            .state::<Arc<connection_control::Controller>>()
            .inner()
            .clone();
        tauri::async_runtime::spawn_blocking(move || {
            let result = controller.stop_and_wait(std::time::Duration::from_secs(60));
            match result {
                Ok(()) => {
                    app.state::<Control>()
                        .exit_ready
                        .store(true, Ordering::Release);
                    app.exit(0);
                }
                Err(error) => {
                    app.state::<Control>()
                        .quitting
                        .store(false, Ordering::Release);
                    report(&app, format!("退出前未能完成网络恢复：{error}"));
                }
            }
        });
    }

    fn icon() -> tauri::image::Image<'static> {
        let rgba = image::load_from_memory(include_bytes!("../icons/tray.png"))
            .expect("bundled tray logo")
            .into_rgba8();
        tauri::image::Image::new_owned(rgba.into_raw(), 44, 44)
    }

    pub fn install(app: &mut tauri::App) -> tauri::Result<()> {
        crate::application_menu::install(app.handle())?;
        app.on_menu_event(|app, event| match event.id.as_ref() {
            "app-show" => self::show(app),
            "app-quit" => self::quit(app),
            _ => (),
        });
        let status = MenuItem::with_id(
            app,
            "vpn-status",
            format!("OpenGodAI FreeVPN · {}", preferences::tr("未连接")),
            false,
            None::<&str>,
        )?;
        let show = MenuItem::with_id(
            app,
            "vpn-show",
            preferences::tr("显示主窗口"),
            true,
            None::<&str>,
        )?;
        let connect = MenuItem::with_id(
            app,
            "vpn-connect",
            preferences::tr("还没有节点"),
            false,
            None::<&str>,
        )?;
        let disconnect = MenuItem::with_id(
            app,
            "vpn-disconnect",
            preferences::tr("断开连接"),
            false,
            None::<&str>,
        )?;
        let quit = MenuItem::with_id(
            app,
            "vpn-quit",
            preferences::tr("断开并退出"),
            true,
            None::<&str>,
        )?;
        let separator = PredefinedMenuItem::separator(app)?;
        let nodes_separator = PredefinedMenuItem::separator(app)?;
        let quit_separator = PredefinedMenuItem::separator(app)?;
        let menu = Menu::with_items(
            app,
            &[
                &status,
                &separator,
                &show,
                &disconnect,
                &nodes_separator,
                &connect,
                &quit_separator,
                &quit,
            ],
        )?;
        app.manage(Control {
            menu: menu.clone(),
            nodes: Mutex::new(Vec::new()),
            nodes_key: Mutex::new(None),
            status,
            show,
            status_key: Mutex::new("未连接".into()),
            connect,
            disconnect,
            quit,
            busy: AtomicBool::new(false),
            quitting: AtomicBool::new(false),
            exit_ready: AtomicBool::new(false),
            error: Mutex::new(None),
        });
        TrayIconBuilder::with_id("ai-free-vpn")
            .icon(icon())
            .icon_as_template(true)
            .tooltip("OpenGodAI FreeVPN")
            .menu(&menu)
            .show_menu_on_left_click(true)
            .on_menu_event(|app, event| match event.id.as_ref() {
                "vpn-show" => self::show(app),
                "vpn-connect" => operate(app, true, None),
                "vpn-disconnect" => operate(app, false, None),
                "vpn-quit" => self::quit(app),
                id => {
                    if let Some(profile) = id.strip_prefix("vpn-node:") {
                        operate(app, true, Some(profile.to_owned()));
                    }
                }
            })
            .build(app)?;
        let app = app.handle().clone();
        std::thread::spawn(move || {
            loop {
                let control = app.state::<Control>();
                if control.exit_ready.load(Ordering::Acquire) {
                    break;
                }
                // Release the engine mutex before dispatching native menu updates to the main thread.
                let snapshot = Some(
                    app.state::<Arc<connection_control::Controller>>()
                        .snapshot(),
                );
                if let Some(snapshot) = snapshot {
                    let quitting = control.quitting.load(Ordering::Acquire);
                    let busy = control.busy.load(Ordering::Acquire) || quitting;
                    let active = matches!(
                        snapshot.state.as_str(),
                        "connecting" | "connected" | "disconnecting" | "reconnecting"
                    );
                    let label = if quitting {
                        "正在断开并退出"
                    } else {
                        match snapshot.state.as_str() {
                            "connecting" => "正在连接",
                            "reconnecting" => "正在重连",
                            "blocked" => "断网保护已保留",
                            "connected" if verified_connection(&snapshot) => "已连接",
                            "connected" => "连接尚未验证",
                            "disconnecting" => "正在断开",
                            "error" => "连接异常",
                            _ => "未连接",
                        }
                    };
                    if let Ok(mut key) = control.status_key.lock() {
                        *key = label.to_owned();
                    }
                    let _ = control
                        .status
                        .set_text(format!("OpenGodAI FreeVPN · {}", preferences::tr(label)));
                    refresh_nodes(&app, &snapshot, !busy);
                    let _ = control.disconnect.set_enabled(
                        !busy && (active || snapshot.guard_active || snapshot.recovery_pending),
                    );
                    let _ = control.disconnect.set_text(preferences::tr(
                        if snapshot.state == "connecting" {
                            "取消连接"
                        } else {
                            "断开连接"
                        },
                    ));
                    let _ = control.quit.set_enabled(!quitting);
                }
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        });
        Ok(())
    }

    pub fn event(app: &tauri::AppHandle, event: tauri::RunEvent) {
        match event {
            tauri::RunEvent::WindowEvent {
                label,
                event: tauri::WindowEvent::CloseRequested { api, .. },
                ..
            } if label == "main" => {
                api.prevent_close();
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }
            tauri::RunEvent::ExitRequested { api, .. } => {
                if !app.state::<Control>().exit_ready.load(Ordering::Acquire) {
                    api.prevent_exit();
                    quit(app);
                }
            }
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen { .. } => show(app),
            _ => (),
        }
    }
}
