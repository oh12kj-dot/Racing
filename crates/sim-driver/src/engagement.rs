//! Phase 5 engagement: the attacker's **Assess** and **Pressure** phases (ADR-0011 §5) and,
//! on that base, **Attack**, **Alongside**, **Complete** and **Abort**
//! (`docs/phase-5-overtaking.md`, P5-B; `docs/phase-5-engagement.md`, ADR-0009).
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
//!   ([`crate::interaction`]): the time gap `h` (`pressure_time_gap`). The corner extra gap
//!   `c_corner t_corner` of the earlier design is deleted (ADR-0012 §5): the predicted lead
//!   trajectory covers a lead that is slower in corners. `c_corner` is a measurement
//!   (the advantage `A_cor` of the committed pass): the mean realised
//!   closing speed over the last [`CORNER_WINDOW_TICKS`] (20 s) of Pressure corner ticks on
//!   which the regulation was not binding.
//! * **Opponent ownership.** Once a belief exists its opponent is latched; in Pressure it is
//!   tracked by id in the view whatever the Decision mode. Assess keeps its opponent through a
//!   Following loss for [`ASSESS_PERSIST_TICKS`] (10 s); a different Following lead drops an
//!   Assess belief.
//!
//! # Attack (P5-B, the committed pass of `docs/phase-5-overtaking-redesign.md`)
//!
//! * **Advantage `A`** (replaces the measured closing): `A = max(A_str, A_cor)`. `A_str` is the
//!   mean over the last 1 s ([`CLOSING_1S_TICKS`]) of the held surplus `max(v_free - v, 0)`,
//!   counted only on ticks on which the binding limiter of the previous tick was the
//!   opponent's bound (`v_P`/`v_S`/`v_G` of the latched lead; other ticks contribute 0);
//!   `v_free` is the Planner's free target ([`crate::Planner::gap_speeds`]). `A_cor` is
//!   `c_corner`. The [`AttackKind`] only labels the larger source.
//! * **Setup** (redesign Amendment 1, a sub-state of Pressure that only lowers speed): with the
//!   opponent latched, `A_cor >= A_MIN_MPS`, the ego outside a braking zone within `v T_SETUP_S`
//!   of the braking point of the next corner C0 and the corner after it (C1) two wide, the gap
//!   law's desired gap grows by `e_setup = min(SETUP_FRACTION A_cor t_C0, G_SETUP_MAX_EXTRA_M)`
//!   until C0's braking point (Amendment 2): the room is made before C0 and the attacker closes
//!   through C0 under its own pace and `v_P`, reaching the exit closing, not bound.
//! * **Exit commit** (the only commit path): within `T_EXIT_COMMIT_S` after C0's exit, targeting
//!   C1. If nothing is admitted the setup expires (`setup_expired`), Pressure restarts the dwell.
//! * **Commit** (Pressure, the minimum Attack dwell `1.5 s - 1.0 s * aggression` spent in
//!   Pressure, a fresh complete view, the Planner free to start a path): (1) the bumper gap is
//!   in `(0, g_des + 5 m]` (the tow), or in `(0, g_des + e_setup + 5 m]` with
//!   `closing_05 >= A_MIN_MPS` (the mean of `v - v_opp` over [`T_CLOSE_TICKS`]; Amendment 2); (2) `A >= A_MIN_MPS`; (3) the ego is not in a braking zone
//!   and the next braking point is at `d_start >= l_trans + v T_COMMIT_MIN` (no upper bound);
//!   (4) a side (the inside of the corner first) passes gate G on the realised path and gate T
//!   against every car except the lead; (5) the conflict station `s_x` exists
//!   ([`crate::attack::conflict_station`]); (6) the corner is two wide from `s_x` to its exit
//!   ([`crate::attack::two_wide_ok`]); (7) the conflict bound `v_X` evaluated now is at least
//!   `v` (committing never demands braking). Each refusal is counted by its reason.
//! * **Conflict bound `v_X`** ([`crate::predictive::conflict_bound`]): armed from the commit; it
//!   restores the guarantee that leaving the lead's path removes, that if the ego is not alongside
//!   when the lead reaches `s_x` it can be behind it there. It is waived while the ego is at
//!   least half a car overlapped (`ds <= sum_hl - hl_min`) and re-armed only at `ds > sum_hl`; it is
//!   disarmed at Complete, once the Abort's checked return has released the target, and with the
//!   belief. [`EngagementMachine::conflict`] hands it to the interaction law, which composes it
//!   into `v_safe` with `min` (it can only lower a speed). An anomalous lead aborts the pass at once
//!   and `v_X` is then the worst-case `v_S` against its bumper gap.
//! * **Move.** The target is a constant offset from the reference line, so the Planner starts an
//!   [`crate::planner::OffsetPath`] with the production transition length; the owner is
//!   [`crate::PathOwner::Engagement`]. The Pressure gap law stays on the lead until the ego
//!   has left its path (then `v_S`/`v_G` release by themselves).
//! * **Alongside** (bumper gap <= 0): side clearance governs both cars; speeds are each car's
//!   own profile on its own line.
//! * **Complete** (ego ahead by `sum of half lengths + 3 m`): a checked return to the racing
//!   line (gates G and T; Amendment 3 exempts cars entirely ahead).
//! * **Abort** at the conflict station `s_x` (every attack), and on every tick after it, if
//!   neither Complete nor a half-car overlap holds. The ego keeps its side while it overlaps
//!   and returns behind the lead once the lead is `sum of half lengths + 2 m` ahead (checked, gate
//!   T). A 3 s dwell later it is back in Pressure.
//! * **Engagement targets (Amendment 2).** Attack, alongside and return targets are clamped to
//!   the corridor limits minus 0.5 m ([`crate::lateral::ENGAGEMENT_LIMIT_MARGIN_M`]).
//! * **Attack line (Amendment 1).** Gate G evaluates the path the Planner realises: the
//!   corridor-clamped offset line ([`crate::attack`]).
//! * There is no defending behaviour in this slice.
//!
//! Nothing here draws a random number or writes a vehicle state. The outputs are the Pressure
//! request that the Driver turns into a [`crate::interaction::GapLaw`] and the lateral target
//! offset the Driver arbitrates (below Avoidance and Blue Flag, above the scenario offset).

use crate::attack::{
    attack_geometry_ok, attack_offset, braking_ahead, conflict_station, corner_ahead, traffic_ok,
    two_wide_ok, two_wide_width, HOLD_PROBE_M, SPAN_MAX_M,
};
use crate::decision::DriverMode;
use crate::interaction::{bumper_gap, conflict_speed, ConflictReq, D0_M, SIDE_CLEARANCE_M};
use crate::lateral::{GeometryCtx, KnotTable, LateralPath, PathOwner};
use crate::perception::{PerceivedCar, PerceivedSelf};
use crate::planner::{clamp_target, offset_transition_length, OffsetPath};
use crate::predictive::PredictCtx;
use crate::traffic_gate::projected_half_extents;
use crate::traffic_view::TrafficView;
use crate::SIM_DT;
use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_track::Track;
use std::collections::VecDeque;

// ---------------------------------------------------------------- belief types

/// Which side of the engagement the driver is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngagementRole {
    /// The driver wants to pass the opponent.
    Attacker,
}

/// Engagement phases (ARCHITECTURE section 7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngagementPhase {
    /// Following the same lead; waiting for held-up evidence.
    Assess,
    /// Held up by the lead: closing up everywhere on the lap.
    Pressure,
    /// Pulling out beside the lead (the attack path is being driven).
    Attack,
    /// Longitudinally overlapping the lead, on the attack line.
    Alongside,
    /// Ahead by the pass distance; the checked return to the racing line is pending.
    Complete,
    /// The pass was given up; keeping the side while overlapping, then back behind the lead.
    Abort,
}

impl EngagementPhase {
    /// Attack, Alongside, Complete or Abort: the attack path is owned by the engagement.
    pub fn in_attack(self) -> bool {
        matches!(
            self,
            EngagementPhase::Attack
                | EngagementPhase::Alongside
                | EngagementPhase::Complete
                | EngagementPhase::Abort
        )
    }
}

/// The source of the measured advantage `A` an attack committed on (a label for counters and
/// fixtures; there is no separate trigger path).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttackKind {
    /// `A_str >= A_cor`: the held surplus behind the lead.
    Straight,
    /// `A_cor > A_str`: the realised closing in the corners.
    Braking,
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
#[derive(Clone, Copy, Debug, Default, PartialEq)]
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
    /// Attacks started (Pressure to Attack).
    pub attack_entries: u32,
    /// Attacks committed with the label `Straight` (`A_str >= A_cor`).
    pub attack_straight_entries: u32,
    /// Attacks committed with the label `Braking` (`A_cor > A_str`).
    pub attack_braking_entries: u32,
    /// Times Alongside was entered.
    pub alongside_entries: u32,
    /// Completed passes: the checked return after Complete was issued.
    pub completions: u32,
    /// Times Abort was entered.
    pub aborts: u32,
    /// Attacks ended without a checked return because a higher-priority lateral owner took
    /// over (Avoidance or Blue Flag).
    pub attacks_suppressed: u32,
    /// Attacks ended without a checked return because the opponent or the view was lost.
    pub attacks_lost: u32,
    /// Ticks in Attack.
    pub attack_ticks: u32,
    /// Ticks in Alongside.
    pub alongside_ticks: u32,
    /// Ticks on which a checked return was refused (gate G, gate T or a moving path).
    pub return_blocked_ticks: u32,
    /// Commit evaluations refused for gate G (`geometry`): the furthest check any side reached.
    pub side_blocked_geometry: u32,
    /// Commit evaluations refused for gate T (`traffic`): the furthest check any side reached.
    pub side_blocked_traffic: u32,
    /// Commit evaluations refused because the bumper gap was outside the tow (`not_in_tow`).
    pub refused_not_in_tow: u32,
    /// Commit evaluations refused because the advantage `A` was below `A_MIN_MPS`
    /// (`no_advantage`).
    pub refused_no_advantage: u32,
    /// Commit evaluations refused by the commit window (`window`).
    pub refused_window: u32,
    /// Commit evaluations refused because the corner cannot hold two cars (`not_two_wide`).
    pub refused_not_two_wide: u32,
    /// Commit evaluations refused because committing would demand braking
    /// (`bailout_infeasible`: `v_X < v`).
    pub refused_bailout_infeasible: u32,
    /// Exit setups entered (redesign Amendment 1).
    pub setup_entries: u32,
    /// Exit setups that ended without a commit within `T_EXIT_COMMIT_S` of C0's exit.
    pub setup_expired: u32,
    /// Setup evaluations refused because C1 cannot hold two cars.
    pub refused_setup_not_two_wide: u32,
    /// Ticks on which the conflict bound `v_X` was the binding speed limit.
    pub v_x_binding_ticks: u32,
    /// The smallest bumper gap to the opponent [m] over the ticks of an Abort with less than a
    /// half-car overlap on which the bodies overlap laterally (`None` without such a tick).
    pub abort_min_gap_m: Option<f64>,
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
    /// was not binding, last 20 s [m/s] (0 without a sample). A measurement only.
    pub c_corner: f64,
    /// The lateral target offset the engagement asks for this tick (from the reference
    /// line [m]); `None` when it asks for nothing.
    pub target_offset: Option<f64>,
    /// The trigger of the current attack, if one is running.
    pub attack_kind: Option<AttackKind>,
    /// The setup's extra desired gap in force [m] (0 outside the approach to C0's exit).
    pub setup_extra_gap_m: f64,
    /// `A_str`: the held surplus over the last second of Assess/Pressure (`None` until the second
    /// is full) [m/s].
    pub a_str: Option<f64>,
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
/// Scan step of the corner detection [m] (the Planner's `HORIZON_STEP_M`).
const STRAIGHT_STEP_M: f64 = 5.0;
/// A drop of the speed profile over one scan step larger than this marks a corner [m/s]
/// (numerical tolerance only).
const BRAKE_DROP_EPS_MPS: f64 = 1.0e-6;
/// Floor of the profile speed used for the corner time [m/s].
const STRAIGHT_SPEED_FLOOR_MPS: f64 = 1.0;

/// The attack needs the bumper gap within this much of the desired gap (the tow) [m].
pub const TOW_MARGIN_M: f64 = 5.0;
/// Measured advantage `A = max(A_str, A_cor)` at or above which an attack may commit [m/s].
pub const A_MIN_MPS: f64 = 1.0;
/// Ticks of the `A_str` measurement (1 s).
pub const CLOSING_1S_TICKS: usize = 60;
/// The next braking point must be at least this many seconds away, beyond the transition, to
/// commit [s].
pub const T_COMMIT_MIN_S: f64 = 1.0;
/// The exit setup starts when the ego is within this many seconds of the braking point of the
/// next corner C0 (redesign Amendment 1) [s].
pub const T_SETUP_S: f64 = 4.0;
/// The setup's extra desired gap is this fraction of `A_cor t_C0` (the closing the ego expects
/// to make in C0) [-].
pub const SETUP_FRACTION: f64 = 0.8;
/// Largest extra desired gap of the setup [m].
pub const G_SETUP_MAX_EXTRA_M: f64 = 20.0;
/// The exit commit is allowed this long after the exit of C0 [s].
pub const T_EXIT_COMMIT_S: f64 = 3.0;
/// Ticks of the `closing_05` measurement (0.5 s): the mean of `v - v_opponent` the setup-widened
/// tow test of the exit commit reads (redesign Amendment 2).
pub const T_CLOSE_TICKS: usize = 30;
/// Minimum Attack dwell in Pressure at aggression 0 [s]; it falls by `1.0 s * aggression`.
pub const ATTACK_DWELL_BASE_S: f64 = 1.5;
/// Aggression span of the Attack dwell [s].
pub const ATTACK_DWELL_SPAN_S: f64 = 1.0;
/// The pass is complete when the ego is ahead by the half lengths plus this [m].
pub const COMPLETE_MARGIN_M: f64 = 3.0;
/// After an Abort the ego returns behind the lead once the lead is this much beyond the half
/// lengths ahead [m].
pub const ABORT_RETURN_MARGIN_M: f64 = 2.0;
/// Gate T of the checked return ignores a car this far beyond the half lengths ahead of the
/// ego (Amendment 3) [m].
pub const RETURN_AHEAD_MARGIN_M: f64 = 2.0;
/// Ticks of the dwell after an Abort return before Pressure resumes (3 s).
pub const ABORT_DWELL_TICKS: u64 = 180;
/// Minimum Attack dwell in Pressure [ticks] for `aggression` (clamped to 0..1).
pub fn attack_dwell_ticks(aggression: f64) -> u64 {
    let s = ATTACK_DWELL_BASE_S - ATTACK_DWELL_SPAN_S * aggression.clamp(0.0, 1.0);
    (s / SIM_DT).round() as u64
}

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

/// What the attack reads beyond the Pressure inputs. All of it is already available to the
/// Driver. `None` in [`EngagementInput`] switches the attack off (the Pressure machine alone).
pub(crate) struct AttackEnv<'a> {
    pub corridor: &'a Corridor,
    pub trajectory: &'a Trajectory,
    pub envelope: &'a PerformanceEnvelope,
    pub reaction_time: f64,
    pub aggression: f64,
    /// The Pressure law's time gap `h` [s].
    pub pressure_h: f64,
    pub ego_half_length: f64,
    pub ego_half_width: f64,
    /// The scenario's lateral target offset the checked return goes back to [m].
    pub scenario_offset: f64,
    /// The Planner's current lateral path and owner (after the blue-flag step).
    pub lateral: Option<(PathOwner, LateralPath)>,
    /// The view of this tick is the fresh complete one, not a held, dead-reckoned one.
    pub view_fresh: bool,
    /// The lead model of the predictive safety layer (pace, anomaly flags) and the profile,
    /// envelope and trajectory it predicts with: the conflict bound `v_X` reads it.
    pub pred: &'a PredictCtx<'a>,
    /// The ego's deliverable braking `a_b` [m/s^2] (ADR-0012).
    pub a_brake: f64,
    /// `tau`: the perception delay plus the pedal lag [s].
    pub tau: f64,
}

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
    /// ([`crate::Planner::gap_speeds`]). `v_free` is the free target the advantage `A_str`
    /// measures the held surplus against.
    pub gap_speeds: (f64, f64),
    /// The binding limiter of the previous tick was the latched opponent's bound
    /// (`v_P`/`v_S`/`v_G`): the minimum of the safety bound and the gap regulation was below
    /// `v_free` and came from the opponent.
    pub opp_bound: bool,
    /// Race-public timing: whether the car with this id has confirmed fewer laps than the
    /// ego. Engagement never targets such an opponent.
    pub opponent_laps_down: &'a dyn Fn(u32) -> bool,
    /// The attack's inputs, or `None` for Assess/Pressure only.
    pub attack: Option<AttackEnv<'a>>,
}

/// What the Driver applies for the next tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pressure {
    /// The latched opponent.
    pub opponent: u32,
}

/// The running attack: the target line and the abort bookkeeping.
#[derive(Clone, Copy, Debug)]
struct AttackState {
    kind: AttackKind,
    /// Offset from the reference line the attack holds [m].
    offset: f64,
    /// Distance still to travel to the conflict station (the abort station) [m]; the station is
    /// reached at `<= 0`.
    abort_remaining: f64,
    /// The conflict station `s_x` (wrapped) [m].
    s_x: f64,
    /// The conflict bound `v_X` is armed (see the module documentation).
    armed: bool,
    /// Station of the previous attack tick (wrapped) [m].
    last_s: f64,
    /// Tick on which the checked return after an Abort was issued.
    returned_at: Option<u64>,
}

/// How a setup ended (read-only reporting, redesign Amendment 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupOutcome {
    /// Still running.
    Open,
    /// The exit commit started an attack.
    Committed,
    /// The exit commit window ran out.
    Expired,
    /// Pressure ended (suppression, calm, belief lost) before an outcome.
    Dropped,
}

/// One setup, for reporting only (it affects no behaviour).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SetupRecord {
    /// Decision tick of the entry.
    pub entry_tick: u64,
    /// The extra desired gap `e_setup` [m].
    pub extra_m: f64,
    /// Bumper gap to the opponent when the ego passed C0's braking point [m].
    pub gap_at_brake: Option<f64>,
    /// Bumper gap to the opponent when the ego reached C0's exit [m].
    pub gap_at_exit: Option<f64>,
    /// `closing_05` when the ego reached C0's exit [m/s] (`None` until 0.5 s of samples).
    pub closing_at_exit: Option<f64>,
    /// How it ended.
    pub outcome: SetupOutcome,
}

/// The exit setup (redesign Amendment 1).
#[derive(Clone, Copy, Debug)]
struct SetupState {
    /// Extra desired gap until C0's braking point [m] (fixed at the entry); the exit commit's
    /// widened tow test reads it too.
    extra_m: f64,
    /// Distance still to travel to C0's braking point [m] (the extra gap applies while > 0).
    brake_remaining: f64,
    /// Distance still to travel to C0's exit [m].
    exit_remaining: f64,
    /// Station of the previous setup tick (wrapped) [m].
    last_s: f64,
    /// Tick on which C0's exit was reached (the exit commit window runs from it).
    exit_tick: Option<u64>,
}

/// The per-driver engagement state machine (attacker Assess, Pressure and attack).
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
    /// The held surplus `max(v_free - v, 0)` of the last [`CLOSING_1S_TICKS`] ticks of
    /// Assess/Pressure on which the opponent's bound was binding (0 on the others).
    surplus: VecDeque<f64>,
    /// The running attack (a belief in an attack phase has one).
    attack: Option<AttackState>,
    /// The exit setup (a Pressure sub-state).
    setup: Option<SetupState>,
    /// Reporting only: one record per setup (the last is the running one while `setup` is
    /// `Some`).
    setup_log: Vec<SetupRecord>,
    /// `v - v_opponent` of the last [`T_CLOSE_TICKS`] ticks of Assess/Pressure (`closing_05`).
    closing: VecDeque<f64>,
    /// The lateral target offset asked for this tick.
    target: Option<f64>,
    /// Partition points of gate G, built on first use.
    table: Option<KnotTable>,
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
            surplus: VecDeque::with_capacity(CLOSING_1S_TICKS),
            attack: None,
            setup: None,
            setup_log: Vec::new(),
            closing: VecDeque::with_capacity(T_CLOSE_TICKS),
            target: None,
            table: None,
        }
    }

    pub(crate) fn belief(&self) -> Option<EngagementBelief> {
        self.belief
    }

    /// The lateral target offset (from the reference line) asked for on the latest step.
    pub(crate) fn target_offset(&self) -> Option<f64> {
        self.target
    }

    pub(crate) fn status(&self) -> EngagementStatus {
        EngagementStatus {
            belief: self.belief,
            counters: self.counters,
            held_up_fraction: self.held_up.bound_fraction(),
            calm_ticks: self.calm_ticks,
            c_corner: self.c_corner,
            target_offset: self.target,
            attack_kind: self.attack.map(|a| a.kind),
            setup_extra_gap_m: self.setup_extra_gap(),
            a_str: self.a_str(),
        }
    }

    /// Forgets the belief and everything derived from it, without counting a drop.
    fn clear_belief(&mut self) {
        self.belief = None;
        self.follow = None;
        self.held_up.clear();
        self.corner_closing.clear();
        self.surplus.clear();
        self.closing.clear();
        self.c_corner = 0.0;
        self.lost_since = None;
        self.calm_ticks = 0;
        self.attack = None;
        self.end_setup(SetupOutcome::Dropped);
    }

    fn drop_belief(&mut self) {
        if self.belief.is_some() {
            self.counters.beliefs_dropped = self.counters.beliefs_dropped.saturating_add(1);
            if self.attack.is_some() {
                self.counters.attacks_lost = self.counters.attacks_lost.saturating_add(1);
            }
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
    /// next interaction law, if any; the lateral target is [`Self::target_offset`].
    pub(crate) fn step(&mut self, i: &EngagementInput<'_>) -> Option<Pressure> {
        self.target = None;
        // The setup is a Pressure sub-state: any other phase (or no belief) ends it.
        if self
            .belief
            .is_none_or(|b| b.phase != EngagementPhase::Pressure)
        {
            self.end_setup(SetupOutcome::Dropped);
        }
        if i.suppressed {
            self.counters.suppressed_ticks = self.counters.suppressed_ticks.saturating_add(1);
            self.calm_ticks = 0;
            if self.belief.is_some_and(|b| b.phase.in_attack()) {
                // A higher-priority lateral owner took over: the attack ends here, the
                // side clearance of the Driver is the safeguard of the release.
                self.counters.attacks_suppressed =
                    self.counters.attacks_suppressed.saturating_add(1);
                self.attack = None;
            }
            if self
                .belief
                .is_some_and(|b| b.phase != EngagementPhase::Assess)
            {
                self.set_phase(EngagementPhase::Assess, i.tick);
                // Assess starts a fresh persistence window.
                self.lost_since = None;
                self.surplus.clear();
                self.closing.clear();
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
            // An existing belief keeps its opponent: in Pressure and the attack phases always,
            // in Assess unless the Following lead is a different car.
            Some(b)
                if b.phase != EngagementPhase::Assess
                    || nearest.is_none_or(|n| n.id == b.opponent) =>
            {
                let attacking = b.phase.in_attack();
                let tracked = i.view.car(b.opponent, track).filter(|c| {
                    if attacking {
                        // The pass moves the opponent from ahead to behind.
                        c.ds.abs() <= OPPONENT_RANGE_M
                    } else {
                        c.ds > 0.0 && c.ds <= OPPONENT_RANGE_M
                    }
                });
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
                if !attacking {
                    self.held_up.push(bound_now);
                }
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
                        self.surplus.clear();
                        self.closing.clear();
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
        if !phase.in_attack() {
            if self.surplus.len() == CLOSING_1S_TICKS {
                self.surplus.pop_front();
            }
            if self.closing.len() == T_CLOSE_TICKS {
                self.closing.pop_front();
            }
            self.closing.push_back(v - opponent.s_dot);
            self.surplus.push_back(if i.opp_bound {
                (i.gap_speeds.0 - v).max(0.0)
            } else {
                0.0
            });
        }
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
                    None
                } else {
                    self.sample_corner(i, opponent.s_dot, v, bound_now);
                    self.update_setup(i, &opponent, v);
                    // The exit commit is the only commit path.
                    if self.setup.is_some_and(|st| st.exit_tick.is_some()) {
                        self.try_attack(i, &opponent, v, dwell);
                    }
                    // `try_attack` may have entered Attack: the Pressure law stays on.
                    self.pressure_request(true, id)
                }
            }
            EngagementPhase::Attack
            | EngagementPhase::Alongside
            | EngagementPhase::Complete
            | EngagementPhase::Abort => self.attack_step(i, &opponent),
        }
    }

    fn pressure_request(&self, in_pressure: bool, opponent: u32) -> Option<Pressure> {
        in_pressure.then_some(Pressure { opponent })
    }

    /// Samples the closing speed of Pressure corner ticks on which the regulation is not
    /// binding and updates `c_corner` (a measurement; it changes no gap).
    fn sample_corner(&mut self, i: &EngagementInput<'_>, v_opponent: f64, v: f64, bound: bool) {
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
    }

    /// `A_str`: the mean held surplus over the last second, once it holds 1 s.
    fn a_str(&self) -> Option<f64> {
        (self.surplus.len() == CLOSING_1S_TICKS)
            .then(|| self.surplus.iter().sum::<f64>() / CLOSING_1S_TICKS as f64)
    }

    /// The setup's extra desired gap [m] while the ego approaches C0's braking point; 0
    /// otherwise (Amendment 2: from the braking point on the desired gap is the normal one).
    pub(crate) fn setup_extra_gap(&self) -> f64 {
        match (self.belief, self.setup) {
            (Some(b), Some(st))
                if b.phase == EngagementPhase::Pressure
                    && st.exit_tick.is_none()
                    && st.brake_remaining > 0.0 =>
            {
                st.extra_m
            }
            _ => 0.0,
        }
    }

    /// `closing_05`: the mean of `v - v_opponent` over the last [`T_CLOSE_TICKS`] ticks, once it
    /// holds that many.
    fn closing_05(&self) -> Option<f64> {
        (self.closing.len() == T_CLOSE_TICKS)
            .then(|| self.closing.iter().sum::<f64>() / T_CLOSE_TICKS as f64)
    }

    /// Reporting only: every setup so far (the last may be running).
    pub(crate) fn setup_log(&self) -> &[SetupRecord] {
        &self.setup_log
    }

    /// Ends the running setup (if any) with `outcome` in the report.
    fn end_setup(&mut self, outcome: SetupOutcome) {
        if self.setup.take().is_some() {
            if let Some(r) = self.setup_log.last_mut() {
                if r.outcome == SetupOutcome::Open {
                    r.outcome = outcome;
                }
            }
        }
    }

    /// One step of the exit setup (module documentation): entry, progress to C0's exit, and
    /// expiry of the exit commit window.
    fn update_setup(&mut self, i: &EngagementInput<'_>, opp: &PerceivedCar, v: f64) {
        let Some(env) = i.attack.as_ref() else {
            self.end_setup(SetupOutcome::Dropped);
            return;
        };
        let track = i.track;
        let s = track.wrap_s(i.perceived.s);
        if let Some(mut st) = self.setup {
            match st.exit_tick {
                None => {
                    let advance = track.signed_delta_s(st.last_s, s);
                    let gap = bumper_gap(opp, env.ego_half_length);
                    let was_before_brake = st.brake_remaining > 0.0;
                    st.brake_remaining -= advance;
                    st.exit_remaining -= advance;
                    st.last_s = s;
                    if was_before_brake && st.brake_remaining <= 0.0 {
                        if let Some(r) = self.setup_log.last_mut() {
                            r.gap_at_brake = Some(gap);
                        }
                    }
                    if st.exit_remaining <= 0.0 {
                        st.exit_tick = Some(i.tick);
                        let closing = self.closing_05();
                        if let Some(r) = self.setup_log.last_mut() {
                            r.gap_at_exit = Some(gap);
                            r.closing_at_exit = closing;
                        }
                    }
                    self.setup = Some(st);
                }
                Some(at) => {
                    let window = (T_EXIT_COMMIT_S / SIM_DT).round() as u64;
                    if i.tick.saturating_sub(at) >= window {
                        // Nothing was admitted: back to plain Pressure, the dwell restarts.
                        self.end_setup(SetupOutcome::Expired);
                        self.counters.setup_expired = self.counters.setup_expired.saturating_add(1);
                        self.set_phase(EngagementPhase::Pressure, i.tick);
                    }
                }
            }
            return;
        }
        // Entry: the corner advantage, the next corner C0 close, the corner after it two wide.
        let a_cor = self.c_corner;
        if a_cor < A_MIN_MPS {
            return;
        }
        let ahead = braking_ahead(track, i.speed_profile, s);
        let (Some(d_start), Some(d_end)) = (ahead.start, ahead.end) else {
            return;
        };
        if ahead.in_zone || d_start > v * T_SETUP_S {
            return;
        }
        let c0 = corner_ahead(track, env.trajectory, s, d_start, d_end);
        let s1 = track.wrap_s(s + c0.exit);
        let a1 = braking_ahead(track, i.speed_profile, s1);
        let (Some(d1_start), Some(d1_end)) = (a1.start, a1.end) else {
            return;
        };
        let c1 = corner_ahead(track, env.trajectory, s1, d1_start, d1_end);
        let (_, opp_hw) = projected_half_extents(opp.half_length, opp.half_width, opp.yaw_rel);
        let needed = two_wide_width(env.ego_half_width, opp_hw, SIDE_CLEARANCE_M);
        let width = |x: f64| {
            let (right, left) = env.corridor.limit_bounds(x);
            left - right
        };
        if !two_wide_ok(
            track,
            s,
            c0.exit + d1_start,
            c0.exit + c1.exit,
            needed,
            &width,
        ) {
            self.counters.refused_setup_not_two_wide =
                self.counters.refused_setup_not_two_wide.saturating_add(1);
            return;
        }
        let t_c0 = corner_time(track, i.speed_profile, track.wrap_s(s + d_start)).unwrap_or(0.0);
        let extra_m = (SETUP_FRACTION * a_cor * t_c0).min(G_SETUP_MAX_EXTRA_M);
        self.setup = Some(SetupState {
            extra_m,
            brake_remaining: d_start,
            exit_remaining: c0.exit,
            last_s: s,
            exit_tick: None,
        });
        self.setup_log.push(SetupRecord {
            entry_tick: i.tick,
            extra_m,
            gap_at_brake: None,
            gap_at_exit: None,
            closing_at_exit: None,
            outcome: SetupOutcome::Open,
        });
        self.counters.setup_entries = self.counters.setup_entries.saturating_add(1);
    }

    /// The conflict bound request while `v_X` is armed (a committed pass is running).
    pub(crate) fn conflict(&self) -> Option<ConflictReq> {
        let (b, st) = (self.belief?, self.attack?);
        st.armed.then_some(ConflictReq {
            opp_id: b.opponent,
            s_x: st.s_x,
        })
    }

    /// Counts a tick on which the conflict bound was the binding speed limit.
    pub(crate) fn note_v_x_binding(&mut self) {
        self.counters.v_x_binding_ticks = self.counters.v_x_binding_ticks.saturating_add(1);
    }

    /// Runs `f` with the gate context of the ego (the knot table is built once).
    fn with_ctx<R>(
        &mut self,
        i: &EngagementInput<'_>,
        env: &AttackEnv<'_>,
        f: impl FnOnce(&GeometryCtx<'_>) -> R,
    ) -> R {
        let table = self
            .table
            .take()
            .unwrap_or_else(|| KnotTable::for_corridor(i.track, env.corridor));
        let ctx = GeometryCtx::from_table(
            i.track,
            env.corridor,
            env.trajectory,
            env.envelope,
            2.0 * env.ego_half_length,
            2.0 * env.ego_half_width,
            &table,
        );
        let out = f(&ctx);
        self.table = Some(table);
        out
    }

    /// The commit (module documentation, §2.2 of the redesign). Enters Attack with the first
    /// side that passes every check; the lateral target is then the side's offset. A refusal is
    /// counted by its reason and does not start the dwell.
    fn try_attack(&mut self, i: &EngagementInput<'_>, opp: &PerceivedCar, v: f64, dwell: u64) {
        let Some(env) = i.attack.as_ref() else {
            return;
        };
        if !env.view_fresh || dwell < attack_dwell_ticks(env.aggression) {
            return;
        }
        let track = i.track;
        let s = track.wrap_s(i.perceived.s);
        // The Planner can only start a path when none is moving.
        let q_hold = match env.lateral {
            None => 0.0,
            Some((_, p)) if p.is_complete(track, s) => p.target(),
            Some(_) => return,
        };
        // (1) In the tow: `g_des + 5 m`, or, from the setup, `g_des + e_setup + 5 m` while the
        // measured closing over the last 0.5 s is at least `A_MIN_MPS` (redesign Amendment 2).
        let gap = bumper_gap(opp, env.ego_half_length);
        let g_des = D0_M + env.pressure_h * v;
        let e_setup = self.setup.map_or(0.0, |st| st.extra_m);
        let closing_05 = self.closing_05();
        let in_tow = gap > 0.0
            && (gap <= g_des + TOW_MARGIN_M
                || (gap <= g_des + e_setup + TOW_MARGIN_M
                    && closing_05.is_some_and(|c| c >= A_MIN_MPS)));
        if !in_tow {
            self.counters.refused_not_in_tow = self.counters.refused_not_in_tow.saturating_add(1);
            return;
        }
        // (2) The measured advantage `A = max(A_str, A_cor)`; its larger source is the label.
        let a_str = self.a_str();
        let a_cor = self.c_corner;
        let advantage = a_str.map_or(0.0, |a| a.max(a_cor));
        if a_str.is_none() || advantage < A_MIN_MPS {
            self.counters.refused_no_advantage =
                self.counters.refused_no_advantage.saturating_add(1);
            return;
        }
        let kind = if a_str.is_some_and(|a| a >= a_cor) {
            AttackKind::Straight
        } else {
            AttackKind::Braking
        };
        // (3) The commit window: not in a braking zone, the next braking point in reach.
        let ahead = braking_ahead(track, i.speed_profile, s);
        let (Some(d_start), Some(d_end)) = (ahead.start, ahead.end) else {
            self.counters.refused_window = self.counters.refused_window.saturating_add(1);
            return;
        };
        if ahead.in_zone {
            self.counters.refused_window = self.counters.refused_window.saturating_add(1);
            return;
        }
        // Side available: the inside of the next corner first, then the other side.
        let corner = corner_ahead(track, env.trajectory, s, d_start, d_end);
        let order = if corner.inside_sign < 0.0 {
            [-1.0, 1.0]
        } else {
            [1.0, -1.0]
        };
        let (_, opp_hw) = projected_half_extents(opp.half_length, opp.half_width, opp.yaw_rel);
        let required = env.ego_half_width + opp_hw + SIDE_CLEARANCE_M;
        let s_lead = track.wrap_s(s + opp.ds);
        let span = (corner.exit + HOLD_PROBE_M).min(SPAN_MAX_M);
        let d_to = corner.exit + HOLD_PROBE_M;
        let snapshot = i.view.snapshot().without_car(opp.id);
        let mut worst = Refusal::None;
        let mut chosen = None;
        for sign in order {
            let offset = attack_offset(env.trajectory, track, s_lead, opp.t, sign, required);
            let l_trans =
                offset_transition_length(offset - q_hold, v, env.reaction_time, env.envelope);
            if d_start < l_trans + v * T_COMMIT_MIN_S {
                worst = worst.max(Refusal::Window);
                continue;
            }
            let path = OffsetPath {
                start_s: s,
                start_offset: q_hold,
                target: offset,
                l_trans,
            };
            let length = span.max(l_trans + HOLD_PROBE_M);
            let geometry = self.with_ctx(i, env, |ctx| {
                attack_geometry_ok(
                    ctx,
                    v,
                    &|x| i.speed_profile.v_at(track.wrap_s(x)),
                    &path,
                    s,
                    length,
                    l_trans + HOLD_PROBE_M,
                )
            });
            if !geometry {
                worst = worst.max(Refusal::Geometry);
                continue;
            }
            let traffic = self.with_ctx(i, env, |ctx| {
                traffic_ok(
                    ctx,
                    &snapshot,
                    &path,
                    s,
                    v,
                    l_trans + HOLD_PROBE_M,
                    env.reaction_time,
                )
            });
            if !traffic {
                worst = worst.max(Refusal::Traffic);
                continue;
            }
            // (5) The conflict station: where the realised attack line meets the lead's
            // expected line (the corridor-clamped racing line shifted by the lead's lateral
            // offset); the end of the corner and its probe when it never does.
            let t_shift = opp.t - env.trajectory.t_at(s_lead);
            let t_attack = |x: f64| {
                clamp_target(
                    env.corridor,
                    Some(env.ego_half_width),
                    x,
                    env.trajectory.t_at(x) + path.dt(track, x),
                )
            };
            let t_lead = |x: f64| {
                env.corridor
                    .clamp_limits(x, env.trajectory.t_at(x) + t_shift)
            };
            let d_x = conflict_station(track, s, d_start, d_to, required, &t_attack, &t_lead);
            // (6) Two wide from the conflict station to the corner exit (track limits).
            let needed = two_wide_width(env.ego_half_width, opp_hw, SIDE_CLEARANCE_M);
            let width = |x: f64| {
                let (right, left) = env.corridor.limit_bounds(x);
                left - right
            };
            if !two_wide_ok(track, s, d_x, corner.exit, needed, &width) {
                worst = worst.max(Refusal::NotTwoWide);
                continue;
            }
            // (7) Bail-out feasible: `v_X` now never demands braking.
            let s_x = track.wrap_s(s + d_x);
            let v_x = conflict_speed(
                env.pred,
                track,
                i.perceived.s,
                env.ego_half_length,
                opp,
                s_x,
                v,
                env.a_brake,
                env.tau,
            );
            if v_x < v {
                worst = worst.max(Refusal::Bailout);
                continue;
            }
            chosen = Some((offset, d_x, s_x));
            break;
        }
        let Some((offset, d_x, s_x)) = chosen else {
            let c = &mut self.counters;
            let n = match worst {
                Refusal::None => return,
                Refusal::Window => &mut c.refused_window,
                Refusal::Geometry => &mut c.side_blocked_geometry,
                Refusal::Traffic => &mut c.side_blocked_traffic,
                Refusal::NotTwoWide => &mut c.refused_not_two_wide,
                Refusal::Bailout => &mut c.refused_bailout_infeasible,
            };
            *n = n.saturating_add(1);
            return;
        };
        self.attack = Some(AttackState {
            kind,
            offset,
            abort_remaining: d_x,
            s_x,
            armed: true,
            last_s: s,
            returned_at: None,
        });
        self.set_phase(EngagementPhase::Attack, i.tick);
        self.end_setup(SetupOutcome::Committed);
        self.counters.attack_entries = self.counters.attack_entries.saturating_add(1);
        match kind {
            AttackKind::Straight => {
                self.counters.attack_straight_entries =
                    self.counters.attack_straight_entries.saturating_add(1);
            }
            AttackKind::Braking => {
                self.counters.attack_braking_entries =
                    self.counters.attack_braking_entries.saturating_add(1);
            }
        }
        self.target = Some(offset);
    }

    /// The checked return to the scenario offset: gate G and gate T (every car, the passed
    /// or overtaken one included) for the return path from where the Planner holds the
    /// attack line. `true` when the engagement may release its target now.
    fn checked_return(&mut self, i: &EngagementInput<'_>, env: &AttackEnv<'_>) -> bool {
        let track = i.track;
        let s = track.wrap_s(i.perceived.s);
        let v = i.perceived.speed.max(0.0);
        let q_hold = match env.lateral {
            // Nothing is being held: there is nothing to return from.
            None => return true,
            Some((_, p)) if p.is_complete(track, s) => p.target(),
            // A path is still moving: the Planner would ignore a new target.
            Some(_) => return false,
        };
        if (q_hold - env.scenario_offset).abs() < 1e-9 {
            return true;
        }
        let l_ret = offset_transition_length(
            env.scenario_offset - q_hold,
            v,
            env.reaction_time,
            env.envelope,
        );
        let path = OffsetPath {
            start_s: s,
            start_offset: q_hold,
            target: env.scenario_offset,
            l_trans: l_ret,
        };
        let length = l_ret + HOLD_PROBE_M;
        // Amendment 3: a car entirely ahead of the ego (by the projected half lengths plus
        // 2 m, at the ego's time) is ordinary following once the ego is back in its path;
        // gate T keeps the cars alongside or behind.
        let age = i.view.snapshot().age_ticks().unwrap_or(0) as f64 * SIM_DT;
        let snapshot = i.view.snapshot().without_cars_where(|c| {
            let (hl, _) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
            let ds = track.signed_delta_s(s, c.s + c.speed * age);
            ds >= env.ego_half_length + hl + RETURN_AHEAD_MARGIN_M
        });
        self.with_ctx(i, env, |ctx| {
            attack_geometry_ok(
                ctx,
                v,
                &|x| i.speed_profile.v_at(track.wrap_s(x)),
                &path,
                s,
                length,
                0.0,
            ) && traffic_ok(ctx, &snapshot, &path, s, v, length, env.reaction_time)
        })
    }

    /// One step of Attack, Alongside, Complete or Abort.
    fn attack_step(&mut self, i: &EngagementInput<'_>, opp: &PerceivedCar) -> Option<Pressure> {
        let (Some(env), Some(mut st)) = (i.attack.as_ref(), self.attack) else {
            // An attack phase without its inputs cannot continue.
            self.drop_belief();
            return None;
        };
        let track = i.track;
        let s = track.wrap_s(i.perceived.s);
        let advance = track.signed_delta_s(st.last_s, s);
        st.abort_remaining -= advance;
        st.last_s = s;
        let (opp_hl, opp_hw) = projected_half_extents(opp.half_length, opp.half_width, opp.yaw_rel);
        let sum_hl = env.ego_half_length + opp_hl;
        let hl_min = env.ego_half_length.min(opp.half_length);
        let ds = opp.ds;
        let mut phase = self.belief.map_or(EngagementPhase::Attack, |b| b.phase);

        // The conflict bound `v_X`: waived while at least a half-car overlapped, re-armed only
        // at a positive bumper gap (`ds > sum_hl`); never again after Complete or once the
        // Abort's checked return has released the target.
        if st.returned_at.is_some()
            || phase == EngagementPhase::Complete
            || (st.armed && ds <= sum_hl - hl_min)
        {
            st.armed = false;
        } else if !st.armed && ds > sum_hl {
            st.armed = true;
        }

        // Ahead by the pass distance: Complete, from Attack, Alongside or Abort.
        if phase != EngagementPhase::Complete && ds <= -(sum_hl + COMPLETE_MARGIN_M) {
            phase = EngagementPhase::Complete;
            self.set_phase(phase, i.tick);
            st.armed = false;
        }
        match phase {
            EngagementPhase::Attack | EngagementPhase::Alongside => {
                if phase == EngagementPhase::Attack {
                    self.counters.attack_ticks = self.counters.attack_ticks.saturating_add(1);
                    if ds <= sum_hl {
                        phase = EngagementPhase::Alongside;
                        self.set_phase(phase, i.tick);
                        self.counters.alongside_entries =
                            self.counters.alongside_entries.saturating_add(1);
                    }
                } else {
                    self.counters.alongside_ticks = self.counters.alongside_ticks.saturating_add(1);
                }
                // An anomalous opponent ends the pass at once. At the conflict station, and
                // every tick after it: abort unless Complete (above) or at least a half-car
                // overlap holds.
                let anomalous = env.pred.model.is_anomalous(opp.id);
                if anomalous || (st.abort_remaining <= 0.0 && ds > sum_hl - hl_min) {
                    phase = EngagementPhase::Abort;
                    self.set_phase(phase, i.tick);
                    self.counters.aborts = self.counters.aborts.saturating_add(1);
                }
                self.target = Some(st.offset);
            }
            EngagementPhase::Complete => {
                if self.checked_return(i, env) {
                    self.counters.completions = self.counters.completions.saturating_add(1);
                    self.clear_belief();
                    return None;
                }
                self.counters.return_blocked_ticks =
                    self.counters.return_blocked_ticks.saturating_add(1);
                self.target = Some(st.offset);
            }
            EngagementPhase::Abort => {
                if let Some(at) = st.returned_at {
                    // Returned behind the lead: the dwell, then Pressure again.
                    if i.tick.saturating_sub(at) >= ABORT_DWELL_TICKS {
                        self.set_phase(EngagementPhase::Pressure, i.tick);
                        self.attack = None;
                        self.held_up.clear();
                        self.surplus.clear();
                        self.closing.clear();
                        self.calm_ticks = 0;
                        return self.pressure_request(true, opp.id);
                    }
                } else if ds >= sum_hl + ABORT_RETURN_MARGIN_M {
                    // Behind the lead by the return margin: the checked return to the lead's
                    // line, gate T included.
                    if self.checked_return(i, env) {
                        st.returned_at = Some(i.tick);
                        st.armed = false;
                    } else {
                        self.counters.return_blocked_ticks =
                            self.counters.return_blocked_ticks.saturating_add(1);
                        self.target = Some(st.offset);
                    }
                } else {
                    // Still overlapping the lead (or not yet behind the return point): keep the
                    // side. No offset is ever held across a changing reference.
                    self.target = Some(st.offset);
                }
            }
            EngagementPhase::Assess | EngagementPhase::Pressure => {}
        }
        let lateral_overlap = (i.perceived.t - opp.t).abs() < env.ego_half_width + opp_hw;
        if phase == EngagementPhase::Abort && ds > sum_hl - hl_min && lateral_overlap {
            // Not half-overlapped in an Abort, on a tick where the bodies overlap laterally (a
            // car beside the other on its own line has no bumper gap to speak of; redesign
            // Amendment 1 item 4): the realised bumper gap to the opponent.
            let g = ds - sum_hl;
            let m = &mut self.counters.abort_min_gap_m;
            *m = Some(m.map_or(g, |x| x.min(g)));
        }
        self.attack = Some(st);
        self.pressure_request(phase != EngagementPhase::Complete, opp.id)
    }
}

/// The furthest commit check a side reached before it was refused (for the counters).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Refusal {
    None,
    Window,
    Geometry,
    Traffic,
    NotTwoWide,
    Bailout,
}

fn phase_is_pressure(b: Option<EngagementBelief>) -> bool {
    b.is_some_and(|b| b.phase == EngagementPhase::Pressure)
}

#[cfg(test)]
mod attack_tests;
#[cfg(test)]
mod tests;
