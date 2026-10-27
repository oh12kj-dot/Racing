//! Phase 5 engagement, reduced by ADR-0011 §5 to the attacker's **Assess** and
//! **Pressure** phases (`docs/phase-5-engagement.md`, ADR-0009).
//!
//! # Per-driver belief (ADR-0009)
//!
//! A driver's belief is built only from what that driver perceives: its
//! [`crate::TrafficView`] (the delayed, noisy all-car view), its own perceived state and
//! the planner's gap-regulation record. It is never shared. The world-level log is
//! derived from the read-only beliefs and is never fed back.
//!
//! # Definitions (all deterministic, none chosen from outcomes)
//!
//! * **Lead.** The in-path car the driver is following: the interaction lead while the
//!   driver is in [`DriverMode::Following`] (the gap regulation `v_G` is active). "Following
//!   the same lead for at least 1.0 s" ([`FOLLOW_MIN_TICKS`] ticks) creates the Assess belief.
//! * **Held up.** On one tick the gap regulation *binds* when `v_G < v_free`
//!   ([`crate::Planner::gap_speeds`] of the previous tick): the free target (profile, pace,
//!   corner margin, lateral cap, blue-flag cap) is what the driver could do without the lead.
//!   The evidence is the fraction of binding ticks in the last [`CLOSING_WINDOW_TICKS`]
//!   (5 s) of the same lead ([`HeldUpWindow::bound_fraction`]; the window restarts with a new
//!   lead and counts only once it holds 5 s).
//! * **Pressure.** Entered from Assess when the held-up fraction is at least
//!   [`PRESSURE_ENTER_FRACTION`] (50%) after the Assess dwell ([`ASSESS_MIN_DWELL_TICKS`]).
//!   Left (back to Assess) when the fraction stays below [`PRESSURE_EXIT_FRACTION`] (20%) for
//!   [`PRESSURE_CALM_TICKS`] (10 s) or on suppression (Avoidance or a blue-flag maneuver); the
//!   belief is dropped when the opponent is more than [`OPPONENT_RANGE_M`] away, no longer
//!   ahead, gone, or lapped.
//! * **Effect.** Pressure changes only the gap regulation of the interaction law
//!   ([`crate::interaction`]): the time gap `h` (`pressure_time_gap`) and the extra desired
//!   gap `c_corner t_corner`. `c_corner` is the mean realised closing speed over the last
//!   [`CORNER_WINDOW_TICKS`] (20 s) of Pressure corner ticks on which the regulation was not
//!   binding; `t_corner` is the largest time from a corner's braking point to its exit among
//!   the corner the car is in and every corner starting within `2 s` of travel. The extra gap
//!   rises at once and falls at most [`EXTRA_GAP_RELEASE_MPS`].
//! * **Opponent ownership.** Once a belief exists its opponent is latched; in Pressure it is
//!   tracked by id in the view whatever the Decision mode. Assess keeps its opponent through a
//!   Following loss for [`ASSESS_PERSIST_TICKS`] (10 s); a different Following lead drops an
//!   Assess belief.
//!
//! Nothing here draws a random number, writes a vehicle state or moves the car laterally:
//! the only output is the Pressure request that the Driver turns into a
//! [`crate::interaction::GapLaw`]. Overtaking is redesigned later as lateral moves on this
//! base: a pull-out leaves the path, so the lead stops limiting the ego.

use crate::decision::DriverMode;
use crate::perception::PerceivedSelf;
use crate::traffic_view::TrafficView;
use crate::SIM_DT;
use sim_line::SpeedProfile;
use sim_track::Track;
use std::collections::VecDeque;

// ---------------------------------------------------------------- belief types

/// Which side of the engagement the driver is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngagementRole {
    /// The driver wants to pass the opponent.
    Attacker,
}

/// Engagement phases (ARCHITECTURE section 7). Only `Assess` and `Pressure` are produced
/// (ADR-0011 §5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngagementPhase {
    /// Following the same lead; waiting for held-up evidence.
    Assess,
    /// Held up by the lead: closing up everywhere on the lap.
    Pressure,
}

/// One driver's belief about its engagement. Built only from that driver's delayed
/// perception (ADR-0009).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngagementBelief {
    /// The driver's role.
    pub role: EngagementRole,
    /// The opponent's car id (`NeighbourTruth::id`).
    pub opponent: u32,
    /// Current phase.
    pub phase: EngagementPhase,
    /// Decision tick on which the current phase was entered.
    pub phase_entered_at: u64,
}

/// Telemetry counters of the engagement machine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EngagementCounters {
    /// Ticks spent in Assess.
    pub assess_ticks: u32,
    /// Ticks spent in Pressure.
    pub pressure_ticks: u32,
    /// Times a belief was created (Assess entered from nothing).
    pub assess_entries: u32,
    /// Times Pressure was entered from Assess on held-up evidence.
    pub pressure_entries: u32,
    /// Times Pressure was left because the held-up evidence stayed below the exit fraction
    /// for the calm time (back to Assess).
    pub pressure_exits_released: u32,
    /// Times a belief was dropped because the opponent was lost (gap above 120 m, no
    /// longer ahead, gone, lapped), the Following lead changed, or the Assess persistence ran
    /// out.
    pub beliefs_dropped: u32,
    /// Ticks on which a higher-priority lateral owner suppressed the machine.
    pub suppressed_ticks: u32,
    /// Ticks on which the view was incomplete.
    pub view_incomplete: u32,
}

/// Read-only telemetry of the engagement machine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngagementStatus {
    /// The current belief, if any.
    pub belief: Option<EngagementBelief>,
    /// Counters.
    pub counters: EngagementCounters,
    /// Fraction of the last 5 s on which the gap regulation bound (`None` until the window
    /// holds 5 s of the same lead).
    pub held_up_fraction: Option<f64>,
    /// Consecutive ticks on which the fraction was below the exit fraction (Pressure).
    pub calm_ticks: u64,
    /// `c_corner`: the mean realised closing speed in Pressure corners while the regulation
    /// was not binding, last 20 s [m/s] (0 without a sample).
    pub c_corner: f64,
    /// The extra desired gap `c_corner t_corner` requested this tick [m].
    pub g_exit_extra: f64,
}

// ----------------------------------------------------------------- constants

/// Ticks of continuous Following with the same lead before Assess (1.0 s).
pub const FOLLOW_MIN_TICKS: u64 = 60;
/// Minimum Assess dwell before Pressure may be entered (0.5 s).
pub const ASSESS_MIN_DWELL_TICKS: u64 = 30;
/// Held-up fraction of the last 5 s at or above which Assess enters Pressure.
pub const PRESSURE_ENTER_FRACTION: f64 = 0.5;
/// Held-up fraction below which Pressure counts a tick as calm.
pub const PRESSURE_EXIT_FRACTION: f64 = 0.20;
/// Consecutive calm ticks that end Pressure (10 s at the 60 Hz Driver tick).
pub const PRESSURE_CALM_TICKS: u64 = 600;
/// Length of the held-up window [ticks] (5 s at the 60 Hz Driver tick).
pub const CLOSING_WINDOW_TICKS: usize = 300;
/// Ticks Assess keeps its opponent after the Following mode is lost (10 s).
pub const ASSESS_PERSIST_TICKS: u64 = 600;
/// The opponent is tracked while it is ahead with a centre gap of at most this [m].
pub const OPPONENT_RANGE_M: f64 = 120.0;
/// Ticks of the `c_corner` window (20 s at 60 Hz).
pub const CORNER_WINDOW_TICKS: u64 = 1200;
/// Look-ahead time of the corner detection for the extra desired gap [s].
const T_OPEN_S: f64 = 2.0;
/// Maximum release rate of the extra desired gap [m/s]. It increases immediately and
/// decreases at most this fast.
pub const EXTRA_GAP_RELEASE_MPS: f64 = 2.0;
/// Scan step of the corner detection [m] (the Planner's `HORIZON_STEP_M`).
const STRAIGHT_STEP_M: f64 = 5.0;
/// A drop of the speed profile over one scan step larger than this marks a corner [m/s]
/// (numerical tolerance only).
const BRAKE_DROP_EPS_MPS: f64 = 1.0e-6;
/// Floor of the profile speed used for the corner time [m/s].
const STRAIGHT_SPEED_FLOOR_MPS: f64 = 1.0;

// ------------------------------------------------------------ pure functions

/// The profile time `t_corner` of the decreasing run of the reference profile containing
/// `s` (from the run's start, the braking point, to its end, the corner exit), or `None`
/// when the profile is not decreasing at `s`.
fn corner_time(track: &Track, profile: &SpeedProfile, s: f64) -> Option<f64> {
    let steps = (track.length() / STRAIGHT_STEP_M).ceil() as usize;
    let decreasing = |x: f64| {
        profile.v_at(track.wrap_s(x + STRAIGHT_STEP_M))
            < profile.v_at(track.wrap_s(x)) - BRAKE_DROP_EPS_MPS
    };
    if !decreasing(s) {
        return None;
    }
    let mut start = s;
    for _ in 0..steps {
        if !decreasing(start - STRAIGHT_STEP_M) {
            break;
        }
        start -= STRAIGHT_STEP_M;
    }
    let mut end = s;
    for _ in 0..steps {
        if !decreasing(end) {
            break;
        }
        end += STRAIGHT_STEP_M;
    }
    let mut t = 0.0;
    let mut x = start;
    while x < end {
        let v0 = profile.v_at(track.wrap_s(x));
        let v1 = profile.v_at(track.wrap_s(x + STRAIGHT_STEP_M));
        t += STRAIGHT_STEP_M / (0.5 * (v0 + v1)).max(STRAIGHT_SPEED_FLOOR_MPS);
        x += STRAIGHT_STEP_M;
    }
    Some(t)
}

/// The largest `t_corner` over the corner the car is in at `s` (if any) and every corner
/// whose start lies in `[s, s + horizon]`. 0 when there is none.
fn max_corner_time_ahead(track: &Track, profile: &SpeedProfile, s: f64, horizon: f64) -> f64 {
    let decreasing = |x: f64| {
        profile.v_at(track.wrap_s(x + STRAIGHT_STEP_M))
            < profile.v_at(track.wrap_s(x)) - BRAKE_DROP_EPS_MPS
    };
    let mut best = corner_time(track, profile, s).unwrap_or(0.0);
    let n = (horizon.max(0.0) / STRAIGHT_STEP_M).floor() as usize;
    let mut prev = decreasing(s);
    for k in 1..=n {
        let x = track.wrap_s(s + k as f64 * STRAIGHT_STEP_M);
        let cur = decreasing(x);
        if cur && !prev {
            if let Some(t) = corner_time(track, profile, x) {
                best = best.max(t);
            }
        }
        prev = cur;
    }
    best
}

/// The last [`CLOSING_WINDOW_TICKS`] binding flags of the gap regulation while following
/// one lead (a ring buffer).
#[derive(Clone, Debug)]
pub struct HeldUpWindow {
    bound: [bool; CLOSING_WINDOW_TICKS],
    len: usize,
    head: usize,
    count: usize,
}

impl HeldUpWindow {
    /// An empty window.
    pub fn new() -> Self {
        Self {
            bound: [false; CLOSING_WINDOW_TICKS],
            len: 0,
            head: 0,
            count: 0,
        }
    }

    /// Forgets every sample.
    pub fn clear(&mut self) {
        self.len = 0;
        self.head = 0;
        self.count = 0;
    }

    /// Adds the flag of one tick, dropping the oldest when the window is full.
    pub fn push(&mut self, bound: bool) {
        if self.len == CLOSING_WINDOW_TICKS && self.bound[self.head] {
            self.count -= 1;
        }
        if bound {
            self.count += 1;
        }
        self.bound[self.head] = bound;
        self.head = (self.head + 1) % CLOSING_WINDOW_TICKS;
        self.len = (self.len + 1).min(CLOSING_WINDOW_TICKS);
    }

    /// Fraction of the last [`CLOSING_WINDOW_TICKS`] (5 s) on which the regulation bound, or
    /// `None` until the window holds 5 s of samples.
    pub fn bound_fraction(&self) -> Option<f64> {
        (self.len == CLOSING_WINDOW_TICKS).then(|| self.count as f64 / CLOSING_WINDOW_TICKS as f64)
    }
}

impl Default for HeldUpWindow {
    fn default() -> Self {
        Self::new()
    }
}

// ------------------------------------------------------------------- machine

/// Everything one machine step reads. All of it is already available to the Driver.
pub(crate) struct EngagementInput<'a> {
    pub tick: u64,
    /// The Decision mode of this tick.
    pub mode: DriverMode,
    /// The interaction lead's car id (the in-path car the gap regulation follows).
    pub lead: Option<u32>,
    /// Avoidance or the blue-flag maneuver is active (higher lateral priority).
    pub suppressed: bool,
    pub view: &'a TrafficView,
    pub perceived: &'a PerceivedSelf,
    pub track: &'a Track,
    pub speed_profile: &'a SpeedProfile,
    /// `(v_free, v_gap)` of the ego's latest Planner update [m/s]
    /// ([`crate::Planner::gap_speeds`]).
    pub gap_speeds: (f64, f64),
    /// Race-public timing: whether the car with this id has confirmed fewer laps than the
    /// ego. Engagement never targets such an opponent.
    pub opponent_laps_down: &'a dyn Fn(u32) -> bool,
}

/// What the Driver applies for the next tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pressure {
    /// The latched opponent.
    pub opponent: u32,
    /// Extra desired gap `c_corner t_corner` [m].
    pub extra_gap: f64,
}

/// The per-driver engagement state machine (attacker Assess and Pressure).
pub(crate) struct EngagementMachine {
    /// `(lead id, tick the current Following run with it began)`.
    follow: Option<(u32, u64)>,
    belief: Option<EngagementBelief>,
    counters: EngagementCounters,
    /// Binding flags of the current run with one lead.
    held_up: HeldUpWindow,
    /// Tick of the first tick of the current run without a Following lead; Assess drops
    /// its belief [`ASSESS_PERSIST_TICKS`] after it.
    lost_since: Option<u64>,
    /// Consecutive Pressure ticks on which the held-up fraction was below
    /// [`PRESSURE_EXIT_FRACTION`].
    calm_ticks: u64,
    /// `(tick, closing)` of the Pressure corner ticks of the last 20 s on which the
    /// regulation was not binding.
    corner_closing: VecDeque<(u64, f64)>,
    c_corner: f64,
    /// The extra desired gap with the release rate limit applied, and the tick it was last
    /// updated.
    extra_smooth: f64,
    extra_tick: Option<u64>,
}

impl EngagementMachine {
    pub(crate) fn new() -> Self {
        Self {
            follow: None,
            belief: None,
            counters: EngagementCounters::default(),
            held_up: HeldUpWindow::new(),
            lost_since: None,
            calm_ticks: 0,
            corner_closing: VecDeque::new(),
            c_corner: 0.0,
            extra_smooth: 0.0,
            extra_tick: None,
        }
    }

    pub(crate) fn belief(&self) -> Option<EngagementBelief> {
        self.belief
    }

    pub(crate) fn status(&self) -> EngagementStatus {
        EngagementStatus {
            belief: self.belief,
            counters: self.counters,
            held_up_fraction: self.held_up.bound_fraction(),
            calm_ticks: self.calm_ticks,
            c_corner: self.c_corner,
            g_exit_extra: self.extra_smooth,
        }
    }

    /// Forgets the belief and everything derived from it, without counting a drop.
    fn clear_belief(&mut self) {
        self.belief = None;
        self.follow = None;
        self.held_up.clear();
        self.corner_closing.clear();
        self.c_corner = 0.0;
        self.extra_smooth = 0.0;
        self.extra_tick = None;
        self.lost_since = None;
        self.calm_ticks = 0;
    }

    fn drop_belief(&mut self) {
        if self.belief.is_some() {
            self.counters.beliefs_dropped = self.counters.beliefs_dropped.saturating_add(1);
        }
        self.clear_belief();
    }

    fn set_phase(&mut self, phase: EngagementPhase, tick: u64) {
        if let Some(b) = &mut self.belief {
            b.phase = phase;
            b.phase_entered_at = tick;
        }
    }

    /// One machine step. Called once per Driver tick. Returns the Pressure request for the
    /// next interaction law, if any.
    pub(crate) fn step(&mut self, i: &EngagementInput<'_>) -> Option<Pressure> {
        if i.suppressed {
            self.counters.suppressed_ticks = self.counters.suppressed_ticks.saturating_add(1);
            self.calm_ticks = 0;
            self.extra_smooth = 0.0;
            self.extra_tick = None;
            if self
                .belief
                .is_some_and(|b| b.phase == EngagementPhase::Pressure)
            {
                self.set_phase(EngagementPhase::Assess, i.tick);
                // Assess starts a fresh persistence window.
                self.lost_since = None;
            }
            return None;
        }
        // The Following mode with a lead. Without it a belief is not dropped at once: its
        // opponent is tracked from the view.
        let following = i.lead.filter(|_| i.mode == DriverMode::Following);
        if following.is_none() && self.belief.is_none() {
            self.drop_belief();
            return None;
        }
        if !i.view.is_complete() {
            // A missing sample is the normal start-up state; either way nothing can be
            // believed.
            self.counters.view_incomplete = self.counters.view_incomplete.saturating_add(1);
            self.drop_belief();
            return None;
        }

        let track = i.track;
        let v = i.perceived.speed.max(0.0);
        let nearest = following.and_then(|id| i.view.car(id, track));
        let bound_now = i.gap_speeds.1 < i.gap_speeds.0;

        let opponent = match self.belief {
            // An existing belief keeps its opponent: in Pressure always, in Assess unless the
            // Following lead is a different car.
            Some(b)
                if b.phase != EngagementPhase::Assess
                    || nearest.is_none_or(|n| n.id == b.opponent) =>
            {
                let tracked = i
                    .view
                    .car(b.opponent, track)
                    .filter(|c| c.ds > 0.0 && c.ds <= OPPONENT_RANGE_M);
                let Some(tracked) = tracked else {
                    self.drop_belief();
                    return None;
                };
                if (i.opponent_laps_down)(tracked.id) {
                    self.drop_belief();
                    return None;
                }
                if nearest.is_some() {
                    self.lost_since = None;
                } else {
                    let lost = *self.lost_since.get_or_insert(i.tick);
                    if b.phase == EngagementPhase::Assess
                        && i.tick.saturating_sub(lost) > ASSESS_PERSIST_TICKS
                    {
                        self.drop_belief();
                        return None;
                    }
                }
                self.held_up.push(bound_now);
                tracked
            }
            // No belief yet (or Assess with a different Following lead): same-lead
            // continuity and the 1.0 s Following run.
            _ => {
                let Some(lead) = nearest else {
                    self.drop_belief();
                    return None;
                };
                // A lapped car is not an Engagement opponent.
                if (i.opponent_laps_down)(lead.id) {
                    self.drop_belief();
                    return None;
                }
                let since = match self.follow {
                    Some((id, since)) if id == lead.id => since,
                    _ => {
                        if self.belief.take().is_some() {
                            self.counters.beliefs_dropped =
                                self.counters.beliefs_dropped.saturating_add(1);
                        }
                        self.held_up.clear();
                        self.corner_closing.clear();
                        self.lost_since = None;
                        self.calm_ticks = 0;
                        self.follow = Some((lead.id, i.tick));
                        i.tick
                    }
                };
                self.held_up.push(bound_now);
                if self.belief.is_none() {
                    if i.tick.saturating_sub(since) < FOLLOW_MIN_TICKS {
                        return None;
                    }
                    self.belief = Some(EngagementBelief {
                        role: EngagementRole::Attacker,
                        opponent: lead.id,
                        phase: EngagementPhase::Assess,
                        phase_entered_at: i.tick,
                    });
                    self.counters.assess_entries = self.counters.assess_entries.saturating_add(1);
                }
                lead
            }
        };

        let phase = self.belief.map_or(EngagementPhase::Assess, |b| b.phase);
        let entered = self.belief.map_or(i.tick, |b| b.phase_entered_at);
        let dwell = i.tick.saturating_sub(entered);
        let fraction = self.held_up.bound_fraction();
        let id = opponent.id;
        match phase {
            EngagementPhase::Assess => {
                self.counters.assess_ticks = self.counters.assess_ticks.saturating_add(1);
                if dwell >= ASSESS_MIN_DWELL_TICKS
                    && fraction.is_some_and(|f| f >= PRESSURE_ENTER_FRACTION)
                {
                    self.set_phase(EngagementPhase::Pressure, i.tick);
                    self.calm_ticks = 0;
                    self.counters.pressure_entries =
                        self.counters.pressure_entries.saturating_add(1);
                }
                self.pressure_request(phase_is_pressure(self.belief), id)
            }
            EngagementPhase::Pressure => {
                self.counters.pressure_ticks = self.counters.pressure_ticks.saturating_add(1);
                // The held-up evidence below the exit fraction for the calm time ends Pressure.
                if fraction.is_some_and(|f| f < PRESSURE_EXIT_FRACTION) {
                    self.calm_ticks = self.calm_ticks.saturating_add(1);
                } else {
                    self.calm_ticks = 0;
                }
                if self.calm_ticks >= PRESSURE_CALM_TICKS {
                    self.set_phase(EngagementPhase::Assess, i.tick);
                    self.calm_ticks = 0;
                    // Assess starts a fresh persistence window.
                    self.lost_since = None;
                    self.counters.pressure_exits_released =
                        self.counters.pressure_exits_released.saturating_add(1);
                    self.extra_smooth = 0.0;
                    self.extra_tick = None;
                    None
                } else {
                    self.corner_extra(i, opponent.s_dot, v, bound_now);
                    self.pressure_request(true, id)
                }
            }
        }
    }

    fn pressure_request(&self, in_pressure: bool, opponent: u32) -> Option<Pressure> {
        in_pressure.then_some(Pressure {
            opponent,
            extra_gap: self.extra_smooth,
        })
    }

    /// Samples the closing speed of Pressure corner ticks on which the regulation is not
    /// binding and sets this tick's extra desired gap `c_corner t_corner` for **every**
    /// corner ahead (detected at the look-ahead station `s + v T_OPEN`, so that the gap is
    /// opened before the braking point). It rises at once and falls at most at
    /// [`EXTRA_GAP_RELEASE_MPS`] (state reset when Pressure was not stepped on the previous
    /// tick).
    fn corner_extra(&mut self, i: &EngagementInput<'_>, v_opponent: f64, v: f64, bound: bool) {
        let tick = i.tick;
        while self
            .corner_closing
            .front()
            .is_some_and(|&(t, _)| tick.saturating_sub(t) > CORNER_WINDOW_TICKS)
        {
            self.corner_closing.pop_front();
        }
        let s = i.track.wrap_s(i.perceived.s);
        if !bound && corner_time(i.track, i.speed_profile, s).is_some() {
            self.corner_closing.push_back((tick, v - v_opponent));
        }
        self.c_corner = if self.corner_closing.is_empty() {
            0.0
        } else {
            // Summed oldest to newest.
            let mut sum = 0.0;
            for &(_, c) in &self.corner_closing {
                sum += c;
            }
            (sum / self.corner_closing.len() as f64).max(0.0)
        };
        let t_max = max_corner_time_ahead(i.track, i.speed_profile, s, v * T_OPEN_S);
        let raw = self.c_corner * t_max;
        let continuous = self.extra_tick.is_some_and(|t| t + 1 == tick);
        let floor = if continuous {
            self.extra_smooth - EXTRA_GAP_RELEASE_MPS * SIM_DT
        } else {
            0.0
        };
        self.extra_smooth = raw.max(floor).max(0.0);
        self.extra_tick = Some(tick);
    }
}

fn phase_is_pressure(b: Option<EngagementBelief>) -> bool {
    b.is_some_and(|b| b.phase == EngagementPhase::Pressure)
}

#[cfg(test)]
mod tests;
