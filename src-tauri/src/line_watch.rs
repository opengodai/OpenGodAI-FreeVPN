//! Decides when a verified connection has to be checked again.
//!
//! A line can die without closing anything: the core keeps running and local connections still
//! open, but nothing comes back. Traffic totals raise the suspicion, a request through the
//! tunnel settles it. Totals are compared in memory only.
use ai_free_vpn_model::Snapshot;
use std::time::{Duration, Instant};

/// Data was sent and nothing at all came back for this long.
const SILENCE: Duration = Duration::from_secs(10);
/// Smallest pause between two checks.
const GAP: Duration = Duration::from_secs(30);
/// Traffic outside the tunnel can hide a dead line, so a line in use is also checked regularly.
const ROUTINE: Duration = Duration::from_secs(60);
/// Less than this since the last check counts as idle; an idle connection is left alone.
const IDLE: u64 = 16 * 1024;

#[derive(Default)]
pub(crate) struct Watch {
    request: u64,
    base: Option<Base>,
    waiting: Option<Instant>,
    hold: Option<Instant>,
    restart: Option<Instant>,
    failures: u32,
}
#[derive(Clone, Copy)]
struct Base {
    at: Instant,
    total: u64,
    up: u64,
    down: u64,
}

impl Watch {
    /// True when the line should be asked now.
    pub(crate) fn due(&mut self, s: &Snapshot, now: Instant) -> bool {
        if self.request != s.operation.request_id {
            *self = Self {
                request: s.operation.request_id,
                ..Self::default()
            };
        }
        if s.state != "connected"
            || !matches!(s.operation.phase.as_str(), "ready" | "failed")
            || !s.traffic.available
        {
            self.base = None;
            self.waiting = None;
            return false;
        }
        let (up, down) = (s.traffic.uploaded, s.traffic.downloaded);
        let total = up.saturating_add(down);
        let base = match &mut self.base {
            // A replaced core counts from zero again.
            Some(base) if up >= base.up && down >= base.down => base,
            _ => {
                self.waiting = None;
                self.base = Some(Base {
                    at: now,
                    total,
                    up,
                    down,
                });
                return false;
            }
        };
        if down > base.down {
            (base.up, base.down) = (up, down);
            self.waiting = None;
        } else if up > base.up && self.waiting.is_none() {
            self.waiting = Some(now);
        }
        if self.hold.is_some_and(|until| now < until) {
            return false;
        }
        let since = now.duration_since(base.at);
        // A connection already shown as failed is asked again, so that it can clear by itself.
        let failed = s.operation.phase == "failed" && since >= ROUTINE;
        let silent = self
            .waiting
            .is_some_and(|from| now.duration_since(from) >= SILENCE);
        let busy = since >= ROUTINE && total.saturating_sub(base.total) >= IDLE;
        failed || silent || busy
    }
    /// Whether a new core may be tried for a line that does not answer.
    pub(crate) fn may_restart(&self, now: Instant) -> bool {
        self.restart.is_none_or(|from| now >= from)
    }
    pub(crate) fn answered(&mut self, now: Instant) {
        self.failures = 0;
        self.restart = None;
        self.settle(now);
    }
    /// The first restart is immediate and the pause before the next one grows while nothing helps.
    /// Asking goes on in between, so that a line that came back is noticed within about a minute.
    pub(crate) fn unanswered(&mut self, now: Instant, restarted: bool) {
        if restarted {
            let pause = [30, 60, 120, 300][self.failures.min(3) as usize];
            self.failures = self.failures.saturating_add(1);
            self.restart = Some(now + Duration::from_secs(pause));
        }
        self.settle(now);
    }
    fn settle(&mut self, now: Instant) {
        self.base = None;
        self.waiting = None;
        self.hold = Some(now + GAP);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn snapshot(up: u64, down: u64) -> Snapshot {
        let mut s = Snapshot {
            state: "connected".into(),
            ..Default::default()
        };
        s.operation.request_id = 1;
        s.operation.phase = "ready".into();
        s.traffic.available = true;
        (s.traffic.uploaded, s.traffic.downloaded) = (up, down);
        s
    }
    /// First second, out of 600, in which a check is due.
    fn first(watch: &mut Watch, start: Instant, at: impl Fn(u64) -> Snapshot) -> Option<u64> {
        (0..600).find(|second| watch.due(&at(*second), start + Duration::from_secs(*second)))
    }

    #[test]
    fn sending_without_any_reply_is_checked_within_seconds() {
        let start = Instant::now();
        let due = first(&mut Watch::default(), start, |s| {
            snapshot(1000 + s * 500, 9000)
        });
        assert_eq!(due, Some(11));
    }
    #[test]
    fn traffic_outside_the_tunnel_cannot_hide_a_dead_line_for_long() {
        let start = Instant::now();
        let due = first(&mut Watch::default(), start, |s| {
            snapshot(s * 500, s * 5000)
        });
        assert_eq!(due, Some(60));
    }
    #[test]
    fn an_idle_connection_is_left_alone() {
        let start = Instant::now();
        assert_eq!(
            first(&mut Watch::default(), start, |_| snapshot(1000, 9000)),
            None
        );
        // A late first packet starts the wait; it does not inherit the idle time.
        let mut watch = Watch::default();
        let due = first(&mut watch, start, |s| {
            snapshot(if s < 300 { 1000 } else { 1200 }, 9000)
        });
        assert_eq!(due, Some(310));
    }
    #[test]
    fn restarts_slow_down_until_the_line_answers_or_the_person_acts() {
        let start = Instant::now();
        let mut watch = Watch::default();
        let mut clock = start;
        let mut pauses = vec![];
        for _ in 0..5 {
            assert!(watch.may_restart(clock));
            watch.unanswered(clock, true);
            assert!(!watch.may_restart(clock));
            pauses.push(watch.restart.unwrap().duration_since(clock).as_secs());
            clock += Duration::from_secs(400);
        }
        assert_eq!(pauses, [30, 60, 120, 300, 300]);
        watch.answered(clock);
        assert!(watch.failures == 0 && watch.may_restart(clock));
        watch.unanswered(clock, true);
        let mut next = snapshot(0, 0);
        next.operation.request_id = 2;
        watch.due(&next, clock);
        assert!(watch.hold.is_none() && watch.failures == 0 && watch.may_restart(clock));
    }
    /// The line of 25 December 2026: silent for 36 minutes, whatever was restarted.
    #[test]
    fn a_dead_line_keeps_being_asked_between_restarts() {
        let start = Instant::now();
        let mut watch = Watch::default();
        let (mut asked, mut restarted) = (vec![], vec![]);
        for second in 0..36 * 60 {
            let now = start + Duration::from_secs(second);
            let mut s = snapshot(1000 + second * 500, 9000);
            if !asked.is_empty() {
                s.operation.phase = "failed".into();
            }
            if watch.due(&s, now) {
                let restart = watch.may_restart(now);
                asked.push(second);
                restarted.extend(restart.then_some(second));
                watch.unanswered(now, restart);
            }
        }
        assert!(asked.windows(2).all(|pair| pair[1] - pair[0] <= 62));
        let pauses: Vec<u64> = restarted.windows(2).map(|p| p[1] - p[0]).collect();
        assert!(pauses.iter().zip([30, 60, 120, 300]).all(|(a, b)| *a >= b));
        assert!(pauses[3..].iter().all(|pause| (300..=362).contains(pause)));
    }
    #[test]
    fn only_a_settled_connection_is_checked_and_a_new_core_starts_over() {
        let start = Instant::now();
        for (state, phase) in [
            ("reconnecting", "ready"),
            ("connected", "verifying"),
            ("disconnected", "idle"),
        ] {
            let due = first(&mut Watch::default(), start, |s| {
                let mut value = snapshot(s * 9000, 0);
                value.state = state.into();
                value.operation.phase = phase.into();
                value
            });
            assert_eq!(due, None);
        }
        let due = first(&mut Watch::default(), start, |s| {
            if s < 5 {
                snapshot(90_000, 90_000)
            } else {
                snapshot(s * 10, 0)
            }
        });
        assert_eq!(due, Some(16));
    }
}
