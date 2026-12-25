//! macOS login and sleep controls; startup and auto-connect remain independent.
use crate::connection_control::{Controller, Desired};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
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
    // Enqueue notification events synchronously, then process them in order off
    // the AppKit thread. Independent tasks can otherwise handle wake before sleep.
    let (events, receiver) = mpsc::channel();
    let sleep_events = events.clone();
    let callback = block2::RcBlock::new(
        move |_: std::ptr::NonNull<objc2_foundation::NSNotification>| {
            let _ = sleep_events.send(PowerEvent::Sleep);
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
    let wake = block2::RcBlock::new(
        move |_: std::ptr::NonNull<objc2_foundation::NSNotification>| {
            let _ = events.send(PowerEvent::Wake);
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
        let mut power = PowerState::default();
        let mut network = NetworkChanges::new(physical_signature());
        loop {
            let c = watch_app.state::<Arc<Controller>>();
            match receiver.recv_timeout(Duration::from_secs(2)) {
                Ok(event) => {
                    let s = c.snapshot();
                    let desired = power.event(event, &s);
                    if let Some((ticket, desired)) = desired {
                        let allowed = matches!(desired, Desired::Disconnect)
                            || crate::desktop::allow_connect(&watch_app).is_ok();
                        if allowed {
                            match c.inner().submit_if_current(ticket, desired) {
                                Ok(next) => {
                                    power.accepted(event, &s, &next);
                                    if matches!(event, PowerEvent::Wake) {
                                        // This reconnect already handles the new network.
                                        // Without it, retain the pre-sleep signature so
                                        // keep-connected-on-sleep can detect a change.
                                        network = NetworkChanges::new(physical_signature());
                                    }
                                }
                                Err(e) if e == "E_SUPERSEDED" => (),
                                Err(e) => report(&watch_app, e),
                            }
                        }
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) if !power.asleep => {
                    let s = c.snapshot();
                    if network.observe(physical_signature(), &s, Instant::now())
                        && crate::desktop::allow_connect(&watch_app).is_ok()
                    {
                        // A full stop explicitly releases the firewall guard.
                        // Keep the protected helper alive and recheck its path.
                        if s.guard_active || s.network.kill_switch {
                            c.recheck_guarded(s.operation.request_id);
                            network.pending = false;
                            continue;
                        }
                        match c
                            .inner()
                            .submit_if_current(s.operation.request_id, Desired::Reconnect(None))
                        {
                            Ok(_) => network.pending = false,
                            Err(e) if e == "E_SUPERSEDED" => network.pending = false,
                            Err(e) => report(&watch_app, e),
                        }
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => (),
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
#[derive(Clone, Copy)]
enum PowerEvent {
    Sleep,
    Wake,
}
#[derive(Default)]
struct PowerState {
    asleep: bool,
    resume: Option<(u64, Option<String>)>,
}
impl PowerState {
    fn event(
        &mut self,
        event: PowerEvent,
        s: &ai_free_vpn_model::Snapshot,
    ) -> Option<(u64, Desired)> {
        match event {
            PowerEvent::Sleep if !self.asleep => {
                self.asleep = true;
                self.resume = None;
                (s.network.disconnect_on_sleep
                    && (matches!(
                        s.state.as_str(),
                        "connected" | "connecting" | "reconnecting"
                    ) || (s.operation.active() && s.operation.target_id.is_some())))
                .then_some((s.operation.request_id, Desired::Disconnect))
            }
            PowerEvent::Wake if self.asleep => {
                self.asleep = false;
                let (ticket, target) = self.resume.take()?;
                (ticket == s.operation.request_id
                    && s.network.auto_reconnect
                    && s.operation.error_code.is_none())
                .then_some((ticket, Desired::Reconnect(target)))
            }
            _ => None,
        }
    }
    fn accepted(
        &mut self,
        event: PowerEvent,
        before: &ai_free_vpn_model::Snapshot,
        after: &ai_free_vpn_model::Snapshot,
    ) {
        if matches!(event, PowerEvent::Sleep) && before.network.auto_reconnect {
            // An update can give the selected line another identity during the sleep, so only a
            // switch that was under way is resumed by name.
            let target = before.operation.target_id.clone();
            let target = target.filter(|_| before.operation.active());
            self.resume = Some((after.operation.request_id, target));
        }
    }
}
struct NetworkChanges {
    observed: Vec<String>,
    changed_at: Instant,
    pending: bool,
    request_id: u64,
}
impl NetworkChanges {
    fn new(observed: Vec<String>) -> Self {
        Self {
            observed,
            changed_at: Instant::now(),
            pending: false,
            request_id: 0,
        }
    }
    fn observe(
        &mut self,
        next: Vec<String>,
        s: &ai_free_vpn_model::Snapshot,
        now: Instant,
    ) -> bool {
        if next != self.observed {
            self.observed = next;
            self.changed_at = now;
            self.pending = true;
            self.request_id = s.operation.request_id;
        }
        if !s.network.auto_reconnect
            || self.request_id != s.operation.request_id
            || matches!(
                s.state.as_str(),
                "disconnected" | "error" | "blocked" | "reconnecting"
            )
        {
            self.pending = false;
        }
        // Keep changes observed during connection preparation until it finishes;
        // require a stable nonempty network to avoid restarting for each address.
        self.pending
            && !self.observed.is_empty()
            && now.duration_since(self.changed_at) >= Duration::from_secs(2)
            && !s.operation.active()
            && s.state == "connected"
    }
}
/// The network an IPv6 address belongs to. macOS replaces its temporary address about once a day
/// inside the same network; that is no change of network and must not cut any connection.
fn ipv6_network(ip: std::net::Ipv6Addr) -> Option<String> {
    let [a, b, c, d, ..] = ip.segments();
    (!ip.is_unicast_link_local()).then(|| format!("{a:x}:{b:x}:{c:x}:{d:x}::/64"))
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
                            if let Some(network) = ipv6_network(ip) {
                                result.push(format!("{name}:{network}"));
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
        let now = Instant::now();
        let later = now + Duration::from_secs(3);
        let mut s = ai_free_vpn_model::Snapshot::default();
        s.network.auto_reconnect = true;
        let mut network = NetworkChanges::new(a);
        assert!(!network.observe(b.clone(), &s, now));
        assert!(!network.observe(b.clone(), &s, later));
        s.state = "connected".into();
        assert!(!network.observe(vec![], &s, later));
        s.operation.phase = "connecting".into();
        assert!(!network.observe(b.clone(), &s, later));
        assert!(!network.observe(b.clone(), &s, later + Duration::from_secs(3)));
        s.operation.phase = "ready".into();
        assert!(network.observe(b.clone(), &s, later + Duration::from_secs(4)));
        s.operation.request_id += 1; // User intent invalidates the deferred reconnect.
        assert!(!network.observe(b, &s, later + Duration::from_secs(5)));
    }
    #[test]
    fn a_new_temporary_address_is_no_change_of_network() {
        let network = |ip: &str| ipv6_network(ip.parse().unwrap());
        let home = network("2001:db8:1:20:147e:9944:7ccd:51f5");
        assert_eq!(home, network("2001:db8:1:20:5d1c:ab:12:9"));
        assert_ne!(home, network("2001:db8:1:21:147e:9944:7ccd:51f5"));
        assert_eq!(network("fe80::1"), None);
    }
    #[test]
    fn sleep_during_a_switch_resumes_the_requested_node_only() {
        let mut s = ai_free_vpn_model::Snapshot::default();
        s.state = "disconnecting".into();
        s.operation.phase = "disconnecting".into();
        s.selected_id = Some("old".into());
        s.operation.target_id = Some("new".into());
        s.network.disconnect_on_sleep = true;
        s.network.auto_reconnect = true;
        let mut power = PowerState::default();
        assert!(matches!(
            power.event(PowerEvent::Sleep, &s),
            Some((0, Desired::Disconnect))
        ));
        let mut stopped = s.clone();
        stopped.operation = Default::default();
        stopped.operation.request_id = 1;
        stopped.state = "disconnected".into();
        power.accepted(PowerEvent::Sleep, &s, &stopped);
        assert!(
            matches!(power.event(PowerEvent::Wake, &stopped), Some((1, Desired::Reconnect(Some(id)))) if id=="new")
        );
        s.operation.target_id = None;
        assert!(power.event(PowerEvent::Sleep, &s).is_none());
        assert!(power.event(PowerEvent::Wake, &stopped).is_none());
    }

    #[test]
    fn network_changes_must_not_interrupt_a_supervisor_retry() {
        let mut s = ai_free_vpn_model::Snapshot::default();
        s.network.auto_reconnect = true;
        s.network.kill_switch = true;
        s.guard_active = true;
        s.state = "reconnecting".into();
        let mut network = NetworkChanges::new(vec![]);
        let now = Instant::now();
        let next = vec!["en0:new".into()];
        assert!(!network.observe(next.clone(), &s, now));
        assert!(!network.observe(next, &s, now + Duration::from_secs(3)));
    }

    #[test]
    fn ordered_sleep_wake_resumes_once_without_overriding_user_intent() {
        let mut s = ai_free_vpn_model::Snapshot::default();
        s.state = "connected".into();
        s.network.disconnect_on_sleep = true;
        s.network.auto_reconnect = true;
        let mut power = PowerState::default();
        assert!(matches!(
            power.event(PowerEvent::Sleep, &s),
            Some((0, Desired::Disconnect))
        ));
        let mut stopped = s.clone();
        stopped.operation.request_id = 1;
        s.selected_id = Some("before the sleep".into());
        power.accepted(PowerEvent::Sleep, &s, &stopped);
        assert!(power.event(PowerEvent::Sleep, &stopped).is_none());
        assert!(matches!(
            power.event(PowerEvent::Wake, &stopped),
            Some((1, Desired::Reconnect(None)))
        ));
        assert!(power.event(PowerEvent::Wake, &stopped).is_none());
        power.event(PowerEvent::Sleep, &stopped);
        power.accepted(PowerEvent::Sleep, &stopped, &stopped);
        stopped.operation.request_id += 1;
        assert!(power.event(PowerEvent::Wake, &stopped).is_none());
        power.event(PowerEvent::Sleep, &s);
        power.accepted(PowerEvent::Sleep, &s, &s);
        s.network.auto_reconnect = false;
        assert!(power.event(PowerEvent::Wake, &s).is_none());
    }
}
