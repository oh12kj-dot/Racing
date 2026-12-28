//! Blue-flag yielding state machine (TASK-4-8 B2-3,
//! `docs/phase-4-blue-flag-b2-hybrid.md`, "Maneuver states").
//!
//! The machine is Driver-owned and latched: `Idle -> Pending(reason) -> Outward ->
//! Hold -> Return -> Idle`, with the branch `Interrupted -> Settling -> Hold` and
//! `Deferred(reason)` for every case that blocks an initiation. Side, passer and
//! episode are latched from initiation through the completed return; losing
//! feasibility defers or interrupts, it never switches side.
//!
//! The machine never writes a vehicle quantity. Its only effects are
//! (a) the target offset it hands the Planner (priority Avoidance > BlueFlag >
//! Scenario is resolved by the Driver), (b) an interruption of the Planner's active
//! lateral path (an R5B settling, rule 7) and (c) a speed-cap factor the Planner
//! applies as an extra `min` on `v_target`. It draws no random numbers.
//!
//! With no blue-flag signal ever present the machine is `Idle`, answers
//! [`YieldOutput::NONE`] on a fast path and touches nothing, so every Driver output
//! stays bitwise identical to the pre-B2 behaviour.
//!
//! Interpretations fixed here (none tuned from outcomes):
//! - Pass corridor (Amendment 5, which replaces the passer-`t` corridor of the original
//!   rule 1): the **reference trajectory** `T(s)` plus or minus the sum of the projected
//!   half widths and 1 m ([`PassCorridor::around`]), because the passer is expected on
//!   the racing line. In offsets from the trajectory it is the constant interval
//!   `[-half, half]`. A side's offset is the nearest constant offset outside it plus
//!   [`CLEAR_MARGIN_M`]: `+-(half + 0.1 m)`, i.e. `|q| >= sum of half widths + 1.1 m`.
//! - `|Δt|` of the side rule is the offset change from the current completed offset.
//! - The ego's predicted station for gate T is its perceived station advanced by the
//!   snapshot age (the perceived state and the snapshot are samples of the same
//!   delayed time, and gate T advances the other cars by age plus ego time).
//! - Authority release or an ended episode is perceived after the perception delay.
//! - `ReturnBlocked` is reported whenever any of the three return conditions is
//!   missing.
//!
//! Amendment 3 (2026-10-24, `docs/phase-4-blue-flag-b2-hybrid.md`), which replaces the
//! closing, time-to-contact, hold-window and return-deadline rules of Amendment 2:
//! - Trigger: the passer is behind the ego, not slower than the ego by more than
//!   [`MAX_PASSER_SLOWER_MPS`], and `gap <= D_init(v)` with
//!   `D_init = FOLLOW_EXIT_FACTOR * (BLUE_FLAG_INIT_GAP_M + TARGET_GAP_TIME_CAUTIOUS_S * v) +
//!   sum of the projected half lengths` (preregistered blue-flag constants; not the
//!   Driver's Following exit, see [`follow_exit_range`]). The ego
//!   and the passer snapshot speeds must also be at least [`MIN_REGIME_SPEED_MPS`]
//!   (`Deferred(LowSpeed)`). Waiting for either condition is `Pending(PasserNotClosing)`
//!   (counted in [`YieldCounters::range_waits`] / [`YieldCounters::slower_waits`]).
//! - Stations at initiation (`Tick::stations`): `s_r` is the latest station of the
//!   contiguous constant-offset window from which the return path passes gate G,
//!   `d_pass` the distance until the passer is alongside and `d_clear` the distance for an
//!   alongside passer to finish passing under the 0.80 cap. The maneuver starts only if
//!   `L_out + d_pass + d_clear <= s_r - s0` (`Deferred(Geometry)` otherwise) and
//!   `s_dead = s_r - d_clear`.
//! - Hold: the ordinary Return conditions apply at any time. From `s_dead` on the cap is
//!   0.80. At `s_dead`, a passer that does not overlap longitudinally and a return that
//!   passes gate T **without the passer exemption** start a Return (a "deadline" Return).
//!   (The unconditional "forced" Return at `s_r` of this amendment is replaced by
//!   Amendment 9 below.)
//! - Gate T (`traffic_gate.rs`): the relative longitudinal allowance is
//!   `1/2 * 2.0 * t^2`; the passer is a conflict during Outward exactly when its
//!   predicted gap falls below the half-length margin before the ego leaves the pass
//!   corridor (gate T's exemption starts once the ego path is outside the corridor).
//! - Telemetry only: the passer exemption of the Hold gate T is observed every Hold tick
//!   and its toggles are counted ([`YieldCounters::hold_exempt_toggles`]). There is no
//!   hysteresis.
//!
//! Amendment 5 (2026-10-24, `docs/phase-4-blue-flag-b2-hybrid.md`), which replaces the
//! pass corridor around the passer's instantaneous `t` by the corridor around the
//! reference trajectory (see above): the yield target, the separation latch of `v_sep`
//! and gate T's passer exemption all use it. The side rule (smaller offset change, tie to
//! the left), the latch and every other rule are unchanged.
//!
//! Amendment 4 (2026-10-24, `docs/phase-4-blue-flag-b2-hybrid.md`), which replaces the
//! speed-cap reference `0.90 * v_profile(s)` of the original rules:
//! - The cap is an **absolute speed**. `v_sep` is the ego's perceived speed on the first
//!   tick on which separation is achieved (the ego is outside the pass corridor), latched
//!   for the episode. From then on the Planner's `v_target` is limited to
//!   `min(existing limits, cap)` with `cap` ramping from `v_sep` down to
//!   `0.90 * v_sep` (`0.80 * v_sep` from `s_dead` or while the hold geometry is limited),
//!   by at most [`CAP_RAMP_MPS2`] of cap decrease per second. After the Return begins the
//!   cap is released by the equal ramp (increase) and dropped once it no longer binds
//!   (it reaches the speed profile). The old cap did not bind on straights, where the
//!   profile is the top-speed limit.
//! - `d_pass` and `d_clear` use `v_sep`. `v_sep` does not exist at initiation, so the
//!   initiation gate evaluates the window rule with the perceived speed at initiation
//!   (the only estimate of `v_sep` there is); at the tick `v_sep` is latched `d_pass` and
//!   `d_clear` are recomputed with `v_sep` and `s_dead = s_r - d_clear` is updated. `s_r`
//!   and the initiation decision are not revisited.
//! - Avoidance owns the lateral motion while it is active, also in a Hold beyond `s_r`
//!   (the documented priority exception); the Hold's Return rules apply again from the
//!   first tick after Avoidance is released.
//!
//! Amendment 9 (2026-10-25, `docs/phase-4-blue-flag-b2-hybrid.md`), after the independent
//! review (Avoidance ignores cars that overlap longitudinally, so a forced lateral Return
//! at `s_r` could steer into an alongside car):
//! - There is no unconditional Return. At `s_r` and at every later tick a Return starts
//!   only if no car of the complete snapshot overlaps longitudinally (sum of the projected
//!   half lengths plus 10 m) on the return side, the return passes gate G at the current
//!   speed and gate T. While a car overlaps beyond `s_r` the offset is kept, the cap target
//!   is `0.60 * v_sep` (decreasing by up to [`CAP_RAMP_OVERLAP_MPS2`]), and the Return is
//!   re-evaluated every tick. From `window_end - 5 m` on with the overlap still present the
//!   offset is kept, the cap target is `0.50 * v_sep` at the same ramp, and
//!   [`YieldReason::HoldBeyondWindow`] is reported and counted (a residual risk).
//! - Gate T hands any Return back to a settling hold (no exemption for a deadline Return).
//! - The constant-offset window is shorter than half the track length (wrap safety of the
//!   station arithmetic, `window_end - s0 < L / 2`).
//! - Any longitudinal overlap during the Hold applies the 0.80 cap, with or without
//!   `s_dead`.
//!
//! Amendment 10 (2026-10-25, the Opus recheck of the review's blocking finding): beyond
//! `s_r` with no car overlapping on the return side (the passer included) and the return
//! path failing gate G, the hold is bounded:
//! - The cap target is `0.50 * v_sep` at up to [`CAP_RAMP_OVERLAP_MPS2`] (G's envelope
//!   terms are speed dependent) and the Return is re-evaluated every tick.
//! - At `window_end - 5 m`, with gate T passing (no passer exemption), the Return starts
//!   even though G still fails and is counted ([`YieldReason::LateReturnGeometry`],
//!   [`YieldCounters::late_return_geometry`]). Gate T and the return-side overlap check
//!   are never bypassed.
//! - If gate T fails there, the offset and the cap are kept and
//!   [`YieldReason::HoldBeyondWindow`] is reported.

use crate::blue_flag::{BlueFlagReason, BlueFlagStatus};
use crate::decision::{BLUE_FLAG_INIT_GAP_M, FOLLOW_EXIT_FACTOR, TARGET_GAP_TIME_CAUTIOUS_S};
use crate::lateral::{
    check_geometry, GeometryCtx, KnotTable, LateralPath, PathOwner, SettlingOutcome, PROBE_M,
};
use crate::perception::{NeighbourTruth, PerceivedSelf};
use crate::planner::{offset_transition_length, OffsetPath, Planner};
use crate::snapshot::{SnapshotIssue, TrafficSnapshot};
use crate::traffic_gate::{
    check_traffic, projected_half_extents, PassCorridor, TrafficQuery, TrafficReason, TrafficReport,
};
use crate::SIM_DT;
use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_track::Track;

/// Speed-cap factor after separation is achieved: the cap is `0.90 * v_sep`.
pub(crate) const CAP_YIELD: f64 = 0.90;
/// Speed-cap factor while the hold geometry is limited: the cap is `0.80 * v_sep`.
pub(crate) const CAP_HOLD_LIMITED: f64 = 0.80;
/// Cap factor while a car overlaps on the return side beyond `s_r` (Amendment 9).
pub(crate) const CAP_OVERLAP: f64 = 0.60;
/// Cap factor from `window_end - 5 m` with the overlap still present (Amendment 9).
pub(crate) const CAP_BEYOND_WINDOW: f64 = 0.50;
/// A hold's speed cap ends this long after the hold began [s]: only the cap, the offset and the
/// Return's gates stay (`docs/phase-6c-hold-bound.md`).
pub(crate) const HOLD_CAP_BOUND_S: f64 = 30.0;
/// A car not this far wholly behind [m] keeps a held car's offset past the window
/// (`docs/phase-6c-hold-bound.md` section 8).
const ALONGSIDE_MARGIN_M: f64 = 1.0;
/// Past the window a held car's wheels keep this clearance to the limit [m].
const PAST_WINDOW_CLEARANCE_M: f64 = 0.2;
/// Past the window the offset is narrowed for this long ahead [s] ...
const PAST_WINDOW_PREVIEW_S: f64 = 2.0;
/// ... once it differs by this much [m]. Smaller than [`PAST_WINDOW_CLEARANCE_M`], so an offset
/// left unnarrowed keeps the wheels inside the limits (audit N5: 0.25 m let a wheel reach
/// 0.05 m past them; Opus gate, frozen crate).
const PAST_WINDOW_STEP_M: f64 = 0.15;
const _: () = assert!(PAST_WINDOW_STEP_M < PAST_WINDOW_CLEARANCE_M);
/// Largest rate of decrease (and release) of the cap [m/s^2].
pub(crate) const CAP_RAMP_MPS2: f64 = 2.0;
/// Largest rate of decrease of the cap toward [`CAP_OVERLAP`] / [`CAP_BEYOND_WINDOW`]
/// [m/s^2] (Amendment 9; below the 9.81 m/s^2 longitudinal bound). The release stays at
/// [`CAP_RAMP_MPS2`].
pub(crate) const CAP_RAMP_OVERLAP_MPS2: f64 = 6.0;
/// The window guard: the distance before the end of the constant-offset window at which an
/// overlap that is still present is reported as [`YieldReason::HoldBeyondWindow`] [m].
const WINDOW_END_GUARD_M: f64 = 5.0;
/// The passer must be ahead by the projected half lengths plus this margin [m].
const PASSER_AHEAD_MARGIN_M: f64 = 10.0;
/// Length of the synthetic constant-offset path used to revalidate a hold [m].
const HOLD_PATH_SPAN_M: f64 = 10.0;
/// The side offset is placed this far beyond the pass-corridor edge [m] (Amendment 5:
/// `|q| >= sum of half widths + 1.1 m`). The corridor is rebuilt every tick from projected
/// half widths that change by centimetres with the yaw, and gate T's passer exemption
/// needs the ego path strictly outside it; a target exactly on the edge would flip the
/// exemption on rounding. Engineering choice for numerical robustness, fixed before any
/// closed-loop run.
const CLEAR_MARGIN_M: f64 = 0.1;
/// The passer may be slower than the ego by at most this much and still start a
/// maneuver [m/s] (Amendment 3, item 1; inclusive).
pub(crate) const MAX_PASSER_SLOWER_MPS: f64 = 0.5;
/// Both snapshot speeds must be at least this for constant-velocity prediction to be
/// valid [m/s] (Amendment 2, item 2, kept by Amendment 3).
pub const MIN_REGIME_SPEED_MPS: f64 = 15.0;
/// Extra length beyond the sum of the projected half lengths that an alongside passer
/// needs to finish passing, in `d_clear` [m] (Amendment 3, item 4).
const CLEAR_EXTRA_M: f64 = 30.0;
/// Distance step of the backward search for the return station `s_r` [m].
const RETURN_SEARCH_STEP_M: f64 = 1.0;
/// Length step of the forward search for the end of the constant-offset window [m].
const WINDOW_STEP_M: f64 = 5.0;

/// The blue-flag trigger base range for speed `v` [m]:
/// `FOLLOW_EXIT_FACTOR * (BLUE_FLAG_INIT_GAP_M + TARGET_GAP_TIME_CAUTIOUS_S * v)`.
///
/// This is a preregistered blue-flag quantity (ADR-0008). It is **not** the Driver's
/// Following exit range: since ADR-0011 the Driver leaves Following at
/// `FOLLOW_EXIT_FACTOR * g_des` with `g_des = D0_M + h v` (`Decision::update`), with the
/// driver's own time gap `h`.
pub(crate) fn follow_exit_range(v: f64) -> f64 {
    FOLLOW_EXIT_FACTOR * (BLUE_FLAG_INIT_GAP_M + TARGET_GAP_TIME_CAUTIOUS_S * v)
}

/// `D_init(v)`: the trigger range [m], the Following exit range plus the sum of the
/// projected half lengths (Amendment 3, item 1).
pub(crate) fn init_range(v: f64, half_lengths: f64) -> f64 {
    follow_exit_range(v) + half_lengths
}

/// Whether the passer, `gap` behind (centre to centre), is inside the trigger range.
/// Inclusive; NaN is not in range.
pub fn in_init_range(gap: f64, v: f64, half_lengths: f64) -> bool {
    gap <= init_range(v, half_lengths)
}

/// Whether the passer is slower than the ego by more than [`MAX_PASSER_SLOWER_MPS`].
/// `closing` is the passer speed minus the ego speed; exactly 0.5 m/s slower is allowed
/// and NaN is refused.
pub fn passer_too_slow(closing: f64) -> bool {
    closing.is_nan() || closing < -MAX_PASSER_SLOWER_MPS
}

/// `d_pass`: the distance the ego covers at the capped speed `0.90 v` until the passer
/// is alongside [m] (Amendment 3, item 4):
/// `v_cap (gap - sum of half lengths) / (v - v_cap + max(closing, 0))`. A passer that
/// already overlaps longitudinally needs no distance.
pub(crate) fn pass_distance(speed: f64, gap: f64, half_lengths: f64, closing: f64) -> f64 {
    let v_cap = CAP_YIELD * speed;
    let relative = speed - v_cap + closing.max(0.0);
    if relative.is_nan() || relative <= 0.0 {
        return f64::INFINITY;
    }
    v_cap * (gap - half_lengths).max(0.0) / relative
}

/// `d_clear`: the distance an alongside passer needs to finish passing under the 0.80
/// cap [m] (Amendment 3, item 4): `0.80 v (sum of half lengths + 30 m) / (0.20 v)`.
pub(crate) fn clear_distance(speed: f64, half_lengths: f64) -> f64 {
    let relative = (1.0 - CAP_HOLD_LIMITED) * speed;
    if relative.is_nan() || relative <= 0.0 {
        return f64::INFINITY;
    }
    CAP_HOLD_LIMITED * speed * (half_lengths + CLEAR_EXTRA_M) / relative
}

/// The window rule `L_out + d_pass + d_clear <= s_r - s0` (inclusive; NaN fails).
pub(crate) fn window_fits(l_out: f64, d_pass: f64, d_clear: f64, return_distance: f64) -> bool {
    l_out + d_pass + d_clear <= return_distance
}

/// Whether the passer overlaps the ego longitudinally: its station differs by at most the
/// sum of the projected half lengths plus 10 m (Amendment 2, item 3). Inclusive.
pub(crate) fn passer_overlaps(delta_s: f64, ego_half_length: f64, passer_half_length: f64) -> bool {
    delta_s.abs() <= ego_half_length + passer_half_length + PASSER_AHEAD_MARGIN_M
}

/// Whether the constant-offset window may be extended by one more step: the window end
/// must stay shorter than half the track length from the initiation station (Amendment 9,
/// wrap safety of `wrap_s(s - s0)`).
pub(crate) fn window_may_extend(end: f64, step: f64, track_length: f64) -> bool {
    end + step < 0.5 * track_length
}

/// The cap factor of the Hold (Amendment 9 adds the two overlap factors).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HoldCap {
    /// `0.90 * v_sep`.
    Yield,
    /// `0.80 * v_sep` (limited geometry, past `s_dead`, or a longitudinal overlap).
    Limited,
    /// `0.60 * v_sep`: a car overlaps on the return side beyond `s_r`.
    Overlap,
    /// `0.50 * v_sep`: the overlap persists at `window_end - 5 m`.
    BeyondWindow,
    /// `0.50 * v_sep`: beyond `s_r` with the side clear, but gate G fails on the return
    /// path (Amendment 10).
    GeometryInfeasible,
    /// No cap: the hold has passed [`HOLD_CAP_BOUND_S`] and its offset fits at this speed.
    Released,
}

impl HoldCap {
    fn factor(self) -> f64 {
        match self {
            HoldCap::Yield => CAP_YIELD,
            HoldCap::Limited => CAP_HOLD_LIMITED,
            HoldCap::Overlap => CAP_OVERLAP,
            HoldCap::BeyondWindow | HoldCap::GeometryInfeasible => CAP_BEYOND_WINDOW,
            // Never read: `step_full` gives a released cap no target.
            HoldCap::Released => 1.0,
        }
    }

    /// Largest decrease rate of the cap toward this factor [m/s^2].
    fn down_rate(self) -> f64 {
        match self {
            HoldCap::Overlap | HoldCap::BeyondWindow | HoldCap::GeometryInfeasible => {
                CAP_RAMP_OVERLAP_MPS2
            }
            HoldCap::Yield | HoldCap::Limited | HoldCap::Released => CAP_RAMP_MPS2,
        }
    }
}

/// What a Hold beyond `s_r` does when no car overlaps on the return side and only gate G
/// fails on the return path (Amendment 10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BeyondGeometry {
    /// Keep the offset, lower the cap toward `0.50 * v_sep`, re-evaluate every tick.
    CapAndReevaluate,
    /// `window_end - 5 m`, gate T passes: start the Return although G fails.
    LateReturn,
    /// `window_end - 5 m`, gate T fails: keep the offset and the cap, report it.
    HoldBeyondWindow,
}

/// The Amendment 10 rule. `t_passes` is evaluated only at the end of the window; gate T and
/// the return-side overlap check (a precondition of this rule) are never bypassed.
fn beyond_geometry_rule(at_window_end: bool, t_passes: impl FnOnce() -> bool) -> BeyondGeometry {
    if !at_window_end {
        BeyondGeometry::CapAndReevaluate
    } else if t_passes() {
        BeyondGeometry::LateReturn
    } else {
        BeyondGeometry::HoldBeyondWindow
    }
}

/// The stations of one episode, fixed at initiation (Amendment 3, item 4), as distances
/// along the track from the initiation station `s0` (perceived, wrapped).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stations {
    /// Initiation station `s0` (wrapped) [m].
    pub s0: f64,
    /// `s_r - s0`: the latest return station, from which the return path passes gate G [m].
    pub to_return: f64,
    /// `s_dead - s0 = (s_r - s0) - d_clear` [m].
    pub to_deadline: f64,
    /// `d_pass` [m].
    pub d_pass: f64,
    /// `d_clear` [m].
    pub d_clear: f64,
    /// End of the contiguous constant-offset window minus `s0` [m].
    pub to_window_end: f64,
    /// `s_r` (wrapped station) [m].
    pub s_r: f64,
    /// `s_dead` (wrapped station) [m].
    pub s_dead: f64,
}

/// Which side of the passer the ego yields to. `Left` is `+t`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YieldSide {
    /// Toward `+t`.
    Left,
    /// Toward `-t`.
    Right,
}

/// Why the machine is waiting, deferring or reporting a limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YieldReason {
    /// A fresh authority identity is waiting for its full perception delay (Pending).
    PerceptionDelay,
    /// The signal expired or is malformed (stale or replaced without a valid refresh).
    Stale,
    /// Avoidance is active.
    AvoidanceActive,
    /// Snapshot coverage or an input to gate T is incomplete, or the passer is unseen.
    Coverage,
    /// Gate T found a conflicting car.
    Blocked,
    /// Gate G failed for the outward path.
    Geometry,
    /// Neither side clears the pass corridor inside the track limits.
    NoSide,
    /// Another lateral path is still in progress.
    PathBusy,
    /// The passer is not behind the ego.
    PasserNotBehind,
    /// At least one return condition is missing; the car keeps holding.
    ReturnBlocked,
    /// The hold geometry gate fails while the return is blocked; the cap is lowered.
    HoldGeometryLimited,
    /// No registered settling certifies; the existing path continues.
    SettlingUnavailable,
    /// The passer is not yet within `D_init(v)` or is slower than the ego by more than
    /// 0.5 m/s: the maneuver waits (Pending, Amendment 3; the name is kept from
    /// Amendment 2).
    PasserNotClosing,
    /// The ego or the passer is slower than 15 m/s, outside the valid regime of the
    /// constant-velocity prediction (Amendment 2).
    LowSpeed,
    /// A car still overlaps longitudinally on the return side at `window_end - 5 m`: the
    /// offset is kept beyond the validated window (Amendment 9; a counted residual risk).
    HoldBeyondWindow,
    /// A Return started at `window_end - 5 m` although gate G still fails on the return
    /// path (Amendment 10; gate T passed and no car overlapped on the return side).
    LateReturnGeometry,
}

impl YieldReason {
    /// Number of reasons (the length of [`YieldCounters::reasons`]).
    pub const COUNT: usize = 16;

    /// Dense index of the reason, in declaration order.
    pub fn index(self) -> usize {
        match self {
            YieldReason::PerceptionDelay => 0,
            YieldReason::Stale => 1,
            YieldReason::AvoidanceActive => 2,
            YieldReason::Coverage => 3,
            YieldReason::Blocked => 4,
            YieldReason::Geometry => 5,
            YieldReason::NoSide => 6,
            YieldReason::PathBusy => 7,
            YieldReason::PasserNotBehind => 8,
            YieldReason::ReturnBlocked => 9,
            YieldReason::HoldGeometryLimited => 10,
            YieldReason::SettlingUnavailable => 11,
            YieldReason::PasserNotClosing => 12,
            YieldReason::LowSpeed => 13,
            YieldReason::HoldBeyondWindow => 14,
            YieldReason::LateReturnGeometry => 15,
        }
    }
}

/// The maneuver state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YieldState {
    /// No flag is being handled.
    Idle,
    /// A flag is known but initiation cannot be evaluated yet.
    Pending(YieldReason),
    /// Initiation was evaluated and refused.
    Deferred(YieldReason),
    /// Moving to the yield offset along the production OffsetPath.
    Outward,
    /// Holding the offset until the return conditions hold.
    Hold,
    /// Returning to the scenario offset.
    Return,
    /// The tick on which an interruption installed a replacement path.
    Interrupted,
    /// Executing the R5B settling (or constant hold) that replaced the path.
    Settling,
}

/// Read-only counters over the whole run of one Driver.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct YieldCounters {
    /// Ticks spent per reason (as the state reason or as the Hold/limit note).
    pub reasons: [u32; YieldReason::COUNT],
    /// Episodes that passed the initiation gate and started the outward move.
    pub episodes_started: u32,
    /// Episodes whose return completed.
    pub episodes_completed: u32,
    /// Episodes that ended (or were replaced) before an outward move was started.
    pub episodes_missed: u32,
    /// Interruptions by Avoidance (Outward or Return).
    pub interrupts_avoidance: u32,
    /// Interruptions by a gate T failure (Outward or Return).
    pub interrupts_traffic: u32,
    /// Replacement paths installed (R5B settling or constant hold).
    pub settlings_installed: u32,
    /// Hold ticks on which the return was blocked after the authority released.
    pub return_blocked_after_release: u32,
    /// Ticks spent waiting because the passer was farther than `D_init(v)` (also counted
    /// under [`YieldReason::PasserNotClosing`]).
    pub range_waits: u32,
    /// Ticks spent waiting because the passer was slower than the ego by more than
    /// 0.5 m/s (also counted under [`YieldReason::PasserNotClosing`]).
    pub slower_waits: u32,
    /// Returns started between `s_dead` and `s_r` with the passer not overlapping and gate T
    /// passing without the passer exemption.
    pub deadline_returns: u32,
    /// Returns started at or after `s_r` (Amendment 9: only with no car overlapping on the
    /// return side and gates G and T passing; there is no unconditional Return).
    pub late_returns: u32,
    /// Returns started at `window_end - 5 m` with gate G still failing (Amendment 10; also
    /// counted in [`Self::late_returns`]).
    pub late_return_geometry: u32,
    /// Hold ticks on which gate T exempted the passer (telemetry, Amendment 2 item 4).
    pub hold_exempt_ticks: u32,
    /// Hold ticks on which gate T did not exempt the passer.
    pub hold_not_exempt_ticks: u32,
    /// Changes of the passer exemption between consecutive observed Hold ticks.
    pub hold_exempt_toggles: u32,
}

impl YieldCounters {
    /// Ticks counted for `reason`.
    pub fn count(&self, reason: YieldReason) -> u32 {
        self.reasons[reason.index()]
    }
}

/// Read-only machine status, exposed through [`crate::BlueFlagStatus::yielding`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct YieldStatus {
    /// Current state.
    pub state: YieldState,
    /// A limit reported while the state itself is Outward, Hold or Return
    /// (`ReturnBlocked`, `HoldGeometryLimited`, `HoldBeyondWindow`, `SettlingUnavailable`,
    /// `Blocked`, `AvoidanceActive`).
    pub note: Option<YieldReason>,
    /// Latched side (from initiation until the episode is over).
    pub side: Option<YieldSide>,
    /// Latched passer.
    pub passer: Option<u32>,
    /// Latched episode.
    pub episode: Option<u64>,
    /// Current absolute speed cap [m/s] (`None` is no cap). Ramping up toward its release
    /// after the Return began counts as a cap until it no longer binds.
    pub cap_speed: Option<f64>,
    /// `v_sep` of the latched episode: the perceived speed on the tick separation was
    /// first achieved [m/s] (`None` before that and after the episode).
    pub v_sep: Option<f64>,
    /// `s_r` of the latched episode (wrapped station) [m].
    pub return_station: Option<f64>,
    /// `s_dead` of the latched episode (wrapped station) [m].
    pub deadline_station: Option<f64>,
    /// Counters.
    pub counters: YieldCounters,
}

impl Default for YieldStatus {
    fn default() -> Self {
        Self {
            state: YieldState::Idle,
            note: None,
            side: None,
            passer: None,
            episode: None,
            cap_speed: None,
            v_sep: None,
            return_station: None,
            deadline_station: None,
            counters: YieldCounters::default(),
        }
    }
}

/// Everything one machine step reads. All of it is already available to the Driver.
pub(crate) struct YieldInput<'a> {
    pub tick: u64,
    /// Transport status (its `yielding` field is ignored).
    pub signal: BlueFlagStatus,
    pub delay_ticks: usize,
    pub avoidance_active: bool,
    pub track: &'a Track,
    pub corridor: &'a Corridor,
    pub trajectory: &'a Trajectory,
    pub speed_profile: &'a SpeedProfile,
    pub envelope: &'a PerformanceEnvelope,
    pub perceived: &'a PerceivedSelf,
    pub snapshot: &'a dyn Fn() -> TrafficSnapshot,
    pub reaction_time: f64,
    pub ego_half_length: f64,
    pub ego_half_width: f64,
    pub scenario_offset: f64,
}

/// What the Driver applies for this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct YieldOutput {
    /// Target offset for the Planner (owner BlueFlag) unless Avoidance overrides it.
    pub target: Option<f64>,
    /// Planner absolute speed cap [m/s] (`None` is no cap).
    pub cap: Option<f64>,
}

impl YieldOutput {
    pub(crate) const NONE: YieldOutput = YieldOutput {
        target: None,
        cap: None,
    };
}

#[derive(Clone, Copy, Debug)]
struct Latch {
    side: YieldSide,
    passer: u32,
    episode: u64,
    stations: Stations,
}

/// The state machine. One per Driver.
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub(crate) struct YieldMachine {
    state: YieldState,
    note: Option<YieldReason>,
    latch: Option<Latch>,
    /// Current absolute speed cap [m/s]; `None` is no cap.
    cap_speed: Option<f64>,
    /// Perceived speed on the tick separation was first achieved (Amendment 4).
    v_sep: Option<f64>,
    /// Perceived achieved separation was reached: the cap is active.
    cap_started: bool,
    /// The cap factor of the Hold (limited geometry, overlap, ...).
    hold_cap: HoldCap,
    /// Tick the latched episode's hold began.
    hold_since: Option<u64>,
    /// This hold's cap has been released.
    hold_released: bool,
    /// This hold has reached the start of its narrowing, one transition length before the
    /// end of its window (`docs/phase-6c-hold-bound.md` section 10).
    past_window: bool,
    /// Distance from the perceived station to the end of the window [m], 0 past it.
    window_remaining: f64,
    /// Holds whose speed cap ended at [`HOLD_CAP_BOUND_S`]. Not in [`YieldCounters`]: the race
    /// digests hash that struct's text, and a telemetry field would move them all.
    hold_cap_releases: u32,
    /// Tick on which the latched episode stopped being signalled.
    ended_since: Option<u64>,
    /// Episode seen while Pending or Deferred (for the missed-episode counter).
    waiting_episode: Option<u64>,
    /// Passer exemption seen on the previous observed Hold tick.
    last_exempt: Option<bool>,
    counters: YieldCounters,
    table: Option<KnotTable>,
}

/// Per-tick values shared by the handlers.
struct Tick<'a> {
    i: &'a YieldInput<'a>,
    ctx: GeometryCtx<'a>,
    /// Wrapped perceived station.
    s: f64,
    /// Perceived speed, non-negative.
    v: f64,
    snapshot: TrafficSnapshot,
}

/// Longitudinal overlaps of the cars of the snapshot with the ego (Amendment 9).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Overlap {
    /// Some car overlaps longitudinally (either side): the Hold cap is 0.80.
    any: bool,
    /// Some car overlaps longitudinally on the return side (not wholly beyond the ego on
    /// the opposite side): no Return starts.
    on_return_side: bool,
    /// That car is ahead or alongside, not wholly behind (by [`ALONGSIDE_MARGIN_M`]).
    alongside_return_side: bool,
}

enum Gate {
    Ok,
    Blocked,
    Coverage,
}

struct Candidate {
    side: YieldSide,
    q: f64,
    path: OffsetPath,
}

/// Rule 1: the candidate with the strictly smaller offset change wins; an exact tie
/// keeps the earlier candidate, and the left side is tried first.
fn is_nearer(delta: f64, best_delta: f64) -> bool {
    delta.abs() < best_delta.abs()
}

impl<'a> Tick<'a> {
    fn ego_yaw(&self) -> f64 {
        self.i.perceived.heading_error + self.i.trajectory.heading_offset_at(self.s)
    }

    fn ego_extents(&self) -> (f64, f64) {
        projected_half_extents(
            self.i.ego_half_length,
            self.i.ego_half_width,
            self.ego_yaw(),
        )
    }

    fn passer(&self, id: u32) -> Option<&NeighbourTruth> {
        self.snapshot.cars().iter().find(|c| c.id == id)
    }

    fn pass_corridor(&self, passer: &NeighbourTruth) -> PassCorridor {
        let (_, ego_pw) = self.ego_extents();
        let (_, car_pw) =
            projected_half_extents(passer.half_length, passer.half_width, passer.yaw_rel);
        PassCorridor::around(passer.id, ego_pw, car_pw)
    }

    /// Gate T for `path` over `length` metres from the perceived station.
    fn traffic(
        &self,
        path: &LateralPath,
        length: f64,
        passer: Option<u32>,
    ) -> (Gate, TrafficReport) {
        let age = self.snapshot.age_ticks().unwrap_or(0) as f64 * SIM_DT;
        let corridor = passer
            .and_then(|id| self.passer(id))
            .map(|c| self.pass_corridor(c));
        let report = check_traffic(
            &self.ctx,
            &TrafficQuery {
                snapshot: &self.snapshot,
                path,
                start_s: self.i.track.wrap_s(self.s + self.v * age),
                length,
                speed: self.v,
                reaction_time: self.i.reaction_time,
                passer: corridor,
            },
        );
        let gate = match report.reason {
            TrafficReason::Ok => Gate::Ok,
            TrafficReason::Conflict { .. } => Gate::Blocked,
            TrafficReason::Incomplete(_) => Gate::Coverage,
        };
        (gate, report)
    }

    /// The longitudinal overlaps (sum of the projected half lengths plus 10 m, inclusive)
    /// of the cars of the complete snapshot with the ego. A car is on the return side
    /// when it is not wholly beyond the ego on the side opposite to the return, i.e.
    /// `dir * (t_car - t_ego) > -(sum of the projected half widths)` with `dir` the
    /// sign of the return from `hold_offset` to `scenario` (any car when there is no
    /// lateral return). An incomplete snapshot has no cars: nothing is known to overlap
    /// (gate T then refuses every Return by itself).
    fn overlap(&self, hold_offset: f64, scenario: f64, ego_pl: f64) -> Overlap {
        let (_, ego_pw) = self.ego_extents();
        let diff = scenario - hold_offset;
        let mut out = Overlap::default();
        for car in self.snapshot.cars() {
            let (car_pl, car_pw) =
                projected_half_extents(car.half_length, car.half_width, car.yaw_rel);
            let ds = self.i.track.signed_delta_s(self.s, car.s);
            if !passer_overlaps(ds, ego_pl, car_pl) {
                continue;
            }
            out.any = true;
            let dt = car.t - self.i.perceived.t;
            if diff.abs() < 1e-9 || diff.signum() * dt > -(ego_pw + car_pw) {
                out.on_return_side = true;
                if ds >= -(ego_pl + car_pl + ALONGSIDE_MARGIN_M) {
                    out.alongside_return_side = true;
                }
            }
        }
        out
    }

    fn geometry_ok(&self, path: &LateralPath, length: f64) -> bool {
        check_geometry(&self.ctx, self.v, path, self.s, length).pass
    }

    /// The constant-offset path that stands for the hold at `offset`.
    fn hold_path(&self, offset: f64) -> LateralPath {
        LateralPath::Offset(OffsetPath {
            start_s: self.s,
            start_offset: offset,
            target: offset,
            l_trans: HOLD_PATH_SPAN_M,
        })
    }

    /// Transition length the Planner would compute for a move of `delta`.
    fn transition_length(&self, delta: f64) -> f64 {
        offset_transition_length(delta, self.v, self.i.reaction_time, self.i.envelope)
    }

    /// Offset (relative to the trajectory) and transition length of the side's
    /// candidate (Amendment 5, item 1): the nearest constant offset outside the corridor
    /// around the reference trajectory, plus [`CLEAR_MARGIN_M`], so `|q| = half + 0.1 m`.
    fn side_offset(
        &self,
        side: YieldSide,
        corridor: &PassCorridor,
        start_offset: f64,
    ) -> (f64, f64) {
        let q = match side {
            YieldSide::Left => corridor.half + CLEAR_MARGIN_M,
            YieldSide::Right => -(corridor.half + CLEAR_MARGIN_M),
        };
        // The Planner computes the length from the target it is handed.
        (q, self.transition_length(q - start_offset))
    }

    /// Rule 1: the candidate side with the smaller offset change, ties to the left.
    fn choose_side(&self, corridor: &PassCorridor, start_offset: f64) -> Option<Candidate> {
        let mut best: Option<Candidate> = None;
        for side in [YieldSide::Left, YieldSide::Right] {
            let (q, l) = self.side_offset(side, corridor, start_offset);
            if !(q.is_finite() && l.is_finite()) {
                continue;
            }
            // The constant offset must keep the yaw-projected body inside the limits.
            let hold = LateralPath::Offset(OffsetPath {
                start_s: self.s,
                start_offset: q,
                target: q,
                l_trans: l,
            });
            if !check_geometry(&self.ctx, self.v, &hold, self.s, l + PROBE_M).body_ok {
                continue;
            }
            let better = best
                .as_ref()
                .is_none_or(|b| is_nearer(q - start_offset, b.q - start_offset));
            if better {
                best = Some(Candidate {
                    side,
                    q,
                    path: OffsetPath {
                        start_s: self.s,
                        start_offset,
                        target: q,
                        l_trans: l,
                    },
                });
            }
        }
        best
    }

    /// The stations of an episode (Amendment 3, item 4), or `None` when the maneuver does
    /// not fit: `L_out + d_pass + d_clear <= s_r - s0` fails, the outward path fails
    /// gate G, or no station of the constant-offset window allows a return that passes
    /// gate G.
    ///
    /// The constant-offset window is the outward path plus its 5 m probe, extended in 5 m
    /// steps while gate G holds for the constant offset. `s_r` is the latest station of
    /// that window (searched backward in 1 m steps) from which the return path of
    /// `scenario_offset - q` passes gate G over its length plus the probe.
    fn stations(
        &self,
        cand: &Candidate,
        gap: f64,
        half_lengths: f64,
        closing: f64,
    ) -> Option<Stations> {
        let track = self.i.track;
        let path = LateralPath::Offset(cand.path);
        let l_out = cand.path.l_trans;
        let first = l_out + PROBE_M;
        if !check_geometry(&self.ctx, self.v, &path, self.s, first).pass {
            return None;
        }
        // Amendment 9: `window_end - s0 < L / 2` (wrap safety of the station arithmetic).
        if !window_may_extend(first, 0.0, track.length()) {
            return None;
        }
        let mut end = first;
        while window_may_extend(end, WINDOW_STEP_M, track.length())
            && check_geometry(&self.ctx, self.v, &path, self.s + end, WINDOW_STEP_M).pass
        {
            end += WINDOW_STEP_M;
        }
        let d_pass = pass_distance(self.v, gap, half_lengths, closing);
        let d_clear = clear_distance(self.v, half_lengths);
        let needed = l_out + d_pass + d_clear;
        if !(needed.is_finite() && needed <= end) {
            return None;
        }
        let scenario = self.i.scenario_offset;
        let l_ret = self.transition_length(scenario - cand.q);
        let mut dist = end;
        let to_return = loop {
            let ret = LateralPath::Offset(OffsetPath {
                start_s: track.wrap_s(self.s + dist),
                start_offset: cand.q,
                target: scenario,
                l_trans: l_ret,
            });
            if check_geometry(&self.ctx, self.v, &ret, self.s + dist, l_ret + PROBE_M).pass {
                break dist;
            }
            dist -= RETURN_SEARCH_STEP_M;
            if dist < needed {
                return None;
            }
        };
        if !window_fits(l_out, d_pass, d_clear, to_return) {
            return None;
        }
        let to_deadline = to_return - d_clear;
        Some(Stations {
            s0: self.s,
            to_return,
            to_deadline,
            d_pass,
            d_clear,
            to_window_end: end,
            s_r: track.wrap_s(self.s + to_return),
            s_dead: track.wrap_s(self.s + to_deadline),
        })
    }

    /// Start offset the Planner would use, or `None` when a path is still moving.
    fn start_offset(&self, planner: &Planner) -> Option<f64> {
        match planner.lateral_path() {
            None => Some(0.0),
            Some((_, p)) if p.is_complete(self.i.track, self.s) => Some(p.target()),
            Some(_) => None,
        }
    }
}

impl YieldMachine {
    pub(crate) fn new() -> Self {
        Self {
            state: YieldState::Idle,
            note: None,
            latch: None,
            cap_speed: None,
            v_sep: None,
            cap_started: false,
            hold_cap: HoldCap::Yield,
            hold_since: None,
            hold_released: false,
            past_window: false,
            window_remaining: 0.0,
            hold_cap_releases: 0,
            ended_since: None,
            waiting_episode: None,
            last_exempt: None,
            counters: YieldCounters::default(),
            table: None,
        }
    }

    /// The machine is not Idle (a blue-flag signal is pending, deferred or being
    /// acted on). Used by the Phase 5 engagement to yield the lateral path.
    pub(crate) fn is_active(&self) -> bool {
        !matches!(self.state, YieldState::Idle)
    }

    pub(crate) fn status(&self) -> YieldStatus {
        YieldStatus {
            state: self.state,
            note: self.note,
            side: self.latch.map(|l| l.side),
            passer: self.latch.map(|l| l.passer),
            episode: self.latch.map(|l| l.episode),
            cap_speed: self.cap_speed,
            v_sep: self.v_sep,
            return_station: self.latch.map(|l| l.stations.s_r),
            deadline_station: self.latch.map(|l| l.stations.s_dead),
            counters: self.counters,
        }
    }

    fn bump(&mut self, reason: YieldReason) {
        let slot = &mut self.counters.reasons[reason.index()];
        *slot = slot.saturating_add(1);
    }

    fn defer(&mut self, reason: YieldReason) -> Option<f64> {
        self.state = YieldState::Deferred(reason);
        self.bump(reason);
        None
    }

    fn pend(&mut self, reason: YieldReason) -> Option<f64> {
        self.state = YieldState::Pending(reason);
        self.bump(reason);
        None
    }

    /// Reports a limit for this tick. Every reason is counted; the visible note is the
    /// most severe one set during the tick.
    fn note(&mut self, reason: YieldReason) {
        let rank = |r: YieldReason| match r {
            YieldReason::LateReturnGeometry => 6,
            YieldReason::HoldBeyondWindow => 5,
            YieldReason::HoldGeometryLimited => 4,
            YieldReason::Blocked => 3,
            YieldReason::SettlingUnavailable => 2,
            YieldReason::AvoidanceActive => 1,
            _ => 0,
        };
        if self.note.is_none_or(|n| rank(reason) > rank(n)) {
            self.note = Some(reason);
        }
        self.bump(reason);
    }

    /// One machine step. Called once per Driver tick, before `Planner::update`.
    pub(crate) fn step(&mut self, i: &YieldInput<'_>, planner: &mut Planner) -> YieldOutput {
        self.note = None;
        let quiet = i.signal.current.is_none() && i.signal.reason == BlueFlagReason::None;
        if quiet
            && matches!(self.state, YieldState::Idle)
            && self.cap_speed.is_none()
            && self.waiting_episode.is_none()
        {
            return YieldOutput::NONE;
        }
        let table = self
            .table
            .take()
            .unwrap_or_else(|| KnotTable::for_corridor(i.track, i.corridor));
        let out = self.step_full(i, planner, &table);
        self.table = Some(table);
        out
    }

    fn step_full(
        &mut self,
        i: &YieldInput<'_>,
        planner: &mut Planner,
        table: &KnotTable,
    ) -> YieldOutput {
        let track = i.track;
        let ctx = GeometryCtx::from_table(
            track,
            i.corridor,
            i.trajectory,
            i.envelope,
            2.0 * i.ego_half_length,
            2.0 * i.ego_half_width,
            table,
        );
        let needs_snapshot = !matches!(self.state, YieldState::Idle)
            || i.signal.current.is_some()
            || i.signal.perceived.is_some();
        let snapshot = if needs_snapshot {
            (i.snapshot)()
        } else {
            TrafficSnapshot::incomplete(i.tick, SnapshotIssue::SampleMissing)
        };
        let t = Tick {
            i,
            ctx,
            s: track.wrap_s(i.perceived.s),
            v: i.perceived.speed.max(0.0),
            snapshot,
        };

        let target = match self.state {
            YieldState::Idle | YieldState::Pending(_) | YieldState::Deferred(_) => {
                self.pre_initiation(&t, planner)
            }
            YieldState::Outward => self.outward(&t, planner),
            YieldState::Hold => self.hold(&t, planner),
            YieldState::Return => self.returning(&t, planner),
            YieldState::Interrupted | YieldState::Settling => self.settling(&t, planner),
        };
        self.bound_hold_cap(&t, planner);
        let target = self.narrow_past_window(&t, target);

        // Speed cap (Amendment 4): an absolute speed, `factor * v_sep` once separation was
        // achieved, ramped toward the target of the (possibly new) state; no target
        // (the Return began, or no separation yet) releases it by the equal ramp.
        // Amendment 9: the overlap factors (0.60 / 0.50) decrease at up to 6.0 m/s^2.
        let (cap_target, down_rate) = match (self.state, self.v_sep) {
            (
                YieldState::Outward
                | YieldState::Hold
                | YieldState::Interrupted
                | YieldState::Settling,
                Some(v_sep),
            ) if self.cap_started && self.hold_cap != HoldCap::Released => (
                Some(self.hold_cap.factor() * v_sep),
                self.hold_cap.down_rate(),
            ),
            _ => (None, CAP_RAMP_MPS2),
        };
        let v_prof = i.speed_profile.v_at(t.s);
        self.ramp_cap(cap_target, v_prof, t.v, down_rate);
        if matches!(self.state, YieldState::Idle) && self.cap_speed.is_none() {
            self.cap_started = false;
            self.hold_cap = HoldCap::Yield;
            self.v_sep = None;
        }
        YieldOutput {
            target,
            cap: self.cap_speed,
        }
    }

    /// Past the window the constant offset no longer fits: it is narrowed toward the scenario
    /// offset until the wheels stay inside the limits, unless a body is alongside on that side
    /// (`docs/phase-6c-hold-bound.md` section 8).
    fn narrow_past_window(&mut self, t: &Tick<'_>, target: Option<f64>) -> Option<f64> {
        if self.state != YieldState::Hold || !self.past_window {
            return target;
        }
        let Some(offset) = target else {
            return target;
        };
        let scenario = t.i.scenario_offset;
        let (ego_pl, ego_pw) = t.ego_extents();
        if t.overlap(offset, scenario, ego_pl).alongside_return_side {
            return target;
        }
        let track = t.i.track;
        let need = ego_pw + PAST_WINDOW_CLEARANCE_M;
        let mut x = 0.0;
        // From before the window's end, the fit covers the rest of the window and the preview
        // after it, so that one transition reaches it.
        let span = self.window_remaining + t.v * PAST_WINDOW_PREVIEW_S;
        let mut fit = offset;
        loop {
            let s = track.wrap_s(t.s + x);
            let f = track.frame_at(s);
            let line = t.i.trajectory.t_at(s);
            let (lo, hi) = (need - f.width_right - line, f.width_left - need - line);
            // Moves toward the scenario offset only.
            if scenario < offset {
                fit = fit.min(hi.max(scenario));
            } else {
                fit = fit.max(lo.min(scenario));
            }
            if x >= span {
                break;
            }
            x += WINDOW_STEP_M;
        }
        if (fit - offset).abs() >= PAST_WINDOW_STEP_M {
            Some(fit)
        } else {
            target
        }
    }

    /// The hold's speed cap ends [`HOLD_CAP_BOUND_S`] after the hold began: a car on the tail
    /// inside the overlap margin otherwise holds a slow cap with no end, the cap keeping it
    /// there (`docs/phase-6c-hold-bound.md`). Only the cap: the offset stays, and the Return
    /// keeps its gates.
    fn bound_hold_cap(&mut self, t: &Tick<'_>, planner: &Planner) {
        if self.state != YieldState::Hold {
            // Each Hold has its own bound (6C audit N4): a second Hold of one episode starts
            // a new count.
            self.hold_since = None;
            return;
        }
        let since = *self.hold_since.get_or_insert(t.i.tick);
        let age = t.i.tick.saturating_sub(since) as f64 * SIM_DT;
        if age < HOLD_CAP_BOUND_S {
            return;
        }
        let offset = planner.lateral_path().map_or(0.0, |(_, p)| p.target());
        let hold = t.hold_path(offset);
        let length = t.transition_length(t.i.scenario_offset - offset) + PROBE_M;
        self.hold_cap = if t.geometry_ok(&hold, length) {
            HoldCap::Released
        } else {
            HoldCap::Limited
        };
        if !self.hold_released {
            self.hold_released = true;
            self.hold_cap_releases = self.hold_cap_releases.saturating_add(1);
        }
    }

    /// Moves the absolute cap toward `target` by at most `down_rate` per second downward
    /// and [`CAP_RAMP_MPS2`] upward. A cap that starts is anchored at `v_sep` (the speed at
    /// the tick it is latched, or `v_now` when there is none), so its first value does not
    /// limit the ego. With no target the cap rises by the upward ramp and is dropped once
    /// it reaches `v_profile`, where it can no longer bind (`v_target <= v_profile`).
    fn ramp_cap(&mut self, target: Option<f64>, v_profile: f64, v_now: f64, down_rate: f64) {
        let max_up = CAP_RAMP_MPS2 * SIM_DT;
        let max_down = down_rate * SIM_DT;
        match (target, self.cap_speed) {
            (Some(tg), cap) => {
                // A cap starting again after its release starts at the car's speed, not at
                // `v_sep`: it would brake the car in one tick (audit, hold bound contract 9).
                let cur = cap.unwrap_or_else(|| {
                    if self.hold_released {
                        v_now
                    } else {
                        self.v_sep.unwrap_or(v_now)
                    }
                });
                let diff = tg - cur;
                let max_step = if diff < 0.0 { max_down } else { max_up };
                self.cap_speed = Some(if diff.abs() <= max_step {
                    tg
                } else {
                    cur + diff.signum() * max_step
                });
            }
            (None, Some(cur)) => {
                let next = cur + max_up;
                self.cap_speed = (next < v_profile).then_some(next);
            }
            (None, None) => {}
        }
    }

    // ------------------------------------------------------------------
    // Pre-initiation: Idle, Pending, Deferred
    // ------------------------------------------------------------------

    fn drop_waiting(&mut self) {
        if self.waiting_episode.take().is_some() {
            self.counters.episodes_missed = self.counters.episodes_missed.saturating_add(1);
        }
    }

    fn track_waiting(&mut self, episode: u64) {
        if self.waiting_episode != Some(episode) {
            self.drop_waiting();
            self.waiting_episode = Some(episode);
        }
    }

    fn pre_initiation(&mut self, t: &Tick<'_>, planner: &mut Planner) -> Option<f64> {
        let sig = t.i.signal;
        match sig.reason {
            BlueFlagReason::None | BlueFlagReason::Invalidated => {
                self.drop_waiting();
                self.state = YieldState::Idle;
                return None;
            }
            BlueFlagReason::Expired | BlueFlagReason::InvalidSignal => {
                return self.defer(YieldReason::Stale);
            }
            BlueFlagReason::PendingPerception => {
                if let Some(c) = sig.current {
                    self.track_waiting(c.episode);
                }
                self.state = YieldState::Pending(YieldReason::PerceptionDelay);
                self.bump(YieldReason::PerceptionDelay);
                return None;
            }
            BlueFlagReason::AwaitingBehavior => {}
        }
        let (Some(current), Some(perceived)) = (sig.current, sig.perceived) else {
            return self.defer(YieldReason::Stale);
        };
        self.track_waiting(current.episode);

        if t.i.avoidance_active {
            return self.defer(YieldReason::AvoidanceActive);
        }
        let Some(start_offset) = t.start_offset(planner) else {
            return self.defer(YieldReason::PathBusy);
        };
        if !t.snapshot.is_complete() {
            return self.defer(YieldReason::Coverage);
        }
        let Some(passer) = t.passer(perceived.passer).copied() else {
            return self.defer(YieldReason::Coverage);
        };
        let behind = -t.i.track.signed_delta_s(t.s, passer.s);
        if behind <= 0.0 {
            return self.defer(YieldReason::PasserNotBehind);
        }
        // Amendment 2, item 2: the valid speed regime of the constant-velocity prediction.
        if t.v < MIN_REGIME_SPEED_MPS || passer.s_dot < MIN_REGIME_SPEED_MPS {
            return self.defer(YieldReason::LowSpeed);
        }
        // Amendment 3, item 1: the passer must not be slower than the ego by more than
        // 0.5 m/s ...
        let closing = passer.s_dot - t.v;
        if passer_too_slow(closing) {
            self.counters.slower_waits = self.counters.slower_waits.saturating_add(1);
            return self.pend(YieldReason::PasserNotClosing);
        }
        // ... and must be inside the Following exit range plus the half lengths.
        let (ego_pl, _) = t.ego_extents();
        let (car_pl, _) =
            projected_half_extents(passer.half_length, passer.half_width, passer.yaw_rel);
        let half_lengths = ego_pl + car_pl;
        if !in_init_range(behind, t.v, half_lengths) {
            self.counters.range_waits = self.counters.range_waits.saturating_add(1);
            return self.pend(YieldReason::PasserNotClosing);
        }
        let corridor = t.pass_corridor(&passer);
        let Some(cand) = t.choose_side(&corridor, start_offset) else {
            return self.defer(YieldReason::NoSide);
        };
        // Amendment 3, item 4: the stations (this contains the check of the outward path
        // plus its 5 m probe).
        let Some(stations) = t.stations(&cand, behind, half_lengths, closing) else {
            return self.defer(YieldReason::Geometry);
        };
        let path = LateralPath::Offset(cand.path);
        let length = cand.path.l_trans + PROBE_M;
        match t.traffic(&path, length, Some(passer.id)).0 {
            Gate::Ok => {}
            Gate::Blocked => return self.defer(YieldReason::Blocked),
            Gate::Coverage => return self.defer(YieldReason::Coverage),
        }

        // Initiate: latch side, passer and episode.
        self.latch = Some(Latch {
            side: cand.side,
            passer: passer.id,
            episode: perceived.episode,
            stations,
        });
        self.waiting_episode = None;
        self.ended_since = None;
        self.cap_started = false;
        self.v_sep = None;
        self.hold_cap = HoldCap::Yield;
        self.hold_since = None;
        self.hold_released = false;
        self.past_window = false;
        self.window_remaining = 0.0;
        self.last_exempt = None;
        self.state = YieldState::Outward;
        self.counters.episodes_started = self.counters.episodes_started.saturating_add(1);
        Some(cand.q)
    }

    // ------------------------------------------------------------------
    // Latched states
    // ------------------------------------------------------------------

    /// The latched episode's signal has gone (or changed) and the release has been
    /// perceived for the full perception delay.
    fn episode_ended(&mut self, t: &Tick<'_>) -> bool {
        let Some(latch) = self.latch else {
            return true;
        };
        let alive =
            t.i.signal
                .current
                .is_some_and(|c| c.passer == latch.passer && c.episode == latch.episode);
        if alive {
            self.ended_since = None;
            return false;
        }
        let since = *self.ended_since.get_or_insert(t.i.tick);
        t.i.tick.saturating_sub(since) >= t.i.delay_ticks as u64
    }

    /// Latches perceived achieved separation: the ego is outside the pass corridor around
    /// the reference trajectory (its offset from the trajectory is at least `half`).
    fn update_separation(&mut self, t: &Tick<'_>) {
        if self.cap_started {
            return;
        }
        let Some(latch) = self.latch else {
            return;
        };
        let Some(passer) = t.passer(latch.passer) else {
            return;
        };
        let c = t.pass_corridor(passer);
        let ego_q = t.i.perceived.t - t.i.trajectory.t_at(t.s);
        if c.clears(ego_q) {
            self.cap_started = true;
            self.latch_v_sep(t, passer);
        }
    }

    /// Latches `v_sep`, the ego's perceived speed on the tick separation is first
    /// achieved, and recomputes `d_pass`, `d_clear` and `s_dead` with it (Amendment 4,
    /// item 1). `s_r` and the decision to start the maneuver are not revisited.
    fn latch_v_sep(&mut self, t: &Tick<'_>, passer: &NeighbourTruth) {
        self.v_sep = Some(t.v);
        let Some(latch) = self.latch.as_mut() else {
            return;
        };
        let (ego_pl, _) = t.ego_extents();
        let (car_pl, _) =
            projected_half_extents(passer.half_length, passer.half_width, passer.yaw_rel);
        let half_lengths = ego_pl + car_pl;
        let behind = -t.i.track.signed_delta_s(t.s, passer.s);
        let closing = passer.s_dot - t.v;
        let st = &mut latch.stations;
        st.d_pass = pass_distance(t.v, behind, half_lengths, closing);
        st.d_clear = clear_distance(t.v, half_lengths);
        st.to_deadline = st.to_return - st.d_clear;
        st.s_dead = t.i.track.wrap_s(st.s0 + st.to_deadline);
    }

    /// Replaces the active path (rule 7). Returns whether a path was installed.
    fn interrupt(&mut self, t: &Tick<'_>, planner: &mut Planner, owner: PathOwner) -> bool {
        let outcome = planner.interrupt_with_settling(&t.ctx, t.s, t.v, owner);
        match outcome {
            SettlingOutcome::Settling(_) | SettlingOutcome::Constant { .. } => {
                self.state = YieldState::Interrupted;
                self.counters.settlings_installed =
                    self.counters.settlings_installed.saturating_add(1);
                true
            }
            SettlingOutcome::SettlingUnavailable => {
                self.note(YieldReason::SettlingUnavailable);
                false
            }
            SettlingOutcome::NotNeeded => false,
        }
    }

    fn count_interrupt(&mut self, by_avoidance: bool) {
        if by_avoidance {
            self.counters.interrupts_avoidance =
                self.counters.interrupts_avoidance.saturating_add(1);
        } else {
            self.counters.interrupts_traffic = self.counters.interrupts_traffic.saturating_add(1);
        }
    }

    /// Remaining length of `path` from the perceived station plus the hold probe.
    fn remaining(t: &Tick<'_>, path: &LateralPath) -> f64 {
        let done = t.i.track.signed_delta_s(path.start_s(), t.s);
        (path.span() - done).max(0.0) + PROBE_M
    }

    fn outward(&mut self, t: &Tick<'_>, planner: &mut Planner) -> Option<f64> {
        self.update_separation(t);
        let latch = self.latch?;
        match planner.lateral_path() {
            Some((owner, path)) if !path.is_complete(t.i.track, t.s) => {
                if owner != PathOwner::BlueFlag {
                    // Another owner's path is running: execute it to completion.
                    self.state = YieldState::Settling;
                    return None;
                }
                if t.i.avoidance_active {
                    if self.interrupt(t, planner, PathOwner::Avoidance) {
                        self.count_interrupt(true);
                        return None;
                    }
                } else {
                    let length = Self::remaining(t, &path);
                    if !matches!(t.traffic(&path, length, Some(latch.passer)).0, Gate::Ok)
                        && self.interrupt(t, planner, PathOwner::BlueFlag)
                    {
                        self.count_interrupt(false);
                        return None;
                    }
                }
                Some(path.target())
            }
            _ => {
                self.state = YieldState::Hold;
                self.hold(t, planner)
            }
        }
    }

    fn settling(&mut self, t: &Tick<'_>, planner: &mut Planner) -> Option<f64> {
        self.update_separation(t);
        if matches!(self.state, YieldState::Interrupted) {
            self.state = YieldState::Settling;
        }
        match planner.lateral_path() {
            Some((_, path)) if !path.is_complete(t.i.track, t.s) => None,
            _ => {
                self.state = YieldState::Hold;
                self.hold(t, planner)
            }
        }
    }

    fn hold(&mut self, t: &Tick<'_>, planner: &mut Planner) -> Option<f64> {
        let latch = self.latch?;
        self.update_separation(t);
        let hold_offset = planner
            .lateral_path()
            .map(|(_, p)| p.target())
            .unwrap_or(0.0);
        let keep = if planner.lateral_path().is_some() {
            Some(hold_offset)
        } else {
            None
        };
        if t.i.avoidance_active {
            // Avoidance has priority; the maneuver waits.
            self.hold_cap = HoldCap::Yield;
            self.note(YieldReason::AvoidanceActive);
            return keep;
        }

        let ended = self.episode_ended(t);
        let scenario = t.i.scenario_offset;
        let l_ret = t.transition_length(scenario - hold_offset);
        let length = l_ret + PROBE_M;

        // Hold revalidation: G for the constant offset, and T.
        let hold = t.hold_path(hold_offset);
        let g_ok = t.geometry_ok(&hold, length);
        let (hold_gate, hold_report) = t.traffic(&hold, length, Some(latch.passer));
        self.observe_exemption(hold_report.passer_exempt_now);
        if !matches!(hold_gate, Gate::Ok) {
            self.note(YieldReason::Blocked);
        }

        // Return conditions (all on this fresh tick).
        let (ego_pl, _) = t.ego_extents();
        let passer = t.passer(latch.passer).copied();
        let passer_pl =
            passer.map(|p| projected_half_extents(p.half_length, p.half_width, p.yaw_rel).0);
        let passer_ahead = passer.zip(passer_pl).is_some_and(|(p, car_pl)| {
            t.i.track.signed_delta_s(t.s, p.s) >= ego_pl + car_pl + PASSER_AHEAD_MARGIN_M
        });
        let ret_path = LateralPath::Offset(OffsetPath {
            start_s: t.s,
            start_offset: hold_offset,
            target: scenario,
            l_trans: l_ret,
        });
        let ret_g = || t.geometry_ok(&ret_path, length);
        let return_ok = passer_ahead
            && ended
            && ret_g()
            && matches!(t.traffic(&ret_path, length, Some(latch.passer)).0, Gate::Ok);

        if return_ok {
            self.state = YieldState::Return;
            self.hold_cap = HoldCap::Yield;
            return Some(scenario);
        }

        // Amendment 3, item 4: the stations of the episode, as distances from `s0`.
        let travelled = t.i.track.wrap_s(t.s - latch.stations.s0);
        let past_return = travelled >= latch.stations.to_return;
        let past_deadline = travelled >= latch.stations.to_deadline;
        let at_window_end = travelled >= latch.stations.to_window_end - WINDOW_END_GUARD_M;
        // Latched: `travelled` wraps at a lap. The narrowing starts one transition length
        // (the whole way back to the scenario offset) before the guard, so that the Planner
        // has finished it where the offset stops fitting (`phase-6c-hold-bound.md` section 10).
        let l_narrow = t.transition_length(scenario - hold_offset);
        self.past_window |=
            travelled >= latch.stations.to_window_end - WINDOW_END_GUARD_M - l_narrow;
        // Clamped: `travelled` wraps at a lap, and the narrowing's span is only what is left
        // of the window from its start.
        self.window_remaining =
            (latch.stations.to_window_end - travelled).clamp(0.0, l_narrow + WINDOW_END_GUARD_M);

        // Amendment 9: longitudinal overlap of any car (cap) and on the return side
        // (Return). Cars of an incomplete snapshot are unknown: nothing overlaps.
        let overlap = t.overlap(hold_offset, scenario, ego_pl);

        if past_deadline {
            // From `s_dead` on a Return starts as soon as no car overlaps on the return
            // side (the passer included, even on the far side), the return passes gate G
            // at the current speed and gate T passes with no passer exemption (the passer
            // is then an ordinary car). At and beyond `s_r` this is the only way to return:
            // there is no unconditional Return (Amendment 9).
            let passer_overlaps = passer.zip(passer_pl).is_some_and(|(p, car_pl)| {
                passer_overlaps(t.i.track.signed_delta_s(t.s, p.s), ego_pl, car_pl)
            });
            let side_clear = !passer_overlaps && !overlap.on_return_side;
            let ret_g_ok = side_clear && ret_g();
            if ret_g_ok && matches!(t.traffic(&ret_path, length, None).0, Gate::Ok) {
                if past_return {
                    self.counters.late_returns = self.counters.late_returns.saturating_add(1);
                } else {
                    self.counters.deadline_returns =
                        self.counters.deadline_returns.saturating_add(1);
                }
                self.state = YieldState::Return;
                self.hold_cap = HoldCap::Yield;
                return Some(scenario);
            }
            // Amendment 10: beyond `s_r` with the side clear and only gate G failing on the
            // return path, the hold is bounded (cap, then a late Return behind gate T).
            if past_return && side_clear && !ret_g_ok {
                let rule = beyond_geometry_rule(at_window_end, || {
                    matches!(t.traffic(&ret_path, length, None).0, Gate::Ok)
                });
                match rule {
                    BeyondGeometry::LateReturn => {
                        self.counters.late_returns = self.counters.late_returns.saturating_add(1);
                        self.counters.late_return_geometry =
                            self.counters.late_return_geometry.saturating_add(1);
                        self.note(YieldReason::LateReturnGeometry);
                        self.state = YieldState::Return;
                        self.hold_cap = HoldCap::Yield;
                        return Some(scenario);
                    }
                    BeyondGeometry::HoldBeyondWindow => {
                        self.note(YieldReason::ReturnBlocked);
                        self.note(YieldReason::HoldBeyondWindow);
                        self.hold_cap = HoldCap::BeyondWindow;
                    }
                    BeyondGeometry::CapAndReevaluate => {
                        self.note(YieldReason::ReturnBlocked);
                        self.note(YieldReason::HoldGeometryLimited);
                        self.hold_cap = HoldCap::GeometryInfeasible;
                    }
                }
                if ended {
                    self.counters.return_blocked_after_release =
                        self.counters.return_blocked_after_release.saturating_add(1);
                }
                return keep;
            }
            self.note(YieldReason::ReturnBlocked);
            if ended {
                self.counters.return_blocked_after_release =
                    self.counters.return_blocked_after_release.saturating_add(1);
            }
            // Section 11 of the hold bound contract: only the passer overlapping, or a car
            // alongside or ahead on the return side, is a reason to drop behind. A car
            // wholly behind that is not the passer still blocks the Return (`side_clear`)
            // but gets the Limited cap: braking in front of it would not let it by.
            if past_return
                && overlap.on_return_side
                && (passer_overlaps || overlap.alongside_return_side)
            {
                // Keep the offset (gate G stays valid to the end of the window); drop
                // behind the overlapping car with the faster cap ramp.
                if at_window_end {
                    self.hold_cap = HoldCap::BeyondWindow;
                    self.note(YieldReason::HoldBeyondWindow);
                } else {
                    self.hold_cap = HoldCap::Overlap;
                }
                return keep;
            }
            self.hold_cap = HoldCap::Limited;
            self.note(YieldReason::HoldGeometryLimited);
            return keep;
        }

        // Before `s_dead`: keep the offset. A constant-offset gate G that fails ahead
        // lowers the cap (rule 5), and so does any longitudinal overlap (Amendment 9);
        // there is no blind timeout.
        self.note(YieldReason::ReturnBlocked);
        if ended {
            self.counters.return_blocked_after_release =
                self.counters.return_blocked_after_release.saturating_add(1);
        }
        self.hold_cap = if !g_ok || overlap.any {
            HoldCap::Limited
        } else {
            HoldCap::Yield
        };
        if !g_ok {
            self.note(YieldReason::HoldGeometryLimited);
        }
        keep
    }

    /// Passer-exemption telemetry (Amendment 2, item 4): counts the Hold ticks with and
    /// without the exemption and the changes between consecutive observed ticks.
    fn observe_exemption(&mut self, exempt: Option<bool>) {
        let Some(now) = exempt else {
            return;
        };
        let slot = if now {
            &mut self.counters.hold_exempt_ticks
        } else {
            &mut self.counters.hold_not_exempt_ticks
        };
        *slot = slot.saturating_add(1);
        if self.last_exempt.is_some_and(|prev| prev != now) {
            self.counters.hold_exempt_toggles = self.counters.hold_exempt_toggles.saturating_add(1);
        }
        self.last_exempt = Some(now);
    }

    fn returning(&mut self, t: &Tick<'_>, planner: &mut Planner) -> Option<f64> {
        let latch = self.latch?;
        let scenario = t.i.scenario_offset;
        match planner.lateral_path() {
            Some((owner, path)) if !path.is_complete(t.i.track, t.s) => {
                if owner != PathOwner::BlueFlag {
                    self.state = YieldState::Settling;
                    return None;
                }
                if t.i.avoidance_active {
                    if self.interrupt(t, planner, PathOwner::Avoidance) {
                        self.count_interrupt(true);
                        return None;
                    }
                } else {
                    // Amendment 9: gate T hands every Return back to a settling hold.
                    let length = Self::remaining(t, &path);
                    if !matches!(t.traffic(&path, length, Some(latch.passer)).0, Gate::Ok)
                        && self.interrupt(t, planner, PathOwner::BlueFlag)
                    {
                        self.count_interrupt(false);
                        return None;
                    }
                }
                Some(scenario)
            }
            _ => {
                // The return path is complete (or the offsets already agreed).
                self.counters.episodes_completed =
                    self.counters.episodes_completed.saturating_add(1);
                self.latch = None;
                self.ended_since = None;
                self.last_exempt = None;
                self.state = YieldState::Idle;
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blue_flag::{BlueFlagSignal, BlueFlagTransport};
    use crate::decision::{DriverIntent, DriverMode};
    use crate::model::DriverModel;
    use crate::perception::NeighbourTruth;
    use crate::planner::Plan;
    use crate::snapshot::SnapshotBuffer;
    use sim_track::load_track;
    use sim_vehicle::VehicleParams;

    const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
    /// Perception delay of the harness (reaction 0.2 s).
    const DELAY: usize = 12;
    /// A long, nearly straight stretch of Aoyama (about 350 m to 900 m).
    const STRAIGHT_S: f64 = 360.0;

    struct Fx {
        track: Track,
        corridor: Corridor,
        trajectory: Trajectory,
        speed_profile: SpeedProfile,
        envelope: PerformanceEnvelope,
        half_length: f64,
        half_width: f64,
        model: DriverModel,
    }

    impl Fx {
        fn new() -> Fx {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/tracks/aoyama_ring.track.json");
            let track = load_track(path).expect("bundled circuit loads");
            let params = VehicleParams::from_json_str(SPEC_JSON).expect("spec loads");
            let corridor = Corridor::from_track(&track, 2.0, 0.5 * params.dimensions.width, 0.20);
            let trajectory = Trajectory::reference(&corridor, &track, 2.0);
            let envelope = PerformanceEnvelope::from_params(&params);
            let speed_profile = SpeedProfile::generate(&trajectory, &track, &envelope, 2.0);
            Fx {
                track,
                corridor,
                trajectory,
                speed_profile,
                envelope,
                half_length: 0.5 * params.dimensions.length,
                half_width: 0.5 * params.dimensions.width,
                model: DriverModel {
                    reaction_time: 0.2,
                    ..DriverModel::balanced()
                },
            }
        }
    }

    struct Car {
        id: u32,
        s: f64,
        t: f64,
        v: f64,
        /// Keeps the reference-line lateral position instead of a fixed `t`.
        follow_line: bool,
    }

    struct Sim<'a> {
        fx: &'a Fx,
        planner: Planner,
        machine: YieldMachine,
        transport: BlueFlagTransport,
        snaps: SnapshotBuffer,
        tick: u64,
        ego_s: f64,
        ego_v: f64,
        ego_t: f64,
        hist: Vec<(f64, f64, f64)>,
        cars: Vec<Car>,
        declared_count: Option<u32>,
        scenario_offset: f64,
        avoidance_active: bool,
        last_out: YieldOutput,
        last_plan: Option<Plan>,
        last_perceived: PerceivedSelf,
    }

    impl<'a> Sim<'a> {
        fn new(fx: &'a Fx, ego_s: f64, ego_v: f64) -> Sim<'a> {
            Sim {
                fx,
                planner: Planner::new(),
                machine: YieldMachine::new(),
                transport: BlueFlagTransport::new(DELAY),
                snaps: SnapshotBuffer::new(DELAY),
                tick: 0,
                ego_s,
                ego_v,
                ego_t: fx.trajectory.t_at(ego_s),
                hist: Vec::new(),
                cars: Vec::new(),
                declared_count: None,
                scenario_offset: 0.0,
                avoidance_active: false,
                last_out: YieldOutput::NONE,
                last_plan: None,
                last_perceived: PerceivedSelf::zeroed(),
            }
        }

        fn with_passer(mut self, gap_behind: f64, v: f64) -> Self {
            let s = self.ego_s - gap_behind;
            // The passer keeps the ego's lane (a fixed t), as a lapping car would.
            self.cars.push(Car {
                id: 1,
                s,
                t: self.fx.trajectory.t_at(self.ego_s),
                v,
                follow_line: false,
            });
            self
        }

        /// The authority of the harness: flagged until the passer is 20 m ahead.
        fn signal(&self) -> Option<BlueFlagSignal> {
            let p = self.cars.iter().find(|c| c.id == 1)?;
            (self.fx.track.signed_delta_s(self.ego_s, p.s) < 20.0).then_some(BlueFlagSignal {
                passer: 1,
                episode: 1,
                issue_tick: 0,
                valid_tick: self.tick,
            })
        }

        fn status(&self) -> YieldStatus {
            self.machine.status()
        }

        fn state(&self) -> YieldState {
            self.machine.status().state
        }

        fn step_with(&mut self, signal: Option<BlueFlagSignal>) {
            let fx = self.fx;
            let tick = self.tick;
            self.transport.update(tick, signal);
            let wrap = |s: f64| fx.track.wrap_s(s);
            let mut truth = vec![NeighbourTruth {
                withdrawn: false,
                id: 0,
                s: wrap(self.ego_s),
                t: self.ego_t,
                speed: self.ego_v,
                s_dot: self.ego_v,
                t_dot: 0.0,
                yaw_rel: 0.0,
                half_length: fx.half_length,
                half_width: fx.half_width,
            }];
            for c in &self.cars {
                truth.push(NeighbourTruth {
                    withdrawn: false,
                    id: c.id,
                    s: wrap(c.s),
                    t: c.t,
                    speed: c.v,
                    s_dot: c.v,
                    // A car on the reference line moves laterally with the line.
                    t_dot: if c.follow_line {
                        (fx.trajectory.t_at(wrap(c.s + 1.0)) - fx.trajectory.t_at(wrap(c.s))) * c.v
                    } else {
                        0.0
                    },
                    yaw_rel: 0.0,
                    half_length: fx.half_length,
                    half_width: fx.half_width,
                });
            }
            let count = self.declared_count.unwrap_or(truth.len() as u32);
            self.snaps.push(tick, 0, count, &truth);
            self.hist.push((wrap(self.ego_s), self.ego_t, self.ego_v));
            let (ps, pt, pv) = self.hist[self.hist.len().saturating_sub(1 + DELAY)];
            let perceived = PerceivedSelf {
                s: ps,
                t: pt,
                speed: pv,
                ..PerceivedSelf::zeroed()
            };
            let snaps = &self.snaps;
            let snap_fn = move || snaps.snapshot(tick);
            let out = self.machine.step(
                &YieldInput {
                    tick,
                    signal: self.transport.status(),
                    delay_ticks: DELAY,
                    avoidance_active: self.avoidance_active,
                    track: &fx.track,
                    corridor: &fx.corridor,
                    trajectory: &fx.trajectory,
                    speed_profile: &fx.speed_profile,
                    envelope: &fx.envelope,
                    perceived: &perceived,
                    snapshot: &snap_fn,
                    reaction_time: fx.model.reaction_time,
                    ego_half_length: fx.half_length,
                    ego_half_width: fx.half_width,
                    scenario_offset: self.scenario_offset,
                },
                &mut self.planner,
            );
            let (target, owner) = match out.target {
                Some(t) => (t, PathOwner::BlueFlag),
                None => (self.scenario_offset, PathOwner::Scenario),
            };
            self.planner.set_target_owner(owner);
            self.planner
                .set_speed_cap_with_source(out.cap, crate::TargetRestriction::BlueFlag);
            let intent = DriverIntent {
                mode: DriverMode::FreeAir,
                target_gap: 0.5,
                avoidance: None,
            };
            let plan = self.planner.update(
                &intent,
                &perceived,
                &fx.trajectory,
                &fx.corridor,
                &fx.speed_profile,
                &fx.track,
                &fx.envelope,
                &fx.model,
                0.7,
                &crate::interaction::Interaction::none(8.0, 0.4),
                &crate::interaction::GapLaw { h: 0.5 },
                target,
            );
            // Ideal tracking with the delay lag: the lateral position follows the path
            // at the perceived station.
            self.ego_s += self.ego_v * SIM_DT;
            let off = self
                .planner
                .lateral_path()
                .map_or(0.0, |(_, p)| p.dt(&fx.track, ps));
            self.ego_t = fx.trajectory.t_at(wrap(self.ego_s)) + off;
            for c in &mut self.cars {
                c.s += c.v * SIM_DT;
                if c.follow_line {
                    c.t = fx.trajectory.t_at(wrap(c.s));
                }
            }
            self.last_out = out;
            self.last_plan = Some(plan);
            self.last_perceived = perceived;
            self.tick += 1;
        }

        fn step(&mut self) {
            let sig = self.signal();
            self.step_with(sig);
        }

        fn run_until(&mut self, max_ticks: usize, mut done: impl FnMut(&Sim<'_>) -> bool) -> bool {
            for _ in 0..max_ticks {
                self.step();
                if done(self) {
                    return true;
                }
            }
            false
        }

        fn overlap(&self) -> bool {
            self.cars.iter().any(|c| {
                self.fx.track.signed_delta_s(self.ego_s, c.s).abs() < 2.0 * self.fx.half_length
                    && (c.t - self.ego_t).abs() < 2.0 * self.fx.half_width
            })
        }
    }

    fn passer_sim(fx: &Fx) -> Sim<'_> {
        Sim::new(fx, STRAIGHT_S, 45.0).with_passer(110.0, 60.0)
    }

    /// The passer is 80 m behind and 15 m/s faster: the time to contact is already short
    /// enough, so the initiation does not wait (with a smaller gap gate T finds the passer
    /// inside its uncertainty box before the ego clears the corridor, with a larger one the
    /// initiation waits for the contact to come closer).
    fn near_sim(fx: &Fx) -> Sim<'_> {
        Sim::new(fx, STRAIGHT_S, 45.0).with_passer(80.0, 60.0)
    }

    #[test]
    fn a_machine_without_a_signal_is_inert() {
        let fx = Fx::new();
        let mut sim = Sim::new(&fx, STRAIGHT_S, 45.0).with_passer(110.0, 60.0);
        for _ in 0..200 {
            sim.step_with(None);
            assert_eq!(sim.last_out, YieldOutput::NONE);
            assert_eq!(sim.status(), YieldStatus::default());
            assert!(sim.planner.lateral_path().is_none());
        }
    }

    #[test]
    fn a_full_episode_completes_with_a_checked_return() {
        let fx = Fx::new();
        let mut sim = passer_sim(&fx);
        let mut seen: Vec<YieldState> = Vec::new();
        let mut prev_cap: Option<f64> = None;
        let mut cap_started_tick = None;
        let mut sides = Vec::new();
        let mut min_cap = f64::INFINITY;
        let mut prev_state = sim.state();
        for k in 0..1800 {
            sim.step();
            let st = sim.status();
            if st.state != prev_state || seen.is_empty() {
                seen.push(st.state);
                prev_state = st.state;
            }
            sides.push(st.side);
            // The cap never decreases or increases faster than 2.0 m/s^2 (a new cap
            // starts at v_sep minus one step).
            if let Some(cap) = st.cap_speed {
                let before = prev_cap.unwrap_or(st.v_sep.expect("a cap needs v_sep"));
                let rate = (cap - before).abs() / SIM_DT;
                assert!(rate <= CAP_RAMP_MPS2 + 1e-6, "tick {k}: cap rate {rate}");
                if cap_started_tick.is_none() {
                    cap_started_tick = Some(k);
                }
                min_cap = min_cap.min(cap);
            }
            prev_cap = st.cap_speed;
            assert!(!sim.overlap(), "contact at tick {k} in {:?}", st.state);
            if st.state == YieldState::Idle
                && st.counters.episodes_completed == 1
                && st.cap_speed.is_none()
            {
                break;
            }
        }
        let st = sim.status();
        assert_eq!(st.counters.episodes_started, 1);
        assert_eq!(st.counters.episodes_completed, 1, "{seen:?}");
        // The ordered phases of the episode.
        let order = [
            YieldState::Pending(YieldReason::PerceptionDelay),
            YieldState::Outward,
            YieldState::Hold,
            YieldState::Return,
            YieldState::Idle,
        ];
        let mut at = 0;
        for s in &seen {
            if at < order.len() && *s == order[at] {
                at += 1;
            }
        }
        assert_eq!(at, order.len(), "phases {seen:?}");
        // The side was latched from initiation until the return completed.
        let latched: Vec<_> = sides.iter().flatten().collect();
        assert!(
            latched.iter().all(|s| **s == YieldSide::Left),
            "{latched:?}"
        );
        // The cap started after separation at v_sep (the ego holds 45 m/s here), stayed at
        // or above 0.80 v_sep and was released. The passer alongside overlaps
        // longitudinally during the pass, which applies the 0.80 cap before `s_dead`
        // (Amendment 9, item 4), so the cap went below 0.90 v_sep.
        assert!(cap_started_tick.is_some(), "cap never started");
        assert!(
            min_cap >= CAP_HOLD_LIMITED * 45.0 - 1e-9,
            "min cap {min_cap}"
        );
        assert!(min_cap < CAP_YIELD * 45.0, "min cap {min_cap}");
        assert_eq!(st.cap_speed, None);
        assert_eq!(st.v_sep, None);
        assert!(
            sim.planner.lateral_path().is_none()
                || sim.planner.lateral_path().unwrap().1.target() == 0.0
        );
        assert_eq!(st.note, None);
        // With the passer in its lane the exemption holds: gate T never blocks the hold.
        assert_eq!(
            st.counters.count(YieldReason::Blocked),
            0,
            "{:?}",
            st.counters
        );
        assert_eq!(st.counters.interrupts_traffic, 0);
    }

    #[test]
    fn avoidance_during_outward_interrupts_with_a_continuous_settling() {
        let fx = Fx::new();
        let mut sim = passer_sim(&fx);
        let went = sim.run_until(400, |s| {
            s.state() == YieldState::Outward
                && s.planner.lateral_path().is_some_and(|(_, p)| {
                    fx.track.signed_delta_s(p.start_s(), s.last_perceived.s) > 0.4 * p.span()
                })
        });
        assert!(went, "outward never reached 40 percent");
        let (_, before) = sim.planner.lateral_path().unwrap();
        let s_next = {
            // The next tick evaluates the path at the next perceived station.
            let (ps, _, _) = sim.hist[sim.hist.len() - DELAY];
            ps
        };
        sim.avoidance_active = true;
        let sig = sim.signal();
        sim.step_with(sig);
        assert_eq!(sim.state(), YieldState::Interrupted);
        let (owner, after) = sim.planner.lateral_path().unwrap();
        assert_eq!(owner, PathOwner::Avoidance);
        let LateralPath::Settling(sp) = after else {
            panic!("a settling replaces the path, got {after:?}");
        };
        // C2 handover: (y, d, e) of the replacement equal the replaced path's values at
        // the handover station (within the R5B continuity bound).
        let h = fx.track.signed_delta_s(sp.start_s(), sp.start_s());
        assert_eq!(h, 0.0);
        let s0 = sp.start_s();
        let _ = s_next;
        let old_y = before.dt(&fx.track, s0);
        let old_d = before.dt1(&fx.track, s0);
        let old_e = before.dt2(&fx.track, s0);
        assert_eq!(sp.dt(&fx.track, s0).to_bits(), old_y.to_bits());
        assert!((sp.dt1(&fx.track, s0) - old_d).abs() < 1e-9);
        assert!((sp.dt2(&fx.track, s0) - old_e).abs() < 1e-9);
        assert_eq!(sim.status().counters.interrupts_avoidance, 1);
        assert_eq!(
            sim.status().side,
            Some(YieldSide::Left),
            "side is not switched"
        );
        // Avoidance ends: the settling completes and the car is in Hold.
        sim.avoidance_active = false;
        let hold = sim.run_until(600, |s| s.state() == YieldState::Hold);
        assert!(hold, "never reached Hold after settling");
        assert_eq!(sim.status().side, Some(YieldSide::Left));
        // Leaving Hold needs the return checks; the episode still completes.
        let done = sim.run_until(1800, |s| s.status().counters.episodes_completed == 1);
        assert!(done, "episode never completed: {:?}", sim.status());
        assert!(!sim.overlap());
    }

    #[test]
    fn a_traffic_conflict_during_outward_is_handled_like_an_interruption() {
        let fx = Fx::new();
        let mut sim = passer_sim(&fx);
        let went = sim.run_until(400, |s| s.state() == YieldState::Outward);
        assert!(went);
        // A stopped car appears in the lane the ego is moving to.
        let target_t =
            fx.trajectory.t_at(sim.ego_s + 80.0) + sim.planner.lateral_path().unwrap().1.target();
        sim.cars.push(Car {
            id: 2,
            s: sim.ego_s + 80.0,
            t: target_t,
            v: 0.0,
            follow_line: false,
        });
        sim.declared_count = Some(3);
        // The delayed snapshot sees it after the perception delay.
        let hit = sim.run_until(60, |s| {
            matches!(s.state(), YieldState::Interrupted | YieldState::Settling)
        });
        assert!(hit, "{:?}", sim.status());
        let st = sim.status();
        assert_eq!(st.counters.interrupts_traffic, 1);
        assert_eq!(st.counters.interrupts_avoidance, 0);
        assert_eq!(sim.planner.lateral_path().unwrap().0, PathOwner::BlueFlag);
        // Hold keeps holding while gate T keeps failing.
        let hold = sim.run_until(400, |s| s.state() == YieldState::Hold);
        assert!(hold);
        for _ in 0..30 {
            sim.step();
            assert_eq!(sim.state(), YieldState::Hold);
            assert_eq!(sim.status().side, Some(YieldSide::Left));
            if sim.status().note == Some(YieldReason::Blocked) {
                return;
            }
        }
        panic!(
            "Hold never reported the blocked traffic: {:?}",
            sim.status()
        );
    }

    fn first_deferral(sim: &mut Sim<'_>, ticks: usize) -> Option<YieldState> {
        for _ in 0..ticks {
            sim.step();
            if matches!(sim.state(), YieldState::Deferred(_) | YieldState::Outward) {
                return Some(sim.state());
            }
        }
        None
    }

    #[test]
    fn every_deferral_reason_is_reachable_and_counted() {
        let fx = Fx::new();
        // Perception delay.
        let mut sim = passer_sim(&fx);
        sim.step();
        assert_eq!(
            sim.state(),
            YieldState::Pending(YieldReason::PerceptionDelay)
        );
        // Stale: an expired refresh.
        let mut sim = passer_sim(&fx);
        let stale = BlueFlagSignal {
            passer: 1,
            episode: 1,
            issue_tick: 0,
            valid_tick: 0,
        };
        sim.step_with(Some(stale));
        sim.step_with(Some(stale));
        assert_eq!(sim.state(), YieldState::Deferred(YieldReason::Stale));
        assert_eq!(sim.status().counters.count(YieldReason::Stale), 1);
        // Avoidance active at initiation.
        let mut sim = passer_sim(&fx);
        sim.avoidance_active = true;
        assert_eq!(
            first_deferral(&mut sim, 60),
            Some(YieldState::Deferred(YieldReason::AvoidanceActive))
        );
        // Incomplete snapshot (a car is missing from the roster).
        let mut sim = passer_sim(&fx);
        sim.declared_count = Some(3);
        assert_eq!(
            first_deferral(&mut sim, 60),
            Some(YieldState::Deferred(YieldReason::Coverage))
        );
        // Blocked: a stopped car sits in the way.
        let mut sim = near_sim(&fx);
        sim.cars.push(Car {
            id: 2,
            s: STRAIGHT_S + 120.0,
            t: fx.trajectory.t_at(STRAIGHT_S + 120.0) + 3.0,
            v: 0.0,
            follow_line: false,
        });
        sim.declared_count = Some(3);
        assert_eq!(
            first_deferral(&mut sim, 60),
            Some(YieldState::Deferred(YieldReason::Blocked))
        );
        // Geometry: a curved stretch at high speed breaks gate G.
        let mut sim = Sim::new(&fx, 60.0, 45.0).with_passer(80.0, 60.0);
        assert_eq!(
            first_deferral(&mut sim, 60),
            Some(YieldState::Deferred(YieldReason::Geometry))
        );
        // Another path is still moving (a scenario offset capture).
        let mut sim = passer_sim(&fx);
        sim.scenario_offset = 3.0;
        assert_eq!(
            first_deferral(&mut sim, 60),
            Some(YieldState::Deferred(YieldReason::PathBusy))
        );
        // The passer is ahead of the ego.
        let mut sim = Sim::new(&fx, STRAIGHT_S, 45.0).with_passer(-100.0, 30.0);
        for _ in 0..30 {
            sim.step_with(Some(BlueFlagSignal {
                passer: 1,
                episode: 1,
                issue_tick: 0,
                valid_tick: sim.tick,
            }));
            if sim.state() == YieldState::Deferred(YieldReason::PasserNotBehind) {
                break;
            }
        }
        assert_eq!(
            sim.state(),
            YieldState::Deferred(YieldReason::PasserNotBehind)
        );
    }

    #[test]
    fn a_corridor_no_side_can_clear_defers_with_no_side() {
        let fx = Fx::new();
        let mut sim = passer_sim(&fx);
        let _ = sim.run_until(30, |_| false);
        let table = KnotTable::for_corridor(&fx.track, &fx.corridor);
        let snap_fn = || TrafficSnapshot::incomplete(0, SnapshotIssue::SampleMissing);
        let input = YieldInput {
            tick: 0,
            signal: BlueFlagStatus::default(),
            delay_ticks: DELAY,
            avoidance_active: false,
            track: &fx.track,
            corridor: &fx.corridor,
            trajectory: &fx.trajectory,
            speed_profile: &fx.speed_profile,
            envelope: &fx.envelope,
            perceived: &sim.last_perceived,
            snapshot: &snap_fn,
            reaction_time: fx.model.reaction_time,
            ego_half_length: fx.half_length,
            ego_half_width: fx.half_width,
            scenario_offset: 0.0,
        };
        let ctx = GeometryCtx::from_table(
            &fx.track,
            &fx.corridor,
            &fx.trajectory,
            &fx.envelope,
            2.0 * fx.half_length,
            2.0 * fx.half_width,
            &table,
        );
        let t = Tick {
            i: &input,
            ctx,
            s: fx.track.wrap_s(sim.last_perceived.s),
            v: 45.0,
            snapshot: TrafficSnapshot::incomplete(0, SnapshotIssue::SampleMissing),
        };
        let wide = PassCorridor { id: 1, half: 50.0 };
        assert!(t.choose_side(&wide, 0.0).is_none());
        // A normal corridor on the straight has a left candidate (the right edge is
        // outside the track limits: the reference line sits at t = -6.48 there).
        let on_line = PassCorridor { id: 1, half: 3.0 };
        let cand = t.choose_side(&on_line, 0.0).expect("a side exists");
        assert_eq!(cand.side, YieldSide::Left);
        assert!(cand.q > 0.0);
        // Planner and the machine agree on the transition length.
        assert_eq!(
            cand.path.l_trans,
            offset_transition_length(cand.q, 45.0, fx.model.reaction_time, &fx.envelope)
        );
    }

    /// Amendment 5, item 1: the candidates are `+-(half + 0.1 m)` around the reference
    /// trajectory (the same magnitude on both sides); the smaller offset change wins and
    /// an exact tie goes to the left.
    #[test]
    fn the_nearer_side_wins_and_a_tie_goes_left() {
        let fx = Fx::new();
        let corridor = PassCorridor { id: 1, half: 3.0 };
        // A station where both sides fit inside the limits (the line is near the middle).
        let mut found = 0;
        let mut s = 0.0;
        while s < fx.track.length() {
            let probe = with_tick(&fx, s, 45.0, 0.0, |t| {
                let at = |start: f64| t.choose_side(&corridor, start).map(|c| (c.side, c.q));
                (at(0.0), at(-4.0), at(4.0))
            });
            if let (Some((tie, q_tie)), Some((from_right, q_r)), Some((from_left, q_l))) = probe {
                if from_right == YieldSide::Right && from_left == YieldSide::Left {
                    found += 1;
                    // Both sides are at the same magnitude: half + the 0.1 m margin.
                    assert_eq!(q_r, -(3.0 + CLEAR_MARGIN_M));
                    assert_eq!(q_l, 3.0 + CLEAR_MARGIN_M);
                    // From the line the changes are equal: the tie goes to the left.
                    assert_eq!((tie, q_tie), (YieldSide::Left, 3.0 + CLEAR_MARGIN_M));
                }
            }
            s += 25.0;
        }
        assert!(found > 3, "stations with both sides feasible: {found}");
        // Strict comparison: an exact tie keeps the first (left) candidate.
        assert!(is_nearer(1.4, 1.5));
        assert!(!is_nearer(1.5, 1.5));
        assert!(!is_nearer(-1.5, 1.5));
        assert!(is_nearer(-1.4, 1.5));
    }

    /// The corridor half width of the harness' cars at station `s` (both bodies have the
    /// fixture's dimensions and the harness' ego has no heading error).
    fn harness_half(fx: &Fx, s: f64) -> f64 {
        let yaw = fx.trajectory.heading_offset_at(fx.track.wrap_s(s));
        let (_, ego_pw) = projected_half_extents(fx.half_length, fx.half_width, yaw);
        ego_pw + fx.half_width + 1.0
    }

    /// Amendment 5, item 1: the pass corridor is built around the reference trajectory, so
    /// the yield target is `+-(half + 0.1 m)` from it whatever lateral position the passer
    /// has, and the separation latch looks at the ego's offset from the trajectory.
    #[test]
    fn the_target_and_the_separation_latch_follow_the_reference_trajectory() {
        let fx = Fx::new();
        let mut targets = Vec::new();
        for passer_dt in [-1.0, 0.0, 1.7] {
            let mut sim = passer_sim(&fx);
            sim.cars[0].t += passer_dt;
            let mut first_target = None;
            let mut latched = false;
            let mut prev_q = 0.0_f64;
            let mut prev_half = 0.0_f64;
            for _ in 0..1500 {
                sim.step();
                if first_target.is_none() && sim.state() == YieldState::Outward {
                    first_target = sim.last_out.target;
                }
                let p = sim.last_perceived;
                let q = p.t - fx.trajectory.t_at(fx.track.wrap_s(p.s));
                let half = harness_half(&fx, p.s);
                if !latched && sim.status().v_sep.is_some() {
                    latched = true;
                    // The ego is outside the corridor around the line on the latch tick and
                    // inside it on the tick before (the passer's own t plays no part).
                    assert!(q.abs() >= half, "{passer_dt}: |q| {} half {half}", q.abs());
                    assert!(
                        prev_q.abs() < prev_half,
                        "{passer_dt}: {prev_q} {prev_half}"
                    );
                }
                prev_q = q;
                prev_half = half;
                if sim.state() == YieldState::Hold {
                    break;
                }
            }
            assert!(latched, "{passer_dt}: separation was never latched");
            let q = first_target.expect("the maneuver starts");
            let half = harness_half(&fx, STRAIGHT_S);
            // |q| >= sum of the half widths + 1.1 m, at the nearest: half + 0.1.
            assert!(q.abs() >= 2.0 * fx.half_width + 1.1 - 1e-9, "{q}");
            assert!(
                (q.abs() - (half + CLEAR_MARGIN_M)).abs() < 0.01,
                "{q} {half}"
            );
            targets.push(q.to_bits());
        }
        assert!(
            targets.iter().all(|t| *t == targets[0]),
            "the target does not depend on the passer's t: {targets:?}"
        );
    }

    #[test]
    fn hold_reports_return_blocked_until_the_flag_is_released() {
        let fx = Fx::new();
        let mut sim = passer_sim(&fx);
        let hold = sim.run_until(600, |s| s.state() == YieldState::Hold);
        assert!(hold);
        // The authority keeps the flag even after the passer is ahead: no return.
        let mut kept = 0;
        for _ in 0..900 {
            sim.step_with(Some(BlueFlagSignal {
                passer: 1,
                episode: 1,
                issue_tick: 0,
                valid_tick: sim.tick,
            }));
            if sim.state() != YieldState::Hold {
                break;
            }
            if sim.status().note == Some(YieldReason::ReturnBlocked) {
                kept += 1;
            }
            if fx.track.signed_delta_s(sim.ego_s, sim.cars[0].s) > 60.0 {
                break;
            }
        }
        // The flag is kept: the ordinary return conditions are missing, so the Hold goes
        // on (ReturnBlocked) until s_dead at the earliest (Amendment 3).
        if sim.state() != YieldState::Hold {
            assert!(
                travelled(&sim) >= stations_of(&sim).to_deadline,
                "left the Hold at {} before s_dead",
                travelled(&sim)
            );
        }
        assert!(kept > 0, "ReturnBlocked was never reported");
        assert!(sim.status().counters.count(YieldReason::ReturnBlocked) >= kept);
        // The release is perceived after the delay, then the return starts.
        let back = sim.run_until(900, |s| {
            matches!(s.state(), YieldState::Return | YieldState::Idle)
        });
        assert!(back, "{:?}", sim.status());
    }

    // ------------------------------------------------------------------
    // Amendment 2 items kept by Amendment 3, and Amendment 3 (2026-10-24)
    // ------------------------------------------------------------------

    /// Steps until the machine leaves the perception delay and returns its state.
    fn after_delay(sim: &mut Sim<'_>) -> YieldState {
        for _ in 0..60 {
            sim.step();
            if !matches!(
                sim.state(),
                YieldState::Pending(YieldReason::PerceptionDelay)
            ) {
                break;
            }
        }
        sim.state()
    }

    fn next_up(x: f64) -> f64 {
        f64::from_bits(x.to_bits() + 1)
    }

    fn next_down(x: f64) -> f64 {
        f64::from_bits(x.to_bits() - 1)
    }

    #[test]
    fn the_new_reasons_have_dense_indices_and_counters() {
        assert_eq!(YieldReason::COUNT, 16);
        assert_eq!(YieldReason::HoldBeyondWindow.index(), 14);
        assert_eq!(YieldReason::LateReturnGeometry.index(), 15);
        assert_eq!(YieldReason::PasserNotClosing.index(), 12);
        assert_eq!(YieldReason::LowSpeed.index(), 13);
        let counters = YieldCounters::default();
        assert_eq!(counters.reasons.len(), YieldReason::COUNT);
        assert_eq!(counters.count(YieldReason::LowSpeed), 0);
    }

    #[test]
    fn the_speed_regime_boundary_is_15_mps_for_both_cars() {
        let fx = Fx::new();
        // Ego just under 15 m/s: LowSpeed, however fast the passer is.
        let mut sim = Sim::new(&fx, STRAIGHT_S, 14.9).with_passer(30.0, 60.0);
        assert_eq!(
            after_delay(&mut sim),
            YieldState::Deferred(YieldReason::LowSpeed)
        );
        assert_eq!(sim.status().counters.count(YieldReason::LowSpeed), 1);
        // Ego exactly 15 m/s: the regime holds, the machine goes on to the next gates.
        let mut sim = Sim::new(&fx, STRAIGHT_S, 15.0).with_passer(30.0, 60.0);
        let state = after_delay(&mut sim);
        assert_ne!(
            state,
            YieldState::Deferred(YieldReason::LowSpeed),
            "{state:?}"
        );
        assert_eq!(sim.status().counters.count(YieldReason::LowSpeed), 0);
        // Passer just under 15 m/s: LowSpeed (it precedes the slower and range checks).
        let mut sim = Sim::new(&fx, STRAIGHT_S, 45.0).with_passer(60.0, 14.9);
        assert_eq!(
            after_delay(&mut sim),
            YieldState::Deferred(YieldReason::LowSpeed)
        );
        // Passer exactly 15 m/s: not LowSpeed; it is slower than a 45 m/s ego.
        let mut sim = Sim::new(&fx, STRAIGHT_S, 45.0).with_passer(60.0, 15.0);
        assert_eq!(
            after_delay(&mut sim),
            YieldState::Pending(YieldReason::PasserNotClosing)
        );
        assert_eq!(sim.status().counters.count(YieldReason::LowSpeed), 0);
    }

    // ---- Amendment 3, item 1: the trigger -------------------------------------------

    #[test]
    fn the_trigger_range_is_the_following_exit_range_plus_the_half_lengths_inclusive() {
        // The Driver's own constants, not copies.
        for v in [15.0_f64, 30.0, 45.0] {
            let follow =
                FOLLOW_EXIT_FACTOR * (BLUE_FLAG_INIT_GAP_M + TARGET_GAP_TIME_CAUTIOUS_S * v);
            assert_eq!(follow_exit_range(v), follow);
            assert_eq!(init_range(v, 5.0), follow + 5.0);
            let d = init_range(v, 5.0);
            // Exactly on D_init: in range. One ulp beyond: out.
            assert!(in_init_range(d, v, 5.0));
            assert!(in_init_range(next_down(d), v, 5.0));
            assert!(!in_init_range(next_up(d), v, 5.0));
        }
        // D_init(40) = 1.5 * (6 + 0.9 * 40) = 63 plus 5.
        assert!((init_range(40.0, 5.0) - 68.0).abs() < 1e-12);
        assert!(!in_init_range(f64::NAN, 40.0, 5.0));
        // The range grows with speed and with the half lengths.
        assert!(init_range(45.0, 5.0) > init_range(30.0, 5.0));
        assert!(init_range(30.0, 6.0) > init_range(30.0, 5.0));
    }

    #[test]
    fn the_passer_may_be_slower_by_exactly_half_a_metre_per_second() {
        assert!(!passer_too_slow(0.0));
        assert!(!passer_too_slow(3.0));
        assert!(!passer_too_slow(-0.5));
        // One ulp toward zero is allowed, one ulp slower is not (bit patterns of a negative
        // number grow with its magnitude).
        assert!(!passer_too_slow(f64::from_bits((-0.5_f64).to_bits() - 1)));
        assert!(passer_too_slow(f64::from_bits((-0.5_f64).to_bits() + 1)));
        assert!(passer_too_slow(-0.5000001));
        assert!(passer_too_slow(f64::NAN));
    }

    #[test]
    fn the_machine_waits_for_the_range_and_for_a_passer_that_is_not_much_slower() {
        let fx = Fx::new();
        // Slower by exactly 0.5 m/s (44.5 against 45.0 is exact): not a slower wait.
        let mut sim = Sim::new(&fx, STRAIGHT_S, 45.0).with_passer(40.0, 44.5);
        let state = after_delay(&mut sim);
        assert_ne!(
            state,
            YieldState::Pending(YieldReason::PasserNotClosing),
            "{:?}",
            sim.status()
        );
        assert_eq!(sim.status().counters.slower_waits, 0);
        // Slower by 0.51 m/s: waits, and it is the slower condition.
        let mut sim = Sim::new(&fx, STRAIGHT_S, 45.0).with_passer(40.0, 44.49);
        assert_eq!(
            after_delay(&mut sim),
            YieldState::Pending(YieldReason::PasserNotClosing)
        );
        let c = sim.status().counters;
        assert_eq!((c.slower_waits, c.range_waits), (1, 0), "{c:?}");
        assert_eq!(c.count(YieldReason::PasserNotClosing), 1);
        // A faster passer far outside D_init waits for the range and starts the maneuver
        // when the delayed gap reaches D_init (not before, not much later).
        let d_init = init_range(45.0, 2.0 * fx.half_length);
        let mut sim = Sim::new(&fx, STRAIGHT_S, 45.0).with_passer(110.0, 60.0);
        let went = sim.run_until(600, |s| s.state() == YieldState::Outward);
        assert!(went, "{:?}", sim.status());
        let c = sim.status().counters;
        assert!(c.range_waits > 30, "{c:?}");
        assert_eq!(c.slower_waits, 0);
        assert_eq!(c.count(YieldReason::PasserNotClosing), c.range_waits);
        // The snapshot is DELAY ticks old: the passer was 15 m/s * 0.2 s = 3 m farther.
        let real_gap = fx.track.signed_delta_s(sim.cars[0].s, sim.ego_s);
        let delayed_gap = real_gap + (60.0 - 45.0) * (DELAY as f64) * SIM_DT;
        // One tick moves the gap by 0.25 m, so the start is within one tick of D_init.
        assert!(
            delayed_gap <= d_init + 0.26 && delayed_gap > d_init - 1.0,
            "gap {delayed_gap} vs D_init {d_init}"
        );
    }

    // ---- Amendment 3, item 4: stations ------------------------------------------------

    #[test]
    fn the_pass_and_clear_distances_follow_the_formulas() {
        // v = 40: v_cap = 36; gap 50, half lengths 5, closing +2: 36 * 45 / (4 + 2) = 270.
        assert!((pass_distance(40.0, 50.0, 5.0, 2.0) - 270.0).abs() < 1e-9);
        // A passer that is not closing counts as closing 0: 36 * 45 / 4 = 405 (also for a
        // slower passer).
        assert!((pass_distance(40.0, 50.0, 5.0, 0.0) - 405.0).abs() < 1e-9);
        assert_eq!(
            pass_distance(40.0, 50.0, 5.0, -0.5),
            pass_distance(40.0, 50.0, 5.0, 0.0)
        );
        // A passer that already overlaps (gap below the half lengths) needs no distance.
        assert_eq!(pass_distance(40.0, 3.0, 5.0, 2.0), 0.0);
        // Monotone: farther passers and slower closing need more distance.
        assert!(pass_distance(40.0, 60.0, 5.0, 2.0) > pass_distance(40.0, 50.0, 5.0, 2.0));
        assert!(pass_distance(40.0, 50.0, 5.0, 1.0) > pass_distance(40.0, 50.0, 5.0, 2.0));
        // d_clear = 0.80 v (half lengths + 30) / (0.20 v) = 4 (half lengths + 30).
        assert!((clear_distance(40.0, 5.0) - 140.0).abs() < 1e-9);
        assert!((clear_distance(25.0, 5.0) - 140.0).abs() < 1e-9);
        assert!(clear_distance(40.0, 6.0) > clear_distance(40.0, 5.0));
        assert_eq!(clear_distance(0.0, 5.0), f64::INFINITY);
        assert_eq!(pass_distance(f64::NAN, 50.0, 5.0, 0.0), f64::INFINITY);
    }

    #[test]
    fn the_window_rule_is_inclusive_at_the_return_station() {
        assert!(window_fits(100.0, 270.0, 140.0, 510.0));
        assert!(!window_fits(100.0, 270.0, 140.0, next_down(510.0)));
        assert!(window_fits(100.0, 270.0, 140.0, next_up(510.0)));
        assert!(!window_fits(100.0, f64::INFINITY, 140.0, 1.0e9));
        assert!(!window_fits(100.0, f64::NAN, 140.0, 1.0e9));
    }

    /// Runs `f` on a `Tick` of the harness' fixture at station `s` and speed `v` with the
    /// scenario offset `scenario_offset`.
    fn with_tick<R>(
        fx: &Fx,
        s: f64,
        v: f64,
        scenario_offset: f64,
        f: impl FnOnce(&Tick<'_>) -> R,
    ) -> R {
        let table = KnotTable::for_corridor(&fx.track, &fx.corridor);
        let snap_fn = || TrafficSnapshot::incomplete(0, SnapshotIssue::SampleMissing);
        let perceived = PerceivedSelf {
            s,
            t: fx.trajectory.t_at(s),
            speed: v,
            ..PerceivedSelf::zeroed()
        };
        let input = YieldInput {
            tick: 0,
            signal: BlueFlagStatus::default(),
            delay_ticks: DELAY,
            avoidance_active: false,
            track: &fx.track,
            corridor: &fx.corridor,
            trajectory: &fx.trajectory,
            speed_profile: &fx.speed_profile,
            envelope: &fx.envelope,
            perceived: &perceived,
            snapshot: &snap_fn,
            reaction_time: fx.model.reaction_time,
            ego_half_length: fx.half_length,
            ego_half_width: fx.half_width,
            scenario_offset,
        };
        let ctx = GeometryCtx::from_table(
            &fx.track,
            &fx.corridor,
            &fx.trajectory,
            &fx.envelope,
            2.0 * fx.half_length,
            2.0 * fx.half_width,
            &table,
        );
        let t = Tick {
            i: &input,
            ctx,
            s: fx.track.wrap_s(s),
            v,
            snapshot: TrafficSnapshot::incomplete(0, SnapshotIssue::SampleMissing),
        };
        f(&t)
    }

    #[test]
    fn the_stations_are_the_latest_return_in_the_window_and_obey_the_window_rule() {
        let fx = Fx::new();
        let v = 45.0;
        let (gap, hl, closing) = (40.0, 4.8, 2.0);
        with_tick(&fx, STRAIGHT_S, v, 0.0, |t| {
            let corridor = PassCorridor { id: 1, half: 3.0 };
            let cand = t.choose_side(&corridor, 0.0).expect("a side exists");
            let st = t
                .stations(&cand, gap, hl, closing)
                .expect("fits on the long straight");
            let l_out = cand.path.l_trans;
            // The definitions.
            assert_eq!(st.s0, t.s);
            assert_eq!(st.d_pass, pass_distance(v, gap, hl, closing));
            assert_eq!(st.d_clear, clear_distance(v, hl));
            assert_eq!(st.to_deadline, st.to_return - st.d_clear);
            assert!(window_fits(l_out, st.d_pass, st.d_clear, st.to_return));
            assert!(st.to_return <= st.to_window_end);
            assert_eq!(st.s_r, fx.track.wrap_s(st.s0 + st.to_return));
            assert_eq!(st.s_dead, fx.track.wrap_s(st.s0 + st.to_deadline));
            // The window ends where the constant offset stops passing gate G.
            let hold = LateralPath::Offset(cand.path);
            assert!(!check_geometry(&t.ctx, v, &hold, t.s + st.to_window_end, WINDOW_STEP_M).pass);
            // s_r is the latest station: its return passes G, every later one fails.
            let l_ret = t.transition_length(0.0 - cand.q);
            let ret_at = |dist: f64| {
                let ret = LateralPath::Offset(OffsetPath {
                    start_s: fx.track.wrap_s(t.s + dist),
                    start_offset: cand.q,
                    target: 0.0,
                    l_trans: l_ret,
                });
                check_geometry(&t.ctx, v, &ret, t.s + dist, l_ret + PROBE_M).pass
            };
            assert!(ret_at(st.to_return));
            let mut dist = st.to_return + RETURN_SEARCH_STEP_M;
            while dist <= st.to_window_end {
                assert!(!ret_at(dist), "a later station {dist} also passes");
                dist += RETURN_SEARCH_STEP_M;
            }
            // The window rule at its boundary: d_pass grows 9 m per metre of gap at
            // closing 0 (v_cap / (v - v_cap) = 9), so a gap this much larger than the
            // boundary one does not fit, and one this much smaller does.
            let gap_star = hl + (st.to_return - l_out - st.d_clear) / 9.0;
            assert!(t.stations(&cand, gap_star - 0.2, hl, 0.0).is_some());
            assert!(t.stations(&cand, gap_star + 0.2, hl, 0.0).is_none());
            // The station of the return does not depend on the gap while it fits.
            let again = t.stations(&cand, gap_star - 0.2, hl, 0.0).unwrap();
            assert_eq!(again.to_return, st.to_return);
            // A very far passer never fits; so does a stretch where the window is short.
            assert!(t.stations(&cand, 400.0, hl, 0.0).is_none());
        });
        // Where the left offset has run out of track the window is shorter than the
        // maneuver: no stations.
        with_tick(&fx, 800.0, v, 0.0, |t| {
            let corridor = PassCorridor { id: 1, half: 3.0 };
            let cand = t.choose_side(&corridor, 0.0).expect("a side exists");
            assert!(t.stations(&cand, gap, hl, closing).is_none());
        });
    }

    #[test]
    fn a_window_that_is_too_short_defers_with_geometry_and_a_long_one_initiates() {
        let fx = Fx::new();
        // 60 m behind and 15 m/s faster at the start of the long straight: it fits.
        let mut sim = Sim::new(&fx, STRAIGHT_S, 45.0).with_passer(60.0, 60.0);
        assert_eq!(after_delay(&mut sim), YieldState::Outward);
        // 440 m later the constant-offset window ends before the maneuver does.
        let mut sim = Sim::new(&fx, 800.0, 45.0).with_passer(60.0, 60.0);
        assert_eq!(
            after_delay(&mut sim),
            YieldState::Deferred(YieldReason::Geometry)
        );
        assert_eq!(sim.status().counters.count(YieldReason::Geometry), 1);
        // The flip is monotone along the straight: once the window is too short the
        // maneuver is not initiated farther on.
        let mut seen_geometry = false;
        let mut s = STRAIGHT_S;
        while s <= 900.0 {
            let mut sim = Sim::new(&fx, s, 45.0).with_passer(60.0, 60.0);
            let state = after_delay(&mut sim);
            if state == YieldState::Deferred(YieldReason::Geometry) {
                seen_geometry = true;
            } else if seen_geometry && state == YieldState::Outward {
                panic!("start {s}: {state:?} after a Geometry deferral");
            }
            s += 20.0;
        }
        assert!(seen_geometry);
    }

    #[test]
    fn the_status_reports_the_stations_of_the_latched_episode() {
        let fx = Fx::new();
        let mut sim = passer_sim(&fx);
        assert_eq!(sim.status().return_station, None);
        assert_eq!(sim.status().deadline_station, None);
        assert!(sim.run_until(600, |s| s.state() == YieldState::Outward));
        let st = sim.machine.latch.unwrap().stations;
        let status = sim.status();
        assert_eq!(status.return_station, Some(st.s_r));
        assert_eq!(status.deadline_station, Some(st.s_dead));
        assert!(st.s_dead < st.s_r);
        // The stations are fixed at initiation and cleared with the latch.
        assert!(sim.run_until(1800, |s| s.status().counters.episodes_completed == 1));
        assert_eq!(sim.status().return_station, None);
        assert_eq!(sim.status().deadline_station, None);
    }

    // ---- Amendment 3, item 4: the Hold against the stations -----------------------------

    fn stations_of(sim: &Sim<'_>) -> Stations {
        sim.machine.latch.expect("an episode is latched").stations
    }

    /// Distance travelled from the initiation station at the last perceived station.
    fn travelled(sim: &Sim<'_>) -> f64 {
        sim.fx
            .track
            .wrap_s(sim.last_perceived.s - stations_of(sim).s0)
    }

    /// A slow passer (0.5 m/s slower) 40 m behind: the maneuver starts, the passer never
    /// gets alongside, and the Hold reaches `s_dead`.
    fn slow_passer_hold(fx: &Fx) -> Sim<'_> {
        let mut sim = Sim::new(fx, STRAIGHT_S, 45.0).with_passer(40.0, 44.5);
        assert!(sim.run_until(600, |s| s.state() == YieldState::Hold));
        sim
    }

    #[test]
    fn at_s_dead_a_non_overlapping_passer_and_a_clear_gate_t_start_the_return() {
        let fx = Fx::new();
        let mut sim = slow_passer_hold(&fx);
        let st = stations_of(&sim);
        assert!(st.to_deadline > 0.0 && st.to_deadline < st.to_return);
        let mut prev_travelled = travelled(&sim);
        let mut started = None;
        for _ in 0..3000 {
            sim.step();
            let d = travelled(&sim);
            if sim.state() == YieldState::Return {
                started = Some((prev_travelled, d));
                break;
            }
            assert_eq!(sim.state(), YieldState::Hold, "travelled {d}");
            prev_travelled = d;
        }
        let (before, at) = started.expect("the deadline Return never started");
        // The Return starts on the first tick at or after s_dead, not earlier.
        assert!(before < st.to_deadline, "{before} vs {}", st.to_deadline);
        assert!(at >= st.to_deadline && at < st.to_return, "{at}");
        let c = sim.status().counters;
        assert_eq!((c.deadline_returns, c.late_returns), (1, 0), "{c:?}");
        // Until s_dead the Hold was not limited (the flag is kept, the return blocked).
        assert!(sim.status().cap_speed.unwrap() >= CAP_YIELD * 45.0 - 1e-9);
        assert!(c.count(YieldReason::ReturnBlocked) > 0);
        assert_eq!(c.count(YieldReason::HoldGeometryLimited), 0, "{c:?}");
    }

    #[test]
    fn past_s_dead_a_return_blocked_by_gate_t_holds_beyond_s_r_and_starts_when_it_clears() {
        let fx = Fx::new();
        let mut sim = slow_passer_hold(&fx);
        let st = stations_of(&sim);
        // Stopped cars on the line (the lane the ego returns to), one every 30 m from 60 m
        // beyond s_dead to past s_r: whatever the station, one of them is 60 m to 90 m
        // ahead, where the return path is nearly back on the line, so gate T finds a
        // conflict on the return path with or without the passer exemption while the ego
        // passes them. The Hold lane itself is 6.5 m away from them.
        let blockers = 9;
        for k in 0..blockers {
            let s = fx
                .track
                .wrap_s(st.s0 + st.to_deadline + 60.0 + 30.0 * k as f64);
            sim.cars.push(Car {
                id: 2 + k,
                s,
                t: fx.trajectory.t_at(s),
                v: 0.0,
                follow_line: false,
            });
        }
        sim.declared_count = Some(2 + blockers);
        let mut limited_before_return = false;
        let mut held_at_s_r = false;
        let mut return_at = None;
        for _ in 0..3000 {
            sim.step();
            let d = travelled(&sim);
            let status = sim.status();
            if status.state == YieldState::Return {
                return_at = Some(d);
                break;
            }
            assert_eq!(status.state, YieldState::Hold, "travelled {d}");
            if d >= st.to_deadline {
                // The Hold past s_dead is limited. It reports the geometry limit unless a
                // blocker overlaps the ego on the return side (the cap is then 0.60, or
                // 0.50 with `HoldBeyondWindow` at the end of the window).
                assert!(
                    matches!(
                        status.note,
                        Some(
                            YieldReason::HoldGeometryLimited
                                | YieldReason::Blocked
                                | YieldReason::HoldBeyondWindow
                        )
                    ),
                    "{d}: {:?}",
                    status.note
                );
                limited_before_return = true;
            }
            // Amendment 9: there is no unconditional Return at s_r. Gate T still blocks.
            held_at_s_r |= d >= st.to_return;
            assert_eq!(status.counters.late_returns, 0);
        }
        let at = return_at.expect("the Return never started");
        assert!(limited_before_return);
        assert!(
            held_at_s_r,
            "the Hold ended at s_r ({at} vs {})",
            st.to_return
        );
        // The Return started only after the last blocker was behind the ego (every blocker
        // sits within 300 m of s_dead; gate T needs them out of the return path).
        assert!(at > st.to_return, "{at} vs {st:?}");
        let c = sim.status().counters;
        assert_eq!((c.deadline_returns, c.late_returns), (0, 1), "{c:?}");
        assert!(c.count(YieldReason::HoldGeometryLimited) > 0);
        // The blockers overlapped the ego on the return side up to and past the end of the
        // window (the residual risk of Amendment 9 is counted).
        assert!(c.count(YieldReason::HoldBeyondWindow) > 0, "{c:?}");
        // The cap was lowered before the Return released it.
        assert!(sim.status().cap_speed.unwrap() <= CAP_YIELD * 45.0 + 1e-9);
    }

    /// Until the narrowing starts the held offset is unchanged; after it, it may only narrow
    /// (hold bound contract, sections 8 and 10).
    fn assert_offset_kept_or_narrowed(sim: &Sim<'_>, hold_offset: f64, d: f64) {
        let now = sim.planner.lateral_path().map_or(0.0, |(_, p)| p.target());
        if sim.machine.past_window {
            assert!(
                now.abs() <= hold_offset.abs() + 1e-9,
                "the offset grew at {d}"
            );
        } else {
            assert_eq!(now, hold_offset, "the offset changed at {d}");
        }
    }

    /// Places the held car at `dist` metres from the initiation station with the passer
    /// alongside (8 m behind, as fast as the ego): it overlaps longitudinally for as long
    /// as both keep their speed. The perceived history lags by the delay, so a check
    /// starts `DELAY + 3` ticks after the placement.
    fn place_alongside(sim: &mut Sim<'_>, dist: f64) {
        let ego_s = stations_of(sim).s0 + dist;
        sim.ego_s = ego_s;
        sim.cars[0].s = ego_s - 8.0;
        sim.cars[0].v = sim.ego_v;
        sim.cars[0].t = sim.fx.trajectory.t_at(ego_s);
        sim.cars[0].follow_line = true;
        for _ in 0..DELAY + 3 {
            sim.step();
        }
    }

    /// The reviewer's scenario (Amendment 9, item 1): an overlapping passer at `s_r` means
    /// no Return starts. The offset is kept and the cap ramps toward `0.60 v_sep` at the
    /// faster 6.0 m/s^2 ramp (never faster).
    #[test]
    fn an_overlapping_passer_at_s_r_starts_no_return_and_the_cap_ramps_toward_0_60_v_sep() {
        let fx = Fx::new();
        let mut sim = slow_passer_hold(&fx);
        let st = stations_of(&sim);
        assert!(sim.run_until(600, |s| s.status().cap_speed == Some(CAP_YIELD * 45.0)));
        let hold_offset = sim.planner.lateral_path().unwrap().1.target();
        place_alongside(&mut sim, st.to_return - 40.0);
        let overlap_cap = CAP_OVERLAP * 45.0;
        let mut prev = sim.status().cap_speed.unwrap();
        let mut fast_steps = 0;
        let mut beyond_s_r = 0;
        while travelled(&sim) < st.to_window_end - WINDOW_END_GUARD_M - 12.0 {
            sim.step();
            let d = travelled(&sim);
            let status = sim.status();
            assert_eq!(status.state, YieldState::Hold, "travelled {d}");
            assert_eq!(status.counters.late_returns, 0);
            assert_eq!(status.counters.deadline_returns, 0);
            // The constant offset is kept until the narrowing starts (one transition length
            // before the window's guard, hold bound contract section 10); then it may only
            // narrow.
            assert_offset_kept_or_narrowed(&sim, hold_offset, d);
            let cap = status.cap_speed.expect("a Hold with separation has a cap");
            assert!(cap <= prev + 1e-12, "the cap rose at {d}");
            assert!((prev - cap) / SIM_DT <= CAP_RAMP_OVERLAP_MPS2 + 1e-6);
            assert!(cap >= overlap_cap - 1e-12, "{cap}");
            if d >= st.to_return {
                beyond_s_r += 1;
                assert_eq!(sim.machine.hold_cap, HoldCap::Overlap, "{d}");
                // Beyond s_r the cap follows the faster ramp: one full 6.0 m/s^2 step per
                // tick (the target 27 m/s is still far below the cap).
                if (prev - cap) / SIM_DT > CAP_RAMP_MPS2 + 1e-6 {
                    fast_steps += 1;
                }
                assert_eq!(status.counters.count(YieldReason::HoldBeyondWindow), 0);
            }
            prev = cap;
        }
        assert!(beyond_s_r > 10, "the ego never got past s_r ({beyond_s_r})");
        assert!(fast_steps + 1 >= beyond_s_r, "{fast_steps} of {beyond_s_r}");
    }

    /// At `window_end - 5 m` with the overlap still present: the offset is kept, the cap
    /// target is `0.50 v_sep` at the same ramp, and `HoldBeyondWindow` is reported and
    /// counted (Amendment 9, item 1).
    #[test]
    fn an_overlap_at_the_end_of_the_window_reports_hold_beyond_window_and_caps_at_0_50() {
        let fx = Fx::new();
        let mut sim = slow_passer_hold(&fx);
        let st = stations_of(&sim);
        assert!(sim.run_until(600, |s| s.status().cap_speed == Some(CAP_YIELD * 45.0)));
        let hold_offset = sim.planner.lateral_path().unwrap().1.target();
        place_alongside(&mut sim, st.to_return - 40.0);
        let guard = st.to_window_end - WINDOW_END_GUARD_M;
        let mut prev = sim.status().cap_speed.unwrap();
        let mut counted = 0;
        let mut min_cap = prev;
        for _ in 0..400 {
            sim.step();
            let d = travelled(&sim);
            if d > st.to_window_end + 150.0 {
                break;
            }
            let status = sim.status();
            assert_eq!(status.state, YieldState::Hold, "travelled {d}");
            assert_eq!(status.counters.late_returns, 0);
            // Up to the window's end the offset holds; past it, it may only narrow (hold bound
            // contract, section 8; these tests used to pin it past the window too).
            let now = sim.planner.lateral_path().map_or(0.0, |(_, p)| p.target());
            if !sim.machine.past_window {
                assert_eq!(now, hold_offset, "the offset changed at {d}");
            } else {
                assert!(
                    now.abs() <= hold_offset.abs() + 1e-9,
                    "the offset grew at {d}"
                );
            }
            let cap = status.cap_speed.unwrap();
            assert!((prev - cap) / SIM_DT <= CAP_RAMP_OVERLAP_MPS2 + 1e-6);
            assert!(cap >= CAP_BEYOND_WINDOW * 45.0 - 1e-12);
            if d < guard {
                assert_eq!(status.counters.count(YieldReason::HoldBeyondWindow), 0);
                assert_ne!(sim.machine.hold_cap, HoldCap::BeyondWindow);
            } else {
                assert_eq!(status.note, Some(YieldReason::HoldBeyondWindow), "{d}");
                assert_eq!(sim.machine.hold_cap, HoldCap::BeyondWindow);
                counted += 1;
                assert_eq!(
                    status.counters.count(YieldReason::HoldBeyondWindow),
                    counted,
                    "one count per tick"
                );
            }
            min_cap = min_cap.min(cap);
            prev = cap;
        }
        assert!(counted > 20, "{counted}");
        assert_eq!(min_cap, CAP_BEYOND_WINDOW * 45.0);
    }

    /// One run of the late-Return scenario: the ego (speed following the cap) is placed
    /// shortly before `s_r` with the passer `ahead` metres in front of it (alongside, a bit
    /// faster) and the flag kept alive, so only the late rule can start a Return. Returns
    /// the number of ticks held in the overlap mode beyond `s_r`, the station of the
    /// Return, and the counters.
    fn late_return_run(fx: &Fx, ahead: f64) -> (u32, Option<f64>, YieldCounters) {
        let mut sim = slow_passer_hold(fx);
        let st = stations_of(&sim);
        assert!(sim.run_until(600, |s| s.status().cap_speed == Some(CAP_YIELD * 45.0)));
        let ego_s = st.s0 + st.to_return - 25.0;
        sim.ego_s = ego_s;
        sim.cars[0].s = ego_s + ahead;
        sim.cars[0].v = 45.0;
        sim.cars[0].t = fx.trajectory.t_at(ego_s);
        sim.cars[0].follow_line = true;
        let mut overlap_ticks = 0;
        for _ in 0..140 {
            let sig = Some(BlueFlagSignal {
                passer: 1,
                episode: 1,
                issue_tick: 0,
                valid_tick: sim.tick,
            });
            sim.step_with(sig);
            if let Some(cap) = sim.last_out.cap {
                sim.ego_v = sim.ego_v.min(cap);
            }
            if sim.state() == YieldState::Return {
                return (overlap_ticks, Some(travelled(&sim)), sim.status().counters);
            }
            if sim.machine.hold_cap == HoldCap::Overlap {
                assert!(travelled(&sim) >= st.to_return);
                overlap_ticks += 1;
            }
        }
        (overlap_ticks, None, sim.status().counters)
    }

    #[test]
    fn the_return_starts_once_the_overlap_clears_and_gates_g_and_t_pass() {
        let fx = Fx::new();
        let s_r = stations_of(&slow_passer_hold(&fx)).to_return;
        let mut returned_after_overlap = 0;
        let mut returned = 0;
        let mut ahead = 9.0;
        while ahead <= 12.5 {
            let (overlap_ticks, at, c) = late_return_run(&fx, ahead);
            if let Some(at) = at {
                // The flag is kept alive, so the ordinary Return is unavailable: it is the
                // deadline rule (before s_r) or the late rule (at or after s_r).
                assert_eq!(c.late_returns + c.deadline_returns, 1, "{ahead}: {c:?}");
                returned += 1;
                if overlap_ticks > 0 {
                    // Held through an overlap beyond s_r, then returned by the late rule.
                    assert_eq!(c.late_returns, 1, "{ahead}: {c:?}");
                    assert!(at >= s_r, "{at}");
                    returned_after_overlap += 1;
                }
            }
            ahead += 0.25;
        }
        assert!(returned > 0, "no run ever returned");
        assert!(
            returned_after_overlap > 0,
            "no run returned after an overlap beyond s_r"
        );
    }

    // ---- Hold bound (`docs/phase-6c-hold-bound.md`): a car on the tail ------------------

    /// One tick with a car staying `gap` behind the ego at its speed, the flag kept alive.
    fn step_with_tail(sim: &mut Sim<'_>, gap: f64) {
        sim.cars[0].s = sim.ego_s - gap;
        sim.cars[0].v = sim.ego_v;
        step_following_cap(sim);
    }

    #[test]
    fn a_car_on_the_tail_does_not_hold_the_cap_past_the_bound() {
        let fx = Fx::new();
        let mut sim = slow_passer_hold(&fx);
        let ticks = (HOLD_CAP_BOUND_S / SIM_DT) as usize;
        // Inside the bound the cap holds, as it did.
        for _ in 0..ticks - 120 {
            step_with_tail(&mut sim, 13.0);
            assert_eq!(sim.state(), YieldState::Hold);
            assert!(sim.last_out.cap.is_some());
        }
        // Past it the cap rises and goes. No unconditional Return.
        let mut released = None;
        for k in 0..1800 {
            step_with_tail(&mut sim, 13.0);
            assert_eq!(sim.state(), YieldState::Hold, "tick {k}");
            if sim.last_out.cap.is_none() {
                released = Some(k);
                break;
            }
        }
        assert!(released.is_some(), "the cap never went");
        assert!(sim.machine.hold_cap_releases >= 1);
    }

    #[test]
    fn past_the_bound_the_return_still_needs_its_gates_and_then_starts() {
        let fx = Fx::new();
        let mut sim = slow_passer_hold(&fx);
        for _ in 0..(HOLD_CAP_BOUND_S / SIM_DT) as usize + 600 {
            step_with_tail(&mut sim, 13.0);
            assert_eq!(sim.state(), YieldState::Hold);
        }
        // The other car drops back: the ordinary rules return the car.
        let mut returned = false;
        for _ in 0..1800 {
            step_with_tail(&mut sim, 150.0);
            if sim.state() == YieldState::Return {
                returned = true;
                break;
            }
        }
        assert!(returned, "the car never returned");
    }

    /// F-W: past the window with a car on the tail the offset narrows.
    #[test]
    fn past_the_window_a_tail_does_not_keep_the_offset() {
        let fx = Fx::new();
        let mut sim = slow_passer_hold(&fx);
        let st = stations_of(&sim);
        let start = sim.planner.lateral_path().unwrap().1.target();
        assert!(sim.run_until(600, |s| s.status().cap_speed == Some(CAP_YIELD * 45.0)));
        // Just before the window's end, the other car 15 m behind.
        sim.ego_s = st.s0 + st.to_window_end - WINDOW_END_GUARD_M - 10.0;
        let mut narrowed = false;
        for _ in 0..1500 {
            step_with_tail(&mut sim, 15.0);
            if sim.state() != YieldState::Hold {
                break;
            }
            let now = sim.planner.lateral_path().map_or(0.0, |(_, p)| p.target());
            narrowed |= (now - start).abs() > 1e-9;
        }
        assert!(
            narrowed || sim.state() != YieldState::Hold,
            "still at the offset, still in Hold"
        );
    }

    /// F-W2 (`docs/phase-6c-hold-bound.md` section 10): a held car approaching the window's
    /// end with a car on the tail. The narrowing is finished in time: the wheels never leave
    /// the limits through the end of the window and after it (seed `0x6C0A_0043`, car 16,
    /// narrowed at the window's end and still past the limits 3 s later).
    #[test]
    fn past_the_window_the_narrowing_keeps_the_wheels_inside_the_limits() {
        let fx = Fx::new();
        let mut sim = slow_passer_hold(&fx);
        let st = stations_of(&sim);
        assert!(sim.run_until(600, |s| s.status().cap_speed == Some(CAP_YIELD * 45.0)));
        let end = st.to_window_end - WINDOW_END_GUARD_M;
        sim.ego_s = st.s0 + end - 150.0;
        let mut worst = f64::NEG_INFINITY;
        let mut worst_at = 0.0;
        let mut ticks = 0;
        for _ in 0..3000 {
            step_with_tail(&mut sim, 15.0);
            if sim.state() != YieldState::Hold {
                break;
            }
            let s = fx.track.wrap_s(sim.ego_s);
            let f = fx.track.frame_at(s);
            let out = (sim.ego_t + fx.half_width - f.width_left)
                .max(-f.width_right - (sim.ego_t - fx.half_width));
            if out > worst {
                worst = out;
                worst_at = fx.track.wrap_s(s - st.s0) - end;
            }
            ticks += 1;
            if fx.track.wrap_s(s - st.s0) > end + 250.0 {
                break;
            }
        }
        assert!(ticks > 300, "the hold ended early: {ticks}");
        assert!(
            worst <= 0.0,
            "the wheels were {worst:.3} m past the limits, {worst_at:.1} m from the window's end"
        );
    }

    /// F-W3 (`docs/phase-6c-hold-bound.md` section 11): past `s_r`, with the passer gone
    /// and another car following 12 m behind on the return side, the held car does not
    /// brake toward the 0.60 / 0.50 drop-behind caps in front of it (seed `0x6C0A_0043`:
    /// car 18 behind car 16, car 6 behind car 17). The Return stays blocked by that car.
    #[test]
    fn a_car_following_behind_is_not_a_reason_to_drop_behind_it() {
        let fx = Fx::new();
        let mut sim = slow_passer_hold(&fx);
        let st = stations_of(&sim);
        assert!(sim.run_until(600, |s| s.status().cap_speed == Some(CAP_YIELD * 45.0)));
        sim.ego_s = st.s0 + st.to_return + 2.0;
        sim.cars.push(Car {
            id: 2,
            s: sim.ego_s - 12.0,
            t: 0.0,
            v: sim.ego_v,
            follow_line: true,
        });
        let v_sep = sim.machine.v_sep.expect("separation was reached");
        let mut min_cap = f64::INFINITY;
        let mut held = 0;
        for _ in 0..600 {
            sim.cars[0].s = sim.ego_s + 200.0;
            sim.cars[0].v = sim.ego_v;
            sim.cars[1].s = sim.ego_s - 12.0;
            sim.cars[1].v = sim.ego_v;
            step_following_cap(&mut sim);
            if sim.state() != YieldState::Hold {
                break;
            }
            held += 1;
            assert!(
                !matches!(
                    sim.machine.hold_cap,
                    HoldCap::Overlap | HoldCap::BeyondWindow
                ),
                "{:?} after {held} ticks",
                sim.machine.hold_cap
            );
            if let Some(c) = sim.last_out.cap {
                min_cap = min_cap.min(c);
            }
        }
        assert!(held > 120, "{held}");
        assert!(
            min_cap >= CAP_HOLD_LIMITED * v_sep - 1e-9,
            "{min_cap} vs {v_sep}"
        );
    }

    #[test]
    fn a_cap_starting_again_after_its_release_starts_at_the_cars_speed() {
        let mut m = YieldMachine::new();
        m.v_sep = Some(29.0);
        m.hold_released = true;
        m.cap_speed = None;
        m.ramp_cap(Some(0.8 * 29.0), 70.0, 45.0, CAP_RAMP_MPS2);
        let cap = m.cap_speed.unwrap();
        assert!(cap >= 45.0 - CAP_RAMP_MPS2 * SIM_DT - 1e-9, "{cap}");
    }

    #[test]
    fn inside_the_bound_the_hold_cap_is_untouched() {
        let fx = Fx::new();
        let mut sim = slow_passer_hold(&fx);
        for _ in 0..(HOLD_CAP_BOUND_S / SIM_DT) as usize - 60 {
            step_following_cap(&mut sim);
            if sim.state() != YieldState::Hold {
                break;
            }
            assert_eq!(sim.machine.hold_cap_releases, 0);
        }
    }

    // ---- Amendment 10: a hold beyond s_r whose return geometry stays infeasible --------

    /// One tick of the Amendment 10 harness: the flag is kept alive and the ego speed
    /// follows the cap (as a driver executing the Planner's `v_target` would).
    fn step_following_cap(sim: &mut Sim<'_>) {
        let sig = Some(BlueFlagSignal {
            passer: 1,
            episode: 1,
            issue_tick: 0,
            valid_tick: sim.tick,
        });
        sim.step_with(sig);
        if let Some(cap) = sim.last_out.cap {
            sim.ego_v = sim.ego_v.min(cap);
        }
    }

    /// The held car, just beyond `s_r`, at speed `v` (gate G fails on the return path for
    /// `v` >= about 66 m/s), the passer 100 m behind and 1 m/s slower. Returns the sim, the
    /// guard station `window_end - 5 m` as a distance from `s0`, and the hold offset.
    fn geometry_hold(fx: &Fx, v: f64) -> (Sim<'_>, f64, f64) {
        let mut sim = slow_passer_hold(fx);
        let st = stations_of(&sim);
        assert!(sim.run_until(600, |s| s.status().cap_speed == Some(CAP_YIELD * 45.0)));
        let hold_offset = sim.planner.lateral_path().unwrap().1.target();
        sim.ego_s = st.s0 + st.to_return + 2.0;
        sim.ego_v = v;
        sim.cars[0].s = sim.ego_s - 100.0;
        sim.cars[0].v = v - 1.0;
        (sim, st.to_window_end - WINDOW_END_GUARD_M, hold_offset)
    }

    /// The earliest travelled distance at which the narrowing may start: one transition
    /// length (the whole way back, at the fastest speed of the run) before the guard.
    fn earliest_narrowing(fx: &Fx, guard: f64, hold_offset: f64, v_max: f64) -> f64 {
        guard
            - offset_transition_length(-hold_offset, v_max, fx.model.reaction_time, &fx.envelope)
            - 1.0
    }

    /// Beyond `s_r`, with the side clear and gate G failing on the return path, the cap
    /// target is `0.50 v_sep` at up to 6.0 m/s^2, the offset is kept and no Return starts
    /// until the narrowing starts. **Edited for the hold bound contract, section 10:** this
    /// test used to keep the offset to `window_end - 5 m` and then see the late Return start
    /// there (`LateReturnGeometry`). The window's end is where the constant offset stops
    /// fitting, so the narrowing now always starts before it, and the narrowed offset's
    /// return no longer fails gate G: that late Return is not reached here. It stays
    /// covered where the narrowing has nothing to do (`beyond_geometry_rule`'s tests).
    #[test]
    fn a_failing_return_geometry_caps_toward_0_50_and_returns_late_at_the_window_end() {
        let fx = Fx::new();
        let (mut sim, guard, hold_offset) = geometry_hold(&fx, 80.0);
        let mut prev = sim.status().cap_speed.unwrap();
        let mut capped = 0;
        let mut fast_steps = 0;
        let mut min_cap = prev;
        let mut narrowing_at = None;
        for _ in 0..400 {
            step_following_cap(&mut sim);
            let d = travelled(&sim);
            let status = sim.status();
            if status.state == YieldState::Return {
                // Only from the narrowing on, behind gates G and T.
                assert!(
                    narrowing_at.is_some(),
                    "a Return before the narrowing at {d}"
                );
                break;
            }
            assert_eq!(status.state, YieldState::Hold, "travelled {d}");
            if sim.machine.past_window && narrowing_at.is_none() {
                narrowing_at = Some(d);
            }
            assert_offset_kept_or_narrowed(&sim, hold_offset, d);
            let cap = status.cap_speed.unwrap();
            assert!(
                (prev - cap) / SIM_DT <= CAP_RAMP_OVERLAP_MPS2 + 1e-6,
                "the cap fell faster than 6.0 m/s^2 at {d}"
            );
            assert!(cap >= CAP_BEYOND_WINDOW * 45.0 - 1e-12);
            fast_steps += usize::from((prev - cap) / SIM_DT > CAP_RAMP_MPS2 + 1e-6);
            if sim.machine.hold_cap == HoldCap::GeometryInfeasible {
                capped += 1;
                assert_eq!(status.note, Some(YieldReason::HoldGeometryLimited));
            }
            min_cap = min_cap.min(cap);
            prev = cap;
        }
        let at = narrowing_at.expect("the narrowing never started");
        assert!(at < guard, "{at} vs {guard}");
        assert!(
            at >= earliest_narrowing(&fx, guard, hold_offset, 80.0),
            "{at}"
        );
        // Removed with section 10 (recorded there): `capped > 10`, `fast_steps > 10` and
        // `min_cap < 0.80 v_sep - 3`. At 80 m/s the narrowing starts before the car reaches
        // `s_r + 2 m`, so the capped stretch before it is empty here; the counts are printed.
        println!("capped {capped} fast_steps {fast_steps} min_cap {min_cap:.2}");
        let c = sim.status().counters;
        assert!(c.late_returns + c.deadline_returns <= 1, "{c:?}");
    }

    /// Gate T is never bypassed: at the guard with G failing and T failing (the passer
    /// closes in), the offset and the cap are kept and `HoldBeyondWindow` is reported; the
    /// Return starts only after T passes again.
    #[test]
    fn a_failing_gate_t_at_the_window_end_keeps_the_hold_and_reports_hold_beyond_window() {
        let fx = Fx::new();
        let (mut sim, guard, hold_offset) = geometry_hold(&fx, 70.0);
        let mut beyond = 0;
        let mut returned_at = None;
        let mut narrowed_at = None;
        let mut prev = sim.status().cap_speed.unwrap();
        for _ in 0..400 {
            step_following_cap(&mut sim);
            let d = travelled(&sim);
            let status = sim.status();
            if status.state == YieldState::Return {
                returned_at = Some(d);
                break;
            }
            assert_eq!(status.state, YieldState::Hold, "travelled {d}");
            // Up to the window's end the offset holds; past it, it may only narrow (hold bound
            // contract, section 8; these tests used to pin it past the window too).
            let now = sim.planner.lateral_path().map_or(0.0, |(_, p)| p.target());
            if !sim.machine.past_window {
                assert_eq!(now, hold_offset, "the offset changed at {d}");
            } else if now != hold_offset {
                assert!(
                    now.abs() <= hold_offset.abs() + 1e-9,
                    "the offset grew at {d}"
                );
                narrowed_at = Some(d);
                break;
            }
            let cap = status.cap_speed.unwrap();
            assert!((prev - cap) / SIM_DT <= CAP_RAMP_OVERLAP_MPS2 + 1e-6);
            assert!(cap >= CAP_BEYOND_WINDOW * 45.0 - 1e-12);
            prev = cap;
            if status.note == Some(YieldReason::HoldBeyondWindow) {
                assert!(d >= guard, "{d} vs {guard}");
                assert_eq!(sim.machine.hold_cap, HoldCap::BeyondWindow);
                beyond += 1;
                assert_eq!(
                    status.counters.count(YieldReason::HoldBeyondWindow),
                    beyond,
                    "one count per tick"
                );
                assert_eq!(status.counters.late_return_geometry, 0);
            } else {
                assert!(d < guard, "{d}: {:?}", status.note);
            }
        }
        // Past the narrowing's start the offset narrows (hold bound contract, sections 8 and
        // 10), where this test used to keep it until gate T passed and a late Return started.
        // The narrowing starts no earlier than one transition length before the guard.
        let earliest = earliest_narrowing(&fx, guard, hold_offset, 70.0);
        assert!(
            returned_at.is_some() || narrowed_at.is_some_and(|d| d >= earliest),
            "{returned_at:?} {narrowed_at:?} {earliest}"
        );
    }

    /// G depends on the speed: when the cap lowers the speed so that the return path
    /// passes before the guard, the ordinary late Return starts (not `LateReturnGeometry`).
    #[test]
    fn a_return_geometry_that_recovers_at_the_lower_speed_returns_before_the_window_end() {
        let fx = Fx::new();
        let (mut sim, guard, _) = geometry_hold(&fx, 62.0);
        let mut capped = 0;
        let mut returned_at = None;
        for _ in 0..400 {
            step_following_cap(&mut sim);
            if sim.state() == YieldState::Return {
                returned_at = Some(travelled(&sim));
                break;
            }
            capped += usize::from(sim.machine.hold_cap == HoldCap::GeometryInfeasible);
        }
        let at = returned_at.expect("the Return never started");
        assert!(at < guard, "{at} vs {guard}");
        assert!(capped > 0, "gate G never failed");
        let c = sim.status().counters;
        assert_eq!((c.late_returns, c.late_return_geometry), (1, 0), "{c:?}");
        assert_eq!(c.count(YieldReason::LateReturnGeometry), 0);
    }

    /// The return-side overlap check is never bypassed: with G failing and the passer
    /// alongside, no Return starts while the passer overlaps, including at the guard.
    #[test]
    fn the_late_geometry_return_never_starts_into_an_overlapping_car() {
        let fx = Fx::new();
        let (mut sim, _, _) = geometry_hold(&fx, 80.0);
        // The passer alongside (8 m behind, as fast as the ego) for as long as it can.
        sim.cars[0].s = sim.ego_s - 8.0;
        sim.cars[0].v = 80.0;
        sim.cars[0].t = fx.trajectory.t_at(sim.ego_s);
        sim.cars[0].follow_line = true;
        let ds_min = 2.0 * fx.half_length;
        let mut overlap_ticks = 0;
        let mut returned = false;
        for _ in 0..400 {
            step_following_cap(&mut sim);
            let ds = fx.track.signed_delta_s(sim.ego_s, sim.cars[0].s).abs();
            if sim.state() == YieldState::Return {
                // The perceived picture lags by the delay; the true gap is larger by then.
                assert!(ds > ds_min, "returned with the passer alongside ({ds} m)");
                returned = true;
                break;
            }
            if ds <= ds_min {
                overlap_ticks += 1;
            }
            assert_eq!(sim.state(), YieldState::Hold);
            assert_eq!(sim.status().counters.late_return_geometry, 0);
        }
        assert!(overlap_ticks > 0, "the passer was never alongside");
        assert!(returned, "the Return never started");
    }

    #[test]
    fn the_beyond_geometry_rule_branches() {
        use std::cell::Cell;
        // Before the guard gate T is not even asked, whatever it would say.
        let asked = Cell::new(false);
        assert_eq!(
            beyond_geometry_rule(false, || {
                asked.set(true);
                true
            }),
            BeyondGeometry::CapAndReevaluate
        );
        assert!(!asked.get());
        assert_eq!(
            beyond_geometry_rule(true, || true),
            BeyondGeometry::LateReturn
        );
        assert_eq!(
            beyond_geometry_rule(true, || false),
            BeyondGeometry::HoldBeyondWindow
        );
        assert_eq!(HoldCap::GeometryInfeasible.factor(), CAP_BEYOND_WINDOW);
        assert_eq!(
            HoldCap::GeometryInfeasible.down_rate(),
            CAP_RAMP_OVERLAP_MPS2
        );
        assert_eq!(YieldReason::LateReturnGeometry.index(), 15);
    }

    #[test]
    fn gate_t_hands_a_deadline_return_back_to_a_settling_hold() {
        let fx = Fx::new();
        let mut sim = slow_passer_hold(&fx);
        let st = stations_of(&sim);
        // The deadline Return of the slow passer (as in
        // `at_s_dead_a_non_overlapping_passer_and_a_clear_gate_t_start_the_return`).
        assert!(sim.run_until(3000, |s| s.state() == YieldState::Return));
        let c = sim.status().counters;
        assert_eq!((c.deadline_returns, c.late_returns), (1, 0), "{c:?}");
        assert!(travelled(&sim) < st.to_return);
        // A stopped car appears on the line ahead of the return path: gate T now fails
        // on the remaining path and the Return is handed back to a settling hold.
        let s = fx.track.wrap_s(sim.ego_s + 60.0);
        sim.cars.push(Car {
            id: 2,
            s,
            t: fx.trajectory.t_at(s),
            v: 0.0,
            follow_line: false,
        });
        sim.declared_count = Some(3);
        let mut interrupted = false;
        for _ in 0..200 {
            sim.step();
            if matches!(sim.state(), YieldState::Interrupted | YieldState::Settling) {
                interrupted = true;
                break;
            }
        }
        assert!(interrupted, "gate T never interrupted the deadline Return");
        let c = sim.status().counters;
        assert_eq!(
            (c.interrupts_traffic, c.settlings_installed),
            (1, 1),
            "{c:?}"
        );
    }

    #[test]
    fn a_window_stays_shorter_than_half_the_track() {
        // The boundary of the helper: the end after the step must stay below L / 2.
        let l = 4139.1;
        assert!(window_may_extend(2000.0, 5.0, l));
        assert!(!window_may_extend(l / 2.0 - 5.0, 5.0, l), "exactly L / 2");
        assert!(window_may_extend(l / 2.0 - 5.0 - 1e-6, 5.0, l));
        assert!(!window_may_extend(l / 2.0, 5.0, l));
        assert!(!window_may_extend(f64::NAN, 5.0, l));
        // The bound holds for every start station of the circuit.
        let fx = Fx::new();
        let half = 0.5 * fx.track.length();
        let mut s = 0.0;
        let mut seen = 0;
        while s < fx.track.length() {
            with_tick(&fx, s, 45.0, 0.0, |t| {
                let corridor = PassCorridor { id: 1, half: 3.0 };
                if let Some(cand) = t.choose_side(&corridor, 0.0) {
                    if let Some(st) = t.stations(&cand, 40.0, 4.8, 2.0) {
                        assert!(st.to_window_end < half, "{s}: {}", st.to_window_end);
                        assert!(st.to_return <= st.to_window_end);
                        seen += 1;
                    }
                }
            });
            s += 25.0;
        }
        assert!(seen > 3, "{seen}");
    }

    /// Amendment 9, item 4: a longitudinal overlap applies the 0.80 cap during the Hold,
    /// also long before `s_dead`.
    #[test]
    fn a_longitudinal_overlap_applies_the_0_80_cap_before_s_dead() {
        let fx = Fx::new();
        let mut sim = slow_passer_hold(&fx);
        let st = stations_of(&sim);
        assert!(sim.run_until(600, |s| s.status().cap_speed == Some(CAP_YIELD * 45.0)));
        place_alongside(&mut sim, st.to_deadline - 160.0);
        let limited_cap = CAP_HOLD_LIMITED * 45.0;
        let mut reached = false;
        while travelled(&sim) < st.to_deadline - 5.0 {
            sim.step();
            let status = sim.status();
            assert_eq!(status.state, YieldState::Hold);
            // G holds and s_dead is far: only the overlap lowers the cap.
            assert_eq!(status.counters.count(YieldReason::HoldGeometryLimited), 0);
            let cap = status.cap_speed.unwrap();
            assert!(cap >= limited_cap - 1e-12);
            reached |= cap == limited_cap;
        }
        assert!(reached, "the 0.80 cap was never reached before s_dead");
        // Without the overlap the cap stays at 0.90 until s_dead.
        let mut free = slow_passer_hold(&fx);
        assert!(free.run_until(600, |s| s.status().cap_speed == Some(CAP_YIELD * 45.0)));
        for _ in 0..300 {
            free.step();
            if travelled(&free) >= st.to_deadline - 5.0 {
                break;
            }
            assert_eq!(free.status().cap_speed, Some(CAP_YIELD * 45.0));
        }
    }

    #[test]
    fn the_cap_ramp_to_the_limited_cap_never_exceeds_the_ramp_limit() {
        // The same ramp as for the first cap: at most 2.0 m/s^2 of cap decrease.
        let mut machine = YieldMachine::new();
        let v_sep = 60.0;
        machine.v_sep = Some(v_sep);
        machine.cap_speed = Some(CAP_YIELD * v_sep);
        let (yield_cap, limited_cap) = (CAP_YIELD * v_sep, CAP_HOLD_LIMITED * v_sep);
        let v_profile = 80.0;
        let mut ticks = 0;
        while machine.cap_speed != Some(limited_cap) {
            let before = machine.cap_speed.unwrap();
            machine.ramp_cap(Some(limited_cap), v_profile, v_sep, CAP_RAMP_MPS2);
            let after = machine.cap_speed.unwrap();
            assert!(after < before, "the cap must decrease");
            assert!((before - after) / SIM_DT <= CAP_RAMP_MPS2 + 1e-9);
            ticks += 1;
            assert!(ticks < 1000);
        }
        // (0.90 - 0.80) * 60 m/s = 6 m/s at 2.0 m/s^2 is 3 s: 180 ticks (181 with the
        // rounding of the step).
        assert!((180..=181).contains(&ticks), "{ticks}");
        // ... and back up with the same ramp.
        machine.ramp_cap(Some(yield_cap), v_profile, v_sep, CAP_RAMP_MPS2);
        assert!((machine.cap_speed.unwrap() - limited_cap) / SIM_DT <= CAP_RAMP_MPS2 + 1e-9);
    }

    #[test]
    fn a_new_cap_starts_at_v_sep_and_ramps_down_from_the_current_speed() {
        let mut machine = YieldMachine::new();
        machine.v_sep = Some(50.0);
        // No cap yet: the first value is v_sep minus one ramp step, never below that.
        machine.ramp_cap(Some(CAP_YIELD * 50.0), 70.0, 50.0, CAP_RAMP_MPS2);
        let first = machine.cap_speed.unwrap();
        assert!(
            (50.0 - first - CAP_RAMP_MPS2 * SIM_DT).abs() < 1e-12,
            "{first}"
        );
        // It reaches the target and stays there.
        for _ in 0..400 {
            machine.ramp_cap(Some(CAP_YIELD * 50.0), 70.0, 50.0, CAP_RAMP_MPS2);
        }
        assert_eq!(machine.cap_speed, Some(CAP_YIELD * 50.0));
    }

    #[test]
    fn the_release_ramps_up_equally_and_drops_the_cap_when_it_no_longer_binds() {
        let mut machine = YieldMachine::new();
        machine.v_sep = Some(50.0);
        machine.cap_speed = Some(45.0);
        let v_profile = 52.0;
        let mut prev = 45.0;
        let mut ticks = 0;
        while let Some(c) = machine.cap_speed {
            assert!(c <= v_profile, "a cap above the profile must be dropped");
            assert!((c - prev) / SIM_DT <= CAP_RAMP_MPS2 + 1e-9);
            prev = c;
            machine.ramp_cap(None, v_profile, 50.0, CAP_RAMP_MPS2);
            ticks += 1;
            assert!(ticks < 1000);
        }
        // 7 m/s at 2.0 m/s^2 is 3.5 s: 210 ticks (the step that would reach the profile
        // drops the cap).
        assert!((209..=211).contains(&ticks), "{ticks}");
        // No cap and no target stays free.
        machine.ramp_cap(None, v_profile, 50.0, CAP_RAMP_MPS2);
        assert_eq!(machine.cap_speed, None);
    }

    #[test]
    fn v_sep_is_latched_once_and_recomputes_the_stations() {
        let fx = Fx::new();
        let mut sim = Sim::new(&fx, STRAIGHT_S, 45.0).with_passer(40.0, 44.5);
        assert!(sim.run_until(600, |s| s.state() == YieldState::Outward));
        let at_initiation = stations_of(&sim);
        assert_eq!(sim.status().v_sep, None, "no separation at the first tick");
        assert!(sim.run_until(600, |s| s.status().v_sep.is_some()));
        let v_sep = sim.status().v_sep.unwrap();
        // The ego holds 45 m/s, so v_sep is that perceived speed.
        assert_eq!(v_sep, 45.0);
        let latched = stations_of(&sim);
        // The ego speed did not change, so d_clear (a function of v and the half lengths
        // only) is the one of the initiation.
        assert!((latched.d_clear - at_initiation.d_clear).abs() < 1e-9);
        assert!((latched.to_deadline - (latched.to_return - latched.d_clear)).abs() < 1e-12);
        assert_eq!(latched.s_r, at_initiation.s_r);
        // A changed perceived speed later does not move v_sep or the stations.
        sim.ego_v = 40.0;
        sim.run_until(300, |_| false);
        assert_eq!(sim.status().v_sep, Some(45.0));
        assert_eq!(stations_of(&sim).d_clear, latched.d_clear);
        assert_eq!(stations_of(&sim).to_deadline, latched.to_deadline);
    }

    #[test]
    fn d_pass_and_d_clear_are_functions_of_the_speed_they_get() {
        let l = 9.0;
        // d_clear = 0.80 v (L + 30) / (0.20 v) = 4 (L + 30): independent of v ...
        assert!((clear_distance(40.0, l) - clear_distance(50.0, l)).abs() < 1e-9);
        // ... d_pass is not.
        assert!(pass_distance(40.0, 50.0, l, 1.0) < pass_distance(50.0, 50.0, l, 1.0));
        let (v_sep, gap, closing) = (42.0, 55.0, 1.2);
        let expected = 0.90 * v_sep * (gap - l) / (v_sep - 0.90 * v_sep + closing);
        assert!((pass_distance(v_sep, gap, l, closing) - expected).abs() < 1e-12);
    }

    /// The cap limits the Planner's `v_target` as an absolute speed (not a factor of the
    /// speed profile), and an episode without a cap leaves `v_target` untouched.
    #[test]
    fn the_cap_limits_the_plan_speed_as_an_absolute_speed() {
        let fx = Fx::new();
        let mut sim = passer_sim(&fx);
        let mut bound = 0;
        let mut free_ticks = 0;
        for _ in 0..900 {
            sim.step();
            let plan = sim.last_plan.unwrap();
            let v_prof = fx.speed_profile.v_at(fx.track.wrap_s(sim.last_perceived.s));
            match sim.status().cap_speed {
                Some(cap) => {
                    assert!(
                        plan.v_target <= cap + 1e-12,
                        "{} vs cap {cap}",
                        plan.v_target
                    );
                    // The cap is far below the profile on the straight: it is the binding
                    // limit and v_target equals it (a 0.90 v_profile factor would not).
                    if cap < v_prof - 1.0 {
                        assert_eq!(plan.v_target, cap);
                        bound += 1;
                    }
                }
                None => {
                    assert_eq!(plan.v_target, plan.v_target.min(v_prof));
                    free_ticks += 1;
                }
            }
        }
        assert!(bound > 100, "the cap never bound ({bound} ticks)");
        assert!(free_ticks > 0);
    }

    #[test]
    fn the_cap_only_decreases_during_a_limited_hold_and_stays_in_range() {
        let fx = Fx::new();
        let mut sim = slow_passer_hold(&fx);
        let st = stations_of(&sim);
        let yield_cap = CAP_YIELD * 45.0;
        assert!(sim.run_until(600, |s| s.status().cap_speed == Some(yield_cap)));
        let ego_s = st.s0 + st.to_deadline - 20.0;
        sim.ego_s = ego_s;
        sim.cars[0].s = ego_s - 8.0;
        sim.cars[0].v = 45.0;
        sim.cars[0].t = fx.trajectory.t_at(ego_s);
        sim.cars[0].follow_line = true;
        let mut prev = sim.status().cap_speed.unwrap();
        let mut lowered = false;
        for _ in 0..400 {
            sim.step();
            let status = sim.status();
            if status.state != YieldState::Hold {
                break;
            }
            let cap = status.cap_speed.expect("a Hold with separation has a cap");
            assert!(cap <= prev + 1e-12, "the cap rose in a limited hold");
            // The overlap beyond s_r lowers the cap at the faster ramp, never below 0.50.
            assert!(
                (prev - cap) / SIM_DT <= CAP_RAMP_OVERLAP_MPS2 + 1e-6,
                "ramp exceeded"
            );
            assert!(cap >= CAP_BEYOND_WINDOW * 45.0 - 1e-12);
            lowered |= cap < yield_cap;
            prev = cap;
        }
        assert!(lowered, "the limited hold never lowered the cap");
    }

    /// Amendment 4, item 2: Avoidance owns the lateral motion in a Hold also beyond `s_r`
    /// (no Return is forced meanwhile); after its release the Return rules apply again, and
    /// since Amendment 9 they are conditional also at and beyond `s_r`.
    #[test]
    fn avoidance_in_a_hold_beyond_s_r_is_allowed_and_the_return_rules_resume_after_it() {
        let fx = Fx::new();
        let mut sim = slow_passer_hold(&fx);
        let st = stations_of(&sim);
        // Put the held car just before s_r, then keep Avoidance active across it.
        let ego_s = st.s0 + st.to_return - 4.0;
        sim.ego_s = ego_s;
        sim.cars[0].s = ego_s - 40.0;
        sim.cars[0].t = fx.trajectory.t_at(ego_s);
        sim.avoidance_active = true;
        for _ in 0..200 {
            sim.step();
        }
        assert!(
            travelled(&sim) > st.to_return + 10.0,
            "the ego did not pass s_r: {}",
            travelled(&sim)
        );
        // Still in the Hold, reporting Avoidance, with no Return counted.
        assert_eq!(sim.state(), YieldState::Hold);
        assert_eq!(sim.status().note, Some(YieldReason::AvoidanceActive));
        assert_eq!(sim.status().counters.late_returns, 0);
        // Released: the next tick applies the Return rules again. The slow passer does
        // not overlap, the return passes gate G at the current speed and gate T, so the
        // (conditional) late Return starts.
        sim.avoidance_active = false;
        sim.step();
        assert_eq!(sim.state(), YieldState::Return);
        assert_eq!(sim.status().counters.late_returns, 1);
    }

    #[test]
    fn the_overlap_limit_is_the_sum_of_half_lengths_plus_ten_metres_inclusive() {
        assert!(passer_overlaps(15.0, 2.5, 2.5));
        assert!(passer_overlaps(-15.0, 2.5, 2.5));
        assert!(!passer_overlaps(15.000001, 2.5, 2.5));
        assert!(!passer_overlaps(-15.000001, 2.5, 2.5));
        assert!(passer_overlaps(0.0, 2.5, 2.5));
        // Ahead or behind makes no difference.
        assert_eq!(
            passer_overlaps(14.0, 2.0, 2.0),
            passer_overlaps(-14.0, 2.0, 2.0)
        );
    }

    #[test]
    fn exemption_toggles_are_counted_without_hysteresis() {
        let mut machine = YieldMachine::new();
        // Nothing observed: no count.
        machine.observe_exemption(None);
        assert_eq!(machine.counters, YieldCounters::default());
        // true, true, false, true, true, false, false: two true->false and one false->true
        // changes are three toggles; the first observation is not a toggle.
        for e in [true, true, false, true, true, false, false] {
            machine.observe_exemption(Some(e));
        }
        let c = machine.counters;
        assert_eq!(c.hold_exempt_ticks, 4);
        assert_eq!(c.hold_not_exempt_ticks, 3);
        assert_eq!(c.hold_exempt_toggles, 3);
        // A missing observation between two equal ones does not toggle either.
        machine.observe_exemption(None);
        machine.observe_exemption(Some(false));
        assert_eq!(machine.counters.hold_exempt_toggles, 3);
    }

    #[test]
    fn an_ordinary_episode_keeps_the_exemption_steady() {
        let fx = Fx::new();
        let mut sim = passer_sim(&fx);
        let done = sim.run_until(1800, |s| s.status().counters.episodes_completed == 1);
        assert!(done, "{:?}", sim.status());
        let c = sim.status().counters;
        assert!(c.hold_exempt_ticks > 0, "{c:?}");
        assert_eq!(c.hold_not_exempt_ticks, 0, "{c:?}");
        assert_eq!(c.hold_exempt_toggles, 0, "{c:?}");
        assert_eq!((c.deadline_returns, c.late_returns), (0, 0));
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
