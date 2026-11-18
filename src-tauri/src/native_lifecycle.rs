//! macOS login and sleep controls; startup and auto-connect remain independent.
use crate::connection_control::{Controller, Desired};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use tauri::Manager;
pub fn set_login_option(enabled: bool) -> Result<(), String> {
    let base = directories::BaseDirs::new().ok_or("无法定位用户目录")?;
    let directory = base.home_dir().join("Library/LaunchAgents");
    let path = directory.join("ai.opengod.freevpn.plist");
    if !enabled {
        if path.exists() {
            std::fs::remove_file(path).map_err(|_| "无法关闭登录启动")?;
        }
        return Ok(());
    }
    std::fs::create_dir_all(directory).map_err(|_| "无法创建登录启动配置目录")?;
    let bytes=br#"<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict><key>Label</key><string>ai.opengod.freevpn</string><key>ProgramArguments</key><array><string>/Applications/OpenGodAI FreeVPN.app/Contents/MacOS/ai-free-vpn</string></array><key>RunAtLoad</key><true/><key>KeepAlive</key><false/><key>ProcessType</key><string>Interactive</string></dict></plist>"#;
    crate::engine::private_write(&path, bytes).map_err(|_| "无法保存登录启动配置".into())
}
pub fn install(app: tauri::AppHandle) {
    if app
        .state::<crate::AppState>()
        .0
        .lock()
        .is_ok_and(|mut e| e.snapshot().network.start_at_login)
    {
        if let Err(error) = set_login_option(true) {
            report(&app, error);
        }
    }
    let resume = Arc::new(AtomicU64::new(0));
    let sleep_resume = resume.clone();
    let callback_app = app.clone();
    let callback = block2::RcBlock::new(
        move |_: std::ptr::NonNull<objc2_foundation::NSNotification>| {
            let app = callback_app.clone();
            let resume = sleep_resume.clone();
            tauri::async_runtime::spawn_blocking(move || {
                let controller = app.state::<Arc<Controller>>();
                let s = controller.snapshot();
                if s.network.disconnect_on_sleep
                    && matches!(
                        s.state.as_str(),
                        "connected" | "connecting" | "reconnecting"
                    )
                {
                    match controller.inner().submit(Desired::Disconnect) {
                        Ok(next) if s.network.auto_reconnect => {
                            resume.store(next.operation.request_id, Ordering::Release)
                        }
                        Ok(_) => resume.store(0, Ordering::Release),
                        Err(e) => report(&app, e),
                    }
                }
            });
        },
    );
    let observer = unsafe {
        objc2_app_kit::NSWorkspace::sharedWorkspace()
            .notificationCenter()
            .addObserverForName_object_queue_usingBlock(
                Some(objc2_app_kit::NSWorkspaceWillSleepNotification),
                None,
                None,
                &callback,
            )
    };
    let _ = Box::leak(Box::new(observer));
    let wake_app = app.clone();
    let wake = block2::RcBlock::new(
        move |_: std::ptr::NonNull<objc2_foundation::NSNotification>| {
            let app = wake_app.clone();
            let ticket = resume.swap(0, Ordering::AcqRel);
            if ticket == 0 {
                return;
            }
            tauri::async_runtime::spawn_blocking(move || {
                let c = app.state::<Arc<Controller>>();
                let s = c.snapshot();
                if s.operation.request_id == ticket
                    && s.network.auto_reconnect
                    && crate::desktop::allow_connect(&app).is_ok()
                {
                    if let Err(e) = c.inner().submit(Desired::Reconnect(None)) {
                        report(&app, e);
                    }
                }
            });
        },
    );
    let observer = unsafe {
        objc2_app_kit::NSWorkspace::sharedWorkspace()
            .notificationCenter()
            .addObserverForName_object_queue_usingBlock(
                Some(objc2_app_kit::NSWorkspaceDidWakeNotification),
                None,
                None,
                &wake,
            )
    };
    let _ = Box::leak(Box::new(observer));
    let watch_app = app.clone();
    std::thread::spawn(move || {
        let mut previous = physical_signature();
        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            let next = physical_signature();
            if next == previous {
                continue;
            }
            let c = watch_app.state::<Arc<Controller>>();
            let s = c.snapshot();
            let reconnect = should_reconnect(&previous, &next, &s);
            previous = next;
            if reconnect && crate::desktop::allow_connect(&watch_app).is_ok() {
                if let Err(e) = c.inner().submit(Desired::Reconnect(None)) {
                    report(&watch_app, e);
                }
            }
        }
    });
    let engine = app.state::<crate::AppState>().0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let auto = engine
            .lock()
            .is_ok_and(|mut engine| engine.snapshot().network.auto_connect);
        if auto {
            let result = crate::desktop::allow_connect(&app).and_then(|_| {
                app.state::<std::sync::Arc<crate::connection_control::Controller>>()
                    .inner()
                    .submit(crate::connection_control::Desired::Connect(None))
                    .map(|_| ())
            });
            if let Err(error) = result {
                if let Some(control) = app.try_state::<crate::desktop::Control>() {
                    if let Ok(mut saved) = control.error.lock() {
                        *saved = Some(error);
                    }
                }
            }
        }
    });
}
fn report(app: &tauri::AppHandle, error: String) {
    if let Some(control) = app.try_state::<crate::desktop::Control>() {
        if let Ok(mut saved) = control.error.lock() {
            *saved = Some(error);
        }
    }
}
fn should_reconnect(
    previous: &[String],
    next: &[String],
    snapshot: &ai_free_vpn_model::Snapshot,
) -> bool {
    previous != next
        && !next.is_empty()
        && snapshot.network.auto_reconnect
        && !snapshot.operation.active()
        && matches!(
            snapshot.state.as_str(),
            "connected" | "blocked" | "reconnecting"
        )
}
fn physical_signature() -> Vec<String> {
    let mut result = vec![];
    let mut list = std::ptr::null_mut();
    unsafe {
        if libc::getifaddrs(&mut list) != 0 {
            return result;
        }
        let mut cursor = list;
        while !cursor.is_null() {
            let i = &*cursor;
            if !i.ifa_addr.is_null() && !i.ifa_name.is_null() {
                let name = std::ffi::CStr::from_ptr(i.ifa_name).to_string_lossy();
                if name.starts_with("en")
                    && i.ifa_flags & (libc::IFF_UP as u32) != 0
                    && i.ifa_flags & (libc::IFF_RUNNING as u32) != 0
                {
                    match (*i.ifa_addr).sa_family as i32 {
                        libc::AF_INET => {
                            let address = &*(i.ifa_addr as *const libc::sockaddr_in);
                            result.push(format!(
                                "{name}:{}",
                                std::net::Ipv4Addr::from(address.sin_addr.s_addr.to_ne_bytes())
                            ));
                        }
                        libc::AF_INET6 => {
                            let address = &*(i.ifa_addr as *const libc::sockaddr_in6);
                            let ip = std::net::Ipv6Addr::from(address.sin6_addr.s6_addr);
                            if !ip.is_unicast_link_local() {
                                result.push(format!("{name}:{ip}"));
                            }
                        }
                        _ => (),
                    }
                }
            }
            cursor = i.ifa_next;
        }
        libc::freeifaddrs(list);
    }
    result.sort();
    result.dedup();
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reconnect_respects_user_disconnect_and_inflight_actions() {
        let a = vec!["en0:old".into()];
        let b = vec!["en0:new".into()];
        let mut s = ai_free_vpn_model::Snapshot::default();
        s.network.auto_reconnect = true;
        assert!(!should_reconnect(&a, &b, &s));
        s.state = "connected".into();
        assert!(should_reconnect(&a, &b, &s));
        assert!(!should_reconnect(&a, &[], &s));
        s.operation.phase = "connecting".into();
        assert!(!should_reconnect(&a, &b, &s));
    }
}
