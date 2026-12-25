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
    /// The state, the generation of the core and `Engine::choices`.
    fn snapshot(&self) -> Result<(Snapshot, u64, u64), String>;
    fn stop(&self) -> Result<(), String>;
    fn select(&self, id: &str) -> Result<(), String>;
    fn start(&self) -> Result<(), String>;
    fn verify(&self, cancelled: &dyn Fn() -> bool) -> Result<(), String>;
    /// Whether anything still answers through the running connection.
    fn answers(&self, cancelled: &dyn Fn() -> bool) -> Result<bool, String>;
    /// Asks the supervisor for a new core in place. False when there is no supervisor.
    fn renew(&self) -> Result<bool, String>;
}

/// Shown while the core runs but nothing comes back through the line.
pub(crate) const SILENT: &str = "当前线路没有响应，请重新连接或更换线路";

#[derive(Default)]
struct Observation {
    value: Snapshot,
    core: u64,
    choices: u64,
    // The helper can replace a core without changing the UI request ID.
    probe: Option<(u64, u64)>,
}

pub struct Controller {
    driver: Arc<dyn Driver>,
    /// The newest request, and whether it leaves the choice of the node to the engine.
    pending: Mutex<Option<(u64, Desired, bool)>>,
    running: AtomicBool,
    generation: AtomicU64,
    operation: Mutex<Operation>,
    cached: Mutex<Observation>,
}
impl Controller {
    pub fn new(engine: Arc<Mutex<Engine>>) -> Arc<Self> {
        Self::with_driver(Arc::new(EngineDriver(engine)))
    }
    fn with_driver(driver: Arc<dyn Driver>) -> Arc<Self> {
        let (value, core, choices) = driver.snapshot().unwrap_or_default();
        Arc::new(Self {
            driver,
            pending: Mutex::new(None),
            running: AtomicBool::new(false),
            generation: AtomicU64::new(0),
            operation: Mutex::new(Operation::default()),
            cached: Mutex::new(Observation {
                value,
                core,
                choices,
                probe: None,
            }),
        })
    }
    // Serialize sampling with publication so an old read cannot replace a
    // newer cache entry. EngineDriver only tries the engine lock here.
    fn refresh(&self, cached: &mut Observation) -> Result<(), String> {
        let choices;
        (cached.value, cached.core, choices) = self.driver.snapshot()?;
        if std::mem::replace(&mut cached.choices, choices) != choices {
            self.forget();
        }
        Ok(())
    }

    /// Drops the outcome of the last operation: other nodes or settings have been chosen since.
    fn forget(&self) {
        let mut op = self.operation.lock().unwrap();
        if !op.active() {
            (op.error_code, op.verified) = (None, false);
            (op.phase, op.target_id) = ("idle".into(), None);
        }
    }
    pub fn snapshot(&self) -> Snapshot {
        let mut cached = self.cached.lock().unwrap();
        let _ = self.refresh(&mut cached);
        let mut value = cached.value.clone();
        {
            let mut op = self.operation.lock().unwrap();
            let same_target = value.selected_id == op.target_id;
            let probed = cached.probe.filter(|(id, _)| *id == op.request_id);
            let replaced = probed.is_some_and(|(_, core)| core != cached.core);
            if matches!(op.phase.as_str(), "ready" | "failed")
                && probed.is_some()
                && same_target
                && (value.state == "reconnecting" || (value.state == "connected" && replaced))
            {
                op.verified = false;
                op.error_code = None;
                op.phase = "recovering".into();
            } else if op.phase == "ready"
                && (value.state != "connected" || !same_target || value.error.is_some())
            {
                op.verified = false;
                op.phase = "idle".into();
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
    fn fresh(&self) -> Result<(Snapshot, u64), String> {
        // An update beside a connection holds the engine while the core checks its nodes, on a slow
        // computer for longer than a moment. A disconnect must not fail for that.
        for _ in 0..2000 {
            let result = {
                let mut cached = self.cached.lock().unwrap();
                self.refresh(&mut cached)
                    .map(|_| (cached.value.clone(), cached.core))
            };
            match result {
                Ok(sample) => return Ok(sample),
                Err(e) if e == "E_STATE_BUSY" => std::thread::sleep(Duration::from_millis(5)),
                Err(e) => return Err(e),
            }
        }
        Err("E_STATE_BUSY".into())
    }
    // Only the untouched initial generation is eligible. A rapid disconnect
    // during startup is authoritative even if this task has not started yet.
    pub fn startup(self: &Arc<Self>) -> Result<(), String> {
        let (s, _) = self.fresh()?;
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

    #[cfg(target_os = "macos")]
    pub(crate) fn recheck_guarded(&self, id: u64) {
        let cached = self.cached.lock().unwrap();
        let mut op = self.operation.lock().unwrap();
        if op.request_id == id
            && matches!(op.phase.as_str(), "ready" | "failed")
            && cached.probe.is_some_and(|(request, _)| request == id)
            && cached.value.state == "connected"
            && op.target_id == cached.value.selected_id
        {
            op.phase = "recovering".into();
            op.error_code = None;
            op.verified = false;
        }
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
            let mut cached = self.cached.lock().unwrap();
            let mut op = self.operation.lock().unwrap();
            if op.request_id != id
                || op.phase != "recovering"
                || cached.value.state != "connected"
                || cached.value.selected_id != op.target_id
                || cached.value.error.is_some()
            {
                return;
            }
            cached.probe = Some((id, cached.core));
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

    /// Keeps asking a connection that is in use, for as long as the application runs.
    pub fn watch(self: &Arc<Self>) {
        let this = self.clone();
        std::thread::spawn(move || {
            let mut watch = crate::line_watch::Watch::default();
            loop {
                std::thread::sleep(Duration::from_secs(2));
                let s = this.snapshot();
                if !watch.due(&s, Instant::now()) {
                    continue;
                }
                let restart = watch.may_restart(Instant::now());
                match this.check_line(&s, restart) {
                    Some(true) => watch.answered(Instant::now()),
                    Some(false) => watch.unanswered(Instant::now(), restart),
                    None => (),
                }
            }
        });
    }
    /// None when the connection changed meanwhile and the answer says nothing about it.
    fn check_line(self: &Arc<Self>, s: &Snapshot, restart: bool) -> Option<bool> {
        let id = s.operation.request_id;
        let core = self.fresh().ok()?.1;
        let cancelled = || !self.current(id);
        // One lost request proves nothing; two rounds in a row do.
        let mut answered = false;
        for _ in 0..2 {
            answered = self.driver.answers(&cancelled).ok()?;
            if answered {
                break;
            }
        }
        {
            let mut cached = self.cached.lock().unwrap();
            self.refresh(&mut cached).ok()?;
            let mut op = self.operation.lock().unwrap();
            if op.request_id != id
                || !matches!(op.phase.as_str(), "ready" | "failed")
                || cached.core != core
                || cached.value.state != "connected"
                || cached.value.selected_id != op.target_id
            {
                return None;
            }
            if answered {
                // A connection shown as failed is verified again by the status loop.
                if op.phase == "failed" {
                    op.phase = "recovering".into();
                    op.error_code = None;
                }
                return Some(true);
            }
            op.phase = "failed".into();
            op.error_code = Some(SILENT.into());
            op.verified = false;
        }
        // Without the network guard a new core leaves the system on its own route for a moment.
        // Do it only for people who asked for reconnection or left the choice of line to us.
        let automatic = s
            .profiles
            .iter()
            .any(|p| p.automatic && Some(&p.id) == s.selected_id.as_ref());
        if restart
            && (automatic || s.network.auto_reconnect)
            && self.current(id)
            && matches!(self.driver.renew(), Ok(false))
            && s.mode == "socks"
        {
            // The local proxy is started by this application and needs no authorization.
            let _ = self.submit_if_current(id, Desired::Reconnect(None));
        }
        Some(false)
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
        let follows = matches!(&desired, Desired::Connect(None) | Desired::Reconnect(None));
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
                follows,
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
                    Some((id, desired, follows)) => {
                        if let Err(error) = this.execute(id, desired, follows) {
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
            op.error_code = error.map(|e| readable(&e));
            op.verified = verified;
        }
    }
    /// Names the node an operation really leads to.
    fn aim(&self, id: u64, target: Option<String>) {
        let mut op = self.operation.lock().unwrap();
        if op.request_id == id {
            op.target_id = target;
        }
    }
    fn execute(&self, id: u64, mut desired: Desired, follows: bool) -> Result<(), String> {
        if !self.current(id) {
            return Ok(());
        }
        let (initial, mut core) = self.fresh()?;
        // An update can have given the selected node another identity since the request.
        if follows
            && let Desired::Connect(target) | Desired::Reconnect(target) = &mut desired
            && *target != initial.selected_id
        {
            *target = initial.selected_id.clone();
            self.aim(id, target.clone());
        }
        // Check conflicts before restoring DNS/routes or changing the selected node.
        if !matches!(desired, Desired::Disconnect) {
            self.driver.preflight()?;
        }
        if !self.current(id) {
            return Ok(());
        }
        let same = matches!(&desired,Desired::Connect(Some(target)) if initial.selected_id.as_ref()==Some(target)&&initial.state=="connected");
        // For an interrupted guarded session, the supervisor restores its own
        // recovery record before enabling the tunnel. A stop would release the guard.
        let guarded_restart = initial.mode == "tun"
            && initial.network.kill_switch
            && initial.recovery_pending
            && matches!(initial.state.as_str(), "disconnected" | "error");
        let retry = matches!(&desired,Desired::Connect(Some(target))|Desired::Reconnect(Some(target))
            if initial.selected_id.as_ref()==Some(target) && (initial.state=="blocked" || guarded_restart));
        if !matches!(desired, Desired::Disconnect) && !retry && initial.held() {
            return Err("E_GUARD_ACTIVE".into());
        }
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
            let (Desired::Connect(target) | Desired::Reconnect(target)) = desired else {
                return Err("E_NODE_NOT_FOUND".into());
            };
            // An update that waited for the end of the connection comes right after it, and can
            // give the selected line another identity.
            let target = if follows {
                self.fresh()?.0.selected_id
            } else {
                target
            };
            let target = target.ok_or("E_NODE_NOT_FOUND")?;
            if !retry {
                self.driver.select(&target)?;
            }
            if !self.current(id) {
                return Ok(());
            }
            self.update(id, "connecting", None, false);
            let started = self.driver.start();
            // From the start on the line in use stays the same. Looking now, while the operation
            // is active, also keeps the choice above from taking away how it ends.
            if let Ok((now, _)) = self.fresh() {
                self.aim(id, now.selected_id);
            }
            started?;
            let deadline = Instant::now() + Duration::from_secs(60);
            loop {
                if !self.current(id) {
                    return Ok(());
                }
                let (s, generation) = self.fresh()?;
                if s.state == "connected" {
                    core = generation;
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
        self.cached.lock().unwrap().probe = Some((id, core));
        self.update(id, "verifying", None, false);
        self.driver.verify(&|| !self.current(id))?;
        self.update(id, "ready", None, true);
        Ok(())
    }
}
/// Keeps a message this application wrote, so the interface can show it in the
/// user's language. Any other text stays an opaque code.
fn readable(error: &str) -> String {
    if crate::preferences::known(error) {
        error.into()
    } else {
        code(error)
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
    fn snapshot(&self) -> Result<(Snapshot, u64, u64), String> {
        self.0
            .try_lock()
            .map(|mut e| {
                let (value, core) = e.snapshot_with_generation();
                (value, core, e.choices)
            })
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
        let verification = crate::diagnostics::verify_connection(self.0.clone());
        match until_cancelled(verification, cancelled) {
            // The service turned this exit away, but its answer came back through the line.
            Err(code) if code.starts_with("E_HTTP_") => Ok(()),
            verified => verified.map(|_| ()),
        }
    }
    fn answers(&self, cancelled: &dyn Fn() -> bool) -> Result<bool, String> {
        until_cancelled(crate::diagnostics::line_answers(self.0.clone()), cancelled)
    }
    fn renew(&self) -> Result<bool, String> {
        self.0.lock().map_err(|_| "E_STATE_BUSY")?.renew_core()
    }
}
fn until_cancelled<T>(
    operation: impl std::future::Future<Output = Result<T, String>>,
    cancelled: &dyn Fn() -> bool,
) -> Result<T, String> {
    tauri::async_runtime::block_on(async {
        tokio::pin!(operation);
        loop {
            tokio::select! {
                value=&mut operation=>return value,
                _=tokio::time::sleep(Duration::from_millis(100))=>if cancelled(){return Err("E_CANCELLED".into());}
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fake {
        value: Mutex<Snapshot>,
        core: AtomicU64,
        choices: AtomicU64,
        trace: Mutex<Vec<String>>,
        stop_entered: AtomicBool,
        hold_stop: AtomicBool,
        hold_connect: AtomicBool,
        fail_verify: AtomicBool,
        deny_start: AtomicBool,
        silent: AtomicBool,
        supervised: AtomicBool,
        // An update that gives the selected line another identity, right after that call.
        moves: Mutex<Option<(&'static str, &'static str)>>,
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
                    automatic: false,
                });
            }
            Arc::new(Self {
                value: Mutex::new(value),
                core: AtomicU64::new(1),
                choices: AtomicU64::new(0),
                trace: Mutex::new(vec![]),
                stop_entered: AtomicBool::new(false),
                hold_stop: AtomicBool::new(false),
                hold_connect: AtomicBool::new(false),
                fail_verify: AtomicBool::new(false),
                deny_start: AtomicBool::new(false),
                silent: AtomicBool::new(false),
                supervised: AtomicBool::new(true),
                moves: Mutex::new(None),
            })
        }
        fn update_after(&self, call: &str, value: &mut Snapshot) {
            let mut moves = self.moves.lock().unwrap();
            if let Some((_, to)) = moves.take_if(|(after, _)| *after == call) {
                value.selected_id = Some(to.into());
                self.choices.fetch_add(1, Ordering::AcqRel);
            }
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
        fn snapshot(&self) -> Result<(Snapshot, u64, u64), String> {
            let choices = self.choices.load(Ordering::Acquire);
            self.value
                .try_lock()
                .map(|v| (v.clone(), self.core.load(Ordering::Acquire), choices))
                .map_err(|_| "E_STATE_BUSY".into())
        }
        fn stop(&self) -> Result<(), String> {
            let mut value = self.value.lock().unwrap();
            self.stop_entered.store(true, Ordering::Release);
            while self.hold_stop.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(2));
            }
            value.state = "disconnected".into();
            value.guard_active = false;
            value.recovery_pending = false;
            self.trace.lock().unwrap().push("stop".into());
            self.update_after("stop", &mut value);
            Ok(())
        }
        fn select(&self, id: &str) -> Result<(), String> {
            let mut value = self.value.lock().unwrap();
            value.selected_id = Some(id.into());
            self.update_after("select", &mut value);
            self.choices.fetch_add(1, Ordering::AcqRel);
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
        fn answers(&self, _: &dyn Fn() -> bool) -> Result<bool, String> {
            Ok(!self.silent.load(Ordering::Acquire))
        }
        fn renew(&self) -> Result<bool, String> {
            let supervised = self.supervised.load(Ordering::Acquire);
            if supervised {
                self.trace.lock().unwrap().push("renew".into());
            }
            Ok(supervised)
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
    fn a_replacement_core_cannot_reuse_green_status_between_polls() {
        let fake = Fake::new();
        let c = Controller::with_driver(fake.clone());
        c.submit(Desired::Connect(None)).unwrap();
        until(|| c.snapshot().operation.verified);
        fake.core.store(2, Ordering::Release);
        let s = c.snapshot();
        assert_eq!(s.state, "connected");
        assert_eq!(s.operation.phase, "recovering");
        assert!(!s.operation.verified);
        c.verify_recovered(&s);
        until(|| c.snapshot().operation.verified);
        assert!(fake.trace.lock().unwrap().is_empty());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn guarded_network_recheck_keeps_the_supervisor_and_respects_stop() {
        let fake = Fake::new();
        fake.value.lock().unwrap().guard_active = true;
        let c = Controller::with_driver(fake.clone());
        let id = c
            .submit(Desired::Connect(None))
            .unwrap()
            .operation
            .request_id;
        until(|| c.snapshot().operation.verified);
        c.recheck_guarded(id);
        let s = c.snapshot();
        assert!(!s.operation.verified);
        c.verify_recovered(&s);
        until(|| c.snapshot().operation.verified);
        assert!(fake.trace.lock().unwrap().is_empty());
        c.stop_and_wait(Duration::from_secs(2)).unwrap();
        c.recheck_guarded(id);
        c.verify_recovered(&s);
        assert_eq!(c.snapshot().state, "disconnected");
        assert_eq!(*fake.trace.lock().unwrap(), vec!["stop"]);
    }

    #[test]
    fn a_failed_probe_is_not_inherited_by_the_recovered_tunnel() {
        let fake = Fake::new();
        fake.fail_verify.store(true, Ordering::Release);
        let c = Controller::with_driver(fake.clone());
        c.submit(Desired::Connect(None)).unwrap();
        until(|| c.snapshot().operation.phase == "failed");
        fake.value.lock().unwrap().state = "reconnecting".into();
        let retry = c.snapshot();
        assert_eq!(retry.operation.phase, "recovering");
        assert!(retry.error.is_none());
        fake.fail_verify.store(false, Ordering::Release);
        fake.value.lock().unwrap().state = "connected".into();
        c.verify_recovered(&c.snapshot());
        until(|| c.snapshot().operation.verified);
        assert!(fake.trace.lock().unwrap().is_empty());
    }

    #[test]
    fn a_silent_line_is_reported_and_renewed_only_with_consent() {
        for (automatic, reconnect, expected) in [
            (false, false, vec![]),
            (false, true, vec!["renew"]),
            (true, false, vec!["renew"]),
        ] {
            let fake = Fake::new();
            {
                let mut s = fake.value.lock().unwrap();
                s.profiles[0].automatic = automatic;
                s.network.auto_reconnect = reconnect;
            }
            let c = Controller::with_driver(fake.clone());
            c.submit(Desired::Connect(None)).unwrap();
            until(|| c.snapshot().operation.verified);
            assert_eq!(c.check_line(&c.snapshot(), true), Some(true));
            assert!(c.snapshot().operation.verified);
            fake.silent.store(true, Ordering::Release);
            // Between two restarts the line is only asked.
            assert_eq!(c.check_line(&c.snapshot(), false), Some(false));
            assert!(fake.trace.lock().unwrap().is_empty());
            assert_eq!(c.check_line(&c.snapshot(), true), Some(false));
            let s = c.snapshot();
            assert!(!s.operation.verified);
            assert_eq!(s.error.as_deref(), Some(SILENT));
            assert_eq!(*fake.trace.lock().unwrap(), expected);
            // The replaced core is verified again and clears the message.
            fake.silent.store(false, Ordering::Release);
            if reconnect || automatic {
                fake.core.store(2, Ordering::Release);
            } else {
                assert_eq!(c.check_line(&c.snapshot(), false), Some(true));
            }
            c.verify_recovered(&c.snapshot());
            until(|| c.snapshot().operation.verified);
            assert!(c.snapshot().error.is_none());
        }
    }

    #[test]
    fn a_silent_local_proxy_restarts_and_a_disconnect_always_wins() {
        let fake = Fake::new();
        {
            let mut s = fake.value.lock().unwrap();
            s.profiles[0].automatic = true;
            s.mode = "socks".into();
        }
        fake.supervised.store(false, Ordering::Release);
        let c = Controller::with_driver(fake.clone());
        c.submit(Desired::Connect(None)).unwrap();
        until(|| c.snapshot().operation.verified);
        let before = c.snapshot();
        fake.silent.store(true, Ordering::Release);
        assert_eq!(c.check_line(&before, true), Some(false));
        until(|| fake.trace.lock().unwrap().len() == 3);
        assert_eq!(
            *fake.trace.lock().unwrap(),
            vec!["stop", "select:a", "start:a"]
        );
        c.stop_and_wait(Duration::from_secs(2)).unwrap();
        assert_eq!(c.check_line(&before, true), None);
        assert_eq!(c.snapshot().state, "disconnected");
    }

    #[test]
    fn a_request_without_a_node_takes_the_one_that_is_selected_when_it_runs() {
        let fake = Fake::new();
        let c = Controller::with_driver(fake.clone());
        {
            // An update holds the engine, so the request sees the former state.
            let mut value = fake.value.lock().unwrap();
            c.submit(Desired::Connect(None)).unwrap();
            value.state = "disconnected".into();
            value.selected_id = Some("b".into());
        }
        until(|| c.snapshot().operation.verified);
        assert_eq!(*fake.trace.lock().unwrap(), vec!["select:b", "start:b"]);
        assert_eq!(c.snapshot().operation.target_id.as_deref(), Some("b"));
    }

    #[test]
    fn an_update_between_the_steps_of_a_reconnection_neither_stops_nor_hides_it() {
        for (after, wanted) in [
            ("stop", ["stop", "select:b", "start:b"]),
            ("select", ["stop", "select:a", "start:b"]),
        ] {
            let fake = Fake::new();
            *fake.moves.lock().unwrap() = Some((after, "b"));
            let c = Controller::with_driver(fake.clone());
            c.submit(Desired::Reconnect(None)).unwrap();
            until(|| c.snapshot().operation.verified);
            assert_eq!(*fake.trace.lock().unwrap(), wanted);
            // Only an operation that names its node is checked for a silent line.
            let shown = c.snapshot();
            assert_eq!(shown.operation.target_id.as_deref(), Some("b"), "{after}");
            assert_eq!(shown.selected_id, shown.operation.target_id);
        }
    }

    #[test]
    fn a_failed_operation_is_forgotten_with_the_nodes_it_was_about() {
        let fake = Fake::new();
        fake.fail_verify.store(true, Ordering::Release);
        let c = Controller::with_driver(fake.clone());
        // The operation chooses the node itself. That does not take its own outcome away.
        c.submit(Desired::Connect(Some("b".into()))).unwrap();
        until(|| c.snapshot().operation.phase == "failed");
        assert_eq!(c.snapshot().error.as_deref(), Some("E_TIMEOUT"));
        assert_eq!(c.snapshot().error.as_deref(), Some("E_TIMEOUT"));
        // A later change of nodes or settings does.
        fake.choices.fetch_add(1, Ordering::AcqRel);
        assert_eq!(c.snapshot().error, None);
        assert_eq!(c.snapshot().operation.phase, "idle");
    }

    #[test]
    fn protected_crash_cannot_implicitly_release_the_guard_on_switch() {
        let fake = Fake::new();
        {
            let mut s = fake.value.lock().unwrap();
            s.state = "blocked".into();
            s.guard_active = true;
            s.network.kill_switch = true;
        }
        let c = Controller::with_driver(fake.clone());
        c.submit(Desired::Connect(Some("b".into()))).unwrap();
        until(|| c.snapshot().operation.phase == "failed");
        assert_eq!(c.snapshot().error.as_deref(), Some("E_GUARD_ACTIVE"));
        assert!(fake.trace.lock().unwrap().is_empty());
        c.submit(Desired::Connect(None)).unwrap();
        until(|| c.snapshot().operation.verified);
        assert_eq!(*fake.trace.lock().unwrap(), vec!["start:a"]);
    }

    #[test]
    fn guarded_recovery_does_not_request_a_release_before_retrying() {
        let fake = Fake::new();
        {
            let mut s = fake.value.lock().unwrap();
            s.state = "disconnected".into();
            s.recovery_pending = true;
            s.network.kill_switch = true;
            s.mode = "tun".into();
        }
        let c = Controller::with_driver(fake.clone());
        c.submit(Desired::Connect(None)).unwrap();
        until(|| c.snapshot().operation.verified);
        assert_eq!(*fake.trace.lock().unwrap(), vec!["start:a"]);
        c.stop_and_wait(Duration::from_secs(2)).unwrap();
        assert!(fake.stop_entered.load(Ordering::Acquire));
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
    #[test]
    fn readable_keeps_only_application_messages() {
        let owned = "代理服务器域名解析失败，尚未接管系统网络";
        assert_eq!(readable(owned), owned);
        assert_eq!(readable("E_TIMEOUT"), "E_TIMEOUT");
        let foreign = readable("provider said no");
        assert_eq!(foreign, code("provider said no"));
        assert!(!foreign.contains("provider"));
    }
}
