//! One latest-request-wins queue for UI, tray and assistant connection changes.
use crate::engine::Engine;
use ai_free_vpn_model::{Snapshot, connection::Operation};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub enum Desired {
    Connect(Option<String>),
    Reconnect(Option<String>),
    Disconnect,
}

pub(crate) trait Driver: Send + Sync {
    fn preflight(&self) -> Result<(), String> {
        Ok(())
    }
    fn snapshot(&self) -> Result<Snapshot, String>;
    fn stop(&self) -> Result<(), String>;
    fn select(&self, id: &str) -> Result<(), String>;
    fn start(&self) -> Result<(), String>;
    fn verify(&self, cancelled: &dyn Fn() -> bool) -> Result<(), String>;
}

pub struct Controller {
    driver: Arc<dyn Driver>,
    pending: Mutex<Option<(u64, Desired)>>,
    running: AtomicBool,
    generation: AtomicU64,
    operation: Mutex<Operation>,
    cached: Mutex<Snapshot>,
}
impl Controller {
    pub fn new(engine: Arc<Mutex<Engine>>) -> Arc<Self> {
        Self::with_driver(Arc::new(EngineDriver(engine)))
    }
    fn with_driver(driver: Arc<dyn Driver>) -> Arc<Self> {
        let cached = driver.snapshot().unwrap_or_default();
        Arc::new(Self {
            driver,
            pending: Mutex::new(None),
            running: AtomicBool::new(false),
            generation: AtomicU64::new(0),
            operation: Mutex::new(Operation::default()),
            cached: Mutex::new(cached),
        })
    }
    pub fn snapshot(&self) -> Snapshot {
        if let Ok(value) = self.driver.snapshot() {
            *self.cached.lock().unwrap() = value;
        }
        let mut value = self.cached.lock().unwrap().clone();
        {
            let mut op = self.operation.lock().unwrap();
            // A supervisor can restart the core without a new UI request.
            // Never carry the previous tunnel's green indicator across a restart.
            if op.phase == "ready"
                && (value.state != "connected"
                    || value.selected_id != op.target_id
                    || value.error.is_some())
            {
                op.verified = false;
                op.phase = if value.state == "reconnecting" {
                    "recovering"
                } else {
                    "idle"
                }
                .into();
            }
            value.operation = op.clone();
        }
        if value.operation.active() {
            value.state = if value.operation.phase == "disconnecting"
                || value.operation.target_id.is_none()
            {
                "disconnecting"
            } else {
                "connecting"
            }
            .into();
            value.error = None;
        }
        if let Some(code) = &value.operation.error_code {
            // A failed probe describes the previous operation. A subsequent
            // core exit describes the current connection and takes priority.
            if value.error.as_deref() != Some("E_CORE_EXIT") {
                value.error = Some(code.clone());
            }
        }
        if value.state != "connected" || value.selected_id != value.operation.target_id {
            value.operation.verified = false;
        }
        value
    }
    fn fresh(&self) -> Result<Snapshot, String> {
        for _ in 0..100 {
            match self.driver.snapshot() {
                Ok(value) => {
                    *self.cached.lock().unwrap() = value.clone();
                    return Ok(value);
                }
                Err(e) if e == "E_STATE_BUSY" => std::thread::sleep(Duration::from_millis(5)),
                Err(e) => return Err(e),
            }
        }
        Err("E_STATE_BUSY".into())
    }
    // Only the untouched initial generation is eligible. A rapid disconnect
    // during startup is authoritative even if this task has not started yet.
    pub fn startup(self: &Arc<Self>) -> Result<(), String> {
        let s = self.fresh()?;
        if !s.network.auto_connect
            || !s.capabilities.supports_auto_connect
            || s.state != "disconnected"
            || s.guard_active
            || s.recovery_pending
            || s.error.is_some()
            || s.selected_id.is_none()
        {
            return Ok(());
        }
        self.submit_if_current(0, Desired::Connect(s.selected_id))
            .map(|_| ())
    }

    pub fn verify_recovered(self: &Arc<Self>, s: &Snapshot) {
        if s.operation.phase != "recovering"
            || s.state != "connected"
            || s.selected_id.is_none()
            || s.selected_id != s.operation.target_id
            || s.error.is_some()
        {
            return;
        }
        let id = s.operation.request_id;
        {
            let mut op = self.operation.lock().unwrap();
            if op.request_id != id || op.phase != "recovering" {
                return;
            }
            op.phase = "verifying".into();
        }
        let this = self.clone();
        std::thread::spawn(move || {
            if !this.current(id) {
                return;
            }
            let outcome = this.driver.verify(&|| !this.current(id));
            match outcome {
                Ok(()) => this.update(id, "ready", None, true),
                Err(err) => this.update(id, "failed", Some(err), false),
            }
        });
    }

    pub fn stop_and_wait(self: &Arc<Self>, timeout: Duration) -> Result<(), String> {
        let id = self.submit(Desired::Disconnect)?.operation.request_id;
        let deadline = Instant::now() + timeout;
        loop {
            let value = self.snapshot();
            if value.operation.request_id != id {
                return Err("E_SUPERSEDED".into());
            }
            if let Some(e) = value.operation.error_code {
                return Err(e);
            }
            if !value.operation.active()
                && value.state == "disconnected"
                && !value.guard_active
                && !value.recovery_pending
            {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err("E_STOP_TIMEOUT".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    pub fn submit(self: &Arc<Self>, desired: Desired) -> Result<Snapshot, String> {
        self.submit_inner(desired, None)
    }
    // Native background decisions must not supersede a newer explicit user action.
    pub(crate) fn submit_if_current(
        self: &Arc<Self>,
        request_id: u64,
        desired: Desired,
    ) -> Result<Snapshot, String> {
        self.submit_inner(desired, Some(request_id))
    }
    fn submit_inner(
        self: &Arc<Self>,
        desired: Desired,
        expected: Option<u64>,
    ) -> Result<Snapshot, String> {
        let current = self.snapshot();
        let target = match &desired {
            Desired::Connect(id) | Desired::Reconnect(id) => {
                id.clone().or(current.selected_id.clone())
            }
            Desired::Disconnect => None,
        };
        if !matches!(&desired, Desired::Disconnect)
            && !current
                .profiles
                .iter()
                .any(|p| Some(&p.id) == target.as_ref())
        {
            return Err("E_NODE_NOT_FOUND".into());
        }
        // This lock defines ordering: an older caller can never overwrite a newer request.
        let admitted = {
            let mut pending = self.pending.lock().unwrap();
            if expected.is_some_and(|id| self.generation.load(Ordering::Acquire) != id) {
                return Err("E_SUPERSEDED".into());
            }
            let request_id = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
            *self.operation.lock().unwrap() = Operation {
                request_id,
                phase: "queued".into(),
                target_id: target.clone(),
                ..Default::default()
            };
            *pending = Some((
                request_id,
                match desired {
                    Desired::Connect(_) => Desired::Connect(target),
                    Desired::Reconnect(_) => Desired::Reconnect(target),
                    v => v,
                },
            ));
            request_id
        };
        self.kick();
        let result = self.snapshot();
        // Never hand a background caller another caller's request ID as its own
        // resume ticket if a concurrent submit won after admission.
        if result.operation.request_id != admitted {
            return Err("E_SUPERSEDED".into());
        }
        Ok(result)
    }
    fn kick(self: &Arc<Self>) {
        if self
            .running
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        let this = self.clone();
        std::thread::spawn(move || {
            loop {
                let next = this.pending.lock().unwrap().take();
                match next {
                    Some((id, desired)) => {
                        if let Err(error) = this.execute(id, desired) {
                            this.update(id, "failed", Some(error), false);
                        }
                    }
                    None => {
                        this.running.store(false, Ordering::Release);
                        if this.pending.lock().unwrap().is_some() {
                            this.kick();
                        }
                        break;
                    }
                }
            }
        });
    }
    fn current(&self, id: u64) -> bool {
        self.generation.load(Ordering::Acquire) == id
    }
    fn update(&self, id: u64, phase: &str, error: Option<String>, verified: bool) {
        let mut op = self.operation.lock().unwrap();
        if op.request_id == id {
            op.phase = phase.into();
            op.error_code = error.map(|e| code(&e));
            op.verified = verified;
        }
    }
    fn execute(&self, id: u64, desired: Desired) -> Result<(), String> {
        if !self.current(id) {
            return Ok(());
        }
        let initial = self.fresh()?;
        // Check conflicts before restoring DNS/routes or changing the selected node.
        if !matches!(desired, Desired::Disconnect) {
            self.driver.preflight()?;
        }
        let same = matches!(&desired,Desired::Connect(Some(target)) if initial.selected_id.as_ref()==Some(target)&&initial.state=="connected");
        let retry = matches!(&desired,Desired::Connect(Some(target))|Desired::Reconnect(Some(target)) if initial.selected_id.as_ref()==Some(target)&&initial.state=="blocked");
        if !same
            && !retry
            && (!matches!(initial.state.as_str(), "disconnected" | "error")
                || initial.guard_active
                || initial.recovery_pending)
        {
            self.update(id, "disconnecting", None, false);
            self.driver.stop()?;
        }
        if !self.current(id) {
            return Ok(());
        }
        if matches!(desired, Desired::Disconnect) {
            self.update(id, "idle", None, false);
            return Ok(());
        }
        if !same {
            let (Desired::Connect(Some(target)) | Desired::Reconnect(Some(target))) = desired
            else {
                return Err("E_NODE_NOT_FOUND".into());
            };
            if !retry {
                self.driver.select(&target)?;
            }
            if !self.current(id) {
                return Ok(());
            }
            self.update(id, "connecting", None, false);
            self.driver.start()?;
            let deadline = Instant::now() + Duration::from_secs(60);
            loop {
                if !self.current(id) {
                    return Ok(());
                }
                let s = self.fresh()?;
                if s.state == "connected" {
                    break;
                }
                if let Some(e) = s.error {
                    return Err(e);
                }
                if matches!(s.state.as_str(), "error" | "disconnected") {
                    return Err("E_CONNECT".into());
                }
                if Instant::now() >= deadline {
                    return Err("E_CONNECT_TIMEOUT".into());
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        if !self.current(id) {
            return Ok(());
        }
        self.update(id, "verifying", None, false);
        self.driver.verify(&|| !self.current(id))?;
        self.update(id, "ready", None, true);
        Ok(())
    }
}
pub(crate) fn code(error: &str) -> String {
    if error.starts_with("E_")
        && error.len() <= 40
        && error
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
    {
        return error.into();
    }
    let hash = error.bytes().fold(0x811c9dc5u32, |h, b| {
        (h ^ b as u32).wrapping_mul(0x01000193)
    });
    format!("E{hash:08X}")
}
struct EngineDriver(Arc<Mutex<Engine>>);
impl Driver for EngineDriver {
    fn preflight(&self) -> Result<(), String> {
        self.0
            .lock()
            .map_err(|_| "E_STATE_BUSY")?
            .check_system_vpn()
    }
    fn snapshot(&self) -> Result<Snapshot, String> {
        self.0
            .try_lock()
            .map(|mut e| e.snapshot())
            .map_err(|_| "E_STATE_BUSY".into())
    }
    fn stop(&self) -> Result<(), String> {
        self.0.lock().map_err(|_| "E_STATE_BUSY")?.stop()
    }
    fn select(&self, id: &str) -> Result<(), String> {
        self.0.lock().map_err(|_| "E_STATE_BUSY")?.select(id)
    }
    fn start(&self) -> Result<(), String> {
        Engine::start_shared(&self.0).map(|_| ())
    }
    fn verify(&self, cancelled: &dyn Fn() -> bool) -> Result<(), String> {
        tauri::async_runtime::block_on(async {
            let operation = crate::diagnostics::verify_connection(self.0.clone());
            tokio::pin!(operation);
            loop {
                tokio::select! {
                    value=&mut operation=>return value.map(|_|()),
                    _=tokio::time::sleep(Duration::from_millis(100))=>if cancelled(){return Err("E_CANCELLED".into());}
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fake {
        value: Mutex<Snapshot>,
        trace: Mutex<Vec<String>>,
        stop_entered: AtomicBool,
        hold_stop: AtomicBool,
        hold_connect: AtomicBool,
        fail_verify: AtomicBool,
        deny_start: AtomicBool,
    }
    impl Fake {
        fn new() -> Arc<Self> {
            let mut value = Snapshot::default();
            value.state = "connected".into();
            value.selected_id = Some("a".into());
            for id in ["a", "b", "c"] {
                value.profiles.push(ai_free_vpn_model::ProfileSummary {
                    id: id.into(),
                    name: id.into(),
                    city: String::new(),
                    country: String::new(),
                    protocol: "VLESS".into(),
                    transport: "XHTTP".into(),
                    group: String::new(),
                    full_config: false,
                });
            }
            Arc::new(Self {
                value: Mutex::new(value),
                trace: Mutex::new(vec![]),
                stop_entered: AtomicBool::new(false),
                hold_stop: AtomicBool::new(false),
                hold_connect: AtomicBool::new(false),
                fail_verify: AtomicBool::new(false),
                deny_start: AtomicBool::new(false),
            })
        }
    }
    impl Driver for Fake {
        fn preflight(&self) -> Result<(), String> {
            if self.deny_start.load(Ordering::Acquire) {
                Err("E_VPN_ACTIVE".into())
            } else {
                Ok(())
            }
        }
        fn snapshot(&self) -> Result<Snapshot, String> {
            self.value
                .try_lock()
                .map(|v| v.clone())
                .map_err(|_| "E_STATE_BUSY".into())
        }
        fn stop(&self) -> Result<(), String> {
            let mut value = self.value.lock().unwrap();
            self.stop_entered.store(true, Ordering::Release);
            while self.hold_stop.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(2));
            }
            value.state = "disconnected".into();
            self.trace.lock().unwrap().push("stop".into());
            Ok(())
        }
        fn select(&self, id: &str) -> Result<(), String> {
            self.value.lock().unwrap().selected_id = Some(id.into());
            self.trace.lock().unwrap().push(format!("select:{id}"));
            Ok(())
        }
        fn start(&self) -> Result<(), String> {
            let mut v = self.value.lock().unwrap();
            v.state = if self.hold_connect.load(Ordering::Acquire) {
                "connecting"
            } else {
                "connected"
            }
            .into();
            self.trace
                .lock()
                .unwrap()
                .push(format!("start:{}", v.selected_id.as_deref().unwrap()));
            Ok(())
        }
        fn verify(&self, _: &dyn Fn() -> bool) -> Result<(), String> {
            if self.fail_verify.load(Ordering::Acquire) {
                Err("E_TIMEOUT".into())
            } else {
                Ok(())
            }
        }
    }
    fn until(mut predicate: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(3);
        while !predicate() {
            assert!(Instant::now() < deadline, "controller timed out");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn external_vpn_conflict_precedes_cleanup_and_selection() {
        let driver = Fake::new();
        driver.value.lock().unwrap().recovery_pending = true;
        driver.deny_start.store(true, Ordering::Release);
        let controller = Controller::with_driver(driver.clone());
        controller
            .submit(Desired::Connect(Some("b".into())))
            .unwrap();
        until(|| controller.snapshot().operation.phase == "failed");
        assert_eq!(controller.snapshot().error.as_deref(), Some("E_VPN_ACTIVE"));
        assert_eq!(
            driver.value.lock().unwrap().selected_id.as_deref(),
            Some("a")
        );
        assert!(driver.trace.lock().unwrap().is_empty());
        assert!(!driver.stop_entered.load(Ordering::Acquire));
    }
    #[test]
    fn latest_node_wins_even_while_native_cleanup_holds_engine_lock() {
        let fake = Fake::new();
        fake.hold_stop.store(true, Ordering::Release);
        let c = Controller::with_driver(fake.clone());
        c.submit(Desired::Connect(Some("b".into()))).unwrap();
        until(|| fake.stop_entered.load(Ordering::Acquire));
        let t = Instant::now();
        c.submit(Desired::Connect(Some("a".into()))).unwrap();
        let last = c.submit(Desired::Connect(Some("c".into()))).unwrap();
        assert!(t.elapsed() < Duration::from_millis(100));
        assert_eq!(last.operation.target_id.as_deref(), Some("c"));
        fake.hold_stop.store(false, Ordering::Release);
        until(|| c.snapshot().operation.verified);
        assert_eq!(
            *fake.trace.lock().unwrap(),
            vec!["stop", "select:c", "start:c"]
        );
    }
    #[test]
    fn cancel_during_connection_preparation_cannot_late_connect() {
        let fake = Fake::new();
        fake.hold_connect.store(true, Ordering::Release);
        let c = Controller::with_driver(fake.clone());
        c.submit(Desired::Connect(Some("b".into()))).unwrap();
        until(|| fake.trace.lock().unwrap().iter().any(|v| v == "start:b"));
        c.stop_and_wait(Duration::from_secs(2)).unwrap();
        assert_eq!(c.snapshot().state, "disconnected");
        assert!(!c.snapshot().operation.verified);
    }
    #[test]
    fn invalid_target_never_disconnects_working_node() {
        let fake = Fake::new();
        let c = Controller::with_driver(fake.clone());
        assert!(c.submit(Desired::Connect(Some("missing".into()))).is_err());
        assert!(fake.trace.lock().unwrap().is_empty());
        assert_eq!(c.snapshot().state, "connected");
    }
    #[test]
    fn stale_background_reconnect_cannot_override_user_disconnect() {
        let fake = Fake::new();
        let c = Controller::with_driver(fake.clone());
        let observed = c.snapshot().operation.request_id;
        c.stop_and_wait(Duration::from_secs(2)).unwrap();
        let disconnected = c.snapshot().operation.request_id;
        assert_eq!(
            c.submit_if_current(observed, Desired::Reconnect(None))
                .unwrap_err(),
            "E_SUPERSEDED"
        );
        assert_eq!(c.snapshot().operation.request_id, disconnected);
        assert_eq!(c.snapshot().state, "disconnected");
        assert_eq!(*fake.trace.lock().unwrap(), vec!["stop"]);
        c.submit_if_current(disconnected, Desired::Connect(None))
            .unwrap();
        until(|| c.snapshot().operation.verified);
    }
    #[test]
    fn startup_requires_explicit_consent_and_never_overrides_disconnect() {
        let fake = Fake::new();
        {
            let mut state = fake.value.lock().unwrap();
            state.state = "disconnected".into();
            state.capabilities.supports_auto_connect = true;
        }
        let c = Controller::with_driver(fake.clone());
        c.startup().unwrap();
        assert_eq!(c.snapshot().operation.request_id, 0);
        fake.value.lock().unwrap().network.auto_connect = true;
        fake.value.lock().unwrap().recovery_pending = true;
        c.startup().unwrap();
        assert_eq!(c.snapshot().operation.request_id, 0);
        fake.value.lock().unwrap().recovery_pending = false;
        c.startup().unwrap();
        until(|| c.snapshot().operation.verified);
        c.stop_and_wait(Duration::from_secs(2)).unwrap();
        assert_eq!(c.startup().unwrap_err(), "E_SUPERSEDED");
        assert_eq!(c.snapshot().state, "disconnected");
    }

    #[test]
    fn restored_tunnel_requires_new_verification_without_restarting_it() {
        let fake = Fake::new();
        let c = Controller::with_driver(fake.clone());
        c.submit(Desired::Connect(None)).unwrap();
        until(|| c.snapshot().operation.verified);
        fake.value.lock().unwrap().state = "reconnecting".into();
        assert!(!c.snapshot().operation.verified);
        fake.value.lock().unwrap().state = "connected".into();
        let recovered = c.snapshot();
        assert!(!recovered.operation.verified);
        fake.fail_verify.store(true, Ordering::Release);
        c.verify_recovered(&recovered);
        until(|| c.snapshot().operation.phase == "failed");
        assert_eq!(c.snapshot().error.as_deref(), Some("E_TIMEOUT"));
        assert!(fake.trace.lock().unwrap().is_empty());
        c.stop_and_wait(Duration::from_secs(2)).unwrap();
        c.verify_recovered(&recovered);
        assert_eq!(c.snapshot().state, "disconnected");
    }

    #[test]
    fn a_later_core_exit_supersedes_the_failed_probe_in_the_status_banner() {
        let fake = Fake::new();
        fake.fail_verify.store(true, Ordering::Release);
        let c = Controller::with_driver(fake.clone());
        c.submit(Desired::Connect(None)).unwrap();
        until(|| c.snapshot().operation.phase == "failed");
        assert_eq!(c.snapshot().error.as_deref(), Some("E_TIMEOUT"));
        {
            let mut state = fake.value.lock().unwrap();
            state.state = "disconnected".into();
            state.error = Some("E_CORE_EXIT".into());
        }
        let current = c.snapshot();
        assert_eq!(current.error.as_deref(), Some("E_CORE_EXIT"));
        assert_eq!(current.operation.error_code.as_deref(), Some("E_TIMEOUT"));
        assert!(!current.operation.verified);
    }

    #[test]
    fn tunnel_readiness_is_not_reported_as_verified_internet() {
        let fake = Fake::new();
        fake.fail_verify.store(true, Ordering::Release);
        let c = Controller::with_driver(fake.clone());
        c.submit(Desired::Connect(Some("a".into()))).unwrap();
        until(|| c.snapshot().operation.phase == "failed");
        let s = c.snapshot();
        assert_eq!(s.state, "connected");
        assert!(!s.operation.verified);
        assert_eq!(s.error.as_deref(), Some("E_TIMEOUT"));
    }
}
