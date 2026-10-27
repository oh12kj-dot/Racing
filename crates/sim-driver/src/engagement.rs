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
//! # Straight-line pass (slice P5-2; "P5-2 contract" of `docs/phase-5-engagement.md`)
//!
//! A pass is completed on a **pass straight** before its braking point; there are no braking
//! duels and no defending. Every trigger is a *measured* quantity of the driver's own
//! perception.
//!
//! * **Pass straight** ([`pass_straight`]). A run of the reference speed profile that does not
//!   decrease and whose length is at least `2 L_out(v_end)`, `L_out` the offset transition
//!   length of the nominal pass offset `2 half_width + 1 m` at the profile speed at the
//!   straight's end. Track data and the car's own width only.
//! * **Corner gap (Amendment 8).** In Pressure and Setup, for every corner (the decreasing run
//!   of the profile) the hold gap is `g_exit = g_close + c_corner t_corner`; it is no longer
//!   limited to corners that lead onto a pass straight. The extra uses the largest `t_corner`
//!   over the corner the car is in and every corner whose start lies in `[s, s + v T_OPEN]`
//!   (`T_OPEN` = 2 s), so that it is opened before the braking point. It rises at once and
//!   falls at most [`EXTRA_GAP_RELEASE_MPS`]. The rest of this item is as P5-2:
//! * **Exit setup.** In Pressure, in the corner (the decreasing run of the profile) that leads
//!   onto a pass straight, the hold gap is `g_exit = g_close + c_corner t_corner`.
//!   `c_corner` is the mean realised closing speed over the last [`CORNER_WINDOW_TICKS`] (20 s)
//!   of Pressure corner ticks on which the hold was not binding (0 without a sample);
//!   `t_corner` is the time from the corner's braking point to its exit along the profile.
//!   With `c_corner = 0` the behaviour is that of P5-1g.
//! * **Commit.** Evaluated every tick in Pressure on a pass straight while the distance to the
//!   braking point `d_brake >= L_out + d_complete`, `d_complete = 2 sum(hl) + 5 m`. Commit when
//!   the car is in the tow (`gap <= g_close + 5 m`, centre gap; P5-2 Amendment 1),
//!   `(gap - sum(hl)) + d_complete <= closing_1s t_brake - margin_commit` (`dv_slip` is
//!   telemetry only), a side exists, gates G and T pass with the lead *not* exempt (for the
//!   lead, gate T uses `sum(projected hl)` longitudinally and `sum(projected hw) + s_min`
//!   laterally, with the standard per-time reach; every other car keeps the standard gate).
//!   Side: the lead's line plus or minus
//!   `sum(projected half widths) + s_min`; the side with room (constant-offset body gate G),
//!   the inside of the next corner when both have room.
//! * **Alongside.** From the longitudinal overlap (`gap <= sum(hl)`), the offset is held at the
//!   latched side; speed is free pace; the F-1 cap against the lead is dropped while the cars
//!   are laterally clear. Gate T is revalidated on the moving path; a failure installs an R5B
//!   settling and the machine holds at the settled offset until a checked return.
//! * **Resolve.** Ahead of the lead by `sum(hl) + 5 m` with `d_brake >= L_ret`: a checked
//!   return to the racing line (no overlapping car on the return side, gate G and gate T with
//!   no exemption). The pass is complete when the return is complete.
//! * **Abort.** At the abort station (`d_brake <= L_ret + 5 m + d_drop`, `d_drop = v t_drop`,
//!   `t_drop = (2 sum(hl) + 5 m) / (5 m/s)`) without Resolve's condition: the
//!   cap becomes `v_lead - 5 m/s` (6 m/s^2 ramp), the car returns behind the lead by a checked
//!   return and goes back to Pressure after a 3 s dwell. Overlap that persists to the braking
//!   point is counted as `AbortLate`.
//!
//! Nothing here draws a random number or writes a vehicle state: the only outputs are the
//! Pressure hold request, an optional lateral offset target for the Planner (owner
//! [`crate::PathOwner::Engagement`]), the pass pace request and an abort speed cap.

use crate::decision::{DriverMode, MIN_GAP_M};
use crate::lateral::{
    check_geometry, GeometryCtx, KnotTable, LateralPath, PathOwner, SettlingOutcome, PROBE_M,
};
use crate::model::DriverModel;
use crate::perception::{
    NeighbourTruth, PerceivedGap, PerceivedSelf, FOLLOW_SEARCH_MAX_M, SAME_LANE_HALF_WIDTH_M,
};
use crate::planner::{offset_transition_length, OffsetPath, Planner};
use crate::snapshot::{SnapshotIssue, TrafficSnapshot};
use crate::traffic_gate::{
    check_traffic, projected_half_extents, LeadMargin, TrafficQuery, TrafficReason, LAT_MARGIN_M,
};
use crate::yielding::passer_overlaps;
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
    /// The driver is being attacked (slice P5-3; never produced yet).
    Defender,
}

/// Engagement phases (ARCHITECTURE section 7). `Assess`, `Pressure` with its `Setup`
/// sub-state (slices P5-1 and P5-1g) and the straight-line pass phases `Commit`, `Alongside`,
/// `Resolve` and `Aborted` (slice P5-2) are reachable.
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
    /// Pulling out (slice P5-2): from the Commit decision until the cars overlap.
    Commit,
    /// Side by side (slice P5-2): the cars overlap longitudinally; the offset is held.
    Alongside,
    /// Ahead of the opponent: the checked return to the racing line (slice P5-2).
    Resolve,
    /// Pass abandoned (slice P5-2): lifting, checked return behind the opponent, dwell.
    Aborted,
}

impl EngagementPhase {
    /// Whether the Pressure rule applies: `Pressure` and its `Setup` sub-state.
    pub fn in_pressure(self) -> bool {
        matches!(self, EngagementPhase::Pressure | EngagementPhase::Setup)
    }

    /// Whether the phase is one of the pass phases of slice P5-2.
    pub fn in_pass(self) -> bool {
        matches!(
            self,
            EngagementPhase::Commit
                | EngagementPhase::Alongside
                | EngagementPhase::Resolve
                | EngagementPhase::Aborted
        )
    }
}

/// Side chosen for the pass (slice P5-2).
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
    /// Commit decisions (a pull-out target was issued; P5-2).
    pub commits: u32,
    /// Passes completed: the checked return after Resolve finished (P5-2).
    pub passes_completed: u32,
    /// Aborts (P5-2).
    pub aborts: u32,
    /// Aborts whose overlap persisted to the braking point (`AbortLate`; P5-2).
    pub aborts_late: u32,
    /// R5B settling interruptions installed by the pass phases (P5-2).
    pub settlings: u32,
    /// Interruption requests for which no settling certified (P5-2).
    pub settling_unavailable: u32,
    /// Checked returns started in Resolve or Aborted (P5-2).
    pub returns_started: u32,
    /// Resolve ticks at or past the braking point with the return not started (P5-2).
    pub resolve_late_ticks: u32,
    /// Pass attempts ended by suppression or by losing the opponent (P5-2).
    pub passes_dropped: u32,
    /// Pressure ticks on a pass straight where the Commit conditions were evaluated (P5-2).
    /// The following counters say which condition stopped the Commit on a tick.
    pub commit_evaluations: u32,
    /// Ticks with too little distance to the braking point (`d_brake < d_complete`).
    pub commit_too_late: u32,
    /// Ticks without a full 1 s closing window.
    pub commit_no_closing: u32,
    /// Ticks on which the centre gap was above `g_close + 5 m` (not in the tow; P5-2
    /// Amendment 1).
    pub commit_not_in_tow: u32,
    /// Ticks on which the required gain exceeded the predicted gain.
    pub commit_gain_short: u32,
    /// Ticks on which neither side had room.
    pub commit_no_side: u32,
    /// Ticks on which the distance to the braking point was below `L_out + d_complete`.
    pub commit_short_after_side: u32,
    /// Ticks on which gate G blocked the pull-out.
    pub commit_gate_g_blocked: u32,
    /// Ticks on which gate T blocked the pull-out.
    pub commit_gate_t_blocked: u32,
    /// Ticks on which gate T could not judge.
    pub commit_gate_incomplete: u32,
    /// Ticks on which a moving path prevented the pull-out.
    pub commit_path_busy: u32,
    /// Aborts of Commit or Alongside because gate G failed on the remaining span to the
    /// braking point (race-level regression ruling).
    pub commit_span_aborts: u32,
}

/// How a pass attempt ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassOutcome {
    /// The checked return after the pass finished.
    Completed,
    /// Aborted at the abort station; the car went back to Pressure.
    AbortedToPressure,
    /// A higher-priority lateral owner took over.
    Suppressed,
    /// The opponent was lost (or lapped) or the snapshot was incomplete.
    Lost,
}

/// Telemetry of one pass attempt (from the Commit decision to its end). Read-only: nothing
/// reads it back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PassAttempt {
    /// The opponent's car id.
    pub opponent: u32,
    /// The side of the pass.
    pub side: EngagementSide,
    /// Decision tick of the Commit.
    pub commit_tick: u64,
    /// Perceived ego station at the Commit [m].
    pub commit_s: f64,
    /// Centre gap to the opponent at the Commit [m].
    pub commit_gap: f64,
    /// Realised closing speed over the last 1 s [m/s].
    pub closing_1s: f64,
    /// Slipstream benefit estimate at the current gap [m/s].
    pub dv_slip: f64,
    /// Required gain `(gap - sum(hl)) + d_complete` [m].
    pub required_gain: f64,
    /// Predicted gain `(closing_1s + dv_slip) t_brake - margin_commit` [m].
    pub predicted_gain: f64,
    /// Distance to the braking point at the Commit [m].
    pub d_brake: f64,
    /// Pull-out transition length `L_out` [m].
    pub l_out: f64,
    /// Return transition length `L_ret` [m].
    pub l_ret: f64,
    /// `c_corner` at the Commit [m/s].
    pub c_corner: f64,
    /// The exit-setup extra gap `c_corner t_corner` of the last corner before the Commit [m].
    pub g_exit_extra: f64,
    /// Tick of the Alongside phase.
    pub alongside_tick: Option<u64>,
    /// Tick of the Resolve phase.
    pub resolve_tick: Option<u64>,
    /// Tick of the Abort.
    pub abort_tick: Option<u64>,
    /// The overlap persisted to the braking point after an Abort.
    pub abort_late: bool,
    /// Tick the checked return started.
    pub return_tick: Option<u64>,
    /// Tick the attempt ended.
    pub end_tick: Option<u64>,
    /// How it ended.
    pub outcome: Option<PassOutcome>,
    /// R5B settling interruptions during the attempt.
    pub settlings: u32,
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
    /// Realised closing speed over the last 1 s (`None` until the window holds 1 s) [m/s].
    pub closing_1s: Option<f64>,
    /// `c_corner`: the mean realised closing speed in Pressure corners while the hold was not
    /// binding, last 20 s [m/s] (0 without a sample).
    pub c_corner: f64,
    /// The extra hold gap `c_corner t_corner` requested this tick [m] (0 outside the exit
    /// setup).
    pub g_exit_extra: f64,
    /// The latched pass while a pass phase is active.
    pub pass: Option<PassInfo>,
}

/// The latched pass of a Commit (read-only telemetry).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PassInfo {
    /// The side of the pass.
    pub side: EngagementSide,
    /// Offset from the reference trajectory held beside the opponent [m].
    pub q_target: f64,
    /// Station of the braking point that ends the pass straight (wrapped) [m].
    pub s_brake: f64,
    /// Latched return transition length [m].
    pub l_ret: f64,
    /// The pass is interrupted (R5B settling) and holds the settled offset.
    pub interrupted: bool,
    /// The checked return has started.
    pub returning: bool,
    /// The current abort speed cap [m/s].
    pub abort_cap: Option<f64>,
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

// --- P5-2 constants (fixed by the contract; not tuned after results) ---

/// Ticks of the realised-closing window of the Commit decision (1 s at 60 Hz).
pub const CLOSING_1S_TICKS: usize = 60;
/// Ticks of the `c_corner` window (20 s at 60 Hz).
pub const CORNER_WINDOW_TICKS: u64 = 1200;
/// Look-ahead time of the corner detection for the extra hold gap [s] (Phase 5 Amendment 8,
/// fixed).
pub const T_OPEN_S: f64 = 2.0;
/// Maximum release rate of the extra hold gap [m/s] (Amendment 8 refinement, fixed). The gap
/// increases immediately and decreases at most this fast.
pub const EXTRA_GAP_RELEASE_MPS: f64 = 2.0;
/// `d_complete = 2 sum(hl) + D_COMPLETE_MARGIN_M` [m].
pub const D_COMPLETE_MARGIN_M: f64 = 5.0;
/// Resolve: ahead of the opponent by `sum(hl) + RESOLVE_AHEAD_MARGIN_M` [m].
pub const RESOLVE_AHEAD_MARGIN_M: f64 = 5.0;
/// The abort station is `s_brake - L_ret - ABORT_STATION_MARGIN_M - d_drop` [m]
/// (`d_drop` from [`abort_drop_distance`]; P5-2 Amendment 1).
pub const ABORT_STATION_MARGIN_M: f64 = 5.0;
/// The abort cap is `v_lead - ABORT_LIFT_MPS` [m/s] (P5-2 Amendment 1: 5 m/s).
pub const ABORT_LIFT_MPS: f64 = 5.0;
/// `t_drop = (2 sum(hl) + 5 m) / ABORT_DROP_RATE_MPS`: the time a car overlapping the lead
/// needs to drop back at this relative speed [m/s] (P5-2 Amendment 1).
pub const ABORT_DROP_RATE_MPS: f64 = 5.0;
/// The Commit's tow condition: the centre gap is at most `g_close + TOW_MARGIN_M` [m]
/// (P5-2 Amendment 1).
pub const TOW_MARGIN_M: f64 = 5.0;
/// The abort cap decreases at most this fast [m/s^2].
pub const ABORT_RAMP_MPS2: f64 = 6.0;
/// Minimum dwell of the Aborted phase before Pressure resumes (3 s at 60 Hz).
pub const ABORT_DWELL_TICKS: u64 = 180;
/// `s_min = S_MIN_BASE_M + S_MIN_SPAN_M (1 - risk_tolerance)` (contract D4, D5) [m].
pub const S_MIN_BASE_M: f64 = 0.5;
/// `s_min` risk-tolerance span [m].
pub const S_MIN_SPAN_M: f64 = 0.5;
/// The cars are laterally clear (the F-1 cap against the opponent is dropped) when the
/// distance between the projected bodies is at least this [m]. It is `S_MIN_BASE_M`, the
/// smallest space the pass keeps.
pub const LATERAL_CLEAR_MARGIN_M: f64 = 0.5;
/// Added to twice the half width for the nominal pass offset of the pass-straight test [m]
/// (`LAT_MARGIN_M`, the largest `s_min`).
const PASS_STRAIGHT_MARGIN_M: f64 = 1.0;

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

/// `s_min = 0.5 m + 0.5 m (1 - risk_tolerance)` (contract D4, D5) [m].
pub fn s_min(risk_tolerance: f64) -> f64 {
    S_MIN_BASE_M + S_MIN_SPAN_M * (1.0 - risk_tolerance.clamp(0.0, 1.0))
}

/// Whether ego is laterally clear of `lead` (Phase 5 Amendment 9 correction): the lateral
/// distance is at least the sum of the projected half widths plus `s_min` [m]. A car that is
/// not clear is one ego would hit if it carried its speed into a braking zone.
pub(crate) fn lead_laterally_clear(
    track: &Track,
    trajectory: &Trajectory,
    perceived: &PerceivedSelf,
    ego_half_length: f64,
    ego_half_width: f64,
    s_min: f64,
    lead: &NeighbourTruth,
) -> bool {
    let s = track.wrap_s(perceived.s);
    let ego_yaw = perceived.heading_error + trajectory.heading_offset_at(s);
    let (_, ego_pw) = projected_half_extents(ego_half_length, ego_half_width, ego_yaw);
    let (_, lead_pw) = projected_half_extents(lead.half_length, lead.half_width, lead.yaw_rel);
    (lead.t - perceived.t).abs() >= ego_pw + lead_pw + s_min
}

/// `d_complete = 2 sum(hl) + 5 m` (P5-2 contract, item 3) [m].
pub fn d_complete(half_lengths: f64) -> f64 {
    2.0 * half_lengths + D_COMPLETE_MARGIN_M
}

/// The required gain of the Commit condition (P5-2 contract, item 3):
/// `(gap - sum(hl)) + d_complete` [m]. `gap` is the centre gap.
pub fn required_gain(gap: f64, half_lengths: f64) -> f64 {
    (gap - half_lengths) + d_complete(half_lengths)
}

/// The predicted gain of the Commit condition (P5-2 Amendment 1, item 2):
/// `closing_1s t_brake - margin_commit` [m]. The slipstream benefit is not part of it: in the
/// tow the measured closing already contains it, and it fades on the pull-out.
pub fn predicted_gain(closing_1s: f64, t_brake: f64, margin_commit: f64) -> f64 {
    closing_1s * t_brake - margin_commit
}

/// The tow condition of the Commit (P5-2 Amendment 1, item 1): the measured centre gap is at
/// most `g_close + 5 m` (inclusive; NaN is not in the tow).
pub fn in_tow(gap: f64, v: f64, aggression: f64) -> bool {
    gap <= close_gap(v, aggression) + TOW_MARGIN_M
}

/// `t_drop = (2 sum(hl) + 5 m) / 5 m/s` (P5-2 Amendment 1, item 4) [s].
pub fn abort_drop_time(half_lengths: f64) -> f64 {
    d_complete(half_lengths) / ABORT_DROP_RATE_MPS
}

/// `d_drop = v t_drop`: how much earlier than `L_ret + 5 m` before the braking point the
/// abort station lies (P5-2 Amendment 1, item 4) [m].
pub fn abort_drop_distance(v: f64, half_lengths: f64) -> f64 {
    v.max(0.0) * abort_drop_time(half_lengths)
}

/// Whether the required gain is reachable: `required <= predicted` (inclusive; NaN is not).
pub fn gain_reachable(required: f64, predicted: f64) -> bool {
    required <= predicted
}

/// A pass straight under the ego (P5-2 contract, item 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PassStraight {
    /// Whole length of the straight (the run behind the station plus the run ahead) [m].
    pub total_m: f64,
    /// Distance from the station to the braking point [m].
    pub remaining_m: f64,
    /// Reference speed profile at the end of the straight [m/s].
    pub v_end: f64,
    /// `L_out(v_end)` [m].
    pub l_out_end: f64,
}

/// Distance behind `s` over which the profile does not decrease (it rises or stays flat up to
/// `s`), scanned in [`STRAIGHT_STEP_M`] steps, at most one lap.
fn run_behind(track: &Track, profile: &SpeedProfile, s: f64) -> f64 {
    let steps = (track.length() / STRAIGHT_STEP_M).ceil() as usize;
    let mut back = 0.0;
    for _ in 0..steps {
        let v1 = profile.v_at(track.wrap_s(s - back));
        let v0 = profile.v_at(track.wrap_s(s - back - STRAIGHT_STEP_M));
        if v1 < v0 - BRAKE_DROP_EPS_MPS {
            break;
        }
        back += STRAIGHT_STEP_M;
    }
    back
}

/// The pass straight under station `s`, or `None` when the profile is decreasing at `s` or the
/// straight is shorter than `2 L_out(v_end)`. `L_out` is the offset transition length of the
/// nominal pass offset `2 half_width + 1 m` at the profile speed at the end of the straight.
/// Track data and the car's own width only (P5-2 contract, item 1).
pub fn pass_straight(
    track: &Track,
    profile: &SpeedProfile,
    envelope: &PerformanceEnvelope,
    reaction_time: f64,
    ego_half_width: f64,
    s: f64,
) -> Option<PassStraight> {
    let remaining = next_straight(track, profile, s).length_m;
    if remaining <= 0.0 {
        return None;
    }
    let total = run_behind(track, profile, s) + remaining;
    let v_end = profile.v_at(track.wrap_s(s + remaining));
    let delta = 2.0 * ego_half_width + PASS_STRAIGHT_MARGIN_M;
    let l_out_end = offset_transition_length(delta, v_end, reaction_time, envelope);
    (total >= 2.0 * l_out_end).then_some(PassStraight {
        total_m: total,
        remaining_m: remaining,
        v_end,
        l_out_end,
    })
}

/// The corner (the decreasing run of the profile) under station `s` and what leads out of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CornerRun {
    /// Time from the corner's braking point to its exit along the profile [s].
    pub t_corner: f64,
    /// Station of the corner's exit, where the next straight begins (wrapped) [m].
    pub exit_s: f64,
}

/// The decreasing run of the reference profile containing `s`, or `None` when the profile is
/// not decreasing at `s` (P5-2 contract, item 2). `t_corner` is the profile time from the
/// run's start (the braking point) to its end (the corner exit).
pub fn corner_run(track: &Track, profile: &SpeedProfile, s: f64) -> Option<CornerRun> {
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
    Some(CornerRun {
        t_corner: t,
        exit_s: track.wrap_s(end),
    })
}

/// The largest `t_corner` over the corner the car is in at `s` (if any) and every corner run
/// whose start lies in `[s, s + horizon]` (Phase 5 Amendment 8 refinement). 0 when there is none.
pub fn max_corner_time_ahead(track: &Track, profile: &SpeedProfile, s: f64, horizon: f64) -> f64 {
    let decreasing = |x: f64| {
        profile.v_at(track.wrap_s(x + STRAIGHT_STEP_M))
            < profile.v_at(track.wrap_s(x)) - BRAKE_DROP_EPS_MPS
    };
    let mut best = corner_run(track, profile, s).map_or(0.0, |r| r.t_corner);
    let n = (horizon.max(0.0) / STRAIGHT_STEP_M).floor() as usize;
    let mut prev = decreasing(s);
    for k in 1..=n {
        let x = track.wrap_s(s + k as f64 * STRAIGHT_STEP_M);
        let cur = decreasing(x);
        if cur && !prev {
            if let Some(run) = corner_run(track, profile, x) {
                best = best.max(run.t_corner);
            }
        }
        prev = cur;
    }
    best
}

/// The side of the inside of the corner that follows the braking point at station `s_brake`:
/// the curvature of the reference trajectory at the slowest station of the decreasing run
/// (left curvature is positive, the inside is the left, `+t`). Left when the curvature is zero.
pub fn corner_inside_side(
    track: &Track,
    profile: &SpeedProfile,
    trajectory: &Trajectory,
    s_brake: f64,
) -> EngagementSide {
    let steps = (track.length() / STRAIGHT_STEP_M).ceil() as usize;
    let decreasing = |x: f64| {
        profile.v_at(track.wrap_s(x + STRAIGHT_STEP_M))
            < profile.v_at(track.wrap_s(x)) - BRAKE_DROP_EPS_MPS
    };
    let mut apex = track.wrap_s(s_brake);
    let mut v_min = profile.v_at(apex);
    let mut x = 0.0;
    for _ in 0..steps {
        if !decreasing(s_brake + x) {
            break;
        }
        x += STRAIGHT_STEP_M;
        let v = profile.v_at(track.wrap_s(s_brake + x));
        if v < v_min {
            v_min = v;
            apex = track.wrap_s(s_brake + x);
        }
    }
    if trajectory.curvature_at(apex) < 0.0 {
        EngagementSide::Right
    } else {
        EngagementSide::Left
    }
}

/// The abort speed cap one tick later: it decreases from `cap` toward `v_lead - 5 m/s` by at
/// most [`ABORT_RAMP_MPS2`], and never below the target (P5-2 contract item 6, Amendment 1).
pub fn abort_cap_next(cap: f64, v_lead: f64) -> f64 {
    let target = (v_lead - ABORT_LIFT_MPS).max(0.0);
    (cap - ABORT_RAMP_MPS2 * SIM_DT).max(target)
}

/// Ring of the last `N` samples of a scalar (a fixed window with a running mean).
#[derive(Clone, Debug)]
pub struct SampleRing<const N: usize> {
    samples: [f64; N],
    len: usize,
    head: usize,
}

impl<const N: usize> SampleRing<N> {
    /// An empty ring.
    pub fn new() -> Self {
        Self {
            samples: [0.0; N],
            len: 0,
            head: 0,
        }
    }

    /// Forgets every sample.
    pub fn clear(&mut self) {
        self.len = 0;
        self.head = 0;
    }

    /// Adds a sample, dropping the oldest when full.
    pub fn push(&mut self, x: f64) {
        self.samples[self.head] = x;
        self.head = (self.head + 1) % N;
        self.len = (self.len + 1).min(N);
    }

    /// The mean of the last `N` samples, or `None` until the ring holds `N` (summed oldest to
    /// newest).
    pub fn full_mean(&self) -> Option<f64> {
        if self.len < N {
            return None;
        }
        let start = (self.head + N - self.len) % N;
        let mut sum = 0.0;
        for k in 0..self.len {
            sum += self.samples[(start + k) % N];
        }
        Some(sum / N as f64)
    }
}

impl<const N: usize> Default for SampleRing<N> {
    fn default() -> Self {
        Self::new()
    }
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

/// The opponent of a pass in the delayed snapshot, by id, ahead or behind within
/// [`FOLLOW_SEARCH_MAX_M`] (P5-2): once the ego is alongside or ahead the opponent is no longer
/// "ahead".
pub fn track_opponent_any<'a>(
    snapshot: &'a TrafficSnapshot,
    track: &Track,
    s: f64,
    id: u32,
) -> Option<&'a NeighbourTruth> {
    snapshot
        .cars()
        .iter()
        .find(|n| n.id == id && track.signed_delta_s(s, n.s).abs() <= FOLLOW_SEARCH_MAX_M)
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
    /// The scenario's lateral offset target [m]: where the checked return of a pass or an
    /// abort goes (the racing line, 0, unless a scenario target is set).
    pub scenario_offset: f64,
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
    /// Extra gap added to `g_close` in Pressure [m] (P5-2 exit setup: `c_corner t_corner`).
    pub pressure_extra_gap: f64,
    /// Ego is not laterally clear of the Pressure opponent (Amendment 9, item 1); `false`
    /// outside Pressure.
    pub pressure_overlapping: bool,
    /// Pass pace (P5-2): `Some(f1_clear)` while the perceived Following gap is the pass
    /// opponent in Commit, Alongside or Aborted. The Planner drops the Following law for that
    /// gap and, when `f1_clear`, the F-1 cap against it.
    pub pass_pace: Option<bool>,
    /// The abort speed cap [m/s] (P5-2): `v_target <= cap` in the Aborted phase.
    pub speed_cap: Option<f64>,
}

impl EngagementOutput {
    /// No request.
    pub(crate) const NONE: EngagementOutput = EngagementOutput {
        target: None,
        pressure_hold: None,
        pressure_lead: None,
        pressure_extra_gap: 0.0,
        pressure_overlapping: false,
        pass_pace: None,
        speed_cap: None,
    };
}

/// Gate T's margins for the latched lead during Commit and Alongside (P5-2 Amendment 1,
/// item 3): longitudinally the sum of the projected half lengths alone (no +10 m), laterally
/// the sum of the projected half widths plus `s_min`. The per-time reach is unchanged.
fn lead_margin(i: &EngagementInput<'_>, lead: &NeighbourTruth) -> LeadMargin {
    LeadMargin {
        id: lead.id,
        lon_margin: 0.0,
        lat_margin: s_min(i.model.risk_tolerance),
    }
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

/// Mirror of the Planner's Pressure hold half-band above `g_close` [m]
/// (`planner.rs` `PRESSURE_HOLD_BAND_M`): outside it the hold is not binding.
const HOLD_BAND_M: f64 = 5.0;

/// The latched state of one pass attempt (P5-2).
#[derive(Clone, Copy, Debug)]
struct PassState {
    side: EngagementSide,
    /// Offset from the reference trajectory held beside the opponent [m].
    q_target: f64,
    /// Station of the braking point ending the pass straight (wrapped) [m].
    s_brake: f64,
    /// Return transition length latched at the Commit [m].
    l_ret: f64,
    /// An R5B settling interrupted the path: hold the settled offset until a checked return.
    interrupted: bool,
    /// The checked return has been approved (the target released to the scenario offset).
    returning: bool,
    return_tick: Option<u64>,
    abort_cap: Option<f64>,
    abort_tick: Option<u64>,
}

/// The per-driver engagement state machine (attacker Assess, Pressure with its Setup
/// sub-state, and the straight-line pass phases).
pub(crate) struct EngagementMachine {
    /// `(lead id, tick the current Following run with it began)`.
    follow: Option<(u32, u64)>,
    belief: Option<EngagementBelief>,
    /// The issued Engagement offset target (relative to the trajectory), Setup only.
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
    /// Realised closing speed (ego speed minus opponent speed) of the last second.
    closing: SampleRing<CLOSING_1S_TICKS>,
    /// `(tick, closing)` of the Pressure corner ticks of the last 20 s on which the hold was
    /// not binding (P5-2 exit setup).
    corner_closing: VecDeque<(u64, f64)>,
    c_corner: f64,
    /// The exit-setup extra gap requested this tick [m].
    exit_extra: f64,
    /// The extra gap with the release rate limit applied, and the tick it was last updated
    /// (Amendment 8 refinement).
    extra_smooth: f64,
    extra_tick: Option<u64>,
    /// The latest exit-setup extra gap that was positive (telemetry of the attempt).
    last_exit_extra: f64,
    pass: Option<PassState>,
    attempts: Vec<PassAttempt>,
    /// The opponent is laterally clear of the ego this tick (pass phases).
    lateral_clear: bool,
    last_tick: u64,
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
            closing: SampleRing::new(),
            corner_closing: VecDeque::new(),
            c_corner: 0.0,
            exit_extra: 0.0,
            extra_smooth: 0.0,
            extra_tick: None,
            last_exit_extra: 0.0,
            pass: None,
            attempts: Vec::new(),
            lateral_clear: false,
            last_tick: 0,
        }
    }

    pub(crate) fn belief(&self) -> Option<EngagementBelief> {
        self.belief
    }

    /// The pass attempts so far (read-only telemetry).
    pub(crate) fn attempts(&self) -> &[PassAttempt] {
        &self.attempts
    }

    pub(crate) fn status(&self) -> EngagementStatus {
        EngagementStatus {
            belief: self.belief,
            estimate: self.estimate,
            requested_offset: self.latched,
            counters: self.counters,
            held_up_fraction: self.held_up.bound_fraction(),
            calm_ticks: self.calm_ticks,
            closing_1s: self.closing.full_mean(),
            c_corner: self.c_corner,
            g_exit_extra: self.exit_extra,
            pass: self.pass.map(|p| PassInfo {
                side: p.side,
                q_target: p.q_target,
                s_brake: p.s_brake,
                l_ret: p.l_ret,
                interrupted: p.interrupted,
                returning: p.returning,
                abort_cap: p.abort_cap,
            }),
        }
    }

    /// Forgets the belief and everything derived from it, without counting a drop.
    fn clear_belief(&mut self) {
        self.belief = None;
        self.follow = None;
        self.latched = None;
        self.held_up.clear();
        self.closing.clear();
        self.corner_closing.clear();
        self.c_corner = 0.0;
        self.exit_extra = 0.0;
        self.extra_smooth = 0.0;
        self.extra_tick = None;
        self.last_exit_extra = 0.0;
        self.lost_since = None;
        self.calm_ticks = 0;
    }

    fn drop_belief(&mut self) {
        let had_belief = self.belief.is_some();
        self.end_pass(PassOutcome::Lost, self.last_tick);
        if had_belief {
            self.counters.beliefs_dropped = self.counters.beliefs_dropped.saturating_add(1);
        }
        self.clear_belief();
    }

    /// Ends the pass attempt in progress (if any) with `outcome`.
    fn end_pass(&mut self, outcome: PassOutcome, tick: u64) {
        if self.pass.take().is_none() {
            return;
        }
        if matches!(outcome, PassOutcome::Suppressed | PassOutcome::Lost) {
            self.counters.passes_dropped = self.counters.passes_dropped.saturating_add(1);
        }
        if let Some(a) = self.attempts.last_mut() {
            a.outcome = Some(outcome);
            a.end_tick = Some(tick);
        }
    }

    /// One machine step. Called once per Driver tick, before `Planner::update`.
    pub(crate) fn step(
        &mut self,
        i: &EngagementInput<'_>,
        planner: &mut Planner,
    ) -> EngagementOutput {
        const NONE: EngagementOutput = EngagementOutput::NONE;
        self.estimate = None;
        self.last_tick = i.tick;
        self.exit_extra = 0.0;
        self.lateral_clear = false;

        if i.suppressed {
            self.counters.suppressed_ticks = self.counters.suppressed_ticks.saturating_add(1);
            self.latched = None;
            self.calm_ticks = 0;
            self.end_pass(PassOutcome::Suppressed, i.tick);
            if let Some(b) = &mut self.belief {
                if b.phase.in_pressure() || b.phase.in_pass() {
                    b.phase = EngagementPhase::Assess;
                    b.phase_entered_at = i.tick;
                    b.side = None;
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
            // An existing belief keeps its opponent: in Pressure and the pass phases always
            // (Amendment 5, item 1), in Assess unless the Following lead is a different car
            // (the old rule).
            Some(b)
                if b.phase != EngagementPhase::Assess
                    || nearest.is_none_or(|n| n.id == b.opponent) =>
            {
                let tracked = nearest.filter(|n| n.id == b.opponent).or_else(|| {
                    if b.phase.in_pass() {
                        track_opponent_any(&snapshot, track, s, b.opponent).copied()
                    } else {
                        track_opponent(&snapshot, track, s, b.opponent).copied()
                    }
                });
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
                        self.closing.clear();
                        self.corner_closing.clear();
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
        // opponent; otherwise the centre gap and speed of the delayed snapshot (negative
        // once the ego is ahead of it).
        let nearest_is_lead = perceived_gap.is_some() && nearest.is_some_and(|n| n.id == lead.id);
        let gap = match perceived_gap {
            Some(g) if nearest_is_lead => g,
            _ => PerceivedGap {
                gap_s: track.signed_delta_s(s, lead.s),
                relative_speed: lead.speed - v,
            },
        };
        // The realised closing speed of this tick (P5-2): the ego's speed minus the opponent's.
        self.closing.push(-gap.relative_speed);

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
                    self.exit_setup(i, gap, v);
                    if !self.try_commit(i, planner, &snapshot, &lead, gap, v) {
                        self.step_setup(i, planner, &snapshot, &lead, phase, q_lead, q_self);
                    }
                }
            }
            EngagementPhase::Commit
            | EngagementPhase::Alongside
            | EngagementPhase::Resolve
            | EngagementPhase::Aborted => {
                self.step_pass(i, planner, &snapshot, &lead);
            }
        }

        let phase_now = self.belief.map(|b| b.phase);
        let in_pressure = phase_now.is_some_and(EngagementPhase::in_pressure);
        let target = match phase_now {
            Some(EngagementPhase::Setup) => self.latched,
            Some(p) if p.in_pass() => self.pass_target(planner),
            _ => None,
        };
        // The Planner's perceived gap (not mode-gated) is the pass opponent: free its speed from
        // the Following law, and from its F-1 cap while laterally clear.
        let pass_pace = match phase_now {
            Some(
                EngagementPhase::Commit | EngagementPhase::Alongside | EngagementPhase::Aborted,
            ) if i.gap.is_some()
                && find_lead(&snapshot, track, s, i.perceived.t)
                    .is_some_and(|n| n.id == lead.id) =>
            {
                Some(self.lateral_clear)
            }
            _ => None,
        };
        let speed_cap = match phase_now {
            Some(EngagementPhase::Aborted) => self.pass.and_then(|p| p.abort_cap),
            _ => None,
        };
        EngagementOutput {
            target,
            pressure_hold: in_pressure.then(|| close_gap_time(i.model.aggression)),
            pressure_lead: in_pressure.then_some(gap),
            pressure_extra_gap: if in_pressure { self.exit_extra } else { 0.0 },
            pressure_overlapping: in_pressure
                && !lead_laterally_clear(
                    track,
                    i.trajectory,
                    i.perceived,
                    i.ego_half_length,
                    i.ego_half_width,
                    s_min(i.model.risk_tolerance),
                    &lead,
                ),
            pass_pace,
            speed_cap,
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

    /// Runs `f` with a gate G context built from the machine's cached knot table.
    fn with_ctx<R>(&mut self, i: &EngagementInput<'_>, f: impl FnOnce(&GeometryCtx<'_>) -> R) -> R {
        let table = self
            .table
            .take()
            .unwrap_or_else(|| KnotTable::for_corridor(i.track, i.corridor));
        let ctx = GeometryCtx::from_table(
            i.track,
            i.corridor,
            i.trajectory,
            i.envelope,
            2.0 * i.ego_half_length,
            2.0 * i.ego_half_width,
            &table,
        );
        let r = f(&ctx);
        drop(ctx);
        self.table = Some(table);
        r
    }

    // ------------------------------------------------------------ exit setup (P5-2)

    /// Samples the closing speed of Pressure corner ticks on which the hold is not binding
    /// and sets this tick's extra hold gap (Phase 5 Amendment 8): `c_corner t_corner` for
    /// **every** corner ahead, the corner detected at the look-ahead station
    /// `s + v T_OPEN`, so that the gap is opened before the braking point. The closing-speed
    /// samples are still taken in the corner the car is actually in (at `s`).
    fn exit_setup(&mut self, i: &EngagementInput<'_>, gap: PerceivedGap, v: f64) {
        let tick = i.tick;
        while self
            .corner_closing
            .front()
            .is_some_and(|&(t, _)| tick.saturating_sub(t) > CORNER_WINDOW_TICKS)
        {
            self.corner_closing.pop_front();
        }
        let s = i.track.wrap_s(i.perceived.s);
        if corner_run(i.track, i.speed_profile, s).is_some() {
            let not_binding = gap.gap_s > close_gap(v, i.model.aggression) + HOLD_BAND_M;
            if not_binding {
                self.corner_closing.push_back((tick, -gap.relative_speed));
            }
        }
        self.update_c_corner();
        // The raw request: the largest c_corner t_corner over the current run and every run
        // that starts within the look-ahead span. It may rise at once and falls at most at
        // `EXTRA_GAP_RELEASE_MPS` (state per engagement; reset when Pressure was not stepped on
        // the previous tick).
        let t_max = max_corner_time_ahead(i.track, i.speed_profile, s, v.max(0.0) * T_OPEN_S);
        let raw = self.c_corner * t_max;
        let continuous = self.extra_tick.is_some_and(|t| t + 1 == tick);
        let floor = if continuous {
            self.extra_smooth - EXTRA_GAP_RELEASE_MPS * SIM_DT
        } else {
            0.0
        };
        self.extra_smooth = raw.max(floor).max(0.0);
        self.extra_tick = Some(tick);
        self.exit_extra = self.extra_smooth;
        if self.exit_extra > 0.0 {
            self.last_exit_extra = self.exit_extra;
        }
    }

    /// `c_corner`: the mean realised closing speed of the samples, at least 0 (0 without a
    /// sample). Summed oldest to newest.
    fn update_c_corner(&mut self) {
        if self.corner_closing.is_empty() {
            self.c_corner = 0.0;
            return;
        }
        let mut sum = 0.0;
        for &(_, c) in &self.corner_closing {
            sum += c;
        }
        self.c_corner = (sum / self.corner_closing.len() as f64).max(0.0);
    }

    // ------------------------------------------------------------------ Commit (P5-2)

    /// The Commit decision (P5-2 contract, item 3). Returns whether the pull-out was issued.
    #[allow(clippy::too_many_arguments)]
    fn try_commit(
        &mut self,
        i: &EngagementInput<'_>,
        planner: &Planner,
        snapshot: &TrafficSnapshot,
        lead: &NeighbourTruth,
        gap: PerceivedGap,
        v: f64,
    ) -> bool {
        let track = i.track;
        let s = track.wrap_s(i.perceived.s);
        let Some(ps) = pass_straight(
            track,
            i.speed_profile,
            i.envelope,
            i.model.reaction_time,
            i.ego_half_width,
            s,
        ) else {
            return false;
        };
        let c = &mut self.counters;
        c.commit_evaluations = c.commit_evaluations.saturating_add(1);
        let hl_sum = i.ego_half_length + lead.half_length;
        let d_brake = ps.remaining_m;
        if d_brake < d_complete(hl_sum) {
            c.commit_too_late = c.commit_too_late.saturating_add(1);
            return false;
        }
        if !in_tow(gap.gap_s, v, i.model.aggression) {
            self.counters.commit_not_in_tow = self.counters.commit_not_in_tow.saturating_add(1);
            return false;
        }
        let Some(closing_1s) = self.closing.full_mean() else {
            self.counters.commit_no_closing = self.counters.commit_no_closing.saturating_add(1);
            return false;
        };
        let v_lead = (v + gap.relative_speed).max(0.0);
        let gap_t = (lead.t - i.perceived.t).abs();
        let dv_slip =
            slipstream_speed_benefit(v, slipstream_wake_factor(gap.gap_s, gap_t, v, v_lead));
        let t_brake = d_brake / v.max(STRAIGHT_SPEED_FLOOR_MPS);
        let margin = margin_commit(i.model.aggression);
        let required = required_gain(gap.gap_s, hl_sum);
        let predicted = predicted_gain(closing_1s, t_brake, margin);
        if !gain_reachable(required, predicted) {
            self.counters.commit_gain_short = self.counters.commit_gain_short.saturating_add(1);
            return false;
        }

        // The Planner starts a new path only from a finished one (or none).
        let start_offset = match planner.lateral_path() {
            None => 0.0,
            Some((_, p)) if p.is_complete(track, s) => p.target(),
            Some(_) => {
                self.counters.commit_path_busy = self.counters.commit_path_busy.saturating_add(1);
                return false;
            }
        };
        // Side: the lead's line plus or minus the projected half widths and `s_min`.
        let ego_yaw = i.perceived.heading_error + i.trajectory.heading_offset_at(s);
        let (_, ego_pw) = projected_half_extents(i.ego_half_length, i.ego_half_width, ego_yaw);
        let (_, lead_pw) = projected_half_extents(lead.half_length, lead.half_width, lead.yaw_rel);
        let d_lat = ego_pw + lead_pw + s_min(i.model.risk_tolerance);
        let q_lead = lead.t - i.trajectory.t_at(track.wrap_s(lead.s));
        let s_brake = track.wrap_s(s + d_brake);
        let inside = corner_inside_side(track, i.speed_profile, i.trajectory, s_brake);
        let mut rooms = [None, None];
        for (k, (side, sign)) in [(EngagementSide::Left, 1.0), (EngagementSide::Right, -1.0)]
            .into_iter()
            .enumerate()
        {
            let q = q_lead + sign * d_lat;
            let l_out =
                offset_transition_length(q - start_offset, v, i.model.reaction_time, i.envelope);
            // Race-level regression ruling: a side is admissible only if the path to `q`
            // (the transition, then the hold at `q`) passes gate G, including the body inside
            // `limit_bounds - 1 m`, over the whole remaining span to the braking point.
            let ok = q.is_finite()
                && l_out.is_finite()
                && self.span_clear(
                    i,
                    LateralPath::Offset(OffsetPath {
                        start_s: s,
                        start_offset,
                        target: q,
                        l_trans: l_out,
                    }),
                    v,
                    d_brake,
                );
            if ok {
                rooms[k] = Some((side, q, l_out));
            }
        }
        let chosen = match rooms {
            [Some(l), Some(r)] => Some(if inside == EngagementSide::Left { l } else { r }),
            [Some(x), None] | [None, Some(x)] => Some(x),
            [None, None] => None,
        };
        let Some((side, q_target, l_out)) = chosen else {
            self.counters.commit_no_side = self.counters.commit_no_side.saturating_add(1);
            return false;
        };
        if d_brake < l_out + d_complete(hl_sum) {
            self.counters.commit_short_after_side =
                self.counters.commit_short_after_side.saturating_add(1);
            return false;
        }
        // Gates G and T, with the opponent not exempt.
        match self.check_request(i, planner, snapshot, lead, q_target, true) {
            Gates::Pass => {}
            Gates::PathBusy => {
                self.counters.commit_path_busy = self.counters.commit_path_busy.saturating_add(1);
                return false;
            }
            Gates::GeometryBlocked => {
                self.counters.commit_gate_g_blocked =
                    self.counters.commit_gate_g_blocked.saturating_add(1);
                return false;
            }
            Gates::TrafficBlocked => {
                self.counters.commit_gate_t_blocked =
                    self.counters.commit_gate_t_blocked.saturating_add(1);
                return false;
            }
            Gates::Incomplete => {
                self.counters.commit_gate_incomplete =
                    self.counters.commit_gate_incomplete.saturating_add(1);
                return false;
            }
        }

        let l_ret = offset_transition_length(
            i.scenario_offset - q_target,
            v,
            i.model.reaction_time,
            i.envelope,
        );
        self.latched = None;
        self.pass = Some(PassState {
            side,
            q_target,
            s_brake,
            l_ret,
            interrupted: false,
            returning: false,
            return_tick: None,
            abort_cap: None,
            abort_tick: None,
        });
        if let Some(b) = &mut self.belief {
            b.side = Some(side);
        }
        self.set_phase(EngagementPhase::Commit, i.tick);
        self.counters.commits = self.counters.commits.saturating_add(1);
        {
            self.attempts.push(PassAttempt {
                opponent: lead.id,
                side,
                commit_tick: i.tick,
                commit_s: s,
                commit_gap: gap.gap_s,
                closing_1s,
                dv_slip,
                required_gain: required,
                predicted_gain: predicted,
                d_brake,
                l_out,
                l_ret,
                c_corner: self.c_corner,
                g_exit_extra: self.last_exit_extra,
                alongside_tick: None,
                resolve_tick: None,
                abort_tick: None,
                abort_late: false,
                return_tick: None,
                end_tick: None,
                outcome: None,
                settlings: 0,
            });
        }
        true
    }

    // --------------------------------------------------- Alongside, Resolve, Abort (P5-2)

    /// The target the Planner is handed in the pass phases: the latched side while the pass
    /// runs, the settled offset after an interruption, `None` (the scenario offset, the racing
    /// line) once the checked return is approved.
    fn pass_target(&self, planner: &Planner) -> Option<f64> {
        let p = self.pass?;
        if p.returning {
            None
        } else if p.interrupted {
            Some(planner.lateral_path().map_or(0.0, |(_, x)| x.target()))
        } else {
            Some(p.q_target)
        }
    }

    /// Gate G over `path` from the ego's station to the braking point `span` ahead (the whole
    /// remaining Commit/Alongside span; race-level regression ruling).
    fn span_clear(
        &mut self,
        i: &EngagementInput<'_>,
        path: LateralPath,
        v: f64,
        span: f64,
    ) -> bool {
        let s = i.track.wrap_s(i.perceived.s);
        self.with_ctx(i, |ctx| {
            check_geometry(ctx, v, &path, s, span.max(0.0)).pass
        })
    }

    /// Gate T over the moving path with the opponent not exempt; on a failure the path is
    /// interrupted by an R5B settling (owner Engagement) and the pass holds the settled
    /// offset. Returns whether a settling or constant hold was installed.
    fn revalidate_moving_path(
        &mut self,
        i: &EngagementInput<'_>,
        planner: &mut Planner,
        snapshot: &TrafficSnapshot,
        pass: &mut PassState,
        lead: Option<LeadMargin>,
    ) -> bool {
        let track = i.track;
        let s = track.wrap_s(i.perceived.s);
        let v = i.perceived.speed.max(0.0);
        let Some((_, path)) = planner.lateral_path() else {
            return false;
        };
        if path.is_complete(track, s) {
            return false;
        }
        let done = track.signed_delta_s(path.start_s(), s);
        let length = (path.span() - done).max(0.0) + PROBE_M;
        let age = snapshot.age_ticks().unwrap_or(0) as f64 * SIM_DT;
        let ok = self.with_ctx(i, |ctx| {
            check_traffic(
                ctx,
                &TrafficQuery {
                    snapshot,
                    path: &path,
                    start_s: track.wrap_s(s + v * age),
                    length,
                    speed: v,
                    reaction_time: i.model.reaction_time,
                    passer: None,
                    lead,
                },
            )
            .reason
                == TrafficReason::Ok
        });
        if ok {
            return false;
        }
        self.interrupt_pass_path(i, planner, pass)
    }

    /// Interrupts the pass's moving path with an R5B settling (owner Engagement), and the pass
    /// then holds the settled offset. Returns whether a settling or constant hold was installed.
    fn interrupt_pass_path(
        &mut self,
        i: &EngagementInput<'_>,
        planner: &mut Planner,
        pass: &mut PassState,
    ) -> bool {
        let s = i.track.wrap_s(i.perceived.s);
        let v = i.perceived.speed.max(0.0);
        let outcome = self.with_ctx(i, |ctx| {
            planner.interrupt_with_settling(ctx, s, v, PathOwner::Engagement)
        });
        match outcome {
            SettlingOutcome::Settling(_) | SettlingOutcome::Constant { .. } => {
                self.counters.settlings = self.counters.settlings.saturating_add(1);
                if let Some(a) = self.attempts.last_mut() {
                    a.settlings = a.settlings.saturating_add(1);
                }
                pass.interrupted = true;
                pass.returning = false;
                true
            }
            SettlingOutcome::SettlingUnavailable => {
                self.counters.settling_unavailable =
                    self.counters.settling_unavailable.saturating_add(1);
                false
            }
            SettlingOutcome::NotNeeded => false,
        }
    }

    /// The checked return: no car of the snapshot overlaps longitudinally on the return side
    /// (the B2 Amendment 9 rule: sum of the projected half lengths plus 10 m), gate G over the
    /// return path and gate T over it with every car, the opponent included, not exempt.
    fn return_ok(
        &mut self,
        i: &EngagementInput<'_>,
        snapshot: &TrafficSnapshot,
        hold: f64,
        v: f64,
    ) -> bool {
        let track = i.track;
        let s = track.wrap_s(i.perceived.s);
        let target = i.scenario_offset;
        let diff = target - hold;
        if diff.abs() < 1e-9 {
            // Already on the target offset: there is nothing to return.
            return true;
        }
        let ego_yaw = i.perceived.heading_error + i.trajectory.heading_offset_at(s);
        let (ego_pl, ego_pw) = projected_half_extents(i.ego_half_length, i.ego_half_width, ego_yaw);
        for car in snapshot.cars() {
            let (car_pl, car_pw) =
                projected_half_extents(car.half_length, car.half_width, car.yaw_rel);
            if !passer_overlaps(track.signed_delta_s(s, car.s), ego_pl, car_pl) {
                continue;
            }
            // On the return side: not wholly beyond the ego on the opposite side.
            let dt = car.t - i.perceived.t;
            if diff.signum() * dt > -(ego_pw + car_pw) {
                return false;
            }
        }
        let l_ret = offset_transition_length(diff, v, i.model.reaction_time, i.envelope);
        let path = LateralPath::Offset(OffsetPath {
            start_s: s,
            start_offset: hold,
            target,
            l_trans: l_ret,
        });
        let length = l_ret + PROBE_M;
        let age = snapshot.age_ticks().unwrap_or(0) as f64 * SIM_DT;
        self.with_ctx(i, |ctx| {
            check_geometry(ctx, v, &path, s, length).pass
                && check_traffic(
                    ctx,
                    &TrafficQuery {
                        snapshot,
                        path: &path,
                        start_s: track.wrap_s(s + v * age),
                        length,
                        speed: v,
                        reaction_time: i.model.reaction_time,
                        passer: None,
                        lead: None,
                    },
                )
                .reason
                    == TrafficReason::Ok
        })
    }

    /// One tick of Commit, Alongside, Resolve or Aborted.
    fn step_pass(
        &mut self,
        i: &EngagementInput<'_>,
        planner: &mut Planner,
        snapshot: &TrafficSnapshot,
        lead: &NeighbourTruth,
    ) {
        let tick = i.tick;
        let Some(mut p) = self.pass else {
            // A pass phase without a latched pass cannot happen; recover into Pressure.
            self.set_phase(EngagementPhase::Pressure, tick);
            return;
        };
        let track = i.track;
        let s = track.wrap_s(i.perceived.s);
        let v = i.perceived.speed.max(0.0);
        let ego_yaw = i.perceived.heading_error + i.trajectory.heading_offset_at(s);
        let (ego_pl, ego_pw) = projected_half_extents(i.ego_half_length, i.ego_half_width, ego_yaw);
        let (lead_pl, lead_pw) =
            projected_half_extents(lead.half_length, lead.half_width, lead.yaw_rel);
        let ds = track.signed_delta_s(s, lead.s);
        let hl_sum = i.ego_half_length + lead.half_length;
        let d_brake = track.signed_delta_s(s, p.s_brake);
        self.lateral_clear =
            (lead.t - i.perceived.t).abs() >= ego_pw + lead_pw + LATERAL_CLEAR_MARGIN_M;
        let ahead = ds <= -(hl_sum + RESOLVE_AHEAD_MARGIN_M);
        let at_abort_station =
            d_brake <= p.l_ret + ABORT_STATION_MARGIN_M + abort_drop_distance(v, hl_sum);
        let mut phase = self.belief.map_or(EngagementPhase::Pressure, |b| b.phase);

        // Gate T on a moving path (the opponent not exempt). After an interruption the
        // settling runs to completion unchallenged, as in B2; a checked return clears it.
        if !p.interrupted {
            // During Commit and Alongside the lead has its own, tighter margins (P5-2
            // Amendment 1, item 3); in Resolve and Aborted the standard gate T applies.
            let lead_gate = matches!(phase, EngagementPhase::Commit | EngagementPhase::Alongside)
                .then(|| lead_margin(i, lead));
            self.revalidate_moving_path(i, planner, snapshot, &mut p, lead_gate);
        }

        // Gate G is revalidated on every tick of Commit and Alongside over the whole remaining
        // span to the braking point (race-level regression ruling). The held or moving path
        // that would leave `limit_bounds - 1 m` aborts the pass: an R5B settling interrupts a
        // moving path (the existing machinery), then the Abort and its checked return.
        if matches!(phase, EngagementPhase::Commit | EngagementPhase::Alongside) && !p.returning {
            if let Some((_, path)) = planner.lateral_path() {
                if !self.span_clear(i, path, v, d_brake) {
                    self.counters.commit_span_aborts =
                        self.counters.commit_span_aborts.saturating_add(1);
                    if !p.interrupted && !path.is_complete(track, s) {
                        self.interrupt_pass_path(i, planner, &mut p);
                    }
                    phase = self.begin_abort(&mut p, tick, v);
                }
            }
        }

        match phase {
            EngagementPhase::Commit => {
                if ds <= hl_sum {
                    phase = EngagementPhase::Alongside;
                    self.set_phase(phase, tick);
                    if let Some(a) = self.attempts.last_mut() {
                        a.alongside_tick = Some(tick);
                    }
                } else if at_abort_station {
                    phase = self.begin_abort(&mut p, tick, v);
                }
            }
            EngagementPhase::Alongside => {
                if ahead && d_brake >= p.l_ret {
                    phase = EngagementPhase::Resolve;
                    self.set_phase(phase, tick);
                    if let Some(a) = self.attempts.last_mut() {
                        a.resolve_tick = Some(tick);
                    }
                } else if at_abort_station {
                    phase = self.begin_abort(&mut p, tick, v);
                }
            }
            _ => {}
        }

        if phase == EngagementPhase::Aborted {
            let cap = p.abort_cap.unwrap_or(v);
            p.abort_cap = Some(abort_cap_next(cap, lead.speed));
            // AbortLate: the overlap persists to the braking point.
            let late = self.attempts.last().is_some_and(|a| a.abort_late);
            if d_brake <= 0.0 && !late && passer_overlaps(ds, ego_pl, lead_pl) {
                self.counters.aborts_late = self.counters.aborts_late.saturating_add(1);
                if let Some(a) = self.attempts.last_mut() {
                    a.abort_late = true;
                }
            }
        }

        let mut finished = None;
        if matches!(phase, EngagementPhase::Resolve | EngagementPhase::Aborted) {
            if phase == EngagementPhase::Resolve && !p.returning && d_brake <= 0.0 {
                self.counters.resolve_late_ticks =
                    self.counters.resolve_late_ticks.saturating_add(1);
            }
            if !p.returning {
                let hold = match planner.lateral_path() {
                    None => Some(0.0),
                    Some((_, x)) if x.is_complete(track, s) => Some(x.target()),
                    Some(_) => None,
                };
                if let Some(hold) = hold {
                    if self.return_ok(i, snapshot, hold, v) {
                        p.returning = true;
                        p.interrupted = false;
                        p.return_tick = Some(tick);
                        self.counters.returns_started =
                            self.counters.returns_started.saturating_add(1);
                        if let Some(a) = self.attempts.last_mut() {
                            a.return_tick = Some(tick);
                        }
                    }
                }
            } else if p.return_tick.is_some_and(|t| tick > t) {
                let done = match planner.lateral_path() {
                    None => i.scenario_offset == 0.0,
                    Some((_, x)) => x.is_complete(track, s) && x.target() == i.scenario_offset,
                };
                if done {
                    finished = Some(phase);
                }
            }
        }

        match finished {
            Some(EngagementPhase::Resolve) => {
                self.counters.passes_completed = self.counters.passes_completed.saturating_add(1);
                self.pass = Some(p);
                self.end_pass(PassOutcome::Completed, tick);
                // The opponent is behind now: the belief ends (no drop is counted).
                self.clear_belief();
                return;
            }
            Some(_)
                if p.abort_tick
                    .is_some_and(|t| tick.saturating_sub(t) >= ABORT_DWELL_TICKS) =>
            {
                self.pass = Some(p);
                self.end_pass(PassOutcome::AbortedToPressure, tick);
                if let Some(b) = &mut self.belief {
                    b.side = None;
                }
                self.set_phase(EngagementPhase::Pressure, tick);
                self.calm_ticks = 0;
                return;
            }
            _ => {}
        }
        self.pass = Some(p);
    }

    /// Starts the Abort: the cap starts at the present speed, the pass stays latched.
    fn begin_abort(&mut self, p: &mut PassState, tick: u64, v: f64) -> EngagementPhase {
        p.abort_cap = Some(v);
        p.abort_tick = Some(tick);
        p.returning = false;
        p.return_tick = None;
        self.counters.aborts = self.counters.aborts.saturating_add(1);
        if let Some(a) = self.attempts.last_mut() {
            a.abort_tick = Some(tick);
        }
        self.set_phase(EngagementPhase::Aborted, tick);
        EngagementPhase::Aborted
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
        match self.check_request(i, planner, snapshot, lead, q_lead, false) {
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
        match self.check_request(i, planner, snapshot, lead, q_lead, false) {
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
        include_lead: bool,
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
            // Setup excludes the lead (it moves onto its line); the Commit does not (P5-2).
            let without_lead;
            let others: &TrafficSnapshot = if include_lead {
                snapshot
            } else {
                without_lead = snapshot.without_car(lead.id);
                &without_lead
            };
            let age = snapshot.age_ticks().unwrap_or(0) as f64 * SIM_DT;
            let report = check_traffic(
                &ctx,
                &TrafficQuery {
                    snapshot: others,
                    path: &path,
                    start_s: track.wrap_s(s + v * age),
                    length,
                    speed: v,
                    reaction_time: i.model.reaction_time,
                    passer: None,
                    lead: include_lead.then(|| lead_margin(i, lead)),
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
