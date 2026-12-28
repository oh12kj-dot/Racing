//! Discrete authority transport only; no yielding or control policy.
use crate::yielding::YieldStatus;
use std::collections::VecDeque;

/// A refresh valid for one simulation tick in a shared authority/Driver clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlueFlagSignal {
    /// Stable passer identity, translated by the orchestration layer.
    pub passer: u32,
    /// Nonzero monotonically increasing authority episode.
    pub episode: u64,
    /// Original authority issuance tick, fixed for the episode.
    pub issue_tick: u64,
    /// Exact decision tick covered by this refresh.
    pub valid_tick: u64,
}

/// Latest transport result; none of these statuses asserts compliance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlueFlagReason {
    /// No current or cancelled signal.
    None,
    /// A fresh identity is waiting for its full perception delay.
    PendingPerception,
    /// Perceived authority signal; maneuver behavior is not implemented.
    AwaitingBehavior,
    /// A stored refresh missed its validity tick.
    Expired,
    /// Disappearance, clock gap or a cancelled episode invalidated perception.
    Invalidated,
    /// Malformed fields, identity changes or non-increasing clock.
    InvalidSignal,
}

/// Read-only latest signal state, independent of the existing AI pipeline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlueFlagStatus {
    /// Accepted current refresh.
    pub current: Option<BlueFlagSignal>,
    /// Delayed sample with the same identity as the current refresh.
    pub perceived: Option<BlueFlagSignal>,
    /// Latest-step reason.
    pub reason: BlueFlagReason,
    /// Yielding state machine (B2-3): state, reason, latched side/passer/episode and
    /// counters. Read-only; the transport itself leaves it at its default and
    /// [`crate::Driver::blue_flag_status`] fills it in.
    pub yielding: YieldStatus,
}

impl Default for BlueFlagStatus {
    fn default() -> Self {
        Self {
            current: None,
            perceived: None,
            reason: BlueFlagReason::None,
            yielding: YieldStatus::default(),
        }
    }
}

#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub(crate) struct BlueFlagTransport {
    delay: usize,
    queue: VecDeque<BlueFlagSignal>,
    current: Option<BlueFlagSignal>,
    highest: u64,
    last_tick: Option<u64>,
    status: BlueFlagStatus,
}

impl BlueFlagTransport {
    pub(crate) fn new(delay: usize) -> Self {
        Self {
            delay,
            queue: VecDeque::new(),
            current: None,
            highest: 0,
            last_tick: None,
            status: BlueFlagStatus::default(),
        }
    }
    fn identity(a: BlueFlagSignal, b: BlueFlagSignal) -> bool {
        (a.passer, a.episode, a.issue_tick) == (b.passer, b.episode, b.issue_tick)
    }
    fn clear(&mut self, reason: BlueFlagReason) {
        self.queue.clear();
        self.current = None;
        self.status = BlueFlagStatus {
            reason,
            ..BlueFlagStatus::default()
        };
    }
    pub(crate) fn status(&self) -> BlueFlagStatus {
        self.status
    }
    pub(crate) fn update(&mut self, tick: u64, signal: Option<BlueFlagSignal>) {
        if self.last_tick.is_some_and(|last| tick <= last) {
            self.clear(BlueFlagReason::InvalidSignal);
            return;
        }
        let skipped = self
            .last_tick
            .is_some_and(|last| last.checked_add(1) != Some(tick));
        self.last_tick = Some(tick);
        let had_current = self.current.is_some();
        if skipped {
            self.clear(BlueFlagReason::Invalidated);
        }
        let Some(signal) = signal else {
            self.clear(if had_current {
                BlueFlagReason::Invalidated
            } else {
                BlueFlagReason::None
            });
            return;
        };
        if signal.episode == 0 || signal.issue_tick > signal.valid_tick || signal.valid_tick > tick
        {
            self.clear(BlueFlagReason::InvalidSignal);
            return;
        }
        if signal.valid_tick < tick {
            self.clear(BlueFlagReason::Expired);
            return;
        }
        let same = self.current.is_some_and(|old| Self::identity(old, signal));
        if !same {
            if signal.episode <= self.highest {
                self.clear(if signal.episode < self.highest || self.current.is_some() {
                    BlueFlagReason::InvalidSignal
                } else {
                    BlueFlagReason::Invalidated
                });
                return;
            }
            self.queue.clear();
            self.highest = signal.episode;
        }
        self.current = Some(signal);
        self.queue.push_back(signal);
        while self.queue.len() > self.delay + 1 {
            self.queue.pop_front();
        }
        let perceived = if self.queue.len() > self.delay {
            self.queue.front().copied()
        } else {
            None
        };
        self.status = BlueFlagStatus {
            current: Some(signal),
            perceived,
            reason: if perceived.is_some() {
                BlueFlagReason::AwaitingBehavior
            } else {
                BlueFlagReason::PendingPerception
            },
            yielding: YieldStatus::default(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn signal(episode: u64, issue_tick: u64, valid_tick: u64) -> BlueFlagSignal {
        BlueFlagSignal {
            passer: 1,
            episode,
            issue_tick,
            valid_tick,
        }
    }
    #[test]
    fn zero_and_full_startup_delay_refresh() {
        for delay in [0, 12] {
            let mut t = BlueFlagTransport::new(delay);
            for tick in 0..=15 {
                t.update(tick, Some(signal(1, 0, tick)));
                assert_eq!(t.status().perceived.is_some(), tick >= delay as u64);
                assert!(t.queue.len() <= delay + 1);
            }
        }
    }
    #[test]
    fn disappearance_expiry_and_resurrection() {
        let mut t = BlueFlagTransport::new(12);
        t.update(0, Some(signal(1, 0, 0)));
        t.update(1, None);
        assert_eq!(t.status().reason, BlueFlagReason::Invalidated);
        t.update(2, Some(signal(1, 0, 2)));
        assert_eq!(t.status().reason, BlueFlagReason::Invalidated);
        t.update(3, Some(signal(2, 3, 3)));
        t.update(4, Some(signal(2, 3, 3)));
        assert_eq!(t.status().reason, BlueFlagReason::Expired);
        assert_eq!(t.status().perceived, None);
    }
    #[test]
    fn replacement_and_identity_errors() {
        let mut t = BlueFlagTransport::new(2);
        t.update(0, Some(signal(1, 0, 0)));
        t.update(1, Some(signal(2, 1, 1)));
        t.update(2, Some(signal(2, 1, 2)));
        assert_eq!(t.status().perceived, None);
        t.update(3, Some(signal(2, 1, 3)));
        assert_eq!(t.status().perceived.unwrap().episode, 2);
        t.update(4, Some(signal(2, 2, 4)));
        assert_eq!(t.status().reason, BlueFlagReason::InvalidSignal);
        t.update(5, Some(signal(1, 0, 5)));
        assert_eq!(t.status().reason, BlueFlagReason::InvalidSignal);
    }
    #[test]
    fn clock_gaps_and_malformed_fields_fail_closed() {
        let mut t = BlueFlagTransport::new(2);
        t.update(0, Some(signal(1, 0, 0)));
        t.update(2, Some(signal(1, 0, 2)));
        assert_eq!(t.status().reason, BlueFlagReason::Invalidated);
        t.update(4, Some(signal(2, 4, 4)));
        assert_eq!(t.status().reason, BlueFlagReason::PendingPerception);
        t.update(4, Some(signal(2, 4, 4)));
        assert_eq!(t.status().reason, BlueFlagReason::InvalidSignal);
        for s in [signal(0, 0, 1), signal(3, 2, 1), signal(3, 1, 2)] {
            let mut fresh = BlueFlagTransport::new(2);
            fresh.update(0, Some(signal(1, 0, 0)));
            fresh.update(1, Some(s));
            assert_eq!(fresh.status().reason, BlueFlagReason::InvalidSignal);
        }
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
