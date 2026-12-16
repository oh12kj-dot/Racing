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
//! * **Pair gap law and expectation** (Phase 5 GT-style design, G1/G2): behind the latched,
//!   non-anomalous opponent the desired gap is `d0 + h_pair v` with `h_pair = 0.20 s - 0.10 s r`,
//!   in Pressure, Attack, Alongside and Abort (the machine exposes the pair,
//!   [`EngagementMachine::pair_opponent`]); that one car is expected to brake by the mirror braking
//!   model and kept `d_pair` away in the prediction. Every other car stays under ADR-0012.
//! * **Commit** (A3 as changed by G5, the only commit path): on a power-limited straight with a
//!   felt wake (`cd_mult <= COMMIT_CD_MAX`), the bumper gap in `(0, g_pair + TOW_MARGIN_M]`, the
//!   measured drive `M = max(closing_05, A_str) >= A_MIN_MPS`, `d_start >= l_trans + v
//!   T_COMMIT_MIN` (no upper bound), a side passing gate G and gate T, the conflict station `s_x`,
//!   two wide and a feasible bail-out (the checks of redesign §2.2). The label is `Straight` if
//!   `closing_05 >= A_str`.
//! * **Dive window** (GT Amendment 1): a second commit interval,
//!   `s in [s_brake - v T_DIVE_PRE_S, s_brake + DIVE_FRAC L_brake]` ([`crate::attack::dive_window`]),
//!   in which the straight, felt-wake and not-in-a-braking-zone conditions and the `d_start` window
//!   are replaced by the fit `l_trans + DIVE_FIT_M <= distance to s_x`; the drive also counts the
//!   corner advantage `A_cor`, gate G evaluates the line with no envelope length (the speed adapts
//!   under braking), the conflict scan starts at `max(d_start, l_trans)` and the label is `Braking`.
//!   The tow gap, `M >= 1`, the side, gates G and T, two wide and the bail-out still apply.
//!   The straight interval is unchanged.//! * **Qualifying overlap `Q`** (B1): `ds <= sum_hl - Q_OVERLAP_M` and the bodies laterally
//!   separated by at least the projected half widths. Q waives `v_X` (re-armed at `ds > sum_hl`)
//!   and at `s_x` the attack aborts unless Q or Complete holds.
//! * **`v_X`** ([`crate::predictive::conflict_bound`]): armed from the commit; it restores the
//!   guarantee that leaving the lead's path removes: if the ego is not alongside when the lead
//!   reaches `s_x` it can be behind it there. Waived by Q, disarmed at Complete, once the
//!   Abort's checked return has released the target, and with the belief. An anomalous lead
//!   aborts the pass at once and `v_X` is then the worst-case `v_S`.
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
    attack_geometry_ok, attack_offset, braking_ahead, braking_zone_key, conflict_station,
    corner_ahead, dive_window, power_limited, traffic_ok, two_wide_ok, two_wide_width,
    HOLD_PROBE_M, SPAN_MAX_M,
};
use crate::decision::DriverMode;
use crate::interaction::{bumper_gap, conflict_speed, ConflictReq, D0_M, SIDE_CLEARANCE_M};
use crate::lateral::{GeometryCtx, KnotTable, LateralPath, PathOwner};
use crate::ownership::{self, OwnEgo, OwnInput, OwnPlan, OwnTelemetry, OWN_EVAL_TICKS, PNR_M};
use crate::perception::{PerceivedCar, PerceivedSelf};
use crate::planner::{clamp_target, offset_transition_length, OffsetPath};
use crate::predictive::{PredictCtx, OWN_BRAKING_DECEL_MPS2};
use crate::risk::{pair_k_b, pair_time_gap, q_overlap_attacker_m, two_wide_extra_m, v_x_margin_m};
use crate::traffic_gate::{projected_half_extents, LON_ACCEL_ALLOWANCE};
use crate::traffic_view::TrafficView;
use crate::SIM_DT;
use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_track::Track;
use std::collections::VecDeque;

mod release_pace;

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

/// A2 attribution telemetry (docs/attack-defence-contract.md 2.3): one commit refusal (read-only).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CommitRefusal {
    /// Sim tick.
    pub tick: u64,
    /// The opponent.
    pub opponent: u32,
    /// Station [m] and speed [m/s] of the ego.
    pub s: f64,
    /// Speed [m/s].
    pub v: f64,
    /// 0 not in tow (the gap), 1 no measured advantage, 2 insufficient run.
    pub kind: u8,
    /// Bumper gap [m] and the pair gap `g_pair + TOW_MARGIN_M` [m].
    pub gap: f64,
    /// `g_pair + TOW_MARGIN_M` [m].
    pub gap_limit: f64,
    /// The measured drive `M` [m/s] (NEG_INFINITY when unknown) and the 0.5 s closing.
    pub drive: f64,
    /// `closing_05` [m/s] (NaN when unknown).
    pub closing: f64,
    /// Distance to the next braking point [m] (NaN when none) and whether in a dive window.
    pub d_brake: f64,
    /// Whether a dive window applies.
    pub dive: bool,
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
    /// Ticks on which the pair opponent was bounded with the mirror braking model (G1).
    pub mirror_pair_ticks: u32,
    /// Attacks that reached the qualifying overlap `Q` (B1), once per attack.
    pub q_reached: u32,
    /// Commits taken in the dive window (GT Amendment 1).
    pub dive_entries: u32,
    /// Overtaking v2 6.21: attacks that reached the mirror condition M, once per attack.
    pub m_reached: u32,
    /// Overtaking v2 6.42 SU: set-up commits.
    pub setup_entries: u32,
    /// Overtaking v2 6.42 SU refusals: [zone/gap, heavy/too far, fit, v_ok, geometry/traffic,
    /// two-wide/bail-out].
    pub setup_refusals: [u32; 6],
    /// Overtaking v2 6.42 TI: set-up attacks aborted at the lead's turn-in without M.
    pub aborts_turn_in: u32,
    /// Overtaking v3 G2: set-up commits refused because the dive was not predicted to own the apex
    /// (`no_ownership`).
    pub ownership_refused: u32,
    /// Overtaking v3 G2: Go decisions (dive braking or not), once per attack.
    pub ownership_go: u32,
    /// Overtaking v3 G2: of those, with the dive braking.
    pub ownership_go_dive: u32,
    /// Overtaking v3 G2: no-Go decisions at the braking onset, once per attack.
    pub ownership_no_go: u32,
    /// Overtaking v3 G2: Go attacks given up before the apex.
    pub ownership_give_up: u32,
    /// Overtaking v3 G2: of those, after the point of no return.
    pub ownership_give_up_late: u32,
    /// Overtaking v3 G2 Amendment 3: Position refusals and no-Go decisions whose dive prediction was
    /// in the opponent's path at the window's entry (`offset_insufficient`).
    pub ownership_offset_insufficient: u32,
    /// Overtaking v3 G1: concessions made as a defender (the corner given to a follower on the inside).
    pub concede: u32,
    /// Overtaking v3 G1: concessions released before the exit (the follower predicted behind, or lost).
    pub concede_released: u32,
    /// Overtaking v3 G1: candidates (a follower clear on the inside in the window) not given the corner.
    pub no_concede: u32,
    /// Ticks on which this driver, as a defender, held a room obligation (B2).
    pub room_obligation_ticks: u32,
    /// Ticks on which the body-aware limit bound overrode the room obligation (B2).
    pub room_conflicts: u32,
    /// Ticks on which the conflict bound `v_X` was the binding speed limit.
    pub v_x_binding_ticks: u32,
    /// The smallest bumper gap to the opponent [m] over the ticks of an Abort with less than a
    /// half-car overlap on which the bodies overlap laterally (`None` without such a tick).
    pub abort_min_gap_m: Option<f64>,
    /// Contract AO1: plain attack commits refused by the Position check (the dive not predicted to
    /// own the apex, or in the opponent's path at the entry).
    pub attack_own_refused: u32,
    /// Contract AO1: plain attack commits taken with the ownership logic.
    pub attack_own_entries: u32,
    /// Contract AO1: plain attacks ended at once by a No-Go.
    pub attack_own_no_go_aborts: u32,
    /// Contract AA2: Abort ticks on which the nose-ahead rule alone lifted the drop-behind cap.
    pub abort_nose_ahead_free_ticks: u32,
    /// Contract MJ1: ticks on which a jumped meet with `m_meet < 0` did not give up the Go.
    pub meet_jump_kept_ticks: u32,
}

/// Compatibility switches for isolating the effects of the current overtaking logic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttackOptions {
    /// Permit an engagement to start an attack.
    pub commit: bool,
    /// Permit the opponent model's slow-corner allowance.
    pub slow_allowance: bool,
    /// Apply the planner's floor at the lead's path.
    pub gap_floor_at_lead: bool,
    /// Use the live set-up and abort rules used by attacks enabled in a World.
    pub live_abort: bool,
    /// Use the close tow gap and its release rule.
    pub tow_close: bool,
    /// Use the mirror threshold for the defender's room obligation.
    pub mirror_rule: bool,
    /// Overtaking v3 G2 (`docs/overtaking-v3-g2.md`): a set-up attack is committed, dived and given
    /// up by the predicted ownership of the corner. Default off; [`Self::coupled`] leaves it off.
    pub ownership: bool,
}

impl AttackOptions {
    /// Reproduce the original one-switch setting.
    pub const fn coupled(enabled: bool) -> Self {
        Self {
            commit: enabled,
            slow_allowance: enabled,
            gap_floor_at_lead: enabled,
            live_abort: enabled,
            tow_close: enabled,
            mirror_rule: enabled,
            ownership: false,
        }
    }
}

/// Read-only telemetry of the engagement machine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngagementStatus {
    /// The current belief, if any.
    pub belief: Option<EngagementBelief>,
    /// Counters.
    pub counters: EngagementCounters,
    /// Last decision of this tick. Stable tokens used by the race trace.
    pub decision: &'static str,
    /// Why the optional set-up branch declined, before the regular commit is evaluated.
    pub setup_decision: &'static str,
    /// The check that blocked a return to the line, if any.
    pub return_decision: &'static str,
    /// The car evaluated this tick, retained through completion or loss of the belief.
    pub decision_opponent: Option<u32>,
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
    /// Distance to the current attack's conflict station, negative after passing it.
    pub conflict_remaining_m: Option<f64>,
    /// Whether the front axle has reached the mirror during the current attack.
    pub mirror_seen: bool,
    /// `A_str`: the held surplus over the last second of Assess/Pressure (`None` until the second
    /// is full) [m/s].
    pub a_str: Option<f64>,
    /// Overtaking v3 G2: the latest ownership predictions of a set-up attack (`None` before the
    /// first one of the attack).
    pub ownership: Option<OwnTelemetry>,
    /// Overtaking v3 G2: where the current set-up attack is in the ownership logic (`None` outside
    /// an attack).
    pub own_phase: Option<OwnPhase>,
    /// Telemetry only: the give-up condition this tick, as is, with (b), with (v).
    pub own_cf_lost: [bool; 3],
    /// Telemetry only (Go inventory): per prediction (as is, (b), hindsight) whether the Go
    /// condition holds and `(m_meet, m_apex)` of the plan in use.
    pub own_cf_m: [Option<(bool, f64, f64)>; 3],
    /// Telemetry only: the same `M` at the give-up check of a Go (flag unused).
    pub own_cf_gu: [Option<(bool, f64, f64)>; 3],
    /// Overtaking v3 G2: the Dive plan's `(m_meet, m_apex)` of the latest Position check (the set-up
    /// commit), refused or not.
    pub own_position: Option<(f64, f64)>,
    /// Overtaking v3 G2 Amendment 2: the planner's braking skill while the dive brakes this tick (the
    /// zone's baked limit); `None` outside the dive.
    pub dive_brake_scale: Option<f64>,
    /// Overtaking v3 G1: this car, as a defender, holds a conceded room obligation.
    pub conceding: bool,
}

/// Where a set-up attack is in the ownership logic of G2 (`docs/overtaking-v3-g2.md`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OwnPhase {
    /// The switch is off, or the attack is not a set-up attack: the existing rules only.
    Off,
    /// Committed by position; the Go decision waits for the braking onset.
    Pending,
    /// Go: the waivers hold (against the opponent only) until the first car reaches the apex
    /// `s_a`; `dive` is the dive braking.
    Go {
        /// The planner brakes at its late-braking cap.
        dive: bool,
        /// The apex station (wrapped) [m].
        s_a: f64,
    },
    /// No Go at the onset: `v_X` was armed and the existing aborts end the attack.
    NoGo,
    /// Gone for the abort by the ownership prediction.
    GaveUp,
}

impl OwnPhase {
    /// A stable token for the traces.
    pub fn label(self) -> &'static str {
        match self {
            OwnPhase::Off => "off",
            OwnPhase::Pending => "pending",
            OwnPhase::Go { dive: false, .. } => "go",
            OwnPhase::Go { dive: true, .. } => "go_dive",
            OwnPhase::NoGo => "no_go",
            OwnPhase::GaveUp => "gave_up",
        }
    }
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
/// The dive window's fit test: the lateral move plus this much must fit before `s_x` [m].
pub const DIVE_FIT_M: f64 = 10.0;
/// Ticks of the `closing_05` measurement (0.5 s): the mean of `v - v_opponent` (Phase 5 A+B, A3).
pub const T_CLOSE_TICKS: usize = 30;
/// The commit needs a felt wake: the Cd multiplier of the ego's own car at most this.
pub const COMMIT_CD_MAX: f64 = 0.97;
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
/// Overtaking v2 6.21 M: the lead's mirror behind its nose minus the attacker's front axle
/// behind its nose (1.9 m assumed, 0.98 m `gt_proto_a` front overhang) [m].
pub const MIRROR_MINUS_AXLE_M: f64 = 1.9 - 0.98;
/// Overtaking v2 6.25 W1: how far ahead of the lead a re-anchored conflict station is searched;
/// with no meeting within it the station is that far ahead (beyond the prediction horizon) [m].
pub const REANCHOR_SPAN_M: f64 = 400.0;
/// Overtaking v2 6.42 SU: the least inside offset of a set-up attack [m].
pub const I_INSIDE_OFFSET_M: f64 = 3.0;
/// Overtaking v2 6.42 SU: the largest centre gap to the lead at a set-up commit [m] (step M band).
pub const SETUP_CENTRE_GAP_MAX_M: f64 = 21.0;
/// Overtaking v2 6.42 SU: a heavy braking zone drops the profile by at least this [m/s].
pub const HEAVY_DROP_MPS: f64 = 25.0;
/// Overtaking v2 6.42 SU: the braking point is at most this far ahead in time [s].
pub const T_SETUP_S: f64 = 3.5;
/// Overtaking v2 6.45 SU: the braking point is at least this far ahead in time [s].
pub const T_SETUP_MIN_S: f64 = 2.5;
/// Overtaking v2 6.42 TI: how early before the lead's turn-in the abort may come [s].
pub const TI_EARLY_S: f64 = 1.0;
/// Overtaking v3 G2 amendment 4 B: the opponent seen braking this many ticks before a Go
/// (3 `DECEL_TAU_S`: the deceleration estimate at 95 %).
pub const OWN_GO_SETTLE_TICKS: u32 = 18;
/// Overtaking v2 6.42 TI: how far below the lead a turn-in abort keeps [m/s].
pub const ABORT_DROP_TURN_IN_MPS: f64 = 3.0;
/// Contract AF1: the closing deceleration the follower may still need at a decision [m/s^2].
pub(crate) const AF_A_AB: f64 = 0.8;
/// Contract AF1: the bumper gap kept at the end of the feasible closing [m].
pub(crate) const AF_G_MIN_M: f64 = 1.0;
/// Contract AF1: the look-ahead before the next turn-in [s].
pub(crate) const AF_T_S: f64 = 3.0;
/// Contract AF1: a perceived lead acceleration below this is "the lead is braking" [m/s^2].
pub(crate) const AF_A_LEAD_BRAKE: f64 = -5.0;
/// Contract AF1: the lateral reach added to the summed half widths for plain following [m].
pub(crate) const AF_LAT_M: f64 = 1.0;

/// Contract AF1: whether the cap applies to the engagement opponent: Assess and Pressure, an Attack
/// whose own phase is pending, No-Go or given up, and an Abort until it has returned. Lifted by a
/// committed Go (or a plain attack without the ownership logic), Alongside and Complete.
pub(crate) fn af_applies(phase: EngagementPhase, own: Option<OwnPhase>, abort_returned: bool) -> bool {
    match phase {
        EngagementPhase::Assess | EngagementPhase::Pressure => true,
        EngagementPhase::Attack => {
            matches!(own, Some(OwnPhase::Pending | OwnPhase::NoGo | OwnPhase::GaveUp))
        }
        EngagementPhase::Abort => !abort_returned,
        EngagementPhase::Alongside | EngagementPhase::Complete => false,
    }
}

#[cfg(test)]
mod af1_tests {
    use super::*;

    #[test]
    fn af_cap_is_the_lead_speed_up_to_g_min_and_grows_with_the_gap() {
        assert_eq!(af_cap(30.0, 0.5), 30.0);
        assert_eq!(af_cap(30.0, AF_G_MIN_M), 30.0);
        assert!((af_cap(30.0, 6.0) - (30.0 + (2.0 * 0.8 * 5.0_f64).sqrt())).abs() < 1e-12);
        let mut last = 0.0;
        for k in 0..200 {
            let c = af_cap(25.0, 0.1 * k as f64);
            assert!(c >= last);
            last = c;
        }
    }

    #[test]
    fn af_applies_before_a_committed_go_only() {
        use EngagementPhase::*;
        for p in [Assess, Pressure] {
            assert!(af_applies(p, None, false));
        }
        for o in [OwnPhase::Pending, OwnPhase::NoGo, OwnPhase::GaveUp] {
            assert!(af_applies(Attack, Some(o), false));
        }
        for o in [OwnPhase::Go { dive: false, s_a: 0.0 }, OwnPhase::Go { dive: true, s_a: 0.0 }, OwnPhase::Off] {
            assert!(!af_applies(Attack, Some(o), false));
        }
        assert!(!af_applies(Attack, None, false));
        assert!(af_applies(Abort, Some(OwnPhase::NoGo), false));
        assert!(!af_applies(Abort, Some(OwnPhase::NoGo), true));
        assert!(!af_applies(Alongside, Some(OwnPhase::Pending), false));
        assert!(!af_applies(Complete, Some(OwnPhase::Pending), false));
    }
}

/// Contract AF1: the abort-feasible speed cap `v_l + sqrt(2 A_AB max(0, g - G_MIN))` [m/s] for a
/// lead at perceived speed `v_l` and bumper gap `g`: closing faster could not be taken back at
/// `A_AB` before the gap is `G_MIN`.
pub(crate) fn af_cap(v_l: f64, g: f64) -> f64 {
    v_l.max(0.0) + (2.0 * AF_A_AB * (g - AF_G_MIN_M).max(0.0)).sqrt()
}
/// Contract OV1: the lateral body gap within which an Abort's cap is a hard bound [m].
const LAT_NEAR_M: f64 = 0.2;
/// Contract OV1 P2: the lateral body gap below which a closing opponent is a threat [m].
const LAT_THREAT_M: f64 = 1.0;
/// Contract OV1 P2: the opponent's lateral speed toward the ego above which it closes [m/s].
const LAT_CLOSE_MIN_MPS: f64 = 0.5;
/// Contract OV1 P2: the lateral time to contact below which the ego drops out [s].
const TTC_LAT_S: f64 = 0.8;
/// Overtaking v2 6.42: the reference curvature of the lead's turn-in [1/m].
pub const TURN_IN_KAPPA_ENG: f64 = 0.004;
/// Overtaking v2 6.41: `s_d` lies this far before that station [m].
pub const S_D_LEAD_ENG_M: f64 = 6.0;
/// Overtaking v2 6.21 A: an Abort keeps below the lead until the bumper gap is this positive [m].
pub const ABORT_CLEAR_M: f64 = 1.0;
/// Overtaking v2 6.21 A: how far below the lead's speed it keeps [m/s].
pub const ABORT_DROP_MPS: f64 = 1.0;
/// Overtaking v2 6.21 P: a straight commit only with the next braking point within this time [s].
pub const T_PULL_S: f64 = 2.0;
/// The longest an attack runs past its precomputed station while the lines are still apart [m]
/// (overtaking v2 S5).
pub const ATTACK_EXTEND_MAX_M: f64 = 150.0;
/// The bumper gap an actual run must close beyond the lead's tail to overlap it [m]
/// (overtaking v2 R2).
pub const RUN_OVERLAP_M: f64 = 1.0;
/// The closing speed below which an aborting attacker may return behind the lead [m/s]
/// (overtaking v2 R1).
pub const ABORT_RETURN_CLOSING_MPS: f64 = 0.5;
/// ... or the time to contact at least this long [s] (overtaking v2 R1).
pub const ABORT_RETURN_TTC_S: f64 = 2.0;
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
    /// The attacker's risk appetite `r` (Amendment R1): its Q threshold, `v_X` margin and
    /// two-wide extra scale with it.
    pub risk: f64,
    /// The numbers the ego's own braking plan needs (overtaking v3 G2).
    pub own: OwnEgo,
}

/// Everything one machine step reads. All of it is already available to the Driver.
pub(crate) struct EngagementInput<'a> {
    pub tick: u64,
    /// Preserve the opening-pack policy during an in-flight lane change.
    pub early_field: bool,
    /// The Decision mode of this tick.
    pub mode: DriverMode,
    /// The interaction lead's car id (the in-path car the gap regulation follows).
    pub lead: Option<u32>,
    /// Avoidance or the blue-flag maneuver is active (higher lateral priority).
    pub suppressed: bool,
    /// A race-control retire or a pit call owns the scenario offset this tick: a release hold
    /// ends at once (audit of the F1-F7 fixes, finding 1).
    pub scenario_move: bool,
    pub view: &'a TrafficView,
    pub perceived: &'a PerceivedSelf,
    pub track: &'a Track,
    pub speed_profile: &'a SpeedProfile,
    /// `(v_free, v_gap)` of the ego's latest Planner update [m/s]
    /// ([`crate::Planner::gap_speeds`]). `v_free` is the free target the advantage `A_str`
    /// measures the held surplus against.
    pub gap_speeds: (f64, f64),
    /// `(v_free, v_G_normal)` ([`crate::Planner::held_up_speeds`]): the held-up evidence while
    /// the belief is in Pressure (overtaking v3 step 1, 5.1).
    pub held_up_speeds: (f64, f64),
    /// The binding limiter of the previous tick was the latched opponent's bound
    /// (`v_P`/`v_S`/`v_G`): the minimum of the safety bound and the gap regulation was below
    /// `v_free` and came from the opponent.
    pub opp_bound: bool,
    /// A2: the gap law's time gap `h` of this tick when the law follows the Pressure opponent (0 otherwise).
    pub law_h: f64,
    /// The felt Cd multiplier of the ego's own car (the previous tick's `AeroWake`): 1.0 without
    /// a wake (Phase 5 A+B, A2).
    pub cd_mult: f64,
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
    /// The predicted gap `v_X` keeps (the attacker's risk margin) [m].
    d_pred: f64,
    /// The mirror braking factor of the attacker's expectation of the opponent.
    k_b: f64,
    /// The conflict bound `v_X` is armed (see the module documentation).
    armed: bool,
    /// M was reached in this attack.
    m_seen: bool,
    /// Overtaking v2 6.42 SU: a set-up attack (pulled out before the braking point).
    setup: bool,
    /// Overtaking v2 6.42: the lead's turn-in station `s_d` of this attack (wrapped) [m].
    s_d: f64,
    /// Overtaking v2 6.42 TI: this attack was aborted at the lead's turn-in.
    ti_abort: bool,
    /// Overtaking v2 6.48 Pt: the zone key of a set-up attack.
    zone_key: i64,
    /// The qualifying overlap `Q` has held on some tick of this attack.
    q_seen: bool,
    /// Station of the previous attack tick (wrapped) [m].
    last_s: f64,
    /// Tick on which the checked return after an Abort was issued.
    returned_at: Option<u64>,
    /// Overtaking v3 G2: the state of the ownership logic.
    own: OwnPhase,
    /// G2 amendment 4 B: consecutive ticks the opponent's model deceleration has been above
    /// [`OWN_BRAKING_DECEL_MPS2`] (held once it reaches [`OWN_GO_SETTLE_TICKS`]).
    own_lead_braking_ticks: u32,
    /// Contract DI1-B: the offset a dive Go holds to the apex (set once at the Go, switch on).
    dive_hold: Option<f64>,
}

/// Contract DI1-B: the offset that puts the planned path at the inside engagement bound less
/// `SIDE_CLEARANCE_M` at the window-entry station `s_entry` (the side of `offset`), never
/// narrower than `offset`. `None` without an entry (`k_entry < 0`) or a side.
fn dive_inside_offset(
    corridor: &Corridor,
    line: &Trajectory,
    ego_half_width: f64,
    track: &Track,
    k_entry: i32,
    s_entry: f64,
    offset: f64,
) -> Option<f64> {
    if k_entry < 0 || offset == 0.0 {
        return None;
    }
    let s_e = track.wrap_s(s_entry);
    let (right, left) = crate::lateral::engagement_bounds(corridor, s_e, ego_half_width);
    let side = offset.signum();
    let t_lim = if side > 0.0 { left - SIDE_CLEARANCE_M } else { right + SIDE_CLEARANCE_M };
    let want = t_lim - line.t_at(s_e);
    Some(if side * want > side * offset { want } else { offset })
}

/// The per-driver engagement state machine (attacker Assess, Pressure and attack).
pub(crate) struct EngagementMachine {
    /// A2-1 (`docs/attack-defence-contract.md`): the commit gap limit follows the law in force. Default off.
    /// A2-2: a dive-window commit does not need the run to reach the overlap before the braking point (G2 decides).
    /// A2 attribution telemetry: commit refusals (read-only, capped).
    pub(crate) refusals: Vec<CommitRefusal>,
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
    /// Side retained after losing the opponent while the Planner still holds the attack path.
    release: Option<(f64, u64, u32)>,
    /// Opt-in for the validated high-grip, green-flag spectator configuration.
    pub(crate) clear_road_release: bool,
    /// Formula route: progress through the end of a retained alignment.
    pub(crate) formula_release: bool,
    /// Origin tick and rear peer that first earned a held-line release. Only a
    /// recognition hint; every observation still needs a fresh clearance check.
    alignment_pair: Option<(u64, u32)>,
    /// Continuous evidence that maintaining the current corridor does not block a peer.
    rear_proof: Option<release_pace::RearProof>,
    decision: &'static str,
    setup_decision: &'static str,
    return_decision: &'static str,
    decision_opponent: Option<u32>,
    /// `v - v_opponent` of the last [`T_CLOSE_TICKS`] ticks of Assess/Pressure (`closing_05`).
    closing: VecDeque<f64>,
    /// The lateral target offset asked for this tick.
    target: Option<f64>,
    /// Partition points of gate G, built on first use.
    table: Option<KnotTable>,
    /// Overtaking v2 S5: the attack ends past its station only when the lines meet.
    live_abort: bool,
    /// Overtaking v3 step 1 (`docs/overtaking-v3-step1.md` 5.1, 5.4), behind
    /// `set_pressure_hold_enabled`, default off: Pressure's held-up evidence from the normal
    /// law, and suppression pausing Pressure.
    pressure_hold: bool,
    /// Consecutive suppressed ticks (overtaking v3, audit note 2 of step 1).
    suppressed_run: u64,
    /// Overtaking v2 6.21 A: the speed cap of an Abort that still overlaps the lead [m/s].
    abort_cap: Option<f64>,
    /// Contract OV1: the abort cap while the bodies are laterally near (`lateral_gap <
    /// ego_hw + opp_hw + LAT_NEAR_M`) in an Abort; the driver's hard bound takes it at the
    /// pedals. Computed whatever the switch (read only when it is on).
    ov_cap: Option<f64>,
    /// Contract OV1 (switch): the hard-bound pedal response and the overlap exit on a lateral threat.
    overlap_track: bool,
    /// 6.48 Pt: the travelled distance [m] (odometer) and the previous station.
    odo: f64,
    odo_prev_s: Option<f64>,
    /// 6.48 Pt: per `(opponent, zone key)`: consecutive set-up commits without M, blocked until
    /// the odometer reading.
    patience: Vec<(u32, i64, u32, f64)>,
    /// 6.48 Pt: odometer readings of the recent set-up aborts.
    setup_aborts: VecDeque<f64>,
    /// 6.48 Pt: no set-up commit before this odometer reading.
    setup_blocked_until: f64,
    /// Overtaking v3 G2: the latest ownership predictions (held for [`OWN_EVAL_TICKS`] ticks).
    own_last: Option<OwnTelemetry>,
    /// The evaluation before `own_last` against the same opponent (contract MJ1).
    own_prev: Option<OwnTelemetry>,
    /// Contract MJ1 (`docs/overtaking-inventory.md` Z2): a meet that jumps more than
    /// [`MEET_JUMP_STEPS`] steps earlier than the last evaluation's does not give up the Go.
    meet_jump_guard: bool,
    /// Contract DI1-B: a dive Go takes the inside line at the window entry (default off).
    dive_inside_hold: bool,
    /// Contract OK1: the opponent's mirror braking factor in the ownership prediction (`None`:
    /// [`ownership::K_C`], bitwise as before).
    own_lead_kb: Option<f64>,
    /// Contract OK2': the driver's perception (preview) delay [s].
    own_delay_s: f64,
    /// Contract BP1 (switch, revised 2): retained for switch plumbing only; the Go decision
    /// deadline is `lead_braking_settled` alone (no longer bundled with BP1), and pace 1.0 is
    /// independent (OK3 `OWN_PSF_B` via `own_fix.1`).
    #[allow(dead_code)]
    bwl: bool,
    /// Contract F1 (switch): see [`EngagementMachine::set_setup_apex_end`].
    setup_apex_end: bool,
    /// Contract F2-T3' (switch): the set-up pull-out is against the lead's lateral position.
    setup_lead_relative: bool,
    /// Contract OK2': (a') extrapolation and (b) pace 1.0 in the ownership prediction (default off).
    own_fix: (bool, bool),
    /// Telemetry only: the give-up counterfactual (default off).
    own_cf: bool,
    /// Telemetry only: the give-up condition this tick, as is, with (b), with (v).
    own_cf_lost: [bool; 3],
    /// Telemetry only (Go inventory): the opponent's actual unwrapped progress per tick.
    own_hs: Option<std::sync::Arc<Vec<f64>>>,
    /// Telemetry only (Go inventory): per prediction (as is, (b), hindsight) whether the Go
    /// condition holds and `(m_meet, m_apex)` of the plan in use; set while deciding or in a Go.
    own_cf_m: [Option<(bool, f64, f64)>; 3],
    /// Telemetry only: the same `M` at the give-up check of a Go (flag unused).
    own_cf_gu: [Option<(bool, f64, f64)>; 3],
    /// Overtaking v3 G2: the switch ([`AttackOptions::ownership`]).
    ownership: bool,
    /// The opponent against whom the waivers of a Go attack hold this tick (set by the attack step).
    own_waiver: Option<u32>,
    /// The planner's braking skill while diving this tick: the zone's baked limit (Amendment 2 of
    /// `docs/overtaking-v3-g2.md`), `None` outside the dive.
    own_dive: Option<f64>,
    /// The baked dive factors of this car's zones.
    dive_limits: crate::dive_limits::DiveLimits,
    /// Overtaking v3 G1: a conceded room obligation is held (telemetry).
    g1_active: bool,
    /// The latest Position check: the Dive plan's `(m_meet, m_apex)`.
    own_position: Option<(f64, f64)>,
    /// Contract M3b (`docs/overtaking-inventory.md` I): 0 off (bitwise), 1 the detector only
    /// (telemetry), 2 the detector and the pull-out.
    loss_mode: u8,
    /// Contract AA1 (`docs/overtaking-inventory.md` X): no drop-behind cap once entirely ahead.
    abort_ahead_free: bool,
    /// Contract AO1 (`docs/overtaking-inventory.md` Y): with ownership on, a plain attack commit
    /// (the dive window or the straight) passes the set-up's Position check and runs the
    /// ownership logic (Go, the dive, the give-up); a No-Go ends it at once.
    attack_own: bool,
    /// Contract AA2 (`docs/overtaking-inventory.md` Y): no drop-behind cap once the nose is ahead
    /// (`ds < 0`), the half-overlapped case of AA1.
    abort_nose_ahead_free: bool,
    /// Contract MM1 (`docs/overtaking-inventory.md` Z): the attacker's meet needs [`ownership::MEET_MARGIN_M`].
    meet_margin: bool,
    /// M3b: when the opponent passed each place: `(odometer station, tick)`.
    loss_trace: VecDeque<(f64, f64)>,
    /// M3b: the time gap at the same place over the last [`LOSS_WINDOW_TICKS`] ticks [s].
    loss_gaps: VecDeque<f64>,
    /// M3b: the opponent the trace belongs to.
    loss_opp: Option<u32>,
    /// M3b: the detector holds until this tick.
    loss_until: u64,
    /// M3b: the detector is on this tick.
    loss_now: bool,
    /// M3b: the ego's speed along the track tangent this tick [m/s].
    ego_sdot: f64,
    /// M3b telemetry: the time gap at the ego's place this tick [s].
    loss_v_lead: Option<f64>,
}

/// M3b (second design, 2026-12-06): the time gap at the same place must shrink over the last
/// [`LOSS_RECENT_TICKS`] by this much [s] more than its own trend over the [`LOSS_TREND_TICKS`]
/// before (per the same time), so that a faster car closing at a steady rate is not "a car
/// ahead losing time".
const LOSS_EXTRA_S: f64 = 0.08;
/// M3b: the recent window (1 s) ...
const LOSS_RECENT_TICKS: usize = 60;
/// M3b: ... and the trend before it (2 s).
const LOSS_TREND_TICKS: usize = 120;
/// M3b: the samples kept (the trend and the recent window, plus the newest sample).
const LOSS_WINDOW_TICKS: usize = LOSS_RECENT_TICKS + LOSS_TREND_TICKS + 1;
/// M3b: the detector holds this long after the last "faster" (1 s).
const LOSS_HOLD_TICKS: u64 = 60;

impl EngagementMachine {
    pub(crate) fn new() -> Self {
        Self {
            refusals: Vec::new(),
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
            release: None,
            clear_road_release: false,
            formula_release: false,
            alignment_pair: None,
            rear_proof: None,
            decision: "no_lead",
            setup_decision: "-",
            return_decision: "-",
            decision_opponent: None,
            closing: VecDeque::with_capacity(T_CLOSE_TICKS),
            target: None,
            table: None,
            live_abort: false,
            pressure_hold: false,
            suppressed_run: 0,
            abort_cap: None,
            ov_cap: None,
            overlap_track: false,
            odo: 0.0,
            odo_prev_s: None,
            patience: Vec::new(),
            setup_aborts: VecDeque::new(),
            setup_blocked_until: 0.0,
            own_last: None,
            own_prev: None,
            meet_jump_guard: false,
            dive_inside_hold: false,
            own_lead_kb: None,
            own_delay_s: 0.0,
            bwl: false,
            setup_apex_end: false,
            setup_lead_relative: false,
            own_fix: (false, false),
            own_cf: false,
            own_cf_lost: [false; 3],
            own_hs: None,
            own_cf_m: [None; 3],
            own_cf_gu: [None; 3],
            ownership: false,
            own_waiver: None,
            own_dive: None,
            dive_limits: crate::dive_limits::DiveLimits::default(),
            g1_active: false,
            own_position: None,
            loss_mode: 0,
            abort_ahead_free: false,
            attack_own: false,
            abort_nose_ahead_free: false,
            meet_margin: false,
            loss_trace: VecDeque::new(),
            loss_gaps: VecDeque::new(),
            loss_opp: None,
            loss_until: 0,
            loss_now: false,
            ego_sdot: 0.0,
            loss_v_lead: None,
        }
    }

    /// Contract M3b: 0 off, 1 detector only, 2 detector and pull-out.
    pub(crate) fn set_loss_mode(&mut self, mode: u8) {
        self.loss_mode = mode;
    }

    /// Contract AA1: an aborting attacker entirely ahead of its opponent is not capped.
    pub(crate) fn set_abort_ahead_free(&mut self, on: bool) {
        self.abort_ahead_free = on;
    }

    /// Contract AO1: plain attack commits run the ownership logic (effective with ownership on).
    pub(crate) fn set_attack_ownership(&mut self, on: bool) {
        self.attack_own = on;
    }

    /// Contract AA2: an aborting attacker whose nose is ahead of its opponent is not capped.
    pub(crate) fn set_meet_jump_guard(&mut self, on: bool) {
        self.meet_jump_guard = on;
    }

    /// Contract DI1-B: at a dive Go the attack's offset is widened (never narrowed) so that the
    /// planned path reaches the inside engagement bound less `SIDE_CLEARANCE_M` at the station
    /// where the cars enter the ownership window; held to the apex or the give-up.
    pub(crate) fn set_dive_inside_hold(&mut self, on: bool) {
        self.dive_inside_hold = on;
    }

    /// Contract OK1: the opponent's mirror braking factor in the attacker's ownership prediction.
    pub(crate) fn set_own_lead_kb(&mut self, kb: Option<f64>) {
        self.own_lead_kb = kb;
    }

    /// Contract OK2': the driver's perception delay [s] the (a') extrapolation covers.
    pub(crate) fn set_own_delay_s(&mut self, d: f64) {
        self.own_delay_s = d;
    }

    /// Contract F1: the set-up's heavy-zone drop is measured to the zone's apex (switch; default off).
    pub(crate) fn set_setup_apex_end(&mut self, on: bool) {
        self.setup_apex_end = on;
    }

    /// Contract F2-T3': the set-up pull-out follows the lead's lateral position (switch; default off).
    pub(crate) fn set_setup_lead_relative(&mut self, on: bool) {
        self.setup_lead_relative = on;
    }

    pub(crate) fn setup_apex_end(&self) -> bool {
        self.setup_apex_end
    }

    /// Contract BP1: the perception delay [s].
    pub(crate) fn own_delay_s(&self) -> f64 {
        self.own_delay_s
    }

    /// Contract BP1: no out-braking before a Go (switch; default off, bitwise).
    pub(crate) fn set_brake_with_lead(&mut self, on: bool) {
        self.bwl = on;
    }

    /// Contract OK2': (a') extrapolation and (b) pace 1.0 in the attacker's ownership prediction.
    pub(crate) fn set_own_pred_fix(&mut self, extrap: bool, pace_one: bool) {
        self.own_fix = (extrap, pace_one);
    }

    /// Telemetry only: the give-up counterfactual of the ownership prediction.
    pub(crate) fn set_own_cf(&mut self, on: bool) {
        self.own_cf = on;
    }

    /// Telemetry only (Go inventory): the opponent's actual unwrapped progress per tick.
    pub(crate) fn set_own_hindsight(&mut self, hs: Option<std::sync::Arc<Vec<f64>>>) {
        self.own_hs = hs;
    }

    pub(crate) fn set_meet_margin(&mut self, on: bool) {
        self.meet_margin = on;
    }

    fn meet_margin_m(&self) -> f64 {
        if self.meet_margin { ownership::MEET_MARGIN_M } else { 0.0 }
    }

    pub(crate) fn set_abort_nose_ahead_free(&mut self, on: bool) {
        self.abort_nose_ahead_free = on;
    }

    /// Contract M3b: the detector "the opponent is losing time" is on this tick.
    pub(crate) fn lead_losing(&self) -> bool {
        self.loss_now
    }

    /// M3b telemetry: `(ego along-track speed, the time gap at this place [s])`.
    pub(crate) fn loss_debug(&self) -> (f64, Option<f64>) {
        (self.ego_sdot, self.loss_v_lead)
    }

    /// Contract M3b: records the opponent's speed at the place it is, and compares the ego's speed
    /// with the opponent's at the place the ego is now.
    fn update_loss(&mut self, tick: u64, opp: &PerceivedCar) {
        if self.loss_opp != Some(opp.id) {
            self.loss_trace.clear();
            self.loss_gaps.clear();
            self.loss_opp = Some(opp.id);
            self.loss_until = 0;
        }
        // The view's delay and the ego's perception delay are constant offsets of this gap; only
        // its change is read.
        let now = tick as f64 * SIM_DT;
        let x = self.odo + opp.ds;
        if self.loss_trace.back().is_none_or(|b| x > b.0) {
            self.loss_trace.push_back((x, now));
        }
        while self.loss_trace.len() >= 2 && self.loss_trace[1].0 <= self.odo {
            self.loss_trace.pop_front();
        }
        let t_lead = match (self.loss_trace.front(), self.loss_trace.get(1)) {
            (Some(a), Some(b)) if a.0 <= self.odo && b.0 > a.0 && b.0 - a.0 < 20.0 => {
                Some(a.1 + (b.1 - a.1) * (self.odo - a.0) / (b.0 - a.0))
            }
            _ => None,
        };
        self.loss_v_lead = t_lead.map(|t| now - t);
        match t_lead {
            Some(t) => {
                let g = now - t;
                if self.loss_gaps.len() == LOSS_WINDOW_TICKS {
                    self.loss_gaps.pop_front();
                }
                self.loss_gaps.push_back(g);
                if self.loss_gaps.len() == LOSS_WINDOW_TICKS {
                    let g_old = self.loss_gaps[0];
                    let g_mid = self.loss_gaps[LOSS_TREND_TICKS];
                    let recent = g_mid - g;
                    let trend = (g_old - g_mid) * LOSS_RECENT_TICKS as f64 / LOSS_TREND_TICKS as f64;
                    if recent - trend >= LOSS_EXTRA_S {
                        self.loss_until = tick + LOSS_HOLD_TICKS;
                    }
                }
            }
            None => self.loss_gaps.clear(),
        }
        self.loss_now = tick < self.loss_until;
    }

    /// Test hook (overtaking v3 G2 rows): the machine is in Pressure on `opponent`, entered long ago.
    pub(crate) fn force_pressure_for_tests(&mut self, opponent: u32) {
        self.belief = Some(EngagementBelief {
            role: EngagementRole::Attacker,
            opponent,
            phase: EngagementPhase::Pressure,
            phase_entered_at: 0,
        });
        self.follow = Some((opponent, 0));
    }

    /// Overtaking v3 G2: the ownership switch.
    pub(crate) fn set_ownership(&mut self, on: bool) {
        self.ownership = on;
    }

    /// The opponent whose predicted in-path overlap, `v_P`, `v_X`, pair gap law, turn-in abort and
    /// lines-met abort are waived this tick (a Go attack before the apex), if any. Nothing else is
    /// waived and no other car is affected.
    pub(crate) fn ownership_waiver(&self) -> Option<u32> {
        self.own_waiver
    }

    /// The planner's braking skill this tick while a Go attack dives: the zone's baked limit.
    pub(crate) fn dive_brake_scale(&self) -> Option<f64> {
        self.own_dive
    }

    /// The baked dive factors of this car's zones.
    pub(crate) fn set_dive_limits(&mut self, limits: crate::dive_limits::DiveLimits) {
        self.dive_limits = limits;
    }

    /// The dive factor of the braking zone `key` (1.00 without a baked entry).
    pub(crate) fn dive_factor(&self, key: i64) -> f64 {
        self.dive_limits.factor(key)
    }

    pub(crate) fn set_pressure_hold(&mut self, on: bool) {
        self.pressure_hold = on;
    }

    pub(crate) fn set_live_abort(&mut self, on: bool) {
        self.live_abort = on;
    }

    /// A checked return is owned by Scenario until the very last metre.
    /// Do not drop the body-aware bound merely because the owner changed.
    pub(crate) fn protect_alignment(&mut self, path: Option<&crate::planner::PlanOffset>) -> bool {
        use crate::lateral::PathOwner;
        if self.alignment_pair.is_none() {
            return false;
        }
        if self.aligning() {
            return path.is_some_and(|p| p.owner == PathOwner::Engagement);
        }
        if self.release.is_none()
            && path.is_some_and(|p| {
                p.owner == PathOwner::Scenario
                    && p.path.target.abs() < 1e-9
                    && p.path.start_offset.abs() > 1e-9
            })
        {
            return true;
        }
        self.alignment_pair = None;
        false
    }

    fn aligning(&self) -> bool {
        matches!((self.release, self.alignment_pair),
            (Some((_, since, _)), Some((origin, _))) if origin == since)
    }

    /// Keep the geometry inputs available until an outstanding return is resolved.
    pub(crate) fn needs_return(&self) -> bool {
        self.release.is_some()
    }

    pub(crate) fn belief(&self) -> Option<EngagementBelief> {
        self.belief
    }

    /// The lateral target offset (from the reference line) asked for on the latest step.
    /// Overtaking v2 6.21 A: an aborting attacker that still overlaps the lead lengthwise keeps
    /// below the lead's speed (`None` otherwise).
    pub(crate) fn abort_speed_cap(&self) -> Option<f64> {
        self.abort_cap
    }

    /// Contract OV1: the abort cap of the latest step while the bodies are laterally near
    /// (`None` otherwise).
    pub(crate) fn overlap_abort_cap(&self) -> Option<f64> {
        self.ov_cap
    }

    /// Contract OV1: the hard-bound pedal response and the overlap exit on a lateral threat.
    /// Default off (bitwise).
    pub(crate) fn set_overlap_track(&mut self, on: bool) {
        self.overlap_track = on;
    }

    /// Contract OV1 switch state.
    pub(crate) fn overlap_track(&self) -> bool {
        self.overlap_track
    }

    /// Contract AF1: an Abort that has returned behind the lead (its cap no longer applies).
    pub(crate) fn abort_returned(&self) -> bool {
        self.attack.is_some_and(|a| a.returned_at.is_some())
    }

    pub(crate) fn target_offset(&self) -> Option<f64> {
        self.target
    }

    pub(crate) fn status(&self) -> EngagementStatus {
        EngagementStatus {
            belief: self.belief,
            counters: self.counters,
            decision: self.decision,
            setup_decision: self.setup_decision,
            return_decision: self.return_decision,
            decision_opponent: self.decision_opponent,
            held_up_fraction: self.held_up.bound_fraction(),
            calm_ticks: self.calm_ticks,
            c_corner: self.c_corner,
            target_offset: self.target,
            attack_kind: self.attack.map(|a| a.kind),
            conflict_remaining_m: self.attack.map(|a| a.abort_remaining),
            mirror_seen: self.attack.is_some_and(|a| a.m_seen),
            a_str: self.a_str(),
            ownership: self.own_last,
            own_phase: self.attack.map(|a| a.own),
            own_cf_lost: self.own_cf_lost,
            own_cf_m: self.own_cf_m,
            own_cf_gu: self.own_cf_gu,
            own_position: self.own_position,
            dive_brake_scale: self.own_dive,
            conceding: self.g1_active,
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
        self.abort_cap = None;
        self.ov_cap = None;
        self.own_waiver = None;
        self.own_dive = None;
        self.decision = "no_lead";
        self.setup_decision = "-";
        self.return_decision = "-";
        self.decision_opponent = self.belief.map(|b| b.opponent).or(i.lead);
        let lost = self.counters.attacks_lost;
        let held_attack = self
            .attack
            .filter(|a| a.returned_at.is_none())
            .and_then(|_| {
                let (owner, path) = i.attack.as_ref()?.lateral?;
                (owner == PathOwner::Engagement).then_some((
                    path.target(),
                    i.tick,
                    self.belief?.opponent,
                ))
            });
        let pressure = self.step_engagement(i);
        if self.counters.attacks_lost != lost
            || (i.suppressed && self.attack.is_none() && held_attack.is_some())
        {
            self.release = held_attack;
            if let Some((offset, _, _)) = self.release {
                self.target = Some(offset);
                if i.suppressed {
                    self.decision = "release_suppressed";
                }
            }
        }
        pressure
    }

    fn step_engagement(&mut self, i: &EngagementInput<'_>) -> Option<Pressure> {
        {
            let s_now = i.track.wrap_s(i.perceived.s);
            if let Some(p) = self.odo_prev_s {
                self.odo += i.track.signed_delta_s(p, s_now).max(0.0);
            }
            self.odo_prev_s = Some(s_now);
        }
        self.loss_now = false;
        // M3b: the ego's speed along the track tangent, as the view gives the others' `s_dot`.
        self.ego_sdot = i.perceived.speed.max(0.0) * i.perceived.heading_error.cos();
        if i.suppressed {
            self.decision = "suppressed";
            if i.attack
                .as_ref()
                .and_then(|env| env.lateral)
                .is_some_and(|(owner, _)| {
                    matches!(owner, PathOwner::Avoidance | PathOwner::BlueFlag)
                })
                || i.scenario_move
            {
                self.release = None;
            }
            if let Some((offset, _, opponent)) = self.release {
                self.target = Some(offset);
                self.decision = "release_suppressed";
                self.decision_opponent = Some(opponent);
            }
            self.suppressed_run = self.suppressed_run.saturating_add(1);
            self.counters.suppressed_ticks = self.counters.suppressed_ticks.saturating_add(1);
            self.calm_ticks = 0;
            if self.belief.is_some_and(|b| b.phase.in_attack()) {
                // A higher-priority lateral owner took over: the attack ends here, the
                // side clearance of the Driver is the safeguard of the release.
                self.counters.attacks_suppressed =
                    self.counters.attacks_suppressed.saturating_add(1);
                self.attack = None;
            }
            if self.pressure_hold {
                // Overtaking v3 step 1 (5.4): a moment of suppression pauses Pressure, it does
                // not end it. Pressure keeps its phase, opponent and windows and requests
                // nothing; an attack phase ends into Pressure.
                if self.belief.is_some_and(|b| b.phase.in_attack()) {
                    self.set_phase(EngagementPhase::Pressure, i.tick);
                }
            } else if self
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
        if let Some((offset, since, opponent)) = self.release {
            self.decision_opponent = Some(opponent);
            self.decision = "release_wait";
            self.return_decision = "view_incomplete";
            self.target = Some(offset);
            if let Some(env) = i.attack.as_ref().filter(|_| i.view.is_complete()) {
                self.return_decision = "path_unavailable";
                let at_scenario = env.lateral.is_none()
                    && (i.perceived.t
                        - env.trajectory.t_at(i.track.wrap_s(i.perceived.s))
                        - env.scenario_offset)
                        .abs()
                        <= SIDE_CLEARANCE_M / 2.0;
                if at_scenario || (env.lateral.is_some() && self.checked_return(i, env)) {
                    self.release = None;
                    self.target = None;
                    self.decision = "release_checked";
                    self.return_decision = "-";
                } else {
                    // If side clearance and the local road limit have already
                    // replaced the held attack line, keep its *completed*
                    // same-side endpoint. Do not restore the aborted request
                    // and start a fresh offset transition. The checked return
                    // and the independent traffic/speed bounds still own the
                    // decision to merge or accelerate.
                    let held = if self.clear_road_release
                        && env.view_fresh
                        && matches!(self.return_decision, "traffic" | "geometry")
                    {
                        Self::completed_release_endpoint(i, env, offset).unwrap_or(offset)
                    } else {
                        offset
                    };
                    if held != offset {
                        self.release = Some((held, since, opponent));
                        self.target = Some(held);
                    }
                    if i.tick.saturating_sub(since) >= ABORT_DWELL_TICKS {
                        self.apply_release_pace(i, env, held, since, opponent);
                    }
                }
            }
            return None;
        }
        // Overtaking v3 (step 1 audit note 2): with the attacks on, evidence older than a
        // suppression longer than the held-up window (a pit stop, a long yellow) is cleared, so
        // neither Pressure nor a commit acts on it.
        if self.suppressed_run > CLOSING_WINDOW_TICKS as u64 && self.pressure_hold && i.attack.is_some() {
            self.held_up.clear();
            self.surplus.clear();
            self.closing.clear();
            self.calm_ticks = 0;
        }
        self.suppressed_run = 0;
        // The Following mode with a lead. Without it a belief is not dropped at once: its
        // opponent is tracked from the view.
        let following = i.lead.filter(|_| i.mode == DriverMode::Following);
        if following.is_none() && self.belief.is_none() {
            self.drop_belief();
            return None;
        }
        if !i.view.is_complete() {
            self.decision = "view_incomplete";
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
        // Overtaking v3 step 1 (5.1): in Pressure the held-up window reads the normal law, so
        // Pressure ends when the ego would no longer be held up at its normal gap.
        let held_now = if self.pressure_hold
            && self.belief.is_some_and(|b| b.phase == EngagementPhase::Pressure)
        {
            i.held_up_speeds.1 < i.held_up_speeds.0
        } else {
            bound_now
        };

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
                    self.decision = "opponent_lost";
                    self.drop_belief();
                    return None;
                };
                if !attacking && (i.opponent_laps_down)(tracked.id) {
                    self.decision = "lapped_car";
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
                    self.held_up.push(held_now);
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
                    self.decision = "lapped_car";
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
                        self.decision = "follow_dwell";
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

        if self.loss_mode > 0 {
            self.update_loss(i.tick, &opponent);
        }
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
        self.decision_opponent = Some(id);
        match phase {
            EngagementPhase::Assess => {
                self.decision = if dwell < ASSESS_MIN_DWELL_TICKS {
                    "assess_dwell"
                } else {
                    "held_up_evidence"
                };
                self.counters.assess_ticks = self.counters.assess_ticks.saturating_add(1);
                if dwell >= ASSESS_MIN_DWELL_TICKS
                    && fraction.is_some_and(|f| f >= PRESSURE_ENTER_FRACTION)
                {
                    self.decision = "pressure_entered";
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
                    self.decision = "pressure_released";
                    self.set_phase(EngagementPhase::Assess, i.tick);
                    self.calm_ticks = 0;
                    // Assess starts a fresh persistence window.
                    self.lost_since = None;
                    self.counters.pressure_exits_released =
                        self.counters.pressure_exits_released.saturating_add(1);
                    None
                } else {
                    self.sample_corner(i, opponent.s_dot, v, bound_now);
                    // The commit from the tow is the only commit path.
                    self.try_attack(i, &opponent, v, dwell);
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

    /// The engagement pair for the interaction law (G1/G2): the latched opponent while the
    /// machine is in Pressure, Attack, Alongside or Abort; `None` otherwise.
    pub(crate) fn pair_opponent(&self) -> Option<u32> {
        self.belief.and_then(|b| {
            matches!(
                b.phase,
                EngagementPhase::Pressure
                    | EngagementPhase::Attack
                    | EngagementPhase::Alongside
                    | EngagementPhase::Abort
            )
            .then_some(b.opponent)
        })
    }

    /// Counts a tick on which the pair opponent was bounded with the mirror braking model.
    pub(crate) fn note_mirror_pair(&mut self) {
        self.counters.mirror_pair_ticks = self.counters.mirror_pair_ticks.saturating_add(1);
    }

    /// `closing_05`: the mean of `v - v_opponent` over the last [`T_CLOSE_TICKS`] ticks, once it
    /// holds that many.
    fn closing_05(&self) -> Option<f64> {
        (self.closing.len() == T_CLOSE_TICKS)
            .then(|| self.closing.iter().sum::<f64>() / T_CLOSE_TICKS as f64)
    }

    /// Counts a tick of a room obligation held by this driver as a defender (B2), and whether the
    /// limit bound overrode it.
    /// Overtaking v3 G1: the defender's concession counters of this tick and whether one is held.
    pub(crate) fn note_g1(&mut self, counts: crate::room::G1Counts, active: bool) {
        self.counters.concede = self.counters.concede.saturating_add(counts.concede);
        self.counters.concede_released = self.counters.concede_released.saturating_add(counts.released);
        self.counters.no_concede = self.counters.no_concede.saturating_add(counts.no_concede);
        self.g1_active = active;
    }

    /// The dive limits of this car (the defender's stand-in for the follower's, G1).
    pub(crate) fn dive_limits(&self) -> &crate::dive_limits::DiveLimits {
        &self.dive_limits
    }

    pub(crate) fn note_room(&mut self, conflict: bool) {
        self.counters.room_obligation_ticks = self.counters.room_obligation_ticks.saturating_add(1);
        if conflict {
            self.counters.room_conflicts = self.counters.room_conflicts.saturating_add(1);
        }
    }

    /// The conflict bound request while `v_X` is armed (a committed pass is running).
    pub(crate) fn conflict(&self) -> Option<ConflictReq> {
        let (b, st) = (self.belief?, self.attack?);
        st.armed.then_some(ConflictReq {
            opp_id: b.opponent,
            s_x: st.s_x,
            d_pred: st.d_pred,
            k_b: st.k_b,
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
        self.with_ctx_ex(i, env, false, f)
    }

    /// [`Self::with_ctx`] with the heading exemption at the bound (G2 amendment 4 A).
    fn with_ctx_ex<R>(
        &mut self,
        i: &EngagementInput<'_>,
        env: &AttackEnv<'_>,
        exempt_clamped_heading: bool,
        f: impl FnOnce(&GeometryCtx<'_>) -> R,
    ) -> R {
        let table = self
            .table
            .take()
            .unwrap_or_else(|| KnotTable::for_corridor(i.track, env.corridor));
        let mut ctx = GeometryCtx::from_table(
            i.track,
            env.corridor,
            env.trajectory,
            env.envelope,
            2.0 * env.ego_half_length,
            2.0 * env.ego_half_width,
            &table,
        );
        ctx.exempt_clamped_heading = exempt_clamped_heading;
        let out = f(&ctx);
        self.table = Some(table);
        out
    }

    /// A2 attribution telemetry (read-only; changes nothing).
    #[allow(clippy::too_many_arguments)]
    fn note_refusal(&mut self, i: &EngagementInput<'_>, opp: &PerceivedCar, v: f64, kind: u8, gap: f64, gap_limit: f64, drive: f64, closing: f64, d_brake: Option<f64>, dive: bool) {
        if self.refusals.len() < 60_000 {
            self.refusals.push(CommitRefusal {
                tick: i.tick,
                opponent: opp.id,
                s: i.track.wrap_s(i.perceived.s),
                v,
                kind,
                gap,
                gap_limit,
                drive,
                closing,
                d_brake: d_brake.unwrap_or(f64::NAN),
                dive,
            });
        }
    }

    /// The commit (module documentation, §2.2 of the redesign). Enters Attack with the first
    /// side that passes every check; the lateral target is then the side's offset. A refusal is
    /// counted by its reason and does not start the dwell.
    fn try_attack(&mut self, i: &EngagementInput<'_>, opp: &PerceivedCar, v: f64, dwell: u64) {
        let Some(env) = i.attack.as_ref() else {
            self.decision = "attack_disabled";
            return;
        };
        if !env.view_fresh {
            self.decision = "view_stale";
            return;
        }
        if dwell < attack_dwell_ticks(env.aggression) {
            self.decision = "attack_dwell";
            return;
        }
        let track = i.track;
        let s = track.wrap_s(i.perceived.s);
        // The Planner can only start a path when none is moving.
        let q_hold = match env.lateral {
            None => 0.0,
            Some((_, p)) if p.is_complete(track, s) => p.target(),
            Some(_) => {
                self.decision = "path_in_motion";
                return;
            }
        };
        // Two commit intervals (GT Amendment 1). The dive window,
        // `s in [s_brake - v T_DIVE_PRE, s_brake + DIVE_FRAC L_brake]`, drops the straight, wake and
        // not-in-a-zone conditions and the `d_start` window for a fit test; the straight interval is
        // as before: a power-limited straight with a felt wake (the slipstream is its source).
        let ahead = braking_ahead(track, i.speed_profile, s);
        let dive = dive_window(track, i.speed_profile, s, v);
        let straight_ok =
            i.cd_mult <= COMMIT_CD_MAX && power_limited(track, env.trajectory, i.speed_profile, s);
        // Overtaking v2 6.42 SU: with the live switch, the set-up commit is tried first.
        if self.live_abort && straight_ok && self.try_setup(i, env, opp, v, q_hold, ahead) {
            return;
        }
        // Contract M3b: while the opponent is losing time the straight and wake condition and the
        // late pull-out window are waived; every other check holds.
        let loss = self.loss_mode == 2 && self.loss_now;
        if dive.is_none() && !straight_ok && !loss {
            self.decision = "no_dive_or_tow_straight";
            return;
        }
        // (1) Close: the bumper gap in `(0, g_pair + 5 m]` with `g_pair = d0 + h_pair v`
        // (G2/G5).
        let gap = bumper_gap(opp, env.ego_half_length);
        let h_pair = pair_time_gap(env.risk);
        let h_commit = h_pair;
        let g_pair = D0_M + h_commit * v;
        if !(gap > 0.0 && gap <= g_pair + TOW_MARGIN_M) {
            self.decision = "commit_gap";
            self.counters.refused_not_in_tow = self.counters.refused_not_in_tow.saturating_add(1);
            self.note_refusal(i, opp, v, 0, gap, g_pair + TOW_MARGIN_M, f64::NEG_INFINITY, f64::NAN, ahead.start, dive.is_some());
            return;
        }
        // (2) The measured drive `M = max(closing_05, A_str)` (the dive window adds `A_cor`); its
        // larger source is the label (a dive-window commit is always `Braking`).
        let closing_05 = self.closing_05();
        let a_str = self.a_str();
        let drive = match (closing_05, a_str) {
            (Some(c), Some(a)) => c.max(a),
            (Some(x), None) | (None, Some(x)) => x,
            (None, None) => f64::NEG_INFINITY,
        };
        let drive = if dive.is_some() {
            drive.max(self.c_corner)
        } else {
            drive
        };
        if drive < A_MIN_MPS {
            self.decision = "measured_advantage";
            self.counters.refused_no_advantage =
                self.counters.refused_no_advantage.saturating_add(1);
            self.note_refusal(i, opp, v, 1, gap, g_pair + TOW_MARGIN_M, drive, closing_05.unwrap_or(f64::NAN), ahead.start, dive.is_some());
            return;
        }
        // Overtaking v2 R2 (docs/overtaking-v2.md 6.16): with the live switch, commit only with an
        // actual run: the measured closing over 0.5 s at least `A_MIN_MPS`, and at that closing
        // the overlap reachable before the next braking point.
        if self.live_abort {
            let run = closing_05.unwrap_or(f64::NEG_INFINITY);
            // M3b: held in the opponent's path the ego cannot close; the held surplus counts.
            let run = if loss { run.max(a_str.unwrap_or(f64::NEG_INFINITY)) } else { run };
            let t_avail = braking_ahead(i.track, i.speed_profile, i.track.wrap_s(i.perceived.s))
                .start
                .map_or(T_COMMIT_MIN_S, |d| (d / v.max(1.0)).max(T_COMMIT_MIN_S));
            let run_short = gap + RUN_OVERLAP_M > run * t_avail;
            if run < A_MIN_MPS || run_short {
                self.decision = "insufficient_run";
                self.counters.refused_no_advantage =
                    self.counters.refused_no_advantage.saturating_add(1);
                self.note_refusal(i, opp, v, 2, gap, g_pair + TOW_MARGIN_M, drive, closing_05.unwrap_or(f64::NAN), ahead.start, dive.is_some());
                return;
            }
        }
        // Overtaking v2 6.21 P: with the live switch a straight commit pulls out late, only with
        // the next braking point within `T_PULL_S`.
        if self.live_abort
            && dive.is_none()
            && !loss
            && ahead.start.is_none_or(|d| d > v * T_PULL_S)
        {
            self.decision = "commit_window";
            self.counters.refused_window = self.counters.refused_window.saturating_add(1);
            return;
        }
        let kind = if dive.is_none()
            && closing_05.is_some_and(|c| c >= a_str.unwrap_or(f64::NEG_INFINITY))
        {
            AttackKind::Straight
        } else {
            AttackKind::Braking
        };
        // (3) The commit window: the dive window, or not in a braking zone with the next
        // braking point in reach.
        let (d_start, d_end) = match dive {
            Some(zone) => zone,
            None => {
                let (Some(d_start), Some(d_end)) = (ahead.start, ahead.end) else {
                    self.decision = "commit_window";
                    self.counters.refused_window = self.counters.refused_window.saturating_add(1);
                    return;
                };
                if ahead.in_zone {
                    self.decision = "commit_window";
                    self.counters.refused_window = self.counters.refused_window.saturating_add(1);
                    return;
                }
                (d_start, d_end)
            }
        };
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
            // Contract AO1 (audit F1): with the ownership logic a Go waives v_X, so the plain
            // offset keeps the set-up's clearance (Amendment 3: `OFFSET_CLEAR_EXTRA_M` and the
            // corridor clamp).
            let offset = if self.attack_own && self.ownership {
                let o = attack_offset(
                    env.trajectory,
                    track,
                    s_lead,
                    opp.t,
                    sign,
                    required + ownership::OFFSET_CLEAR_EXTRA_M,
                );
                let t_ref = env.trajectory.t_at(s_lead);
                clamp_target(env.corridor, Some(env.ego_half_width), s_lead, t_ref + o) - t_ref
            } else {
                attack_offset(env.trajectory, track, s_lead, opp.t, sign, required)
            };
            let l_trans =
                offset_transition_length(offset - q_hold, v, env.reaction_time, env.envelope);
            if dive.is_none() && d_start < l_trans + v * T_COMMIT_MIN_S {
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
            let exempt = self.ownership;
            let geometry = self.with_ctx_ex(i, env, exempt, |ctx| {
                attack_geometry_ok(
                    ctx,
                    v,
                    &|x| i.speed_profile.v_at(track.wrap_s(x)),
                    &path,
                    s,
                    length,
                    // Under braking the speed adapts along the path (the Planner's offset-path
                    // lateral cap): in the dive window only the starting point is checked
                    // against the envelope; the straight interval checks the whole transition.
                    if dive.is_some() {
                        0.0
                    } else {
                        l_trans + HOLD_PROBE_M
                    },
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
            let d_x = conflict_station(
                track,
                s,
                // The scan starts where the move is done: until then the attack line is, by
                // construction, still within `required` of the lead's.
                if dive.is_some() {
                    d_start.max(l_trans)
                } else {
                    d_start
                },
                d_to,
                required,
                &t_attack,
                &t_lead,
            );
            // The dive window's fit: the move must be able to finish before the conflict
            // station (GT Amendment 1).
            if dive.is_some() && l_trans + DIVE_FIT_M > d_x {
                worst = worst.max(Refusal::Window);
                continue;
            }
            // (6) Two wide from the conflict station to the corner exit (track limits).
            let needed = two_wide_width(
                env.ego_half_width,
                opp_hw,
                SIDE_CLEARANCE_M,
                two_wide_extra_m(env.risk),
            );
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
                v_x_margin_m(env.risk),
                pair_k_b(env.risk),
            );
            if v_x < v {
                worst = worst.max(Refusal::Bailout);
                continue;
            }
            chosen = Some((offset, d_x, s_x, l_trans));
            break;
        }
        let Some((offset, d_x, s_x, l_trans)) = chosen else {
            self.decision = match worst {
                Refusal::None => "no_candidate_side",
                Refusal::Window => "commit_window",
                Refusal::Geometry => "geometry",
                Refusal::Traffic => "traffic",
                Refusal::NotTwoWide => "two_wide",
                Refusal::Bailout => "bailout_infeasible",
            };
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
        // Contract AO1: with ownership on, the plain commit passes the set-up's Position check
        // (the Dive plan on the chosen path owns the apex and is not in the opponent's path at the
        // entry) and runs the ownership logic; off (or ownership off) it is as before.
        let (own, s_d, zone_key) = if self.attack_own && self.ownership {
            let zone_key = braking_zone_key(track, i.speed_profile, s + d_start);
            let s_d = turn_in_station(track, env.trajectory, track.wrap_s(s + d_start));
            let lateral = LateralPath::Offset(OffsetPath {
                start_s: s,
                start_offset: q_hold,
                target: offset,
                l_trans,
            });
            let position = ownership::ownership_prediction(
                &OwnInput {
                    track,
                    corridor: env.corridor,
                    pred: env.pred,
                    ego: OwnEgo { dive_f: self.dive_limits.factor(zone_key), ..env.own },
                    ego_s: i.perceived.s,
                    ego_v: i.perceived.speed.max(0.0),
                    ego_half_length: env.ego_half_length,
                    ego_half_width: env.ego_half_width,
                    path: Some(&lateral),
                    opp,
                    meet_margin: self.meet_margin_m(),
                    lead_kb: self.own_lead_kb.unwrap_or(ownership::K_C),
                    opp_delay_s: self.own_delay_s,
                    fix_extrap: self.own_fix.0,
                    fix_pace_one: self.own_fix.1,
                    extrap_speed_only: false,
                    cf_telemetry: self.own_cf,
                    opp_x: None,
                    hindsight: None,
                },
                OwnPlan::Dive,
            );
            self.own_position = position.map(|o| (o.m_meet, o.m_apex));
            let in_path = position.is_some_and(|o| o.entry_in_path);
            if in_path || !position.is_some_and(|o| o.m_apex >= 0.0) {
                self.decision = if in_path { "attack_offset_insufficient" } else { "attack_no_ownership" };
                self.counters.attack_own_refused = self.counters.attack_own_refused.saturating_add(1);
                return;
            }
            self.counters.attack_own_entries = self.counters.attack_own_entries.saturating_add(1);
            (OwnPhase::Pending, s_d, zone_key)
        } else {
            (OwnPhase::Off, 0.0, 0)
        };
        if std::env::var_os("RACING_TRACE_ADMISSION").is_some() && (2850.0..3150.0).contains(&s) {
            use sim_math::DetMath;
            let offered=OffsetPath {start_s:s,start_offset:q_hold,target:offset,l_trans};
            let yaw=i.perceived.heading_error+env.trajectory.heading_offset_at(s);
            let (_,w0)=projected_half_extents(env.ego_half_length,env.ego_half_width,yaw);
            let error=i.perceived.t-env.trajectory.t_at(s)-q_hold;
            let stop=v*v/(2.0*env.a_brake.max(1.0));
            let span=l_trans.max(d_x).max(stop);
            let margin=|path:&OffsetPath,from:f64,len:f64| {
                let n=len.ceil() as usize;
                (0..=n).map(|k| {
                    let dx=from+len*k as f64/n.max(1) as f64;
                    let x=track.wrap_s(s+dx);
                    let f=track.frame_at(x);
                    let t=env.trajectory.t_at(x)+path.dt(track,x)+error;
                    let yaw=(env.trajectory.heading_offset_at(x).dtan()+path.dt1(track,x)).datan();
                    let (_,w)=projected_half_extents(env.ego_half_length,env.ego_half_width,yaw);
                    let w=w.max(w0)+0.30;
                    ((t-w+f.width_right).min(f.width_left-t-w),dx)
                }).min_by(|a,b|a.0.total_cmp(&b.0)).unwrap()
            };
            let straight=OffsetPath {start_s:s,start_offset:q_hold,target:q_hold,l_trans};
            let midpoint=track.wrap_s(s+l_trans);
            let rev_v=i.speed_profile.v_at(midpoint).min(v);
            let ret_len=offset_transition_length(env.scenario_offset-offset,rev_v,env.reaction_time,env.envelope);
            let retreat=OffsetPath {start_s:midpoint,start_offset:offset,target:env.scenario_offset,l_trans:ret_len};
            let all= i.view.relative_cars(track).take(24).map(|c|(c.id+1,c.ds,c.t,c.s_dot,c.t_dot)).collect::<Vec<_>>();
            let stock_ok=self.with_ctx(i,env,|ctx| traffic_ok(ctx,i.view.snapshot(),&straight,s,v,l_trans,env.reaction_time));
            let age=i.view.snapshot().age_ticks().unwrap_or(0) as f64*SIM_DT;
            // At admission, a return time is not known. Check an early abort
            // at the first completed offset under both coast and normal
            // brake intent; no future vehicle state is consulted.
            let abort_witness = [0.0, -env.a_brake.min(4.0)].map(|acc| {
                let horizon=(l_trans+ret_len)/(v*0.75).max(1.0) + env.reaction_time;
                let n=(horizon/SIM_DT).ceil() as usize;
                for k in 0..=n {
                    let t=(k as f64*SIM_DT).min(horizon);
                    let ds=(v*t+0.5*acc*t*t).max(0.0);
                    if ds<l_trans {continue}
                    let xs=track.wrap_s(s+ds);
                    let q=retreat.dt(track,xs);
                    let xy=env.trajectory.t_at(xs)+q+error;
                    let yaw=(env.trajectory.heading_offset_at(xs).dtan()+retreat.dt1(track,xs)).datan();
                    let (hl,hw)=projected_half_extents(env.ego_half_length,env.ego_half_width,yaw);
                    let dt=age+t;
                    for c in i.view.cars() {
                        let (cl,cw)=projected_half_extents(c.half_length,c.half_width,c.yaw_rel);
                        let cs=track.wrap_s(c.s+c.s_dot*dt);
                        let ct=c.t+c.t_dot*dt;
                        let lon=track.signed_delta_s(xs,cs).abs()-hl-cl;
                        let lat=(ct-xy).abs()-hw.max(w0)-cw;
                        // Report physical buffered margin, with the same
                        // reachable-body growth as the ordinary traffic gate.
                        let un_s=0.5*LON_ACCEL_ALLOWANCE*dt*dt;
                        let un_t=0.5*crate::traffic_gate::LAT_ACCEL_ALLOWANCE*dt*dt;
                        if lon<un_s+crate::traffic_gate::LON_MARGIN_M && lat<un_t+crate::traffic_gate::LAT_MARGIN_M {
                            return (c.id+1,t,ds,lon,lat,un_s,un_t);
                        }
                    }
                }
                (0,0.,0.,0.,0.,0.,0.)
            });
            eprintln!("abort_witness,{},{:.3},{:?}",i.tick,s,abort_witness);
            if std::env::var_os("RACING_TRACE_CONTRACT").is_some() &&
                (2920.0..2980.0).contains(&s) {
              let fdata=(0..=396).map(|k| {
                  let ds=k as f64;
                  let x=track.wrap_s(s+ds);
                  let f=track.frame_at(x);
                  let (r,l)=env.corridor.limit_bounds(x);
                  (ds,env.trajectory.t_at(x),f.curvature,f.width_left,f.width_right,r,l,
                     i.speed_profile.v_at(x),
                     env.envelope.max_lat_accel(i.speed_profile.v_at(x).min(v),0.0,1.0,1.0))
              }).collect::<Vec<_>>();
              let cars=i.view.cars().iter().map(|c| {
                   (c.id+1,track.signed_delta_s(s,c.s),c.t,c.s_dot,c.t_dot,c.half_length,c.half_width,c.yaw_rel)
              }).collect::<Vec<_>>();
              eprintln!("contract,{},{:.5},{:.5},{:.5},{:.5},{},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:?},{:?}",
                i.tick,s,v,i.perceived.t,yaw,opp.id+1,q_hold,offset,l_trans,d_x,ret_len,env.reaction_time,age,
                env.ego_half_length,env.ego_half_width,fdata,cars);
            }


            eprintln!("admission,{},{:.3},{:.3},{:.3},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:?},{:?},{:?},{},{:?}",
            i.tick,s,i.perceived.t,v*3.6,opp.id+1,q_hold,offset,l_trans,d_x,stop,span,ret_len,
              margin(&offered,0.,span),margin(&straight,0.,span),margin(&retreat,l_trans,ret_len+HOLD_PROBE_M),stock_ok,all);
        }
        self.attack = Some(AttackState {
            kind,
            offset,
            abort_remaining: d_x,
            s_x,
            d_pred: v_x_margin_m(env.risk),
            k_b: pair_k_b(env.risk),
            armed: true,
            m_seen: false,
            setup: false,
            s_d,
            ti_abort: false,
            zone_key,
            q_seen: false,
            last_s: s,
            returned_at: None,
            own,
            own_lead_braking_ticks: 0,
            dive_hold: None,
        });
        self.decision = if loss && dive.is_none() && !straight_ok { "loss_committed" } else { "attack_committed" };
        self.set_phase(EngagementPhase::Attack, i.tick);
        self.counters.attack_entries = self.counters.attack_entries.saturating_add(1);
        if dive.is_some() {
            self.counters.dive_entries = self.counters.dive_entries.saturating_add(1);
        }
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

    /// Overtaking v2 6.42 SU: the set-up commit. In Pressure (the caller), on a power-limited
    /// straight with a felt wake, before a heavy braking zone whose start is within
    /// `[l_att + 1.5 v, 3.5 v]`, with the lead at most `SETUP_CENTRE_GAP_MAX_M` ahead (centre):
    /// pull out to the inside (at least `I_INSIDE_OFFSET_M` from the reference line) when gates G
    /// and T, two-wide and bail-out hold and M is predicted by the lead's turn-in. `true` when it
    /// committed.
    fn try_setup(
        &mut self,
        i: &EngagementInput<'_>,
        env: &AttackEnv<'_>,
        opp: &PerceivedCar,
        v: f64,
        q_hold: f64,
        ahead: crate::attack::BrakingAhead,
    ) -> bool {
        let track = i.track;
        let s = track.wrap_s(i.perceived.s);
        if ahead.in_zone || !(opp.ds > 0.0 && opp.ds <= SETUP_CENTRE_GAP_MAX_M) {
            self.setup_decision = "zone_or_gap";
            self.counters.setup_refusals[0] += 1;
            return false;
        }
        let (Some(d_start), Some(d_end)) = (ahead.start, ahead.end) else {
            self.setup_decision = "no_braking_zone";
            return false;
        };
        // A heavy zone: the profile falls by at least `HEAVY_DROP_MPS` over it.
        let v_in = i.speed_profile.v_at(track.wrap_s(s + d_start));
        let mut v_min = v_in;
        let mut x = d_start;
        // Contract F1: the drop is measured to the apex when that lies beyond the run's end.
        let d_measure = if self.setup_apex_end {
            ownership::heavy_measure_end(track, i.speed_profile, s, d_start, d_end)
        } else {
            d_end
        };
        while x <= d_measure {
            v_min = v_min.min(i.speed_profile.v_at(track.wrap_s(s + x)));
            x += 5.0;
        }
        if v_in - v_min < HEAVY_DROP_MPS || d_start > v * T_SETUP_S {
            // D3 telemetry: which of the two conditions refused (the counter below is shared).
            self.setup_decision = if v_in - v_min < HEAVY_DROP_MPS { "heavy_drop" } else { "distance" };
            self.counters.setup_refusals[1] += 1;
            return false;
        }
        // 6.48 Pt: patience per opponent and zone, and after two aborts within a lap.
        let zone_key = braking_zone_key(track, i.speed_profile, s + d_start);
        if self.odo < self.setup_blocked_until
            || self
                .patience
                .iter()
                .any(|&(id, z, _, until)| id == opp.id && z == zone_key && self.odo < until)
        {
            self.setup_decision = "patience";
            self.counters.setup_refusals[3] += 1;
            return false;
        }
        let corner = corner_ahead(track, env.trajectory, s, d_start, d_end);
        let sign = if corner.inside_sign < 0.0 { -1.0 } else { 1.0 };
        let (_, opp_hw) = projected_half_extents(opp.half_length, opp.half_width, opp.yaw_rel);
        let required = env.ego_half_width + opp_hw + SIDE_CLEARANCE_M;
        let s_lead = track.wrap_s(s + opp.ds);
        // Amendment 3 (ownership on): the attacker lines up clear of the lead's body, `reach` and
        // 0.3 m beyond the lead's present shift, at least `I_INSIDE_OFFSET_M`, inside the corridor.
        let extra = if self.ownership { ownership::OFFSET_CLEAR_EXTRA_M } else { 0.0 };
        let offset = attack_offset(env.trajectory, track, s_lead, opp.t, sign, required + extra);
        let offset = sign * (sign * offset).max(I_INSIDE_OFFSET_M);
        // Contract F2-T3' (`SETUP_LEAD_RELATIVE`): the pull-out is against the lead's lateral position
        // where the paths meet, not a constant offset from the line: where the reference line swings
        // inside between the ego's station and the lead's (the turn-in), the lead is further inside
        // by that drift and a constant offset lands on it.
        let offset = if self.setup_lead_relative {
            let l0 = offset_transition_length(offset - q_hold, v, env.reaction_time, env.envelope);
            offset + sign * ownership::line_drift_inside(env.trajectory, track, s, opp.ds, sign, l0 + HOLD_PROBE_M)
        } else {
            offset
        };
        let offset = if self.ownership {
            let t_ref = env.trajectory.t_at(s_lead);
            clamp_target(env.corridor, Some(env.ego_half_width), s_lead, t_ref + offset) - t_ref
        } else {
            offset
        };
        let l_att = offset_transition_length(offset - q_hold, v, env.reaction_time, env.envelope);
        // 6.45: the window is time-only, `T_SETUP_MIN_S v <= d_start` (the move may still be under
        // way at the braking point; TI judges the outcome).
        if d_start < v * T_SETUP_MIN_S {
            self.setup_decision = "setup_window";
            self.counters.setup_refusals[2] += 1;
            return false;
        }
        // The lead's turn-in `s_d`: the first station after the braking point with the reference
        // curvature at `TURN_IN_KAPPA`, less `S_D_LEAD_M`.
        let _ = d_end;
        let s_d = turn_in_station(track, env.trajectory, track.wrap_s(s + d_start));
        // 6.48: V is not a gate; its prediction is telemetry only.
        let path = OffsetPath {
            start_s: s,
            start_offset: q_hold,
            target: offset,
            l_trans: l_att,
        };
        let span = (corner.exit + HOLD_PROBE_M).min(SPAN_MAX_M);
        let length = span.max(l_att + HOLD_PROBE_M);
        let snapshot = i.view.snapshot().without_car(opp.id);
        let exempt = self.ownership;
        let geometry = self.with_ctx_ex(i, env, exempt, |ctx| {
            attack_geometry_ok(
                ctx,
                v,
                &|x| i.speed_profile.v_at(track.wrap_s(x)),
                &path,
                s,
                length,
                l_att + HOLD_PROBE_M,
            )
        });
        if !geometry {
            self.setup_decision = "geometry";
            self.counters.setup_refusals[4] += 1;
            return false;
        }
        let traffic = self.with_ctx(i, env, |ctx| {
            traffic_ok(ctx, &snapshot, &path, s, v, l_att + HOLD_PROBE_M, env.reaction_time)
        });
        if !traffic {
            self.setup_decision = "traffic";
            self.counters.setup_refusals[4] += 1;
            return false;
        }
        let t_shift = opp.t - env.trajectory.t_at(s_lead);
        let t_attack = |x: f64| {
            clamp_target(
                env.corridor,
                Some(env.ego_half_width),
                x,
                env.trajectory.t_at(x) + path.dt(track, x),
            )
        };
        let t_lead = |x: f64| env.corridor.clamp_limits(x, env.trajectory.t_at(x) + t_shift);
        let d_to = corner.exit + HOLD_PROBE_M;
        let d_x = conflict_station(track, s, l_att, d_to, required, &t_attack, &t_lead);
        let needed = two_wide_width(
            env.ego_half_width,
            opp_hw,
            SIDE_CLEARANCE_M,
            two_wide_extra_m(env.risk),
        );
        let width = |x: f64| {
            let (right, left) = env.corridor.limit_bounds(x);
            left - right
        };
        if !two_wide_ok(track, s, d_x, corner.exit, needed, &width) {
            self.setup_decision = "two_wide";
            self.counters.setup_refusals[5] += 1;
            return false;
        }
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
            v_x_margin_m(env.risk),
            pair_k_b(env.risk),
        );
        if v_x < v {
            self.setup_decision = "bailout_infeasible";
            self.counters.setup_refusals[5] += 1;
            return false;
        }
        // Overtaking v3 G2 step 1 (Position): the dive must be predicted to own the apex.
        let own = if self.ownership {
            let lateral = LateralPath::Offset(path);
            let position = ownership::ownership_prediction(
                &OwnInput {
                    track,
                    corridor: env.corridor,
                    pred: env.pred,
                    ego: OwnEgo { dive_f: self.dive_limits.factor(zone_key), ..env.own },
                    ego_s: i.perceived.s,
                    ego_v: i.perceived.speed.max(0.0),
                    ego_half_length: env.ego_half_length,
                    ego_half_width: env.ego_half_width,
                    path: Some(&lateral),
                    opp,
                    meet_margin: self.meet_margin_m(),
                    lead_kb: self.own_lead_kb.unwrap_or(ownership::K_C),
                    opp_delay_s: self.own_delay_s,
                    fix_extrap: self.own_fix.0,
                    fix_pace_one: self.own_fix.1,
                    extrap_speed_only: false,
                    cf_telemetry: self.own_cf,
                    opp_x: None,
                    hindsight: None,
                },
                OwnPlan::Dive,
            );
            self.own_position = position.map(|o| (o.m_meet, o.m_apex));
            if position.is_some_and(|o| o.entry_in_path) {
                // Amendment 3: the paths are already in conflict when the cars close in.
                self.setup_decision = "offset_insufficient";
                self.counters.ownership_refused = self.counters.ownership_refused.saturating_add(1);
                self.counters.ownership_offset_insufficient =
                    self.counters.ownership_offset_insufficient.saturating_add(1);
                return false;
            }
            let owns = position.is_some_and(|o| o.m_apex >= 0.0);
            if !owns {
                self.setup_decision = "no_ownership";
                self.counters.ownership_refused = self.counters.ownership_refused.saturating_add(1);
                return false;
            }
            OwnPhase::Pending
        } else {
            OwnPhase::Off
        };
        if std::env::var_os("RACING_TRACE_ADMISSION").is_some() && (2850.0..3150.0).contains(&s) {
            use sim_math::DetMath;
            let l_trans=l_att;
            let offered=OffsetPath {start_s:s,start_offset:q_hold,target:offset,l_trans};
            let yaw=i.perceived.heading_error+env.trajectory.heading_offset_at(s);
            let (_,w0)=projected_half_extents(env.ego_half_length,env.ego_half_width,yaw);
            let error=i.perceived.t-env.trajectory.t_at(s)-q_hold;
            let stop=v*v/(2.0*env.a_brake.max(1.0));
            let span=l_trans.max(d_x).max(stop);
            let margin=|path:&OffsetPath,from:f64,len:f64| {
                let n=len.ceil() as usize;
                (0..=n).map(|k| {
                    let dx=from+len*k as f64/n.max(1) as f64;
                    let x=track.wrap_s(s+dx);
                    let f=track.frame_at(x);
                    let t=env.trajectory.t_at(x)+path.dt(track,x)+error;
                    let yaw=(env.trajectory.heading_offset_at(x).dtan()+path.dt1(track,x)).datan();
                    let (_,w)=projected_half_extents(env.ego_half_length,env.ego_half_width,yaw);
                    let w=w.max(w0)+0.30;
                    ((t-w+f.width_right).min(f.width_left-t-w),dx)
                }).min_by(|a,b|a.0.total_cmp(&b.0)).unwrap()
            };
            let straight=OffsetPath {start_s:s,start_offset:q_hold,target:q_hold,l_trans};
            let midpoint=track.wrap_s(s+l_trans);
            let rev_v=i.speed_profile.v_at(midpoint).min(v);
            let ret_len=offset_transition_length(env.scenario_offset-offset,rev_v,env.reaction_time,env.envelope);
            let retreat=OffsetPath {start_s:midpoint,start_offset:offset,target:env.scenario_offset,l_trans:ret_len};
            let all= i.view.relative_cars(track).take(24).map(|c|(c.id+1,c.ds,c.t,c.s_dot,c.t_dot)).collect::<Vec<_>>();
            let stock_ok=self.with_ctx(i,env,|ctx| traffic_ok(ctx,i.view.snapshot(),&straight,s,v,l_trans,env.reaction_time));
            let age=i.view.snapshot().age_ticks().unwrap_or(0) as f64*SIM_DT;
            // At admission, a return time is not known. Check an early abort
            // at the first completed offset under both coast and normal
            // brake intent; no future vehicle state is consulted.
            let abort_witness = [0.0, -env.a_brake.min(4.0)].map(|acc| {
                let horizon=(l_trans+ret_len)/(v*0.75).max(1.0) + env.reaction_time;
                let n=(horizon/SIM_DT).ceil() as usize;
                for k in 0..=n {
                    let t=(k as f64*SIM_DT).min(horizon);
                    let ds=(v*t+0.5*acc*t*t).max(0.0);
                    if ds<l_trans {continue}
                    let xs=track.wrap_s(s+ds);
                    let q=retreat.dt(track,xs);
                    let xy=env.trajectory.t_at(xs)+q+error;
                    let yaw=(env.trajectory.heading_offset_at(xs).dtan()+retreat.dt1(track,xs)).datan();
                    let (hl,hw)=projected_half_extents(env.ego_half_length,env.ego_half_width,yaw);
                    let dt=age+t;
                    for c in i.view.cars() {
                        let (cl,cw)=projected_half_extents(c.half_length,c.half_width,c.yaw_rel);
                        let cs=track.wrap_s(c.s+c.s_dot*dt);
                        let ct=c.t+c.t_dot*dt;
                        let lon=track.signed_delta_s(xs,cs).abs()-hl-cl;
                        let lat=(ct-xy).abs()-hw.max(w0)-cw;
                        // Report physical buffered margin, with the same
                        // reachable-body growth as the ordinary traffic gate.
                        let un_s=0.5*LON_ACCEL_ALLOWANCE*dt*dt;
                        let un_t=0.5*crate::traffic_gate::LAT_ACCEL_ALLOWANCE*dt*dt;
                        if lon<un_s+crate::traffic_gate::LON_MARGIN_M && lat<un_t+crate::traffic_gate::LAT_MARGIN_M {
                            return (c.id+1,t,ds,lon,lat,un_s,un_t);
                        }
                    }
                }
                (0,0.,0.,0.,0.,0.,0.)
            });
            eprintln!("abort_witness,{},{:.3},{:?}",i.tick,s,abort_witness);
            if std::env::var_os("RACING_TRACE_CONTRACT").is_some() &&
                (2920.0..2980.0).contains(&s) {
              let fdata=(0..=396).map(|k| {
                  let ds=k as f64;
                  let x=track.wrap_s(s+ds);
                  let f=track.frame_at(x);
                  let (r,l)=env.corridor.limit_bounds(x);
                  (ds,env.trajectory.t_at(x),f.curvature,f.width_left,f.width_right,r,l,
                     i.speed_profile.v_at(x),
                     env.envelope.max_lat_accel(i.speed_profile.v_at(x).min(v),0.0,1.0,1.0))
              }).collect::<Vec<_>>();
              let cars=i.view.cars().iter().map(|c| {
                   (c.id+1,track.signed_delta_s(s,c.s),c.t,c.s_dot,c.t_dot,c.half_length,c.half_width,c.yaw_rel)
              }).collect::<Vec<_>>();
              eprintln!("contract,{},{:.5},{:.5},{:.5},{:.5},{},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:?},{:?}",
                i.tick,s,v,i.perceived.t,yaw,opp.id+1,q_hold,offset,l_trans,d_x,ret_len,env.reaction_time,age,
                env.ego_half_length,env.ego_half_width,fdata,cars);
            }


            eprintln!("admission,{},{:.3},{:.3},{:.3},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:?},{:?},{:?},{},{:?}",
            i.tick,s,i.perceived.t,v*3.6,opp.id+1,q_hold,offset,l_trans,d_x,stop,span,ret_len,
              margin(&offered,0.,span),margin(&straight,0.,span),margin(&retreat,l_trans,ret_len+HOLD_PROBE_M),stock_ok,all);
        }
        self.attack = Some(AttackState {
            kind: AttackKind::Braking,
            offset,
            abort_remaining: d_x,
            s_x,
            d_pred: v_x_margin_m(env.risk),
            k_b: pair_k_b(env.risk),
            armed: false,
            m_seen: false,
            setup: true,
            s_d,
            ti_abort: false,
            zone_key,
            q_seen: false,
            last_s: s,
            returned_at: None,
            own,
            own_lead_braking_ticks: 0,
            dive_hold: None,
        });
        self.decision = "setup_committed";
        self.set_phase(EngagementPhase::Attack, i.tick);
        self.counters.attack_entries = self.counters.attack_entries.saturating_add(1);
        self.counters.setup_entries = self.counters.setup_entries.saturating_add(1);
        self.counters.attack_braking_entries =
            self.counters.attack_braking_entries.saturating_add(1);
        self.target = Some(offset);
        true
    }

    fn completed_release_endpoint(
        i: &EngagementInput<'_>,
        env: &AttackEnv<'_>,
        request: f64,
    ) -> Option<f64> {
        let Some((PathOwner::Engagement, LateralPath::Offset(path))) = env.lateral else {
            return None;
        };
        let s = i.track.wrap_s(i.perceived.s);
        let delta = request - env.scenario_offset;
        let there = path.target - env.scenario_offset;
        if !path.is_complete(i.track, s)
            // Only an existing inward adjustment of our own held path.
            // An unrelated owner, side change, or turn back toward the
            // racing line may not replace the release lock.
            || (path.start_offset - request).abs() > SIDE_CLEARANCE_M / 2.0
            || there.signum() != delta.signum()
            || there.abs() < SIDE_CLEARANCE_M
            || (delta.abs() - there.abs()) <= SIDE_CLEARANCE_M / 2.0
        {
            return None;
        }
        Some(path.target)
    }

    /// The checked return to the scenario offset: gate G and gate T (every car, the passed
    /// or overtaken one included) for the return path from where the Planner holds the
    /// attack line. `true` when the engagement may release its target now.
    fn checked_return(&mut self, i: &EngagementInput<'_>, env: &AttackEnv<'_>) -> bool {
        self.return_decision = "-";
        let track = i.track;
        let s = track.wrap_s(i.perceived.s);
        let v = i.perceived.speed.max(0.0);
        let q_hold = match env.lateral {
            // Nothing is being held: there is nothing to return from.
            None => return true,
            Some((_, p)) if p.is_complete(track, s) => p.target(),
            // A path is still moving: the Planner would ignore a new target.
            Some((owner, path)) => {
                if std::env::var_os("RACING_TRACE_ANTE").is_some() && (3100.0..3520.0).contains(&s) && i.tick % 6 == 0 {
                    eprintln!("ante_move,{},{:.3},{:.3},{:.3},{:?},{:.3},{:.5},{:.5},{:.3},{}", i.tick,s,i.perceived.t,v*3.6,owner,
                        path.dt(track,s),path.dt1(track,s),path.dt2(track,s),path.target(), i.lead.map_or(0,|id|id+1));
                }
                self.return_decision = "path_in_motion";
                return false;
            }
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
        // gate T keeps cars alongside, behind, or reachable during the return.
        let age = i.view.snapshot().age_ticks().unwrap_or(0) as f64 * SIM_DT;
        let snapshot = i.view.snapshot().without_cars_where(|c| {
            let (hl, _) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
            let ds = track.signed_delta_s(s + v * age, c.s + c.s_dot * age);
            let sweep_time = length / v.max(1.0) + env.reaction_time;
            let closing = (v - c.s_dot).max(0.0);
            let horizon = age + sweep_time;
            let uncertainty = 0.5 * LON_ACCEL_ALLOWANCE * horizon * horizon;
            ds - closing * sweep_time - uncertainty
                >= env.ego_half_length + hl + RETURN_AHEAD_MARGIN_M
        });
        let reason = self.with_ctx(i, env, |ctx| {
            if !attack_geometry_ok(
                ctx,
                v,
                &|x| i.speed_profile.v_at(track.wrap_s(x)),
                &path,
                s,
                length,
                0.0,
            ) {
                "geometry"
            } else if !traffic_ok(ctx, &snapshot, &path, s, v, length, env.reaction_time) {
                "traffic"
            } else {
                "-"
            }
        });
        // Observe exactly the same accepted full-return state. A failed
        // complete return may still leave a narrower legal same-side path.
        static PARTIAL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *PARTIAL.get_or_init(|| std::env::var_os("RACING_TRACE_PARTIAL").is_some())
            && self.clear_road_release && env.view_fresh && i.tick % 3 == 0
        {
            use sim_math::DetMath;
            let continuation = env.lateral.unwrap().1;
            let raw = |x| env.trajectory.t_at(x) + continuation.dt(track, x);
            let error = i.perceived.t - raw(s);
            let yaw = i.perceived.heading_error + env.trajectory.heading_offset_at(s);
            let (_, w0) = projected_half_extents(env.ego_half_length, env.ego_half_width, yaw);
            let runway = crate::interaction::look_ahead(v).max(l_ret);
            let margin = |p: &dyn Fn(f64) -> (f64, f64), len: f64| -> f64 {
                let n = len.ceil() as usize;
                (0..=n).map(|k| {
                    let x = track.wrap_s(s + len * k as f64 / n.max(1) as f64);
                    let f = track.frame_at(x);
                    let (t, dt) = p(x);
                    let yaw = (env.trajectory.heading_offset_at(x).dtan() + dt).datan();
                    let (_, w) = projected_half_extents(env.ego_half_length, env.ego_half_width, yaw);
                    let w = w.max(w0) + 0.30;
                    (t + error - w + f.width_right).min(f.width_left - t - error - w)
                }).fold(f64::INFINITY, f64::min)
            };
            let danger = margin(&|x| (raw(x), continuation.dt1(track, x)), runway);
            if danger < 0.0 || (3100.0..3520.0).contains(&s) {
                let results = self.with_ctx(i, env, |ctx| {
                    [0.25, 0.50, 0.75, 1.0].map(|part| {
                        let target = q_hold + part * (env.scenario_offset - q_hold);
                        let len = offset_transition_length(target - q_hold, v, env.reaction_time, env.envelope);
                        let path = OffsetPath { start_s: s, start_offset: q_hold, target, l_trans: len };
                        let end = runway.max(len + HOLD_PROBE_M);
                        let y = margin(&|x| (env.trajectory.t_at(x) + path.dt(track, x), path.dt1(track, x)), end);
                        let geometry = attack_geometry_ok(ctx, v, &|x| i.speed_profile.v_at(track.wrap_s(x)), &path, s, end, 0.0);
                        let shifted = LateralPath::Offset(path);
                        let report = crate::traffic_gate::check_traffic(ctx, &crate::traffic_gate::TrafficQuery {
                            snapshot: i.view.snapshot(), path: &shifted, start_s: track.wrap_s(s + v * age),
                            length: end, speed: v, reaction_time: env.reaction_time, passer: None,
                        });
                        let inherited = (y >= 0.0 && geometry).then(|| {
                            let response = env.reaction_time + age;
                            // Shadow only: check coasting and modest speed drift. No
                            // actual authority to use the path is granted here.
                            let horizon = end / v.max(1.0) + env.reaction_time;
                            let n = (horizon / SIM_DT).ceil() as usize;
                            for k in 0..=n {
                                let elapsed = (k as f64 * SIM_DT).min(horizon);
                                let obs_elapsed = age + elapsed;
                                let u = 0.5 * LON_ACCEL_ALLOWANCE * obs_elapsed * obs_elapsed;
                                let ut = 0.5 * crate::traffic_gate::LAT_ACCEL_ALLOWANCE * obs_elapsed * obs_elapsed;
                                for sign in [-1.0, 0.0, 1.0] {
                                    let x = track.wrap_s(s + (v * obs_elapsed + sign * 0.5 * elapsed * elapsed).max(0.0));
                                    let yy = |q: &LateralPath| {
                                        let yaw = (env.trajectory.heading_offset_at(x).dtan() + q.dt1(track,x)).datan();
                                        let dims = projected_half_extents(env.ego_half_length,env.ego_half_width,yaw);
                                        (env.trajectory.t_at(x) + q.dt(track,x) + error, dims.0, dims.1.max(w0))
                                    };
                                    let (new_t,nl,nw) = yy(&shifted);
                                    let (old_t,ol,ow) = yy(&continuation);
                                    for c in i.view.cars() {
                                        let cs = track.wrap_s(c.s + c.s_dot * obs_elapsed);
                                        let ct = c.t+c.t_dot*obs_elapsed;
                                        let (cl,cw)=projected_half_extents(c.half_length,c.half_width,c.yaw_rel);
                                        let dx=track.signed_delta_s(x,cs).abs();
                                        let physical=dx-nl-cl-u;
                                        let lateral=(new_t-ct).abs()-nw-cw-ut-crate::traffic_gate::LAT_MARGIN_M;
                                        let old_lateral=(old_t-ct).abs()-ow-cw-ut-crate::traffic_gate::LAT_MARGIN_M;
                                        let lon=physical-crate::traffic_gate::LON_MARGIN_M;
                                        if lon > 0.0 || lateral > 0.0 { continue; }
                                        // At the shared prefix don't make a real overlapping
                                        // body legal. A conservative conflict can only be
                                        // inherited while physical rear room is still proven
                                        // and this route isn't reducing the existing room.
                                        let rear = track.signed_delta_s(x,cs) < 0.0;
                                        let inherited_prefix = elapsed <= response && rear
                                            && physical > 0.30 && nl <= ol + 0.001
                                            && lateral + 0.001 >= old_lateral;
                                        if !inherited_prefix {
                                            return (c.id+1,elapsed,sign,physical,lateral,old_lateral);
                                        }
                                    }
                                }
                            }
                            (0,0.,0.,0.,0.,0.)
                        });
                        (part, target, len, y, geometry, report.reason, report.conflict_time, inherited)
                    })
                });
                eprintln!("partial,{},{:.3},{:.3},{:.3},{:.3},{:.3},{},{:?}",i.tick,s,i.perceived.t,v*3.6,q_hold,danger,reason,results);
            }
        }
        self.return_decision = reason;
        reason == "-"
    }

    /// Overtaking v3 G2: the ownership predictions for the opponent now, repeated at most every
    /// [`OWN_EVAL_TICKS`] ticks (in between the last is held). `path` is the ego's lateral path.
    fn own_refresh(
        &mut self,
        i: &EngagementInput<'_>,
        env: &AttackEnv<'_>,
        opp: &PerceivedCar,
        path: Option<&LateralPath>,
        zone_key: i64,
    ) -> OwnTelemetry {
        if let Some(t) = self.own_last {
            if t.opponent == opp.id && i.tick.saturating_sub(t.tick) < OWN_EVAL_TICKS {
                return t;
            }
        }
        let hs_x: Option<Vec<f64>> = self.own_hs.as_ref().map(|h| {
            let t0 = i.tick as usize;
            let at = |j: usize| h.get(j).copied().or_else(|| h.last().copied()).unwrap_or(0.0);
            let base = at(t0);
            (0..=ownership::OWN_STEPS).map(|k| at(t0 + 6 * k) - base).collect()
        });
        let table_and_inp = OwnInput {
            track: i.track,
            corridor: env.corridor,
            pred: env.pred,
            ego: OwnEgo { dive_f: self.dive_limits.factor(zone_key), ..env.own },
            ego_s: i.perceived.s,
            ego_v: i.perceived.speed.max(0.0),
            ego_half_length: env.ego_half_length,
            ego_half_width: env.ego_half_width,
            path,
            opp,
            meet_margin: self.meet_margin_m(),
            lead_kb: self.own_lead_kb.unwrap_or(ownership::K_C),
            opp_delay_s: self.own_delay_s,
            fix_extrap: self.own_fix.0,
            // Contract BP1 (revised): pace 1.0 is independent of BP1 (OK3 `OWN_PSF_B` only);
            // BP1 on does not change the Pending prediction's perceived pace.
            fix_pace_one: self.own_fix.1,
            extrap_speed_only: false,
            cf_telemetry: self.own_cf,
            opp_x: None,
            hindsight: hs_x.as_deref(),
        };
        let t = ownership::evaluate(&table_and_inp, i.tick);
        // Only the evaluation just before (same opponent, consecutive) is a continuation.
        self.own_prev = self
            .own_last
            .filter(|p| p.opponent == opp.id && i.tick.saturating_sub(p.tick) <= 2 * OWN_EVAL_TICKS);
        self.own_last = Some(t);
        t
    }

    /// One step of Attack, Alongside, Complete or Abort.
    fn attack_step(&mut self, i: &EngagementInput<'_>, opp: &PerceivedCar) -> Option<Pressure> {
        let (Some(env), Some(mut st)) = (i.attack.as_ref(), self.attack) else {
            // An attack phase without its inputs cannot continue.
            self.decision = "attack_inputs_lost";
            self.drop_belief();
            return None;
        };
        self.abort_cap = None;
        let track = i.track;
        let s = track.wrap_s(i.perceived.s);
        let advance = track.signed_delta_s(st.last_s, s);
        st.abort_remaining -= advance;
        st.last_s = s;
        let (opp_hl, opp_hw) = projected_half_extents(opp.half_length, opp.half_width, opp.yaw_rel);
        let sum_hl = env.ego_half_length + opp_hl;
        let ds = opp.ds;
        let mut phase = self.belief.map_or(EngagementPhase::Attack, |b| b.phase);
        // The qualifying overlap Q (B1): the nose at least `Q_OVERLAP_M` past the lead's tail and
        // the bodies laterally separated by the projected half widths.
        let lateral_gap = (i.perceived.t - opp.t).abs();
        let q = ds <= sum_hl - q_overlap_attacker_m(env.risk)
            && lateral_gap >= env.ego_half_width + opp_hw;
        if q && !st.q_seen {
            st.q_seen = true;
            self.counters.q_reached = self.counters.q_reached.saturating_add(1);
        }

        // Overtaking v2 6.25 W1: once the lead is past the conflict station and the attack runs
        // on (S5), the station is re-anchored to the next station where the two lines come within
        // `required`, so `v_X` keeps its meaning (stop behind the lead where the lines meet) and
        // never becomes an in-path bound against a car that is not in path.
        if self.live_abort
            && matches!(phase, EngagementPhase::Attack | EngagementPhase::Alongside)
            && track.signed_delta_s(track.wrap_s(s + ds), st.s_x) <= 0.0
        {
            let required = env.ego_half_width + opp_hw + SIDE_CLEARANCE_M;
            let s_lead = track.wrap_s(s + ds);
            let t_shift = opp.t - env.trajectory.t_at(s_lead);
            let offset = st.offset;
            let t_attack = |x: f64| {
                clamp_target(
                    env.corridor,
                    Some(env.ego_half_width),
                    x,
                    env.trajectory.t_at(x) + offset,
                )
            };
            let t_lead =
                |x: f64| env.corridor.clamp_limits(x, env.trajectory.t_at(x) + t_shift);
            let from = ds.max(0.0);
            let d_x = conflict_station(
                track,
                s,
                from,
                from + REANCHOR_SPAN_M,
                required,
                &t_attack,
                &t_lead,
            );
            st.s_x = track.wrap_s(s + d_x);
        }
        // Overtaking v2 6.21 M: the attacker's front axle at or ahead of the lead's mirror.
        let m_now = ds <= env.ego_half_length - opp_hl + MIRROR_MINUS_AXLE_M
            && lateral_gap >= env.ego_half_width + opp_hw;
        if m_now && !st.m_seen {
            st.m_seen = true;
            if st.setup {
                // 6.48 Pt: M earned resets the patience of this opponent and zone.
                let key = st.zone_key;
                self.patience.retain(|e| !(e.0 == opp.id && e.1 == key));
            }
            self.counters.m_reached = self.counters.m_reached.saturating_add(1);
        }
        // Overtaking v3 G2: the ownership predictions of a set-up attack (telemetry with the switch
        // off) and, with it on, the Go decision, the waivers and the give-up.
        let mut own_waive = false;
        let mut own_giveup = false;
        // Contract AO1: a plain attack committed with the ownership logic (`own` not `Off`; plain
        // attacks are always `Off` without the switch).
        let plain_own = !st.setup && st.own != OwnPhase::Off;
        // Contract DI1-B: the dive Go's held offset is the target while the Go stands.
        let mut dive_hold_active = false;
        if (st.setup || plain_own)
            && st.returned_at.is_none()
            && matches!(phase, EngagementPhase::Attack | EngagementPhase::Alongside)
        {
            let path = env.lateral.map(|(_, p)| p);
            let t = self.own_refresh(i, env, opp, path.as_ref(), st.zone_key);
            let past = |a: f64| track.signed_delta_s(s, a) <= 0.0
                || track.signed_delta_s(track.wrap_s(s + ds), a) <= 0.0;
            let body_overlap = ds.abs() < sum_hl && lateral_gap < env.ego_half_width + opp_hw;
            // The Go decision is taken at the ego's braking onset, or before it when the turn-in abort
            // is due: the lead is ahead of the ego, so it reaches its turn-in station earlier than the
            // ego reaches its own braking onset, and an abort that comes first would leave no Go
            // ever (found in the G2 rows: every attack ended at the turn-in with the decision pending).
            let ti_due = !st.m_seen && !m_now && {
                let d_sd = track.signed_delta_s(track.wrap_s(s + ds), st.s_d);
                d_sd <= 0.0
            };
            // Amendment 4 B: the Go waits until the opponent's braking has been measured.
            // Latched once settled (a lift after that does not undo it).
            if env.pred.model.decel(opp.id) > OWN_BRAKING_DECEL_MPS2 {
                st.own_lead_braking_ticks = st.own_lead_braking_ticks.saturating_add(1);
            } else if st.own_lead_braking_ticks < OWN_GO_SETTLE_TICKS {
                st.own_lead_braking_ticks = 0;
            }
            let lead_braking_settled = st.own_lead_braking_ticks >= OWN_GO_SETTLE_TICKS;
            match st.own {
                OwnPhase::Pending
                    if ti_due
                        || lead_braking_settled && ownership::at_braking_onset(
                            track,
                            i.speed_profile,
                            s,
                            i.perceived.speed,
                            env.reaction_time,
                        ) =>
                {
                    let z = 1.0 - env.risk;
                    let meets = |o: Option<ownership::Ownership>| {
                        o.is_some_and(|o| o.at_least(z * o.sigma))
                    };
                    let a = ownership::apex_station(track, i.speed_profile, s);
                    if self.own_cf {
                        // Telemetry only: the Go condition with each prediction, and M of the plan
                        // the decision as is takes (Normal if it meets, else Dive).
                        let dive_used = !meets(t.normal);
                        let row = |n: Option<ownership::Ownership>, d: Option<ownership::Ownership>| {
                            let o = if dive_used { d } else { n };
                            o.map(|o| (a.is_some() && (meets(n) || meets(d)), o.m_meet, o.m_apex))
                                .or(Some((a.is_some() && (meets(n) || meets(d)), f64::NAN, f64::NAN)))
                        };
                        self.own_cf_m = [row(t.normal, t.dive), row(t.cf[0], t.cf[1]), row(t.cf[4], t.cf[5])];
                    }
                    st.own = match a {
                        Some(s_a) if meets(t.normal) => OwnPhase::Go { dive: false, s_a },
                        Some(s_a) if meets(t.dive) => OwnPhase::Go { dive: true, s_a },
                        _ => OwnPhase::NoGo,
                    };
                    if self.dive_inside_hold && matches!(st.own, OwnPhase::Go { dive: true, .. }) {
                        st.dive_hold = t.dive.and_then(|o| {
                            dive_inside_offset(
                                env.corridor,
                                env.pred.trajectory,
                                env.ego_half_width,
                                track,
                                o.dbg.k_entry,
                                o.dbg.s_entry,
                                st.offset,
                            )
                        });
                    }
                    match st.own {
                        OwnPhase::Go { dive, .. } => {
                            self.counters.ownership_go = self.counters.ownership_go.saturating_add(1);
                            if dive {
                                self.counters.ownership_go_dive =
                                    self.counters.ownership_go_dive.saturating_add(1);
                            }
                        }
                        _ => {
                            // No Go: `v_X` is armed at once; the existing aborts end the attack.
                            if t.normal.is_some_and(|o| o.entry_in_path)
                                || t.dive.is_some_and(|o| o.entry_in_path)
                            {
                                self.counters.ownership_offset_insufficient =
                                    self.counters.ownership_offset_insufficient.saturating_add(1);
                            }
                            st.armed = true;
                            self.counters.ownership_no_go =
                                self.counters.ownership_no_go.saturating_add(1);
                        }
                    }
                }
                _ => {}
            }
            if let OwnPhase::Go { dive, s_a } = st.own {
                dive_hold_active = dive && !past(s_a);
                if !past(s_a) {
                    // Owned or not: the opponent already behind the ego's mirror is owned.
                    let plan = if dive { t.dive } else { t.normal };
                    // Contract MJ1: a meet that jumped earlier than the last evaluation's
                    // continuation is not used for the give-up (the apex still is).
                    let prev = self.own_prev.and_then(|p| if dive { p.dive } else { p.normal });
                    let jumped = self.meet_jump_guard
                        && plan.zip(prev).is_some_and(|(o, p)| meet_jumped(&o, &p));
                    let lost = ds > 0.0
                        && plan.is_none_or(|o| (!jumped && o.m_meet < 0.0) || o.m_apex < 0.0);
                    if self.own_cf {
                        // Telemetry only: the same condition with the counterfactual predictions.
                        let cf_lost = |i: usize| {
                            let plan = t.cf[i + usize::from(dive)];
                            let prev = self.own_prev.and_then(|p| p.cf[i + usize::from(dive)]);
                            let jumped = self.meet_jump_guard
                                && plan.zip(prev).is_some_and(|(o, p)| meet_jumped(&o, &p));
                            ds > 0.0
                                && plan.is_none_or(|o| (!jumped && o.m_meet < 0.0) || o.m_apex < 0.0)
                        };
                        self.own_cf_lost = [lost, cf_lost(0), cf_lost(2)];
                        let m = |o: Option<ownership::Ownership>| {
                            Some((false, o.map_or(f64::NAN, |o| o.m_meet), o.map_or(f64::NAN, |o| o.m_apex)))
                        };
                        let d = usize::from(dive);
                        self.own_cf_gu = [m(plan), m(t.cf[d]), m(t.cf[4 + d])];
                    }
                    if ds > 0.0
                        && jumped
                        && plan.is_some_and(|o| o.m_meet < 0.0 && o.m_apex >= 0.0)
                    {
                        self.counters.meet_jump_kept_ticks =
                            self.counters.meet_jump_kept_ticks.saturating_add(1);
                    }
                    if lost {
                        // Give up. Before the point of no return the ego can still brake behind:
                        // `v_X` is re-armed. After it the ego holds its side, capped below the
                        // opponent, and makes the checked return.
                        let late = t.full.is_some_and(|f| f.m_meet >= PNR_M);
                        st.own = OwnPhase::GaveUp;
                        own_giveup = true;
                        self.counters.ownership_give_up =
                            self.counters.ownership_give_up.saturating_add(1);
                        if late {
                            st.ti_abort = true;
                            st.armed = false;
                            self.counters.ownership_give_up_late =
                                self.counters.ownership_give_up_late.saturating_add(1);
                        } else {
                            st.armed = true;
                        }
                    } else if !body_overlap {
                        own_waive = true;
                        self.own_waiver = Some(opp.id);
                        self.own_dive = dive.then(|| self.dive_limits.factor(st.zone_key));
                    }
                }
            }
        }
        // Contract AO1: a plain attack's No-Go ends it at once while not yet alongside (the set-up's
        // No-Go ends at the lead's turn-in, TI, which a plain attack does not have).
        let plain_no_go = plain_own
            && st.own == OwnPhase::NoGo
            && ds > sum_hl
            && st.returned_at.is_none()
            && matches!(phase, EngagementPhase::Attack);
        // The conflict bound `v_X`: waived by Q, re-armed only at a positive bumper gap
        // (`ds > sum_hl`); never again after Complete or once the Abort's checked return has
        // released the target.
        if st.returned_at.is_some() || phase == EngagementPhase::Complete || (st.armed && q) {
            st.armed = false;
        } else if !st.armed && ds > sum_hl {
            st.armed = true;
        }
        // Overtaking v2 6.42 V: a set-up attack keeps `v_X` off while M is predicted by the lead's
        // turn-in; once the prediction fails behind the lead, `v_X` re-arms at once.
        if (st.setup && (!st.m_seen || own_waive) || plain_own && own_waive)
            && !matches!(st.own, OwnPhase::NoGo | OwnPhase::GaveUp)
            && matches!(phase, EngagementPhase::Attack | EngagementPhase::Alongside)
            && st.returned_at.is_none()
        {
            // 6.48: a set-up attack waives `v_X` until TI (or the anomalous abort); V's
            // prediction is telemetry only. G2: ownership (a Go) waives it until the apex.
            st.armed = false;
        }

        // Ahead by the pass distance: Complete, from Attack, Alongside or Abort.
        if phase != EngagementPhase::Complete && ds <= -(sum_hl + COMPLETE_MARGIN_M) {
            phase = EngagementPhase::Complete;
            self.set_phase(phase, i.tick);
            st.armed = false;
        }
        match phase {
            EngagementPhase::Attack | EngagementPhase::Alongside => {
                self.decision = "attack_running";
                if phase == EngagementPhase::Attack {
                    self.counters.attack_ticks = self.counters.attack_ticks.saturating_add(1);
                    if ds <= sum_hl {
                        self.decision = "alongside_entered";
                        phase = EngagementPhase::Alongside;
                        self.set_phase(phase, i.tick);
                        self.counters.alongside_entries =
                            self.counters.alongside_entries.saturating_add(1);
                    }
                } else {
                    self.counters.alongside_ticks = self.counters.alongside_ticks.saturating_add(1);
                }
                // An anomalous opponent ends the pass at once. At the conflict station, and
                // every tick after it: abort unless Complete (above) or Q holds.
                let anomalous = env.pred.model.is_anomalous(opp.id);
                // Overtaking v2 S5 (docs/overtaking-v2.md 6.15): past the precomputed station the
                // attack ends only when the lines actually meet (laterally inside the two half
                // widths plus the side clearance) or `ATTACK_EXTEND_MAX_M` beyond it.
                let lines_met = if self.live_abort {
                    lateral_gap < env.ego_half_width + opp_hw + SIDE_CLEARANCE_M
                        || st.abort_remaining < -ATTACK_EXTEND_MAX_M
                } else {
                    true
                };
                // Overtaking v2 6.42 TI: a set-up attack without M aborts at the lead's turn-in, or
                // a second before it once M is no longer predicted while overlapping.
                let ti = st.setup && !st.m_seen && !m_now && !own_waive && !own_giveup && {
                    let d_sd = track.signed_delta_s(track.wrap_s(s + ds), st.s_d);
                    // 6.48 C: the current perceived closing extrapolated over the lead's time to
                    // `s_d` must reach M's longitudinal condition.
                    let t_l = d_sd / opp.s_dot.max(1.0);
                    let ds_at_sd = ds - (i.perceived.speed - opp.s_dot) * t_l;
                    let c_ok = ds_at_sd <= env.ego_half_length - opp_hl + MIRROR_MINUS_AXLE_M;
                    d_sd <= 0.0 || (d_sd <= TI_EARLY_S * opp.s_dot.max(0.0) && !c_ok && ds <= sum_hl)
                };
                if ti {
                    st.ti_abort = true;
                    self.counters.aborts_turn_in = self.counters.aborts_turn_in.saturating_add(1);
                }
                let cs = st.abort_remaining <= 0.0 && !q && lines_met && !own_waive;
                let aborting = anomalous || own_giveup || plain_no_go || ti || cs;
                if plain_no_go && !anomalous && !own_giveup {
                    self.counters.attack_own_no_go_aborts =
                        self.counters.attack_own_no_go_aborts.saturating_add(1);
                }
                if aborting && st.setup {
                    // 6.48 Pt: a set-up commit that ended without M.
                    let lap = track.length();
                    let odo = self.odo;
                    let entry = match self
                        .patience
                        .iter_mut()
                        .find(|e| e.0 == opp.id && e.1 == st.zone_key)
                    {
                        Some(e) => e,
                        None => {
                            self.patience.push((opp.id, st.zone_key, 0, 0.0));
                            self.patience.last_mut().unwrap()
                        }
                    };
                    entry.2 = (entry.2 + 1).min(4);
                    entry.3 = odo + f64::from(1u32 << entry.2) * lap;
                    self.setup_aborts.push_back(odo);
                    while self.setup_aborts.front().is_some_and(|&a| odo - a > lap) {
                        self.setup_aborts.pop_front();
                    }
                    if self.setup_aborts.len() >= 2 {
                        self.setup_blocked_until = odo + lap;
                    }
                }
                if aborting {
                    self.decision = if anomalous {
                        "abort_anomalous"
                    } else if own_giveup || plain_no_go {
                        "abort_ownership"
                    } else if ti {
                        "abort_turn_in"
                    } else {
                        "abort_conflict"
                    };
                    phase = EngagementPhase::Abort;
                    self.set_phase(phase, i.tick);
                    self.counters.aborts = self.counters.aborts.saturating_add(1);
                }
                self.target = Some(match st.dive_hold {
                    Some(h) if dive_hold_active && matches!(st.own, OwnPhase::Go { dive: true, .. }) => h,
                    _ => st.offset,
                });
            }
            EngagementPhase::Complete => {
                self.decision = "complete_wait_return";
                if self.checked_return(i, env) {
                    self.decision = "pass_completed";
                    self.counters.completions = self.counters.completions.saturating_add(1);
                    self.clear_belief();
                    return None;
                }
                self.counters.return_blocked_ticks =
                    self.counters.return_blocked_ticks.saturating_add(1);
                self.target = Some(st.offset);
            }
            EngagementPhase::Abort => {
                self.decision = "abort_wait_return";
                // Overtaking v2 6.21 A: brake and drop behind first; the side is held below.
                // Amendment 4 C (ownership on): no dead band up to the return margin.
                let clear = if self.ownership { ABORT_RETURN_MARGIN_M } else { ABORT_CLEAR_M };
                // Contract AA1: entirely ahead (`ds < -sum_hl`), dropping behind would hold the
                // opponent, which is held by the ego in turn (the two-car standstill).
                let ahead = self.abort_ahead_free && ds < -sum_hl
                    // Contract AA2: half-overlapped with the nose ahead, the same mutual hold.
                    || self.abort_nose_ahead_free && ds < 0.0;
                // Contract AA2 (audit N2): ticks on which AA2 alone lifted the cap (telemetry).
                if self.live_abort
                    && st.returned_at.is_none()
                    && ahead
                    && !(self.abort_ahead_free && ds < -sum_hl)
                {
                    self.counters.abort_nose_ahead_free_ticks =
                        self.counters.abort_nose_ahead_free_ticks.saturating_add(1);
                }
                if self.live_abort && st.returned_at.is_none() && ds < sum_hl + clear && !ahead {
                    let gave_up = self.ownership && st.own == OwnPhase::GaveUp;
                    let drop = if st.ti_abort || gave_up { ABORT_DROP_TURN_IN_MPS } else { ABORT_DROP_MPS };
                    self.abort_cap = Some((opp.s_dot - drop).max(0.0));
                }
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
                    // line, gate T included, once not closing on it (overtaking v2 R1).
                    let closing = closing_on_return(ds - sum_hl, i.perceived.speed - opp.s_dot);
                    if closing {
                        self.return_decision = "closing_on_opponent";
                    }
                    if !closing && self.checked_return(i, env) {
                        self.decision = "abort_returned";
                        st.returned_at = Some(i.tick);
                        st.armed = false;
                    } else {
                        if self.live_abort
                            && matches!(self.return_decision, "traffic" | "closing_on_opponent")
                        {
                            self.abort_cap = Some((opp.s_dot - ABORT_DROP_MPS).max(0.0));
                        }
                        // Amendment 4 C: any refused return keeps the drop below the lead.
                        if self.live_abort && self.ownership {
                            let drop = if st.ti_abort || st.own == OwnPhase::GaveUp {
                                ABORT_DROP_TURN_IN_MPS
                            } else {
                                ABORT_DROP_MPS
                            };
                            self.abort_cap = Some((opp.s_dot - drop).max(0.0));
                        }
                        self.counters.return_blocked_ticks =
                            self.counters.return_blocked_ticks.saturating_add(1);
                        self.target = Some(st.offset);
                    }
                } else {
                    // Still overlapping the lead (or not yet behind the return point): keep the
                    // side. No offset is ever held across a changing reference.
                    self.return_decision = "opponent_still_alongside";
                    self.target = Some(st.offset);
                }
            }
            EngagementPhase::Assess | EngagementPhase::Pressure => {}
        }
        if phase == EngagementPhase::Abort {
            let returned = st.returned_at.is_some();
            // Contract OV1 P2: an opponent closing laterally on the ego while it still overlaps
            // lengthwise: drop out of the overlap (longitudinal only; P1 enforces the cap).
            let clear = if self.ownership { ABORT_RETURN_MARGIN_M } else { ABORT_CLEAR_M };
            if self.overlap_track && !returned && ds < sum_hl + clear {
                let g_lat = lateral_gap - (env.ego_half_width + opp_hw);
                let side = if i.perceived.t >= opp.t { 1.0 } else { -1.0 };
                let c_lat = opp.t_dot * side;
                if g_lat < LAT_THREAT_M && c_lat > LAT_CLOSE_MIN_MPS && g_lat / c_lat < TTC_LAT_S {
                    let cap = (opp.s_dot - ABORT_DROP_TURN_IN_MPS).max(0.0);
                    self.abort_cap = Some(self.abort_cap.map_or(cap, |c| c.min(cap)));
                }
            }
            if lateral_gap < env.ego_half_width + opp_hw + LAT_NEAR_M {
                self.ov_cap = self.abort_cap;
            }
        }
        let lateral_overlap = lateral_gap < env.ego_half_width + opp_hw;
        if phase == EngagementPhase::Abort && lateral_overlap {
            // In an Abort, on a tick where the bodies overlap laterally (a car beside the other
            // on its own line has no bumper gap to speak of): the realised bumper gap to the
            // opponent.
            let g = ds - sum_hl;
            let m = &mut self.counters.abort_min_gap_m;
            *m = Some(m.map_or(g, |x| x.min(g)));
        }
        self.attack = Some(st);
        self.pressure_request(phase != EngagementPhase::Complete, opp.id)
    }
}

/// Overtaking v2 6.47: the turn-in `s_d` of the heavy zone starting at `zs`: the first station
/// with `|kappa_ref| >= TURN_IN_KAPPA_ENG` (scanned in 1 m steps, at most 300 m), less
/// `S_D_LEAD_ENG_M`. One function for the set-up commit, TI and the braking observation.
pub(crate) fn turn_in_station(track: &Track, trajectory: &Trajectory, zs: f64) -> f64 {
    let mut x = 0.0;
    while trajectory.curvature_at(track.wrap_s(zs + x)).abs() < TURN_IN_KAPPA_ENG && x < 300.0 {
        x += 1.0;
    }
    track.wrap_s(zs + x - S_D_LEAD_ENG_M)
}

/// Overtaking v2 R1 (docs/overtaking-v2.md 6.9): an aborting attacker still closing on the
/// lead does not steer back onto its line yet. `gap` is the bumper gap [m], `closing` the
/// closing speed [m/s].
fn closing_on_return(gap: f64, closing: f64) -> bool {
    closing > ABORT_RETURN_CLOSING_MPS && gap < closing * ABORT_RETURN_TTC_S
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

/// Contract MJ1 (`docs/overtaking-inventory.md` Z2): steps a meet may move earlier than the
/// last evaluation's continuation (`k_prev - 1`) before it is taken for a jump.
pub(crate) const MEET_JUMP_STEPS: i32 = 3;

/// Whether `o`'s meet jumped earlier than the continuation of `prev`'s (its apex step when it
/// had no meet).
fn meet_jumped(o: &ownership::Ownership, prev: &ownership::Ownership) -> bool {
    let k_prev = if prev.dbg.k_meet >= 0 { prev.dbg.k_meet } else { prev.dbg.k_apex };
    o.dbg.k_meet >= 0 && k_prev >= 0 && o.dbg.k_meet < k_prev - 1 - MEET_JUMP_STEPS
}

#[cfg(test)]
mod attack_tests;
#[cfg(test)]
mod tests;
