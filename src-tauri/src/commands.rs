//! Application IPC adapters; domain behavior lives in the engine and controller.
use super::*;
#[tauri::command]
pub(crate) async fn system_vpn_settings(app: tauri::AppHandle) -> Result<(), String> {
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

#[tauri::command]
pub(crate) async fn open_releases(app: tauri::AppHandle) -> Result<(), String> {
    open_project_page(app, true).await
}
#[tauri::command]
pub(crate) async fn open_repository(app: tauri::AppHandle) -> Result<(), String> {
    open_project_page(app, false).await
}
pub(crate) async fn open_project_page(app: tauri::AppHandle, releases: bool) -> Result<(), String> {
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
pub(crate) fn activate_profile(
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
pub(crate) async fn batch_profiles(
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
pub(crate) fn get_app_language() -> Option<String> {
    preferences::saved_language()
}
#[tauri::command]
pub(crate) async fn set_app_language(
    app: tauri::AppHandle,
    language: String,
) -> Result<(), String> {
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
pub(crate) async fn get_ip_info(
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
pub(crate) async fn run_speed_test(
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
pub(crate) fn cancel_speed_test() -> ai_free_vpn_model::diagnostics::SpeedProgress {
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
pub(crate) fn get_session_stats() -> ai_free_vpn_model::traffic::Session {
    traffic_stats::session()
}

#[tauri::command]
pub(crate) fn get_speed_status() -> ai_free_vpn_model::diagnostics::SpeedProgress {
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
pub(crate) async fn get_latency(
    state: State<'_, AppState>,
) -> Result<ai_free_vpn_model::diagnostics::LatencyReading, String> {
    #[cfg(target_os = "ios")]
    {
        let _ = state;
        Err("E_UNSUPPORTED".into())
    }
    #[cfg(not(target_os = "ios"))]
    {
        diagnostics::cached_latency(state.0.clone())
    }
}

#[tauri::command]
pub(crate) async fn measure_latency(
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
pub(crate) async fn save_network(
    app: tauri::AppHandle,
    settings: ai_free_vpn_model::NetworkSettings,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let engine = state.0.clone();
    let snapshot = tauri::async_runtime::spawn_blocking(move || {
        // Switching a rule on can need data that is not on this device, for example after settings
        // came from a backup. Rules that wait for theirs already do not make other saves wait.
        #[cfg(not(target_os = "ios"))]
        {
            let (original, root) = route_presets::editable(&engine)?;
            network::validate_change(&original, &settings)?;
            let known = routing_assets::missing(&root, &original);
            let missing = routing_assets::missing(&root, &settings);
            if missing.iter().any(|asset| !known.contains(asset)) {
                let settings = route_presets::renewed(&root, settings)?;
                return route_presets::commit(&engine, &original, settings);
            }
        }
        let mut engine = engine.lock().map_err(|_| "状态锁不可用")?;
        engine.save_network(settings)?;
        Ok(engine.snapshot())
    })
    .await
    .map_err(|_| "网络设置保存任务未完成")??;
    crate::forget_outcome(&app);
    Ok(snapshot)
}

#[tauri::command]
pub(crate) async fn get_profile_config(
    id: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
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
pub(crate) async fn update_profile_config(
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
pub(crate) async fn export_profile(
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
pub(crate) async fn import_file(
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
pub(crate) async fn get_subscriptions(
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
pub(crate) async fn set_subscription_schedule(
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
pub(crate) async fn set_all_subscription_schedules(
    app: tauri::AppHandle,
    cadence: subscriptions::Cadence,
) -> Result<Vec<subscriptions::SubscriptionSummary>, String> {
    #[cfg(target_os = "ios")]
    {
        let _ = (app, cadence);
        Err("订阅调度当前先支持桌面".into())
    }
    #[cfg(not(target_os = "ios"))]
    {
        let root = app
            .path()
            .app_data_dir()
            .map_err(|_| "无法定位私有订阅目录")?;
        tauri::async_runtime::spawn_blocking(move || subscriptions::schedule_all(&root, cadence))
            .await
            .map_err(|_| "保存订阅更新计划未完成")?
    }
}

#[tauri::command]
pub(crate) async fn add_subscription(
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
pub(crate) async fn refresh_subscription(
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
pub(crate) async fn remove_subscription(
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
pub(crate) async fn get_snapshot(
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
pub(crate) fn rename_profile(
    id: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let mut engine = state.0.lock().map_err(|_| "状态锁不可用")?;
    engine.rename(&id, &name)?;
    Ok(engine.snapshot())
}

#[tauri::command]
pub(crate) fn remove_profile(id: String, state: State<'_, AppState>) -> Result<Snapshot, String> {
    let mut engine = state.0.lock().map_err(|_| "状态锁不可用")?;
    engine.remove(&id)?;
    Ok(engine.snapshot())
}

#[tauri::command]
pub(crate) async fn select_profile(
    app: tauri::AppHandle,
    id: String,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    #[cfg(target_os = "android")]
    crate::forget_session(app.clone(), &state.0).await?;
    let _ = app;
    let mut engine = state.0.lock().map_err(|_| "状态锁不可用")?;
    engine.select(&id)?;
    Ok(engine.snapshot())
}

#[tauri::command]
pub(crate) async fn set_final_exit(
    app: tauri::AppHandle,
    id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let engine = state.0.clone();
    #[cfg(target_os = "android")]
    crate::forget_session(app.clone(), &engine).await?;
    let snapshot = tauri::async_runtime::spawn_blocking(move || {
        let mut engine = engine.lock().map_err(|_| "状态锁不可用")?;
        engine.set_final_exit(id.as_deref())?;
        Ok::<_, String>(engine.snapshot())
    })
    .await
    .map_err(|_| "E_STATE_BUSY")??;
    crate::forget_outcome(&app);
    Ok(snapshot)
}

#[tauri::command]
pub(crate) fn set_mode(mode: String, state: State<'_, AppState>) -> Result<Snapshot, String> {
    let mut engine = state.0.lock().map_err(|_| "状态锁不可用")?;
    engine.set_mode(&mode)?;
    Ok(engine.snapshot())
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[tauri::command]
pub(crate) async fn connect(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let _ = state;
    desktop::allow_connect(&app)?;
    app.state::<Arc<connection_control::Controller>>()
        .inner()
        .submit(connection_control::Desired::Connect(None))
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[tauri::command]
pub(crate) async fn disconnect(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let _ = state;
    desktop::clear_error(&app);
    app.state::<Arc<connection_control::Controller>>()
        .inner()
        .submit(connection_control::Desired::Disconnect)
}

#[tauri::command]
pub(crate) async fn import_config(
    app: tauri::AppHandle,
    config_json: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    import_any(app, state.0.clone(), config_json, name).await
}

pub(crate) async fn import_any(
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
    #[cfg(not(target_os = "ios"))]
    if backup::is_backup(&config_json) {
        return Err("这是备份文件，请在“设置 → 备份与恢复”中打开".into());
    }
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
pub(crate) async fn import_link(
    app: tauri::AppHandle,
    link: String,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    import_config(app, link, String::new(), state).await
}

#[tauri::command]
pub(crate) async fn import_clipboard(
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
pub(crate) async fn import_qr(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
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
