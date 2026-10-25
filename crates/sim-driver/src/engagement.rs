//! Phase 5 engagement, slice P5-1 (`docs/phase-5-engagement.md`, ADR-0009):
//! the per-driver [`EngagementBelief`] and the attacker's **Assess** and **Setup**
//! phases (slipstream positioning with no lateral commit).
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
//!   [`FOLLOW_MIN_TICKS`] ticks.
//! * **Next straight.** From the perceived station, along the reference speed
//!   profile, the run on which the profile does not decrease (scanned every
//!   [`STRAIGHT_STEP_M`]). The first station where it decreases by more than
//!   [`BRAKE_DROP_EPS_MPS`] is the **next braking point** (`corner`); if the profile is
//!   decreasing right now the straight has length zero. The straight time is
//!   `sum(h / v_profile)` over the run, so it uses the reference speed profile and
//!   not a constant.
//! * **Target straight** (Amendment 3). Assess and Setup evaluate the gain for the next full
//!   straight that begins after the next braking point ([`target_straight`]), never for
//!   the partly consumed current one. At Setup entry it is latched by its start station
//!   (distance from the entry station, accumulated per tick with `signed_delta_s`). Setup
//!   persists through the braking zone and the corner and is re-evaluated only when the
//!   latched start is reached: it stays when the gain for the latched straight is positive
//!   (and the 1.0 s minimum dwell allows leaving otherwise), else it returns to Assess.
//!   Leaving the latched straight (its braking point, the Commit decision point of P5-2)
//!   without a Commit returns to Assess. Abort, suppression and lost Following end Setup
//!   anywhere. The Setup entry length test (`L_out + d_setup`) applies to the target
//!   straight.
//! * **Slipstream estimate.** The wake model of `sim-core/src/wake.rs` is mirrored
//!   (constants `SLIPSTREAM_*`, checked bit-for-bit against `wake.rs` by a test in
//!   `sim-core`). Its drag multiplier `cd_mult = 1 - 0.15 w` at the Setup gap and the
//!   lateral separation gives, for a drag-dominated constant-power car, the speed
//!   benefit `v (cd_mult^(-1/3) - 1)`. (Amendment 1) It is evaluated at the **Setup
//!   gap** `g_setup = MIN_GAP_M + 0.30 s * v` (centre gap), the gap Setup closes up to,
//!   and not at the present gap, and is not capped by the profile headroom. The lateral
//!   separation entering the wake is the one Setup would realise: while the ego's
//!   line is within [`LINE_TOL_M`] of the lead's it does not move, so the present
//!   `|Delta t|`; beyond it Setup moves onto the lead's line, so zero (a larger
//!   present offset must not hide the benefit that Setup is there to obtain).
//! * **Held-up closing speed** (Amendment 2, replacing the potential closing of
//!   Amendment 1). Following keeps the gap and sheds the measured closing speed, so the
//!   measured closing speed cannot be the input, and comparing the ego's potential with
//!   the lead's current speed overestimates what the cars can realise (the lead
//!   accelerates too). The closing term is the ego's own held-up deficit: the mean, over
//!   the last [`CLOSING_WINDOW_TICKS`] (5 s) of Following the same lead, of
//!   `max(0, v_target_free - v_target_used)` of its own Planner (the target without the
//!   Following gap term against the actual target; [`crate::Planner::target_speeds`],
//!   sampled from the previous Planner update). It is non-zero only while the Following
//!   term binds, and uses only the ego's own planner signals: nothing about the lead's
//!   intent.
//! * **Gain.** `(closing + benefit) * straight_time - needed`, with the held-up closing
//!   speed above and `needed = gap + hl_ego + hl_lead + margin_commit` at the present
//!   gap (`margin_commit = 5 m + 10 m (1 - aggression)`, unchanged). With the
//!   centre-to-centre gap, `gap + hl_ego + hl_lead` is exactly the contract's "bumper
//!   gap + sum of the lengths": the distance the ego's centre must gain for its rear to
//!   clear the lead's front.
//! * **Setup entry.** `gain > 0`, the next braking point at least
//!   `L_out(v) + d_setup` ahead (`d_setup = 60 m - 30 m overtaking_skill`;
//!   `L_out` is the offset transition length of one pass-corridor half width,
//!   `hw_ego + hw_lead + 1 m`), a minimum Assess dwell, and, when the lead's line is
//!   more than [`LINE_TOL_M`] away, an Engagement offset path that passes gate G and
//!   gate T. Otherwise it stays in Assess.
//! * **Setup pace** (Amendment 4, superseding the Amendment 2 time-gap cap). While in
//!   Setup, in any section of the track and in any Decision mode (Amendment 5), the
//!   engagement output asks the Planner to replace its Following term by `min(F-1 kinematic cap, v_hold)`, with
//!   `v_hold = v_lead + 0.6 (gap - g_setup)` only when `gap <= g_setup + 5 m` (else no
//!   bound), with `v_lead` and the gap of the latched opponent
//!   ([`EngagementOutput::setup_lead`]). `g_setup = MIN_GAP_M + SETUP_GAP_TIME_S * v`. The attacker therefore
//!   drives at its own pace until it is within 5 m of `g_setup`; every other cap stays
//!   min-composed. It is released only when Setup is left (gain, suppression, lost
//!   the opponent or suppression; Commit is slice P5-2), not at a braking point. Outside
//!   Setup Following is unchanged.
//! * **Opponent ownership** (Amendment 5). Once a belief exists its opponent is latched. In
//!   Setup it is tracked by id from the delayed snapshot ([`track_opponent`]) while it is
//!   ahead with a centre gap of at most [`FOLLOW_SEARCH_MAX_M`], whatever the Decision
//!   mode, the perceived gap or the opponent's lane; the gap and speed then come from the
//!   snapshot (the perceived gap is used only while the Following lead is the opponent).
//!   Setup ends on a gap above 120 m, an opponent no longer ahead (or gone), suppression
//!   and the straight rules of Amendment 3, not on a Following-mode loss. Assess keeps its
//!   opponent through a Following loss for [`ASSESS_PERSIST_TICKS`] (10 s, counted from the
//!   first lost tick, restarted when Setup is left) under the same gap condition, so it can
//!   enter Setup again; a different Following lead drops an Assess belief as before.
//! * **Setup behaviour.** The lateral target is the lead's offset from the
//!   reference trajectory, so that `|Delta t|` to the lead's line is at most
//!   [`LINE_TOL_M`] (re-issued when the lead's line moves by more than
//!   [`REISSUE_M`] from the issued target). Every issued target is checked with gates
//!   G and T first. Gate T excludes the lead itself: Setup stays behind it and the
//!   Following layer owns that separation.
//! * **Dwell.** Assess before Setup: [`ASSESS_MIN_DWELL_TICKS`] (0.5 s). Setup before
//!   leaving on `gain <= 0`: [`SETUP_MIN_DWELL_TICKS`] (1.0 s). A belief whose opponent is
//!   lost (see above) is dropped immediately; a higher-priority lateral owner
//!   (Avoidance, BlueFlag) suppresses Setup immediately (back to Assess).
//!
//! Nothing here draws a random number or writes a vehicle state: the only output is
//! an optional lateral offset target for the Planner (owner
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

/// Engagement phases (ARCHITECTURE section 7). Only `Assess` and `Setup` are
/// reachable in slice P5-1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngagementPhase {
    /// Evaluating the next straight.
    Assess,
    /// Holding the slipstream, aligned with the lead's line.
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
    /// Ticks spent in Setup.
    pub setup_ticks: u32,
    /// Times a belief was created (Assess entered from nothing).
    pub assess_entries: u32,
    /// Times Setup was entered.
    pub setup_entries: u32,
    /// Times Setup was left at the latched straight's start because the gain for it was
    /// non-positive (Amendment 3).
    pub setup_exits_gain: u32,
    /// Times Setup was left because the latched straight ended without a Commit
    /// (Amendment 3).
    pub setup_exits_straight_end: u32,
    /// Times a belief was dropped because Following or the lead was lost, or the
    /// lead changed.
    pub beliefs_dropped: u32,
    /// Ticks on which a higher-priority lateral owner suppressed the machine.
    pub suppressed_ticks: u32,
    /// Ticks with a positive gain but a braking point nearer than `L_out + d_setup`.
    pub braking_point_waits: u32,
    /// Engagement offset targets issued (each passed gates G and T).
    pub lateral_requests: u32,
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
    /// Ticks on which the Setup close-up (Following gap time cap) was requested.
    pub closeup_ticks: u32,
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
}

// ----------------------------------------------------------------- constants

/// Ticks of continuous Following with the same lead before Assess (1.0 s).
pub const FOLLOW_MIN_TICKS: u64 = 60;
/// Minimum Assess dwell before Setup may be entered (0.5 s).
pub const ASSESS_MIN_DWELL_TICKS: u64 = 30;
/// Minimum Setup dwell before it may be left on `gain <= 0` (1.0 s).
pub const SETUP_MIN_DWELL_TICKS: u64 = 60;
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

/// The Setup gap `g_setup = MIN_GAP_M + 0.30 s * v` (centre gap) [m] at the speed `v`.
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
}

impl HeldUpWindow {
    /// An empty window.
    pub fn new() -> Self {
        Self {
            samples: [0.0; CLOSING_WINDOW_TICKS],
            len: 0,
            head: 0,
        }
    }

    /// Forgets every sample.
    pub fn clear(&mut self) {
        self.len = 0;
        self.head = 0;
    }

    /// Number of samples held (at most [`CLOSING_WINDOW_TICKS`]).
    #[cfg(test)]
    pub(crate) fn sample_count(&self) -> usize {
        self.len
    }

    /// Adds the deficit of one tick, dropping the oldest when the window is full.
    pub fn push(&mut self, deficit: f64) {
        self.samples[self.head] = deficit;
        self.head = (self.head + 1) % CLOSING_WINDOW_TICKS;
        self.len = (self.len + 1).min(CLOSING_WINDOW_TICKS);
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
    /// `(v_target_free, v_target_used)` of the ego's latest Planner update [m/s]
    /// ([`crate::Planner::target_speeds`]).
    pub target_speeds: (f64, f64),
}

/// What the Driver applies for this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EngagementOutput {
    /// Target offset for the Planner (owner Engagement) unless a higher owner wins.
    pub target: Option<f64>,
    /// Setup time gap [s] while in Setup (Amendment 4): switches the Planner's Following
    /// term to the Setup hold target.
    pub setup_hold: Option<f64>,
    /// The latched opponent's centre gap and relative speed while in Setup (Amendment 5,
    /// item 2): what the Setup longitudinal rule uses when the driver is not in Following
    /// mode (the Planner then has no Following term of its own).
    pub setup_lead: Option<PerceivedGap>,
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

/// The target straight latched at Setup entry (Amendment 3, item 2) and the progress along
/// the track since then. Progress is accumulated from `signed_delta_s` per tick, so lap
/// wrapping stays with the track.
#[derive(Clone, Copy, Debug)]
struct Latch {
    /// Station of the previous tick [m].
    s_prev: f64,
    /// Distance travelled since Setup entry [m].
    travelled: f64,
    /// Distance from the entry station to the latched straight's start [m].
    to_start: f64,
    /// Distance from the entry station to the end (braking point) of the latched straight
    /// [m].
    to_end: f64,
    /// The latched straight (length and time from its start).
    straight: Straight,
    /// The latched straight's start has been reached.
    arrived: bool,
    /// The re-evaluation at the start found a positive gain: Setup stays on the straight.
    decided: bool,
}

/// The per-driver engagement state machine (attacker Assess and Setup).
pub(crate) struct EngagementMachine {
    /// `(lead id, tick the current Following run with it began)`.
    follow: Option<(u32, u64)>,
    belief: Option<EngagementBelief>,
    /// The issued Engagement offset target (relative to the trajectory).
    latched: Option<f64>,
    estimate: Option<GainEstimate>,
    counters: EngagementCounters,
    table: Option<KnotTable>,
    /// Held-up deficits of the current Following run with one lead (Amendment 2).
    held_up: HeldUpWindow,
    /// The latched target straight while in Setup (Amendment 3).
    latch: Option<Latch>,
    /// Tick of the first tick of the current run without a Following lead (Amendment 5);
    /// Assess drops its belief [`ASSESS_PERSIST_TICKS`] after it.
    lost_since: Option<u64>,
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
            latch: None,
            lost_since: None,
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
        }
    }

    fn drop_belief(&mut self) {
        if self.belief.take().is_some() {
            self.counters.beliefs_dropped = self.counters.beliefs_dropped.saturating_add(1);
        }
        self.follow = None;
        self.latched = None;
        self.held_up.clear();
        self.latch = None;
        self.lost_since = None;
    }

    /// One machine step. Called once per Driver tick, before `Planner::update`.
    pub(crate) fn step(&mut self, i: &EngagementInput<'_>, planner: &Planner) -> EngagementOutput {
        const NONE: EngagementOutput = EngagementOutput {
            target: None,
            setup_hold: None,
            setup_lead: None,
        };
        self.estimate = None;

        if i.suppressed {
            self.counters.suppressed_ticks = self.counters.suppressed_ticks.saturating_add(1);
            self.latched = None;
            self.latch = None;
            if let Some(b) = &mut self.belief {
                if b.phase == EngagementPhase::Setup {
                    b.phase = EngagementPhase::Assess;
                    b.phase_entered_at = i.tick;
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
            // An existing belief keeps its opponent: in Setup always (Amendment 5, item 1),
            // in Assess unless the Following lead is a different car (the old rule).
            Some(b)
                if b.phase == EngagementPhase::Setup
                    || nearest.is_none_or(|n| n.id == b.opponent) =>
            {
                let tracked = nearest
                    .filter(|n| n.id == b.opponent)
                    .or_else(|| track_opponent(&snapshot, track, s, b.opponent).copied());
                let Some(tracked) = tracked else {
                    self.drop_belief();
                    return NONE;
                };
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
                self.held_up.push(held_up_deficit(i.target_speeds));
                tracked
            }
            // No belief yet (or Assess with a different Following lead): same-lead
            // continuity and the 1.0 s Following run.
            _ => {
                let Some(lead) = nearest else {
                    self.drop_belief();
                    return NONE;
                };
                let since = match self.follow {
                    Some((id, since)) if id == lead.id => since,
                    _ => {
                        if self.belief.take().is_some() {
                            self.counters.beliefs_dropped =
                                self.counters.beliefs_dropped.saturating_add(1);
                        }
                        self.latched = None;
                        self.latch = None;
                        self.held_up.clear();
                        self.lost_since = None;
                        self.follow = Some((lead.id, i.tick));
                        i.tick
                    }
                };
                // Held-up window (Amendment 2): one sample per tick of Following this lead.
                self.held_up.push(held_up_deficit(i.target_speeds));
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

        // Gain over the target straight (Amendment 3): in Assess the next full straight
        // after the next braking point, in Setup the one latched at entry. The lateral
        // separation entering the wake is the one Setup would realise: within the
        // tolerance the ego does not move, so the present separation; beyond it Setup
        // moves onto the lead's line (zero).
        let in_setup_now = self
            .belief
            .is_some_and(|b| b.phase == EngagementPhase::Setup)
            && self.latch.is_some();
        let target = if in_setup_now {
            None
        } else {
            target_straight(track, i.speed_profile, s)
        };
        let straight = match (&self.latch, target) {
            (Some(l), _) if in_setup_now => l.straight,
            (_, Some(t)) => t.straight,
            _ => Straight {
                length_m: 0.0,
                time_s: 0.0,
            },
        };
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
        // The braking point that ends the target straight (the Commit decision point).
        let corner = if in_setup_now {
            self.latch
                .map(|l| track.wrap_s(s + (l.to_end - l.travelled)))
        } else {
            target.map(|t| track.wrap_s(t.start_s + t.straight.length_m))
        };
        let phase = {
            let b = self.belief.as_mut().expect("belief exists here");
            b.corner = corner;
            b.phase
        };
        let entered = self.belief.as_ref().map_or(i.tick, |b| b.phase_entered_at);
        let dwell = i.tick.saturating_sub(entered);

        match phase {
            EngagementPhase::Assess => {
                self.counters.assess_ticks = self.counters.assess_ticks.saturating_add(1);
                if let Some(target) =
                    target.filter(|_| dwell >= ASSESS_MIN_DWELL_TICKS && estimate.gain > 0.0)
                {
                    let delta_out = i.ego_half_width + lead.half_width + LAT_MARGIN_M;
                    let l_out =
                        offset_transition_length(delta_out, v, i.model.reaction_time, i.envelope);
                    if target.straight.length_m >= l_out + d_setup(i.model.overtaking_skill) {
                        self.try_enter_setup(i, planner, &snapshot, &lead, q_lead, target);
                    } else {
                        self.counters.braking_point_waits =
                            self.counters.braking_point_waits.saturating_add(1);
                    }
                }
            }
            EngagementPhase::Setup => {
                self.counters.setup_ticks = self.counters.setup_ticks.saturating_add(1);
                if self.advance_latch(s, track, estimate.gain, dwell, i.tick) {
                    self.maintain_line(i, planner, &snapshot, &lead, q_lead, q_self);
                }
            }
            // Later slices; unreachable in P5-1.
            EngagementPhase::Commit
            | EngagementPhase::Alongside
            | EngagementPhase::Resolve
            | EngagementPhase::Aborted => {}
        }

        let in_setup = self
            .belief
            .is_some_and(|b| b.phase == EngagementPhase::Setup);
        // Setup pace (Amendment 4): throughout Setup, in any section; released only when
        // Setup is left.
        let closeup = in_setup;
        if closeup {
            self.counters.closeup_ticks = self.counters.closeup_ticks.saturating_add(1);
        }
        EngagementOutput {
            target: if in_setup { self.latched } else { None },
            setup_hold: closeup.then_some(SETUP_GAP_TIME_S),
            setup_lead: closeup.then_some(gap),
        }
    }

    fn set_phase(&mut self, phase: EngagementPhase, tick: u64) {
        if let Some(b) = &mut self.belief {
            b.phase = phase;
            b.phase_entered_at = tick;
        }
    }

    /// Leaves Setup for Assess and forgets the latch and the issued target.
    fn leave_setup(&mut self, tick: u64) {
        self.set_phase(EngagementPhase::Assess, tick);
        self.latched = None;
        self.latch = None;
        // Assess starts a fresh persistence window (Amendment 5, item 3).
        self.lost_since = None;
    }

    /// Setup bookkeeping of one tick (Amendment 3, items 2 and 3): progress along the
    /// track, the single re-evaluation at the latched straight's start and the exit when
    /// that straight is left without a Commit. Returns whether the machine stays in Setup.
    fn advance_latch(&mut self, s: f64, track: &Track, gain: f64, dwell: u64, tick: u64) -> bool {
        let Some(mut l) = self.latch else {
            self.leave_setup(tick);
            return false;
        };
        l.travelled += track.signed_delta_s(l.s_prev, s);
        l.s_prev = s;
        if !l.arrived && l.travelled >= l.to_start {
            l.arrived = true;
        }
        if l.arrived && !l.decided {
            if gain > 0.0 {
                l.decided = true;
            } else if dwell >= SETUP_MIN_DWELL_TICKS {
                self.leave_setup(tick);
                self.counters.setup_exits_gain = self.counters.setup_exits_gain.saturating_add(1);
                return false;
            }
        }
        if l.arrived && l.travelled >= l.to_end {
            self.leave_setup(tick);
            self.counters.setup_exits_straight_end =
                self.counters.setup_exits_straight_end.saturating_add(1);
            return false;
        }
        self.latch = Some(l);
        true
    }

    fn enter_setup(&mut self, tick: u64, s: f64, target: TargetStraight) {
        self.set_phase(EngagementPhase::Setup, tick);
        // Latch the target straight by its start station (Amendment 3, item 2).
        self.latch = Some(Latch {
            s_prev: s,
            travelled: 0.0,
            to_start: target.to_start_m,
            to_end: target.to_start_m + target.straight.length_m,
            straight: target.straight,
            arrived: false,
            decided: false,
        });
        self.counters.setup_entries = self.counters.setup_entries.saturating_add(1);
    }

    /// Assess to Setup: no path when the lead's line is within the tolerance;
    /// otherwise the Engagement path must pass gates G and T.
    fn try_enter_setup(
        &mut self,
        i: &EngagementInput<'_>,
        planner: &Planner,
        snapshot: &TrafficSnapshot,
        lead: &NeighbourTruth,
        q_lead: f64,
        target: TargetStraight,
    ) {
        let track_s = i.track.wrap_s(i.perceived.s);
        let q_self = i.perceived.t - i.trajectory.t_at(track_s);
        if (q_lead - q_self).abs() <= LINE_TOL_M {
            self.enter_setup(i.tick, track_s, target);
            return;
        }
        match self.check_request(i, planner, snapshot, lead, q_lead) {
            Gates::Pass => {
                self.latched = Some(q_lead);
                self.counters.lateral_requests = self.counters.lateral_requests.saturating_add(1);
                self.enter_setup(i.tick, track_s, target);
            }
            other => self.count_gate(other),
        }
    }

    /// Setup: keep `|Delta t|` to the lead's line within the tolerance by issuing a
    /// checked target when the line has moved away.
    fn maintain_line(
        &mut self,
        i: &EngagementInput<'_>,
        planner: &Planner,
        snapshot: &TrafficSnapshot,
        lead: &NeighbourTruth,
        q_lead: f64,
        q_self: f64,
    ) {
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
