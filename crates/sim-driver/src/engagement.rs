//! Phase 5 engagement (`docs/phase-5-engagement.md`, ADR-0009): the per-driver
//! [`EngagementBelief`] and the attacker's **Assess** and **Pressure** phases, with the
//! lateral **Setup** line move as a sub-state of Pressure on straights (slices P5-1 to
//! P5-1g; Amendment 6).
//!
//! # Per-driver belief (ADR-0009)
//!
//! A driver's belief is built only from what that driver perceives: the delayed
//! full-traffic snapshot (the same delay as the existing perception), its own
//! perceived state and its perceived lead gap. It is never shared. The world-level
//! log is derived from the read-only beliefs and is never fed back.
//!
//! # Definitions (all deterministic, none chosen from outcomes)
//!
//! * **Lead.** The nearest car ahead within the Following search range and lane
//!   width (the same rule as [`crate::Perception::update`], applied to the delayed
//!   snapshot so that the opponent has an identity). "Following the same lead for at
//!   least 1.0 s" is the driver being in [`DriverMode::Following`] with that lead for
//!   [`FOLLOW_MIN_TICKS`] ticks; it creates the Assess belief.
//! * **Held up** (Amendment 6, item 1). On one tick the Following term is *binding* when
//!   the target of the ordinary Following law is below the free target
//!   (`v_target_following < v_target_free`, [`crate::Planner::held_up_speeds`]). The
//!   free target carries every other term (braking horizon, pace, corner margin, the
//!   F-1 cap, Avoidance, speed cap), so the F-1 cap alone is not "held up". Outside
//!   Pressure the Following target is the actual target. Inside Pressure the Following law
//!   is replaced by the Pressure rule, so the Planner evaluates the **counterfactual**
//!   Following law every tick (with the Pressure opponent's gap and the Decision target
//!   gap, in any Decision mode) and the binding is measured against that: "would the
//!   ordinary law have held me up". The evidence is the fraction of binding ticks in the
//!   last [`CLOSING_WINDOW_TICKS`] (5 s) of the same lead ([`HeldUpWindow::bound_fraction`];
//!   the window restarts with a new lead and counts only once it holds 5 s).
//! * **Pressure** (Amendment 6). Entered from Assess when the held-up fraction is at least
//!   [`PRESSURE_ENTER_FRACTION`] (50%) after the Assess dwell; no gain prediction is
//!   involved. Left when the fraction stays below [`PRESSURE_EXIT_FRACTION`] (20%) for
//!   [`PRESSURE_CALM_TICKS`] (10 s) consecutive ticks (back to Assess), on suppression
//!   (Avoidance or blue flag; back to Assess), and, with the belief dropped, when the
//!   opponent is more than 120 m away, no longer ahead or gone.
//! * **Pressure pace** (Amendment 6, item 2; Amendments 4 and 5). While in Pressure, in any
//!   section and in any Decision mode, the engagement output asks the Planner to replace
//!   its Following term by `min(F-1 kinematic cap, v_hold)`, with
//!   `v_hold = v_lead + 0.6 (gap - g_close)` only when `gap <= g_close + 5 m` (else no
//!   bound) and `v_lead` and the gap of the latched opponent
//!   ([`EngagementOutput::pressure_lead`]); `g_close = MIN_GAP_M + T_close v` with
//!   `T_close = 0.20 s + 0.20 s (1 - aggression)` ([`close_gap`]). Every other cap stays
//!   min-composed. Outside Pressure Following is unchanged.
//! * **Opponent ownership** (Amendment 5). Once a belief exists its opponent is latched. In
//!   Pressure it is tracked by id from the delayed snapshot ([`track_opponent`]) while it
//!   is ahead with a centre gap of at most [`FOLLOW_SEARCH_MAX_M`], whatever the Decision
//!   mode, the perceived gap or the opponent's lane; the gap and speed then come from the
//!   snapshot (the perceived gap is used only while the Following lead is the opponent).
//!   Assess keeps its opponent through a Following loss for [`ASSESS_PERSIST_TICKS`] (10 s,
//!   counted from the first lost tick, restarted when Pressure is left) under the same gap
//!   condition; a different Following lead drops an Assess belief.
//! * **Setup sub-state** (Amendment 6, item 3). In Pressure on a straight (the reference
//!   speed profile is not decreasing at the station; [`next_straight`]) whose remaining
//!   length is at least `L_out + d_setup` (`d_setup = 60 m - 30 m overtaking_skill`;
//!   `L_out` is the offset transition length of one pass-corridor half width), the machine
//!   enters Setup. Setup's lateral target is the lead's offset from the reference
//!   trajectory, so that `|Delta t|` to the lead's line is at most [`LINE_TOL_M`]
//!   (re-issued when the lead's line moves by more than [`REISSUE_M`] from the issued
//!   target). Every issued target is checked with gates G and T first; gate T excludes the
//!   lead itself. Setup ends at the straight's braking point (back to Pressure, the target
//!   released), on suppression and with Pressure.
//! * **Next straight / target straight.** From the perceived station, along the reference
//!   speed profile, the run on which the profile does not decrease (scanned every
//!   [`STRAIGHT_STEP_M`]). The first station where it decreases by more than
//!   [`BRAKE_DROP_EPS_MPS`] is the **next braking point**; if the profile is decreasing
//!   right now the straight has length zero. The **target straight** ([`target_straight`])
//!   is the next full straight after the next braking point; it is the straight of the
//!   gain telemetry and the `corner` of the belief.
//! * **Slipstream estimate and gain (telemetry only).** The wake model of
//!   `sim-core/src/wake.rs` is mirrored (constants `SLIPSTREAM_*`, checked bit-for-bit
//!   against `wake.rs` by a test in `sim-core`). The gain is
//!   `(closing + benefit) * straight_time - needed` with the held-up closing speed (the
//!   mean of the held-up deficit over the last 5 s), the slipstream benefit at the Setup
//!   gap `MIN_GAP_M + 0.30 s v`, and `needed = gap + hl_ego + hl_lead + margin_commit`.
//!   Since Amendment 6 it no longer gates anything: it is kept as telemetry for the
//!   Commit decision of P5-2.
//! * **Dwell.** Assess before Pressure: [`ASSESS_MIN_DWELL_TICKS`] (0.5 s). A belief whose
//!   opponent is lost is dropped immediately; a higher-priority lateral owner (Avoidance,
//!   BlueFlag) suppresses Pressure and Setup immediately (back to Assess).
//!
//! Nothing here draws a random number or writes a vehicle state: the only outputs are the
//! Pressure hold request and an optional lateral offset target for the Planner (owner
//! [`crate::PathOwner::Engagement`]).

use crate::decision::{DriverMode, MIN_GAP_M};
use crate::lateral::{check_geometry, GeometryCtx, KnotTable, LateralPath, PROBE_M};
use crate::model::DriverModel;
use crate::perception::{
    NeighbourTruth, PerceivedGap, PerceivedSelf, FOLLOW_SEARCH_MAX_M, SAME_LANE_HALF_WIDTH_M,
};
use crate::planner::{offset_transition_length, OffsetPath, Planner};
use crate::snapshot::{SnapshotIssue, TrafficSnapshot};
use crate::traffic_gate::{check_traffic, TrafficQuery, TrafficReason, LAT_MARGIN_M};
use crate::SIM_DT;
use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_track::Track;

// ---------------------------------------------------------------- belief types

/// Which side of the engagement the driver is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngagementRole {
    /// The driver wants to pass the opponent.
    Attacker,
    /// The driver is being attacked (slice P5-3; never produced yet).
    Defender,
}

/// Engagement phases (ARCHITECTURE section 7). Only `Assess`, `Pressure` and its `Setup`
/// sub-state are reachable (slices P5-1 and P5-1g).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngagementPhase {
    /// Following the same lead; waiting for held-up evidence (Amendment 6).
    Assess,
    /// Held up by the lead: closing up everywhere on the lap (Amendment 6). The
    /// longitudinal rule is the Pressure rule; the lateral line is the reference line.
    Pressure,
    /// A sub-state of [`EngagementPhase::Pressure`] on a straight (Amendment 6, item 3):
    /// Pressure plus the lateral move onto the lead's line (gates G and T). Everything the
    /// Pressure phase does applies; see [`EngagementPhase::in_pressure`].
    Setup,
    /// Pulling out (slice P5-2).
    Commit,
    /// Side by side (slice P5-2).
    Alongside,
    /// Returning to the line after the pass (slice P5-2).
    Resolve,
    /// Pass abandoned (slice P5-2).
    Aborted,
}

impl EngagementPhase {
    /// Whether the Pressure rule applies: `Pressure` and its `Setup` sub-state.
    pub fn in_pressure(self) -> bool {
        matches!(self, EngagementPhase::Pressure | EngagementPhase::Setup)
    }
}

/// Side chosen for the pass (slice P5-2; always `None` in P5-1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngagementSide {
    /// Pass on the left (`+t`).
    Left,
    /// Pass on the right (`-t`).
    Right,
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
    /// Side of the pass, once chosen.
    pub side: Option<EngagementSide>,
    /// Station of the next braking point (wrapped) [m], when the straight has one
    /// ahead.
    pub corner: Option<f64>,
    /// Decision tick on which the current phase was entered.
    pub phase_entered_at: u64,
}

/// Telemetry counters of the engagement machine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EngagementCounters {
    /// Ticks spent in Assess.
    pub assess_ticks: u32,
    /// Ticks spent in Pressure, including its Setup sub-state (Amendment 6).
    pub pressure_ticks: u32,
    /// Ticks spent in the Setup sub-state.
    pub setup_ticks: u32,
    /// Times a belief was created (Assess entered from nothing).
    pub assess_entries: u32,
    /// Times Pressure was entered from Assess on held-up evidence.
    pub pressure_entries: u32,
    /// Times Pressure was left because the held-up evidence stayed below the exit fraction
    /// for the calm time (back to Assess).
    pub pressure_exits_released: u32,
    /// Times the Setup sub-state was entered.
    pub setup_entries: u32,
    /// Times the Setup sub-state was left at the straight's braking point (back to
    /// Pressure; the Commit decision point of P5-2).
    pub setup_exits_straight_end: u32,
    /// Times a belief was dropped because the opponent was lost (gap above 120 m, no
    /// longer ahead, gone), the Following lead changed, or the Assess persistence ran out.
    pub beliefs_dropped: u32,
    /// Ticks on which a higher-priority lateral owner suppressed the machine.
    pub suppressed_ticks: u32,
    /// Ticks on a straight in Pressure where the remaining straight was shorter than
    /// `L_out + d_setup`, so the Setup line move was not started.
    pub braking_point_waits: u32,
    /// Engagement offset targets issued (each passed gates G and T).
    pub lateral_requests: u32,
    /// Held Engagement lines released because the lead's line had left the tolerance
    /// without a new checked target replacing them.
    pub lines_released_stale: u32,
    /// Held Engagement lines released because the held offset failed gate G ahead.
    pub lines_released_gate_g: u32,
    /// Candidate paths rejected by gate G.
    pub gate_g_blocked: u32,
    /// Candidate paths rejected by gate T.
    pub gate_t_blocked: u32,
    /// Candidate paths gate T could not judge (coverage or input).
    pub gate_incomplete: u32,
    /// Ticks on which a candidate path could not start because a path was moving.
    pub path_busy: u32,
    /// Ticks on which the delayed snapshot was incomplete.
    pub snapshot_incomplete: u32,
    /// Ticks on which the opponent was tracked from the delayed snapshot while the driver
    /// was not in Following mode (Amendment 5, items 1 and 3).
    pub tracked_without_following_ticks: u32,
}

/// The numbers behind one gain evaluation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GainEstimate {
    /// Held-up closing speed: the mean over the last 5 s of Following of
    /// `max(0, v_target_free - v_target_used)` [m/s].
    pub closing: f64,
    /// Wake factor `w` at the Setup gap and the realised separation (`0..1`).
    pub wake_factor: f64,
    /// Slipstream speed benefit estimate [m/s].
    pub benefit: f64,
    /// Distance to the next braking point along the straight [m].
    pub straight_m: f64,
    /// Time to cover the straight at the reference speed profile [s].
    pub straight_s: f64,
    /// Distance the ego's centre must gain: `gap + hl_ego + hl_lead + margin_commit` [m].
    pub needed: f64,
    /// `(closing + benefit) * straight_s - needed` [m].
    pub gain: f64,
}

/// Read-only telemetry of the engagement machine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngagementStatus {
    /// The current belief, if any.
    pub belief: Option<EngagementBelief>,
    /// The latest gain evaluation (`None` when none was made this tick).
    pub estimate: Option<GainEstimate>,
    /// The issued Engagement offset target [m] (`None` when none is issued).
    pub requested_offset: Option<f64>,
    /// Counters.
    pub counters: EngagementCounters,
    /// Fraction of the last 5 s on which the Following law bound (`None` until the window
    /// holds 5 s of the same lead).
    pub held_up_fraction: Option<f64>,
    /// Consecutive ticks on which the fraction was below the exit fraction (Pressure).
    pub calm_ticks: u64,
}

// ----------------------------------------------------------------- constants

/// Ticks of continuous Following with the same lead before Assess (1.0 s).
pub const FOLLOW_MIN_TICKS: u64 = 60;
/// Minimum Assess dwell before Setup may be entered (0.5 s).
pub const ASSESS_MIN_DWELL_TICKS: u64 = 30;
/// Held-up fraction of the last 5 s at or above which Assess enters Pressure (Amendment 6,
/// item 1).
pub const PRESSURE_ENTER_FRACTION: f64 = 0.5;
/// Held-up fraction below which Pressure counts a tick as calm (Amendment 6, item 1).
pub const PRESSURE_EXIT_FRACTION: f64 = 0.20;
/// Consecutive calm ticks that end Pressure (10 s at the 60 Hz Driver tick).
pub const PRESSURE_CALM_TICKS: u64 = 600;
/// Close-up time gap base [s]: `T_close = 0.20 s + 0.20 s (1 - aggression)` (Amendment 6).
pub const PRESSURE_GAP_TIME_BASE_S: f64 = 0.20;
/// Close-up time gap aggression span [s].
pub const PRESSURE_GAP_TIME_SPAN_S: f64 = 0.20;
/// Tolerated `|Delta t|` between the ego's and the lead's line [m] (contract D2).
pub const LINE_TOL_M: f64 = 1.0;
/// A latched Engagement target is re-issued when the lead's line is more than this
/// far from it [m] (half of [`LINE_TOL_M`]).
pub const REISSUE_M: f64 = 0.5 * LINE_TOL_M;
/// `margin_commit` base [m] (contract D5).
pub const MARGIN_COMMIT_BASE_M: f64 = 5.0;
/// `margin_commit` aggression span [m] (contract D5).
pub const MARGIN_COMMIT_SPAN_M: f64 = 10.0;
/// `d_setup` base [m] (contract D5).
pub const D_SETUP_BASE_M: f64 = 60.0;
/// `d_setup` overtaking-skill span [m] (contract D5).
pub const D_SETUP_SPAN_M: f64 = 30.0;
/// Transition length of the constant-offset path that gate G checks for a held line [m]
/// (any positive value: start and target offsets coincide).
const HELD_LINE_L_TRANS_M: f64 = 1.0;
/// Scan step of the straight [m] (the Planner's `HORIZON_STEP_M`).
pub const STRAIGHT_STEP_M: f64 = 5.0;
/// A drop of the speed profile over one scan step larger than this marks the braking
/// point [m/s] (numerical tolerance only).
pub const BRAKE_DROP_EPS_MPS: f64 = 1.0e-6;
/// Ticks Assess keeps its opponent after the Following mode is lost (10 s at the 60 Hz
/// Driver tick; Amendment 5, item 3).
pub const ASSESS_PERSIST_TICKS: u64 = 600;
/// Setup time gap [s] (Amendment 1): `g_setup = MIN_GAP_M + SETUP_GAP_TIME_S * v`.
pub const SETUP_GAP_TIME_S: f64 = 0.30;
/// Floor of the profile speed used for the straight time [m/s].
const STRAIGHT_SPEED_FLOOR_MPS: f64 = 1.0;

/// Mirror of `sim-core/src/wake.rs` `DRAG_REDUCTION_MAX`.
pub const SLIPSTREAM_DRAG_REDUCTION_MAX: f64 = 0.15;
/// Mirror of `wake.rs` `WAKE_NEAR_M` [m].
pub const SLIPSTREAM_NEAR_M: f64 = 5.0;
/// Mirror of `wake.rs` `WAKE_FAR_M` [m].
pub const SLIPSTREAM_FAR_M: f64 = 40.0;
/// Mirror of `wake.rs` `WAKE_HALF_WIDTH_M0` [m].
pub const SLIPSTREAM_HALF_WIDTH_M0: f64 = 1.2;
/// Mirror of `wake.rs` `WAKE_SPREAD_RATE`.
pub const SLIPSTREAM_SPREAD_RATE: f64 = 0.05;
/// Mirror of `wake.rs` `V_WAKE_MIN_MPS` [m/s].
pub const SLIPSTREAM_V_MIN_MPS: f64 = 0.5;
/// Mirror of `wake.rs` `WAKE_MULT_MIN`.
pub const SLIPSTREAM_MULT_MIN: f64 = 0.4;
/// Mirror of `wake.rs` `WAKE_MULT_MAX`.
pub const SLIPSTREAM_MULT_MAX: f64 = 1.0;

// ------------------------------------------------------------ pure functions

/// The drag-reduction wake factor `w = h g r_v` of `wake.rs::pair_wake_factor` (its
/// first component), for a follower with the leader `gap_s` ahead and `gap_t`
/// to the side. The expression is the same, so the result is bitwise equal.
pub fn slipstream_wake_factor(gap_s: f64, gap_t: f64, v_follow: f64, v_lead: f64) -> f64 {
    if !(gap_s.is_finite() && gap_t.is_finite() && gap_s > 0.0 && gap_s < SLIPSTREAM_FAR_M) {
        return 0.0;
    }
    let r_v = if v_follow.is_finite() && v_lead.is_finite() && v_follow >= SLIPSTREAM_V_MIN_MPS {
        (v_lead / v_follow).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let sigma = SLIPSTREAM_HALF_WIDTH_M0 + SLIPSTREAM_SPREAD_RATE * gap_s;
    let g = 1.0 - sim_math::smoothstep(0.0, sigma, gap_t.abs());
    let h = 1.0 - sim_math::smoothstep(SLIPSTREAM_NEAR_M, SLIPSTREAM_FAR_M, gap_s);
    h * g * r_v
}

/// The wake's drag multiplier for the factor `w` (`wake.rs` `cd_mult`).
pub fn slipstream_cd_mult(wake_factor: f64) -> f64 {
    (1.0 - SLIPSTREAM_DRAG_REDUCTION_MAX * wake_factor)
        .clamp(SLIPSTREAM_MULT_MIN, SLIPSTREAM_MULT_MAX)
}

/// Speed benefit of the wake [m/s] for a drag-dominated car at constant power:
/// `v (cd_mult^(-1/3) - 1)`.
pub fn slipstream_speed_benefit(v: f64, wake_factor: f64) -> f64 {
    v.max(0.0) * (slipstream_cd_mult(wake_factor).powf(-1.0 / 3.0) - 1.0)
}

/// `margin_commit = 5 m + 10 m (1 - aggression)` (contract D5).
pub fn margin_commit(aggression: f64) -> f64 {
    MARGIN_COMMIT_BASE_M + MARGIN_COMMIT_SPAN_M * (1.0 - aggression)
}

/// `d_setup = 60 m - 30 m overtaking_skill` (contract D5).
pub fn d_setup(overtaking_skill: f64) -> f64 {
    D_SETUP_BASE_M - D_SETUP_SPAN_M * overtaking_skill
}

/// The run of the reference speed profile from a station on which it does not
/// decrease.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Straight {
    /// Distance from the station to the next braking point [m] (zero when the
    /// profile is decreasing right there).
    pub length_m: f64,
    /// Time to cover it at the profile speed [s].
    pub time_s: f64,
}

/// The next straight from `s0` (see the module documentation). Scans at most one
/// lap.
pub fn next_straight(track: &Track, profile: &SpeedProfile, s0: f64) -> Straight {
    let steps = (track.length() / STRAIGHT_STEP_M).ceil() as usize;
    let mut length = 0.0;
    let mut time = 0.0;
    for _ in 0..steps {
        let v0 = profile.v_at(track.wrap_s(s0 + length));
        let v1 = profile.v_at(track.wrap_s(s0 + length + STRAIGHT_STEP_M));
        if v1 < v0 - BRAKE_DROP_EPS_MPS {
            break;
        }
        time += STRAIGHT_STEP_M / (0.5 * (v0 + v1)).max(STRAIGHT_SPEED_FLOOR_MPS);
        length += STRAIGHT_STEP_M;
    }
    Straight {
        length_m: length,
        time_s: time,
    }
}

/// The target straight of Amendment 3: the next full straight that begins after the next
/// braking point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TargetStraight {
    /// Station where the straight begins (wrapped) [m].
    pub start_s: f64,
    /// Distance from the evaluation station to `start_s` along the track [m].
    pub to_start_m: f64,
    /// The straight itself (length and time from `start_s`).
    pub straight: Straight,
}

/// The target straight from `s0` (Amendment 3, items 1 and 2). The next braking point is the
/// first station at or after `s0` where the profile decreases (`s0` itself when it is
/// decreasing there); the straight begins where the profile stops decreasing after it and
/// runs to the next braking point. The partly consumed current straight is never the target.
/// `None` when the profile never decreases within a lap.
pub fn target_straight(track: &Track, profile: &SpeedProfile, s0: f64) -> Option<TargetStraight> {
    let steps = (track.length() / STRAIGHT_STEP_M).ceil() as usize;
    let decreasing = |x: f64| {
        profile.v_at(track.wrap_s(s0 + x + STRAIGHT_STEP_M))
            < profile.v_at(track.wrap_s(s0 + x)) - BRAKE_DROP_EPS_MPS
    };
    let mut x = 0.0;
    let mut found = false;
    for _ in 0..steps {
        if decreasing(x) {
            found = true;
            break;
        }
        x += STRAIGHT_STEP_M;
    }
    if !found {
        return None;
    }
    // Past the braking zone and the corner: the first station where it stops decreasing.
    for _ in 0..steps {
        if !decreasing(x) {
            break;
        }
        x += STRAIGHT_STEP_M;
    }
    if decreasing(x) {
        return None;
    }
    let start_s = track.wrap_s(s0 + x);
    Some(TargetStraight {
        start_s,
        to_start_m: x,
        straight: next_straight(track, profile, start_s),
    })
}

/// The Pressure close-up time gap `T_close = 0.20 s + 0.20 s (1 - aggression)` [s]
/// (Amendment 6, item 2).
pub fn close_gap_time(aggression: f64) -> f64 {
    PRESSURE_GAP_TIME_BASE_S + PRESSURE_GAP_TIME_SPAN_S * (1.0 - aggression.clamp(0.0, 1.0))
}

/// The Pressure close-up gap `g_close = MIN_GAP_M + T_close * v` (centre gap) [m] at the
/// speed `v` (Amendment 6, item 2).
pub fn close_gap(v: f64, aggression: f64) -> f64 {
    MIN_GAP_M + close_gap_time(aggression) * v.max(0.0)
}

/// The Setup gap `g_setup = MIN_GAP_M + 0.30 s * v` (centre gap) [m] at the speed `v`. Only
/// the gain telemetry (the slipstream benefit at the Setup gap) still uses it.
pub fn setup_gap(v: f64) -> f64 {
    MIN_GAP_M + SETUP_GAP_TIME_S * v.max(0.0)
}

/// Length of the held-up window [ticks] (Amendment 2: 5 s at the 60 Hz Driver tick).
pub const CLOSING_WINDOW_TICKS: usize = 300;

/// The ego's held-up deficit of one tick (Amendment 2): `max(0, v_target_free -
/// v_target_used)` [m/s], from [`crate::Planner::target_speeds`] as `(free, used)`.
/// Non-finite inputs give zero.
pub fn held_up_deficit(target_speeds: (f64, f64)) -> f64 {
    let (free, used) = target_speeds;
    let d = free - used;
    if d.is_finite() {
        d.max(0.0)
    } else {
        0.0
    }
}

/// The last [`CLOSING_WINDOW_TICKS`] held-up deficits of the ego while Following one
/// lead (a ring buffer). The mean is the Assess closing term (Amendment 2).
#[derive(Clone, Debug)]
pub struct HeldUpWindow {
    samples: [f64; CLOSING_WINDOW_TICKS],
    len: usize,
    head: usize,
    /// Number of held samples with a positive deficit (the Following term bound).
    bound: usize,
}

impl HeldUpWindow {
    /// An empty window.
    pub fn new() -> Self {
        Self {
            samples: [0.0; CLOSING_WINDOW_TICKS],
            len: 0,
            head: 0,
            bound: 0,
        }
    }

    /// Forgets every sample.
    pub fn clear(&mut self) {
        self.len = 0;
        self.head = 0;
        self.bound = 0;
    }

    /// Number of samples held (at most [`CLOSING_WINDOW_TICKS`]).
    #[cfg(test)]
    pub(crate) fn sample_count(&self) -> usize {
        self.len
    }

    /// Adds the deficit of one tick, dropping the oldest when the window is full.
    pub fn push(&mut self, deficit: f64) {
        if self.len == CLOSING_WINDOW_TICKS && self.samples[self.head] > 0.0 {
            self.bound -= 1;
        }
        if deficit > 0.0 {
            self.bound += 1;
        }
        self.samples[self.head] = deficit;
        self.head = (self.head + 1) % CLOSING_WINDOW_TICKS;
        self.len = (self.len + 1).min(CLOSING_WINDOW_TICKS);
    }

    /// Number of held samples on which the Following term bound (deficit above zero).
    pub fn bound_count(&self) -> usize {
        self.bound
    }

    /// Fraction of the last [`CLOSING_WINDOW_TICKS`] (5 s) on which the Following term bound
    /// (`v_target_used < v_target_free`), or `None` until the window holds 5 s of samples
    /// (Amendment 6, item 1).
    pub fn bound_fraction(&self) -> Option<f64> {
        (self.len == CLOSING_WINDOW_TICKS).then(|| self.bound as f64 / CLOSING_WINDOW_TICKS as f64)
    }

    /// Mean of the held samples [m/s] (zero when empty). Summed oldest to newest, so the
    /// value depends only on the samples in the window.
    pub fn mean(&self) -> f64 {
        if self.len == 0 {
            return 0.0;
        }
        let start = (self.head + CLOSING_WINDOW_TICKS - self.len) % CLOSING_WINDOW_TICKS;
        let mut sum = 0.0;
        for k in 0..self.len {
            sum += self.samples[(start + k) % CLOSING_WINDOW_TICKS];
        }
        sum / self.len as f64
    }
}

impl Default for HeldUpWindow {
    fn default() -> Self {
        Self::new()
    }
}

/// Inputs of [`estimate_gain`].
#[derive(Clone, Copy, Debug)]
pub struct GainInputs {
    /// Perceived centre-to-centre gap [m] (enters the needed distance).
    pub gap_s: f64,
    /// Held-up closing speed [m/s] ([`HeldUpWindow::mean`]).
    pub closing: f64,
    /// Perceived lead speed [m/s].
    pub v_lead: f64,
    /// Perceived own speed [m/s].
    pub v_self: f64,
    /// Perceived lateral separation to the lead [m] (absolute).
    pub gap_t: f64,
    /// Ego half length [m].
    pub hl_self: f64,
    /// Lead half length [m].
    pub hl_lead: f64,
    /// `aggression` of the model.
    pub aggression: f64,
    /// The next straight.
    pub straight: Straight,
}

/// The straight gain of the contract.
pub fn estimate_gain(i: &GainInputs) -> GainEstimate {
    // The benefit is that of the Setup gap, the gap Setup closes up to (Amendment 1).
    let wake_factor = slipstream_wake_factor(setup_gap(i.v_self), i.gap_t, i.v_self, i.v_lead);
    let benefit = slipstream_speed_benefit(i.v_self, wake_factor);
    let needed = i.gap_s + i.hl_self + i.hl_lead + margin_commit(i.aggression);
    let gain = (i.closing + benefit) * i.straight.time_s - needed;
    GainEstimate {
        closing: i.closing,
        wake_factor,
        benefit,
        straight_m: i.straight.length_m,
        straight_s: i.straight.time_s,
        needed,
        gain,
    }
}

/// The lead in the delayed snapshot: the nearest car ahead within
/// [`FOLLOW_SEARCH_MAX_M`] and the lane half width, by the rule of
/// [`crate::Perception::update`] (ties keep the lower id).
pub fn find_lead<'a>(
    snapshot: &'a TrafficSnapshot,
    track: &Track,
    s: f64,
    t: f64,
) -> Option<&'a NeighbourTruth> {
    let mut best: Option<(f64, &NeighbourTruth)> = None;
    for n in snapshot.cars() {
        let d = track.signed_delta_s(s, n.s);
        let same_lane = (t - n.t).abs() < SAME_LANE_HALF_WIDTH_M;
        if d > 0.0 && d < FOLLOW_SEARCH_MAX_M && same_lane && best.is_none_or(|(g, _)| d < g) {
            best = Some((d, n));
        }
    }
    best.map(|(_, n)| n)
}

/// The latched opponent in the delayed snapshot (Amendment 5, item 1): by id, ahead of the
/// ego and with a centre gap of at most [`FOLLOW_SEARCH_MAX_M`]. No lane condition: Setup
/// moves onto the opponent's line and keeps it through corners.
pub fn track_opponent<'a>(
    snapshot: &'a TrafficSnapshot,
    track: &Track,
    s: f64,
    id: u32,
) -> Option<&'a NeighbourTruth> {
    snapshot.cars().iter().find(|n| {
        let d = track.signed_delta_s(s, n.s);
        n.id == id && d > 0.0 && d <= FOLLOW_SEARCH_MAX_M
    })
}

// ------------------------------------------------------------------- machine

/// Everything one machine step reads. All of it is already available to the Driver.
pub(crate) struct EngagementInput<'a> {
    pub tick: u64,
    /// The Decision mode of this tick.
    pub mode: DriverMode,
    /// Avoidance or the blue-flag maneuver is active (higher lateral priority).
    pub suppressed: bool,
    pub gap: Option<PerceivedGap>,
    pub perceived: &'a PerceivedSelf,
    pub snapshot: &'a dyn Fn() -> TrafficSnapshot,
    pub track: &'a Track,
    pub corridor: &'a Corridor,
    pub trajectory: &'a Trajectory,
    pub speed_profile: &'a SpeedProfile,
    pub envelope: &'a PerformanceEnvelope,
    pub model: &'a DriverModel,
    pub ego_half_length: f64,
    pub ego_half_width: f64,
    /// `(v_target_free, v_target_following)` of the ego's latest Planner update [m/s]
    /// ([`crate::Planner::held_up_speeds`]): the target with the ordinary Following law,
    /// which in Pressure is the counterfactual (Amendment 6, item 1).
    pub held_up_speeds: (f64, f64),
    /// Race-public timing: whether the car with this id has confirmed fewer laps than the
    /// ego (Amendment 7). Engagement never targets such an opponent.
    pub opponent_laps_down: &'a dyn Fn(u32) -> bool,
}

/// What the Driver applies for this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EngagementOutput {
    /// Target offset for the Planner (owner Engagement) unless a higher owner wins.
    pub target: Option<f64>,
    /// Close-up time gap `T_close` [s] while in Pressure (Amendment 6, item 2): switches the
    /// Planner's Following term to the Pressure hold target.
    pub pressure_hold: Option<f64>,
    /// The latched opponent's centre gap and relative speed while in Pressure (Amendment 5,
    /// item 2): what the Pressure longitudinal rule uses when the driver is not in
    /// Following mode (the Planner then has no Following term of its own).
    pub pressure_lead: Option<PerceivedGap>,
}

/// Result of checking a candidate Engagement path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gates {
    Pass,
    PathBusy,
    GeometryBlocked,
    TrafficBlocked,
    Incomplete,
}

/// The per-driver engagement state machine (attacker Assess, Pressure and its Setup
/// sub-state).
pub(crate) struct EngagementMachine {
    /// `(lead id, tick the current Following run with it began)`.
    follow: Option<(u32, u64)>,
    belief: Option<EngagementBelief>,
    /// The issued Engagement offset target (relative to the trajectory).
    latched: Option<f64>,
    estimate: Option<GainEstimate>,
    counters: EngagementCounters,
    table: Option<KnotTable>,
    /// Held-up deficits of the current run with one lead (Amendments 2 and 6).
    held_up: HeldUpWindow,
    /// Tick of the first tick of the current run without a Following lead (Amendment 5);
    /// Assess drops its belief [`ASSESS_PERSIST_TICKS`] after it.
    lost_since: Option<u64>,
    /// Consecutive Pressure ticks on which the held-up fraction was below
    /// [`PRESSURE_EXIT_FRACTION`] (Amendment 6, item 1).
    calm_ticks: u64,
}

impl EngagementMachine {
    pub(crate) fn new() -> Self {
        Self {
            follow: None,
            belief: None,
            latched: None,
            estimate: None,
            counters: EngagementCounters::default(),
            table: None,
            held_up: HeldUpWindow::new(),
            lost_since: None,
            calm_ticks: 0,
        }
    }

    pub(crate) fn belief(&self) -> Option<EngagementBelief> {
        self.belief
    }

    pub(crate) fn status(&self) -> EngagementStatus {
        EngagementStatus {
            belief: self.belief,
            estimate: self.estimate,
            requested_offset: self.latched,
            counters: self.counters,
            held_up_fraction: self.held_up.bound_fraction(),
            calm_ticks: self.calm_ticks,
        }
    }

    fn drop_belief(&mut self) {
        if self.belief.take().is_some() {
            self.counters.beliefs_dropped = self.counters.beliefs_dropped.saturating_add(1);
        }
        self.follow = None;
        self.latched = None;
        self.held_up.clear();
        self.lost_since = None;
        self.calm_ticks = 0;
    }

    /// One machine step. Called once per Driver tick, before `Planner::update`.
    pub(crate) fn step(&mut self, i: &EngagementInput<'_>, planner: &Planner) -> EngagementOutput {
        const NONE: EngagementOutput = EngagementOutput {
            target: None,
            pressure_hold: None,
            pressure_lead: None,
        };
        self.estimate = None;

        if i.suppressed {
            self.counters.suppressed_ticks = self.counters.suppressed_ticks.saturating_add(1);
            self.latched = None;
            self.calm_ticks = 0;
            if let Some(b) = &mut self.belief {
                if b.phase.in_pressure() {
                    b.phase = EngagementPhase::Assess;
                    b.phase_entered_at = i.tick;
                    // Assess starts a fresh persistence window (Amendment 5, item 3).
                    self.lost_since = None;
                }
            }
            return NONE;
        }
        // The Following mode with a perceived lead. Without it a belief is not dropped at
        // once (Amendment 5): its opponent is tracked from the delayed snapshot.
        let perceived_gap = i.gap.filter(|_| i.mode == DriverMode::Following);
        if perceived_gap.is_none() && self.belief.is_none() {
            self.drop_belief();
            return NONE;
        }
        let snapshot = (i.snapshot)();
        if let Some(issue) = snapshot.issue() {
            // A missing sample is the normal start-up state; any other issue is a
            // coverage problem. Either way nothing can be believed.
            if issue != SnapshotIssue::SampleMissing {
                self.counters.snapshot_incomplete =
                    self.counters.snapshot_incomplete.saturating_add(1);
            }
            self.drop_belief();
            return NONE;
        }

        let track = i.track;
        let s = track.wrap_s(i.perceived.s);
        let v = i.perceived.speed.max(0.0);
        // The Following lead of the delayed snapshot (only while the mode is Following).
        let nearest = perceived_gap.and_then(|_| find_lead(&snapshot, track, s, i.perceived.t));
        let nearest = nearest.copied();

        let lead: NeighbourTruth = match self.belief {
            // An existing belief keeps its opponent: in Pressure always (Amendment 5, item 1),
            // in Assess unless the Following lead is a different car (the old rule).
            Some(b) if b.phase.in_pressure() || nearest.is_none_or(|n| n.id == b.opponent) => {
                let tracked = nearest
                    .filter(|n| n.id == b.opponent)
                    .or_else(|| track_opponent(&snapshot, track, s, b.opponent).copied());
                let Some(tracked) = tracked else {
                    self.drop_belief();
                    return NONE;
                };
                if (i.opponent_laps_down)(tracked.id) {
                    self.drop_belief();
                    return NONE;
                }
                if nearest.is_some() {
                    self.lost_since = None;
                } else {
                    let lost = *self.lost_since.get_or_insert(i.tick);
                    if b.phase == EngagementPhase::Assess
                        && i.tick.saturating_sub(lost) > ASSESS_PERSIST_TICKS
                    {
                        self.drop_belief();
                        return NONE;
                    }
                    self.counters.tracked_without_following_ticks = self
                        .counters
                        .tracked_without_following_ticks
                        .saturating_add(1);
                }
                self.held_up.push(held_up_deficit(i.held_up_speeds));
                tracked
            }
            // No belief yet (or Assess with a different Following lead): same-lead
            // continuity and the 1.0 s Following run.
            _ => {
                let Some(lead) = nearest else {
                    self.drop_belief();
                    return NONE;
                };
                // A lapped car is not an Engagement opponent (Amendment 7); the passer
                // keeps the Phase 4 behaviour (Following / Avoidance / blue-flag yield).
                if (i.opponent_laps_down)(lead.id) {
                    self.drop_belief();
                    return NONE;
                }
                let since = match self.follow {
                    Some((id, since)) if id == lead.id => since,
                    _ => {
                        if self.belief.take().is_some() {
                            self.counters.beliefs_dropped =
                                self.counters.beliefs_dropped.saturating_add(1);
                        }
                        self.latched = None;
                        self.held_up.clear();
                        self.lost_since = None;
                        self.calm_ticks = 0;
                        self.follow = Some((lead.id, i.tick));
                        i.tick
                    }
                };
                // Held-up window (Amendments 2 and 6): one sample per tick of this lead.
                self.held_up.push(held_up_deficit(i.held_up_speeds));
                if self.belief.is_none() {
                    if i.tick.saturating_sub(since) < FOLLOW_MIN_TICKS {
                        return NONE;
                    }
                    self.belief = Some(EngagementBelief {
                        role: EngagementRole::Attacker,
                        opponent: lead.id,
                        phase: EngagementPhase::Assess,
                        side: None,
                        corner: None,
                        phase_entered_at: i.tick,
                    });
                    self.counters.assess_entries = self.counters.assess_entries.saturating_add(1);
                }
                lead
            }
        };
        // The gap to the opponent: the perceived one while the Following lead is the
        // opponent; otherwise the centre gap and speed of the delayed snapshot.
        let gap = match perceived_gap {
            Some(g) if nearest.is_some_and(|n| n.id == lead.id) => g,
            _ => PerceivedGap {
                gap_s: track.signed_delta_s(s, lead.s),
                relative_speed: lead.speed - v,
            },
        };

        // The lead's line and the ego's line as offsets from the reference trajectory.
        let q_lead = lead.t - i.trajectory.t_at(track.wrap_s(lead.s));
        let q_self = i.perceived.t - i.trajectory.t_at(s);

        // Gain telemetry over the target straight (Amendment 3 definition; since
        // Amendment 6 it gates nothing). The lateral separation entering the wake is the one
        // Setup would realise: within the tolerance the ego does not move, so the present
        // separation; beyond it Setup moves onto the lead's line (zero).
        let target = target_straight(track, i.speed_profile, s);
        let straight = target.map_or(
            Straight {
                length_m: 0.0,
                time_s: 0.0,
            },
            |t| t.straight,
        );
        let realised_gap_t = if (q_lead - q_self).abs() > LINE_TOL_M {
            0.0
        } else {
            (lead.t - i.perceived.t).abs()
        };
        let v_lead = (v + gap.relative_speed).max(0.0);
        let closing = self.held_up.mean();
        let estimate = estimate_gain(&GainInputs {
            gap_s: gap.gap_s,
            closing,
            v_lead,
            v_self: v,
            gap_t: realised_gap_t,
            hl_self: i.ego_half_length,
            hl_lead: lead.half_length,
            aggression: i.model.aggression,
            straight,
        });
        self.estimate = Some(estimate);
        let phase = {
            let b = self.belief.as_mut().expect("belief exists here");
            // The braking point that ends the target straight (the Commit decision point).
            b.corner = target.map(|t| track.wrap_s(t.start_s + t.straight.length_m));
            b.phase
        };
        let entered = self.belief.as_ref().map_or(i.tick, |b| b.phase_entered_at);
        let dwell = i.tick.saturating_sub(entered);
        let fraction = self.held_up.bound_fraction();

        match phase {
            EngagementPhase::Assess => {
                self.counters.assess_ticks = self.counters.assess_ticks.saturating_add(1);
                // Held-up evidence alone (Amendment 6, item 1): no gain prediction.
                if dwell >= ASSESS_MIN_DWELL_TICKS
                    && fraction.is_some_and(|f| f >= PRESSURE_ENTER_FRACTION)
                {
                    self.set_phase(EngagementPhase::Pressure, i.tick);
                    self.calm_ticks = 0;
                    self.counters.pressure_entries =
                        self.counters.pressure_entries.saturating_add(1);
                }
            }
            EngagementPhase::Pressure | EngagementPhase::Setup => {
                self.counters.pressure_ticks = self.counters.pressure_ticks.saturating_add(1);
                if phase == EngagementPhase::Setup {
                    self.counters.setup_ticks = self.counters.setup_ticks.saturating_add(1);
                }
                // The held-up evidence below the exit fraction for the calm time ends Pressure.
                if fraction.is_some_and(|f| f < PRESSURE_EXIT_FRACTION) {
                    self.calm_ticks = self.calm_ticks.saturating_add(1);
                } else {
                    self.calm_ticks = 0;
                }
                if self.calm_ticks >= PRESSURE_CALM_TICKS {
                    self.leave_pressure(i.tick);
                    self.counters.pressure_exits_released =
                        self.counters.pressure_exits_released.saturating_add(1);
                } else {
                    self.step_setup(i, planner, &snapshot, &lead, phase, q_lead, q_self);
                }
            }
            // Later slices; unreachable.
            EngagementPhase::Commit
            | EngagementPhase::Alongside
            | EngagementPhase::Resolve
            | EngagementPhase::Aborted => {}
        }

        let (in_pressure, in_setup) = self.belief.map_or((false, false), |b| {
            (b.phase.in_pressure(), b.phase == EngagementPhase::Setup)
        });
        EngagementOutput {
            target: if in_setup { self.latched } else { None },
            pressure_hold: in_pressure.then(|| close_gap_time(i.model.aggression)),
            pressure_lead: in_pressure.then_some(gap),
        }
    }

    fn set_phase(&mut self, phase: EngagementPhase, tick: u64) {
        if let Some(b) = &mut self.belief {
            b.phase = phase;
            b.phase_entered_at = tick;
        }
    }

    /// Leaves Pressure (and Setup) for Assess and forgets the issued target.
    fn leave_pressure(&mut self, tick: u64) {
        self.set_phase(EngagementPhase::Assess, tick);
        self.latched = None;
        self.calm_ticks = 0;
        // Assess starts a fresh persistence window (Amendment 5, item 3).
        self.lost_since = None;
    }

    /// The Setup sub-state of Pressure (Amendment 6, item 3): on a straight with room for
    /// the line move, enter Setup and keep `|Delta t|` to the lead's line within the
    /// tolerance through gates G and T; leave it at the straight's braking point.
    #[allow(clippy::too_many_arguments)]
    fn step_setup(
        &mut self,
        i: &EngagementInput<'_>,
        planner: &Planner,
        snapshot: &TrafficSnapshot,
        lead: &NeighbourTruth,
        phase: EngagementPhase,
        q_lead: f64,
        q_self: f64,
    ) {
        let track = i.track;
        let s = track.wrap_s(i.perceived.s);
        let v = i.perceived.speed.max(0.0);
        // Remaining length of the straight under the ego (zero when the profile is
        // decreasing right here: the braking zone and the corner).
        let remaining = next_straight(track, i.speed_profile, s).length_m;
        if phase == EngagementPhase::Setup {
            if remaining <= 0.0 {
                // The braking point (the Commit decision point of P5-2): back to Pressure.
                self.set_phase(EngagementPhase::Pressure, i.tick);
                self.latched = None;
                self.counters.setup_exits_straight_end =
                    self.counters.setup_exits_straight_end.saturating_add(1);
            } else {
                self.maintain_line(i, planner, snapshot, lead, q_lead, q_self, remaining);
            }
            return;
        }
        if remaining <= 0.0 {
            return;
        }
        let delta_out = i.ego_half_width + lead.half_width + LAT_MARGIN_M;
        let l_out = offset_transition_length(delta_out, v, i.model.reaction_time, i.envelope);
        if remaining >= l_out + d_setup(i.model.overtaking_skill) {
            self.try_enter_setup(i, planner, snapshot, lead, q_lead, q_self);
        } else {
            self.counters.braking_point_waits = self.counters.braking_point_waits.saturating_add(1);
        }
    }

    /// Pressure to Setup: no path when the lead's line is within the tolerance; otherwise
    /// the Engagement path must pass gates G and T.
    fn try_enter_setup(
        &mut self,
        i: &EngagementInput<'_>,
        planner: &Planner,
        snapshot: &TrafficSnapshot,
        lead: &NeighbourTruth,
        q_lead: f64,
        q_self: f64,
    ) {
        if (q_lead - q_self).abs() <= LINE_TOL_M {
            self.set_phase(EngagementPhase::Setup, i.tick);
            self.counters.setup_entries = self.counters.setup_entries.saturating_add(1);
            return;
        }
        match self.check_request(i, planner, snapshot, lead, q_lead) {
            Gates::Pass => {
                self.latched = Some(q_lead);
                self.counters.lateral_requests = self.counters.lateral_requests.saturating_add(1);
                self.set_phase(EngagementPhase::Setup, i.tick);
                self.counters.setup_entries = self.counters.setup_entries.saturating_add(1);
            }
            other => self.count_gate(other),
        }
    }

    /// Gate G over the held offset `q`: the constant offset from the ego's station over the
    /// distance a release needs (the transition back to the reference line plus the probe),
    /// but not beyond the end of the straight (`remaining`). The reference line drifts
    /// across the track, so an offset that was inside the limits when it was issued can leave
    /// them later.
    fn held_line_clear(&mut self, i: &EngagementInput<'_>, q: f64, remaining: f64) -> bool {
        let track = i.track;
        let s = track.wrap_s(i.perceived.s);
        let v = i.perceived.speed.max(0.0);
        let l_release = offset_transition_length(q, v, i.model.reaction_time, i.envelope);
        let length = (l_release + PROBE_M).min(remaining.max(0.0));
        let path = LateralPath::Offset(OffsetPath {
            start_s: s,
            start_offset: q,
            target: q,
            l_trans: HELD_LINE_L_TRANS_M,
        });
        let table = self
            .table
            .take()
            .unwrap_or_else(|| KnotTable::for_corridor(track, i.corridor));
        let ctx = GeometryCtx::from_table(
            track,
            i.corridor,
            i.trajectory,
            i.envelope,
            2.0 * i.ego_half_length,
            2.0 * i.ego_half_width,
            &table,
        );
        let pass = check_geometry(&ctx, v, &path, s, length).pass;
        self.table = Some(table);
        pass
    }

    /// Setup: keep `|Delta t|` to the lead's line within the tolerance by issuing a
    /// checked target when the line has moved away. A held line is released (the Planner
    /// then returns to the reference line, which is inside the corridor) when the lead's
    /// line has left the tolerance without a new checked target having replaced it, or when
    /// the held offset would leave the track ahead (gate G).
    #[allow(clippy::too_many_arguments)]
    fn maintain_line(
        &mut self,
        i: &EngagementInput<'_>,
        planner: &Planner,
        snapshot: &TrafficSnapshot,
        lead: &NeighbourTruth,
        q_lead: f64,
        q_self: f64,
        remaining: f64,
    ) {
        if let Some(l) = self.latched {
            if (q_lead - l).abs() > LINE_TOL_M {
                self.latched = None;
                self.counters.lines_released_stale =
                    self.counters.lines_released_stale.saturating_add(1);
            } else if !self.held_line_clear(i, l, remaining) {
                self.latched = None;
                self.counters.lines_released_gate_g =
                    self.counters.lines_released_gate_g.saturating_add(1);
            }
        }
        let (reference, threshold) = match self.latched {
            Some(l) => (l, REISSUE_M),
            None => (q_self, LINE_TOL_M),
        };
        if (q_lead - reference).abs() <= threshold {
            return;
        }
        match self.check_request(i, planner, snapshot, lead, q_lead) {
            Gates::Pass => {
                self.latched = Some(q_lead);
                self.counters.lateral_requests = self.counters.lateral_requests.saturating_add(1);
            }
            // A moving path is not a failure of the request: the latched target (if
            // any) stays and the request is retried when the path has finished.
            Gates::PathBusy if self.latched.is_some() => {}
            other => self.count_gate(other),
        }
    }

    fn count_gate(&mut self, gates: Gates) {
        let c = &mut self.counters;
        match gates {
            Gates::Pass => {}
            Gates::PathBusy => c.path_busy = c.path_busy.saturating_add(1),
            Gates::GeometryBlocked => c.gate_g_blocked = c.gate_g_blocked.saturating_add(1),
            Gates::TrafficBlocked => c.gate_t_blocked = c.gate_t_blocked.saturating_add(1),
            Gates::Incomplete => c.gate_incomplete = c.gate_incomplete.saturating_add(1),
        }
    }

    /// Checks the Engagement offset path to `q_target` that the Planner would start
    /// now (same start station, start offset and transition length) with gate G and
    /// gate T (the lead excluded from T).
    fn check_request(
        &mut self,
        i: &EngagementInput<'_>,
        planner: &Planner,
        snapshot: &TrafficSnapshot,
        lead: &NeighbourTruth,
        q_target: f64,
    ) -> Gates {
        let track = i.track;
        let s = track.wrap_s(i.perceived.s);
        let v = i.perceived.speed.max(0.0);
        // The Planner starts a new path only from a finished one (or none).
        let start_offset = match planner.lateral_path() {
            None => 0.0,
            Some((_, p)) if p.is_complete(track, s) => p.target(),
            Some(_) => return Gates::PathBusy,
        };
        let l_trans = offset_transition_length(
            q_target - start_offset,
            v,
            i.model.reaction_time,
            i.envelope,
        );
        let path = LateralPath::Offset(OffsetPath {
            start_s: s,
            start_offset,
            target: q_target,
            l_trans,
        });
        let length = l_trans + PROBE_M;

        let table = self
            .table
            .take()
            .unwrap_or_else(|| KnotTable::for_corridor(track, i.corridor));
        let ctx = GeometryCtx::from_table(
            track,
            i.corridor,
            i.trajectory,
            i.envelope,
            2.0 * i.ego_half_length,
            2.0 * i.ego_half_width,
            &table,
        );
        let outcome = if !check_geometry(&ctx, v, &path, s, length).pass {
            Gates::GeometryBlocked
        } else {
            let others = snapshot.without_car(lead.id);
            let age = snapshot.age_ticks().unwrap_or(0) as f64 * SIM_DT;
            let report = check_traffic(
                &ctx,
                &TrafficQuery {
                    snapshot: &others,
                    path: &path,
                    start_s: track.wrap_s(s + v * age),
                    length,
                    speed: v,
                    reaction_time: i.model.reaction_time,
                    passer: None,
                },
            );
            match report.reason {
                TrafficReason::Ok => Gates::Pass,
                TrafficReason::Conflict { .. } => Gates::TrafficBlocked,
                TrafficReason::Incomplete(_) => Gates::Incomplete,
            }
        };
        self.table = Some(table);
        outcome
    }
}

#[cfg(test)]
mod tests;
