#[cfg(target_os = "android")]
mod android;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod application_menu;
#[cfg(not(target_os = "ios"))]
mod backup;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod connection_control;
#[cfg(not(target_os = "ios"))]
mod diagnostics;
mod digest;
mod engine;
mod full_config;
#[cfg(not(target_os = "ios"))]
mod geodata;
mod helper;
mod helper_errors;
mod http_latency;
#[cfg(not(target_os = "ios"))]
mod importer;
mod insights;
mod line_watch;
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
mod routing_assets;
mod secure_store;
mod storage;
mod subscriptions;
mod traffic_stats;
#[cfg(not(target_os = "ios"))]
mod transfer;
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

mod build_info;
use build_info::get_build_info;
mod app_state;
use app_state::AppState;
mod commands;
use commands::*;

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
    #[cfg(target_os = "android")]
    let version = {
        // A version lookup must never prevent a disconnect from being applied.
        state
            .0
            .lock()
            .map_err(|_| "状态锁不可用")?
            .mobile_state(status);
        static VERSION: tokio::sync::OnceCell<serde_json::Value> =
            tokio::sync::OnceCell::const_new();
        VERSION
            .get_or_try_init(|| async { mobile_call(app, "version", serde_json::json!({})).await })
            .await
            .cloned()
            .unwrap_or_default()
    };
    #[cfg(target_os = "ios")]
    let version = mobile_call(app, "version", serde_json::json!({})).await?;
    let mut engine = state.0.lock().map_err(|_| "状态锁不可用")?;
    #[cfg(target_os = "ios")]
    engine.mobile_state(status);
    if let Some(value) = version["version"].as_str() {
        engine.mobile_version(value);
    }
    Ok(engine.snapshot())
}
/// A message about the last connection goes with the nodes or settings it was about.
pub(crate) fn forget_outcome(app: &tauri::AppHandle) {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if let Some(controller) = app.try_state::<Arc<connection_control::Controller>>() {
        controller.forget();
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    let _ = app;
}
/// The system can start the last session again, for example with always-on. After another choice
/// of node, exit or data that session would lead somewhere else than the interface says.
#[cfg(target_os = "android")]
pub(crate) async fn forget_session(
    app: tauri::AppHandle,
    engine: &Mutex<Engine>,
) -> Result<(), String> {
    engine
        .lock()
        .map_err(|_| "状态锁不可用")?
        .ensure_stopped()?;
    let status = mobile_call(app, "stop", serde_json::json!({})).await?;
    engine
        .lock()
        .map_err(|_| "状态锁不可用")?
        .mobile_state(status);
    Ok(())
}
#[cfg(target_os = "android")]
#[tauri::command]
async fn applied_bypass(app: tauri::AppHandle) -> Result<Vec<String>, String> {
    let value = mobile_call(app, "appliedBypass", serde_json::json!({})).await?;
    serde_json::from_value(value["packages"].clone()).map_err(|_| "E_ANDROID_RESPONSE".into())
}

#[cfg(any(target_os = "android", target_os = "ios"))]
#[tauri::command]
async fn connect(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<Snapshot, String> {
    let engine = state.0.clone();
    // The core judges the lines of an automatic selection, which must not wait on this thread.
    let (config, name, options) = tauri::async_runtime::spawn_blocking(move || {
        let mut engine = engine.lock().map_err(|_| "状态锁不可用")?;
        let (config, name) = engine.mobile_config()?;
        Ok::<_, String>((config, name, engine.mobile_options().to_string()))
    })
    .await
    .map_err(|_| "E_STATE_BUSY")??;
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
            {
                let controller = connection_control::Controller::new(engine.clone());
                controller.watch();
                app.manage(controller);
            }
            preferences::initialize(&root).map_err(std::io::Error::other)?;
            #[cfg(not(target_os = "ios"))]
            traffic_stats::start(root.clone(), engine.clone()).map_err(std::io::Error::other)?;
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            desktop::install(app)?;
            #[cfg(target_os = "macos")]
            local_control::install(app.handle().clone()).map_err(std::io::Error::other)?;
            #[cfg(target_os = "macos")]
            native_lifecycle::install(app.handle().clone());
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            desktop::start_if_requested(app.handle().clone());
            #[cfg(not(target_os = "ios"))]
            subscriptions::start(root.clone(), &engine).map_err(std::io::Error::other)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_build_info,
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
            route_presets::preview_team_routes,
            #[cfg(not(target_os = "ios"))]
            route_presets::preview_route_qr,
            #[cfg(not(target_os = "ios"))]
            route_presets::import_routes_clipboard,
            #[cfg(not(target_os = "ios"))]
            route_presets::export_routes_clipboard,
            #[cfg(not(target_os = "ios"))]
            route_presets::get_routing_data,
            #[cfg(not(target_os = "ios"))]
            route_presets::update_routing_data,
            #[cfg(not(target_os = "ios"))]
            route_presets::cancel_routing_download,
            #[cfg(target_os = "android")]
            applied_bypass,
            system_vpn_settings,
            get_app_language,
            set_app_language,
            get_snapshot,
            batch_profiles,
            get_ip_info,
            run_speed_test,
            cancel_speed_test,
            get_session_stats,
            get_speed_status,
            get_latency,
            measure_latency,
            #[cfg(not(target_os = "ios"))]
            virtual_browser::get_virtual_profile,
            #[cfg(not(target_os = "ios"))]
            virtual_browser::save_virtual_profile,
            #[cfg(not(target_os = "ios"))]
            virtual_browser::launch_virtual_browser,
            #[cfg(not(target_os = "ios"))]
            virtual_browser::close_virtual_browser,
            save_network,
            #[cfg(not(target_os = "ios"))]
            backup::export_backup,
            #[cfg(not(target_os = "ios"))]
            backup::open_backup,
            #[cfg(not(target_os = "ios"))]
            backup::unlock_backup,
            #[cfg(not(target_os = "ios"))]
            backup::restore_backup,
            #[cfg(not(target_os = "ios"))]
            backup::close_backup,
            get_profile_config,
            update_profile_config,
            export_profile,
            import_file,
            select_profile,
            set_final_exit,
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
            set_all_subscription_schedules,
            add_subscription,
            refresh_subscription,
            remove_subscription,
            rename_profile,
            remove_profile,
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
    use ai_free_vpn_model::node_list;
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

    pub fn start_if_requested(app: tauri::AppHandle) {
        tauri::async_runtime::spawn_blocking(move || {
            let controller = app.state::<Arc<connection_control::Controller>>();
            if app.state::<Control>().quitting.load(Ordering::Acquire) {
                return;
            }
            if let Err(error) = controller.inner().startup() {
                if error != "E_SUPERSEDED" {
                    report(&app, error);
                }
            }
        });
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
        // The menu offers no other order, so it follows the default one of the node list.
        let mut profiles = snapshot.profiles.clone();
        node_list::order(&mut profiles, "default", &[], 0);
        let key = profiles
            .iter()
            .map(|p| {
                (
                    p.id.clone(),
                    // The automatic entry keeps one stored name and follows the menu language.
                    if p.automatic && p.name == "自动选线" {
                        preferences::tr("自动选线")
                    } else {
                        p.name.clone()
                    },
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

    /// macOS colours its menu-bar picture itself. On Windows and Linux the white dove would be
    /// lost on a light bar, so it comes with the black background of the app icon.
    fn icon() -> tauri::image::Image<'static> {
        let file: &[u8] = if cfg!(target_os = "macos") {
            include_bytes!("../icons/tray.png")
        } else {
            include_bytes!("../icons/32x32.png")
        };
        let picture = image::load_from_memory(file)
            .expect("bundled tray logo")
            .into_rgba8();
        let (width, height) = picture.dimensions();
        tauri::image::Image::new_owned(picture.into_raw(), width, height)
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
            .icon_templated(icon())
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
                let controller = app.state::<Arc<connection_control::Controller>>();
                {
                    let snapshot = controller.snapshot();
                    let quitting = control.quitting.load(Ordering::Acquire);
                    let busy = control.busy.load(Ordering::Acquire) || quitting;
                    if !busy {
                        controller.inner().verify_recovered(&snapshot);
                    }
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
