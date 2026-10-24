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
//! - Pass corridor: the passer's snapshot `t` plus or minus the sum of the projected
//!   half widths and 1 m ([`PassCorridor::around`]). A side's offset is the smallest
//!   (largest) constant offset that puts the ego path outside the corridor at the
//!   stations where the maneuver starts, ends its transition and ends its probe.
//! - `|Δt|` of the side rule is the offset change from the current completed offset.
//! - The ego's predicted station for gate T is its perceived station advanced by the
//!   snapshot age (the perceived state and the snapshot are samples of the same
//!   delayed time, and gate T advances the other cars by age plus ego time).
//! - Authority release or an ended episode is perceived after the perception delay.
//! - `ReturnBlocked` is reported whenever any of the three return conditions is
//!   missing.
//!
//! Amendment 2 (2026-10-24, `docs/phase-4-blue-flag-b2-hybrid.md`):
//! - Initiation also needs the ego and passer snapshot speeds to be at least
//!   [`MIN_REGIME_SPEED_MPS`] (`Deferred(LowSpeed)`), a closing speed of at least
//!   [`MIN_CLOSING_MPS`] (`Pending(PasserNotClosing)`), a time to contact of at most
//!   `L_out / v + 2 s` (reported as `Pending(PasserNotClosing)` too and counted in
//!   [`YieldCounters::ttc_waits`], because the amendment names no reason for it) and a
//!   feasible constant-offset window of at least `L_out + d_hold + L_ret + 5 m`
//!   (`Deferred(Geometry)`). `Sigma lengths` is read as the sum of the projected half
//!   lengths of ego and passer, as everywhere else in the contract.
//! - Return deadline: the hold gate G over `L_ret + 5 m` failing means the end of the
//!   feasible constant-offset window is within `L_ret + 5 m`, which is exactly
//!   `s >= s_dead` (the window end minus `L_ret` minus 5 m). From there the Return
//!   starts as soon as the return path passes G and gate T **without the passer
//!   exemption**; otherwise the Hold continues (cap 0.80, `HoldGeometryLimited`) only
//!   while the passer overlaps longitudinally within the sum of the projected half
//!   lengths plus 10 m. With no overlap the machine does not hold past the window: it
//!   starts the Return anyway (a "forced" Return, counted in
//!   [`YieldCounters::forced_returns`]) and does not interrupt that Return on a gate T
//!   failure (holding again would defeat the rule); Avoidance still interrupts it.
//! - Telemetry only: the passer exemption of the Hold gate T is observed every Hold tick
//!   and its toggles are counted ([`YieldCounters::hold_exempt_toggles`]). There is no
//!   hysteresis.

use crate::blue_flag::{BlueFlagReason, BlueFlagStatus};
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

/// Speed-cap factor after separation is achieved: `0.90 * v_profile(s)`.
pub(crate) const CAP_YIELD: f64 = 0.90;
/// Speed-cap factor while the hold geometry is limited: `0.80 * v_profile(s)`.
pub(crate) const CAP_HOLD_LIMITED: f64 = 0.80;
/// Largest rate of decrease (and release) of the cap [m/s^2].
pub(crate) const CAP_RAMP_MPS2: f64 = 2.0;
/// The passer must be ahead by the projected half lengths plus this margin [m].
const PASSER_AHEAD_MARGIN_M: f64 = 10.0;
/// Length of the synthetic constant-offset path used to revalidate a hold [m].
const HOLD_PATH_SPAN_M: f64 = 10.0;
/// The side offset is placed this far beyond the pass-corridor edge [m]. The corridor
/// is rebuilt every tick from projected half widths that change by centimetres with
/// the yaw, and gate T's passer exemption needs the ego path strictly outside it; a
/// target exactly on the edge would flip the exemption on rounding. Engineering
/// choice for numerical robustness, fixed before any closed-loop run.
const CLEAR_MARGIN_M: f64 = 0.1;
/// Smallest closing speed (passer minus ego, along `s`) that starts a maneuver [m/s]
/// (Amendment 2, item 1).
pub(crate) const MIN_CLOSING_MPS: f64 = 0.5;
/// Slack added to `L_out / v` in the time-to-contact condition [s] (Amendment 2).
pub(crate) const TTC_MARGIN_S: f64 = 2.0;
/// Both snapshot speeds must be at least this for constant-velocity prediction to be
/// valid [m/s] (Amendment 2, item 2).
pub(crate) const MIN_REGIME_SPEED_MPS: f64 = 15.0;
/// The authority's release clearance of the production authority values [m]. The Driver
/// does not know the authority; the value is the one fixed in the contract table.
pub(crate) const RELEASE_CLEARANCE_M: f64 = 20.0;

/// Feasible constant-offset window the initiation needs [m]: `L_out + d_hold + L_ret + 5 m`.
pub(crate) fn required_window(l_out: f64, d_hold: f64, l_ret: f64) -> f64 {
    l_out + d_hold + l_ret + PROBE_M
}

/// Whether the passer overlaps the ego longitudinally: its station differs by at most the
/// sum of the projected half lengths plus 10 m (Amendment 2, item 3). Inclusive.
pub(crate) fn passer_overlaps(delta_s: f64, ego_half_length: f64, passer_half_length: f64) -> bool {
    delta_s.abs() <= ego_half_length + passer_half_length + PASSER_AHEAD_MARGIN_M
}

/// Predicted time to longitudinal contact [s]:
/// `(gap - sum of projected half lengths - 10 m) / closing` (Amendment 2, item 1). May be
/// negative when the cars already overlap longitudinally.
pub(crate) fn time_to_contact(gap: f64, half_lengths: f64, closing: f64) -> f64 {
    (gap - half_lengths - PASSER_AHEAD_MARGIN_M) / closing
}

/// Largest time to contact that still starts the maneuver [s]: `L_out / v + 2 s`.
pub(crate) fn time_to_contact_limit(l_out: f64, speed: f64) -> f64 {
    l_out / speed + TTC_MARGIN_S
}

/// Distance the ego covers at the capped speed while the passer drives past [m]
/// (Amendment 2, item 1): `d_hold = v_cap (gap + sum of half lengths + 10 m +
/// release_clearance) / (v_passer - v_cap)` with `v_cap = 0.90 v`. Infinite when the
/// passer is not faster than the capped ego.
pub(crate) fn hold_distance(speed: f64, gap: f64, half_lengths: f64, passer_speed: f64) -> f64 {
    let v_cap = CAP_YIELD * speed;
    let relative = passer_speed - v_cap;
    if relative.is_nan() || relative <= 0.0 {
        return f64::INFINITY;
    }
    v_cap * (gap + half_lengths + PASSER_AHEAD_MARGIN_M + RELEASE_CLEARANCE_M) / relative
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
    /// The passer's closing speed is below 0.5 m/s (or its time to contact is still too
    /// long): the maneuver waits (Pending, Amendment 2).
    PasserNotClosing,
    /// The ego or the passer is slower than 15 m/s, outside the valid regime of the
    /// constant-velocity prediction (Amendment 2).
    LowSpeed,
}

impl YieldReason {
    /// Number of reasons (the length of [`YieldCounters::reasons`]).
    pub const COUNT: usize = 14;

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
    /// Ticks spent waiting only because the time to contact was still too long
    /// (also counted under [`YieldReason::PasserNotClosing`]).
    pub ttc_waits: u32,
    /// Returns started at the return deadline with gate T passing without the passer
    /// exemption.
    pub deadline_returns: u32,
    /// Returns started because the Hold could not continue past the feasible window
    /// and the passer did not overlap (gate T was not required).
    pub forced_returns: u32,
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
    /// (`ReturnBlocked`, `HoldGeometryLimited`, `SettlingUnavailable`, `Blocked`,
    /// `AvoidanceActive`).
    pub note: Option<YieldReason>,
    /// Latched side (from initiation until the episode is over).
    pub side: Option<YieldSide>,
    /// Latched passer.
    pub passer: Option<u32>,
    /// Latched episode.
    pub episode: Option<u64>,
    /// Current speed-cap factor (`1.0` is no cap).
    pub cap_factor: f64,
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
            cap_factor: 1.0,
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
    /// Planner speed-cap factor (`None` is no cap).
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
}

/// The state machine. One per Driver.
pub(crate) struct YieldMachine {
    state: YieldState,
    note: Option<YieldReason>,
    latch: Option<Latch>,
    cap_factor: f64,
    /// Perceived achieved separation was reached: the cap is active.
    cap_started: bool,
    /// The hold geometry is limited: the cap target is lowered.
    hold_limited: bool,
    /// Tick on which the latched episode stopped being signalled.
    ended_since: Option<u64>,
    /// Episode seen while Pending or Deferred (for the missed-episode counter).
    waiting_episode: Option<u64>,
    /// The Return in progress was forced by the end of the feasible window: gate T does
    /// not interrupt it.
    forced_return: bool,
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
        PassCorridor::around(passer.id, passer.t, ego_pw, car_pw)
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
    /// candidate that clears `corridor` at the key stations of the maneuver.
    fn side_offset(
        &self,
        side: YieldSide,
        corridor: &PassCorridor,
        start_offset: f64,
    ) -> (f64, f64) {
        let track = self.i.track;
        let traj = self.i.trajectory;
        let fold = |l: f64| {
            let stations = [self.s, self.s + l, self.s + l + PROBE_M];
            let mut q = match side {
                YieldSide::Left => f64::NEG_INFINITY,
                YieldSide::Right => f64::INFINITY,
            };
            for st in stations {
                let t_ref = traj.t_at(track.wrap_s(st));
                q = match side {
                    YieldSide::Left => q.max(corridor.hi + CLEAR_MARGIN_M - t_ref),
                    YieldSide::Right => q.min(corridor.lo - CLEAR_MARGIN_M - t_ref),
                };
            }
            q
        };
        let mut l = self.transition_length(0.0);
        let mut q = fold(l);
        for _ in 0..3 {
            l = self.transition_length(q - start_offset);
            q = fold(l);
        }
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
            cap_factor: 1.0,
            cap_started: false,
            hold_limited: false,
            ended_since: None,
            waiting_episode: None,
            forced_return: false,
            last_exempt: None,
            counters: YieldCounters::default(),
            table: None,
        }
    }

    pub(crate) fn status(&self) -> YieldStatus {
        YieldStatus {
            state: self.state,
            note: self.note,
            side: self.latch.map(|l| l.side),
            passer: self.latch.map(|l| l.passer),
            episode: self.latch.map(|l| l.episode),
            cap_factor: self.cap_factor,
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
            && self.cap_factor >= 1.0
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

        // Speed cap: ramp toward the target of the (possibly new) state.
        let cap_target = match self.state {
            YieldState::Outward
            | YieldState::Hold
            | YieldState::Interrupted
            | YieldState::Settling
                if self.cap_started =>
            {
                if self.hold_limited {
                    CAP_HOLD_LIMITED
                } else {
                    CAP_YIELD
                }
            }
            _ => 1.0,
        };
        let v_prof = i.speed_profile.v_at(t.s);
        self.ramp_cap(cap_target, v_prof);
        if matches!(self.state, YieldState::Idle) && self.cap_factor >= 1.0 {
            self.cap_started = false;
            self.hold_limited = false;
        }
        YieldOutput {
            target,
            cap: (self.cap_factor < 1.0).then_some(self.cap_factor),
        }
    }

    fn ramp_cap(&mut self, target: f64, v_profile: f64) {
        let max_step = CAP_RAMP_MPS2 * SIM_DT / v_profile.max(1.0);
        let diff = target - self.cap_factor;
        self.cap_factor = if diff.abs() <= max_step {
            target
        } else {
            (self.cap_factor + diff.signum() * max_step).clamp(0.0, 1.0)
        };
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
        // Amendment 2, item 1: the passer must be closing.
        let closing = passer.s_dot - t.v;
        if closing.is_nan() || closing < MIN_CLOSING_MPS {
            return self.pend(YieldReason::PasserNotClosing);
        }
        let corridor = t.pass_corridor(&passer);
        let Some(cand) = t.choose_side(&corridor, start_offset) else {
            return self.defer(YieldReason::NoSide);
        };
        // Amendment 2, item 1: initiate only when the contact is near enough.
        let (ego_pl, _) = t.ego_extents();
        let (car_pl, _) =
            projected_half_extents(passer.half_length, passer.half_width, passer.yaw_rel);
        let half_lengths = ego_pl + car_pl;
        if time_to_contact(behind, half_lengths, closing)
            > time_to_contact_limit(cand.path.l_trans, t.v)
        {
            self.counters.ttc_waits = self.counters.ttc_waits.saturating_add(1);
            return self.pend(YieldReason::PasserNotClosing);
        }
        // Amendment 2, item 1: a long enough feasible constant-offset window (this
        // contains the previous check of the outward path plus its 5 m probe).
        let path = LateralPath::Offset(cand.path);
        let length = cand.path.l_trans + PROBE_M;
        let l_ret = t.transition_length(t.i.scenario_offset - cand.q);
        let required = required_window(
            cand.path.l_trans,
            hold_distance(t.v, behind, half_lengths, passer.s_dot),
            l_ret,
        );
        let window_ok = required.is_finite()
            && required <= t.i.track.length()
            && t.geometry_ok(&path, required);
        if !window_ok {
            return self.defer(YieldReason::Geometry);
        }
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
        });
        self.waiting_episode = None;
        self.ended_since = None;
        self.cap_started = false;
        self.hold_limited = false;
        self.forced_return = false;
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

    /// Latches perceived achieved separation: the ego is outside the pass corridor.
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
        let ego_t = t.i.perceived.t;
        if ego_t <= c.lo || ego_t >= c.hi {
            self.cap_started = true;
        }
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
            self.hold_limited = false;
            self.note(YieldReason::AvoidanceActive);
            return keep;
        }

        self.forced_return = false;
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
            self.hold_limited = false;
            return Some(scenario);
        }

        if g_ok {
            self.note(YieldReason::ReturnBlocked);
            if ended {
                self.counters.return_blocked_after_release =
                    self.counters.return_blocked_after_release.saturating_add(1);
            }
            self.hold_limited = false;
            return keep;
        }

        // Return deadline (Amendment 2, item 3): the end of the feasible constant-offset
        // window is within `L_ret + 5 m`, i.e. `s >= s_dead`. The passer is then an
        // ordinary car for gate T.
        if ret_g() && matches!(t.traffic(&ret_path, length, None).0, Gate::Ok) {
            self.counters.deadline_returns = self.counters.deadline_returns.saturating_add(1);
            self.state = YieldState::Return;
            self.hold_limited = false;
            return Some(scenario);
        }
        // Otherwise the Hold may continue past the window only while the passer overlaps
        // longitudinally (within the sum of the projected half lengths plus 10 m).
        let overlaps = passer.zip(passer_pl).is_some_and(|(p, car_pl)| {
            passer_overlaps(t.i.track.signed_delta_s(t.s, p.s), ego_pl, car_pl)
        });
        if overlaps {
            self.note(YieldReason::ReturnBlocked);
            if ended {
                self.counters.return_blocked_after_release =
                    self.counters.return_blocked_after_release.saturating_add(1);
            }
            self.hold_limited = true;
            self.note(YieldReason::HoldGeometryLimited);
            return keep;
        }
        // No overlap: the machine never holds past the feasible window.
        self.counters.forced_returns = self.counters.forced_returns.saturating_add(1);
        self.forced_return = true;
        self.state = YieldState::Return;
        self.hold_limited = false;
        Some(scenario)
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
                } else if !self.forced_return {
                    // A Return forced by the end of the feasible window is not handed
                    // back to a settling hold; Avoidance above still interrupts it.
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
                self.forced_return = false;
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
    use sim_vehicle::{AeroWake, VehicleParams};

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
            self.planner.set_speed_cap_factor(out.cap);
            let intent = DriverIntent {
                mode: DriverMode::FreeAir,
                target_gap: 0.5,
                engagement: 0.0,
                risk_budget: 0.5,
                w_reference: 1.0,
                w_defensive: 0.0,
                w_overtake: 0.0,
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
                None,
                target,
                AeroWake::NEUTRAL,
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
        let mut prev_cap = 1.0_f64;
        let mut cap_started_tick = None;
        let mut sides = Vec::new();
        let mut min_cap = 1.0_f64;
        let mut prev_state = sim.state();
        for k in 0..1800 {
            sim.step();
            let st = sim.status();
            if st.state != prev_state || seen.is_empty() {
                seen.push(st.state);
                prev_state = st.state;
            }
            sides.push(st.side);
            // The cap never decreases or increases faster than 2.0 m/s^2.
            let v_prof = fx.speed_profile.v_at(fx.track.wrap_s(sim.last_perceived.s));
            let rate = (st.cap_factor - prev_cap).abs() * v_prof / SIM_DT;
            assert!(rate <= CAP_RAMP_MPS2 + 1e-6, "tick {k}: cap rate {rate}");
            if st.cap_factor < 1.0 && cap_started_tick.is_none() {
                cap_started_tick = Some(k);
            }
            prev_cap = st.cap_factor;
            min_cap = min_cap.min(st.cap_factor);
            assert!(!sim.overlap(), "contact at tick {k} in {:?}", st.state);
            if st.state == YieldState::Idle
                && st.counters.episodes_completed == 1
                && st.cap_factor == 1.0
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
        // The cap started after separation, stayed at or above 0.90 and was released.
        assert!(cap_started_tick.is_some(), "cap never started");
        assert!(min_cap >= CAP_YIELD - 1e-12, "min cap {min_cap}");
        assert_eq!(st.cap_factor, 1.0);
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
        let wide = PassCorridor {
            id: 1,
            lo: -50.0,
            hi: 50.0,
        };
        assert!(t.choose_side(&wide, 0.0).is_none());
        // A normal corridor on the straight has a left candidate (the right edge is
        // outside the track limits for a passer on the reference line).
        let on_line = PassCorridor {
            id: 1,
            lo: fx.trajectory.t_at(t.s) - 3.0,
            hi: fx.trajectory.t_at(t.s) + 3.0,
        };
        let cand = t.choose_side(&on_line, 0.0).expect("a side exists");
        assert_eq!(cand.side, YieldSide::Left);
        assert!(cand.q > 0.0);
        // Planner and the machine agree on the transition length.
        assert_eq!(
            cand.path.l_trans,
            offset_transition_length(cand.q, 45.0, fx.model.reaction_time, &fx.envelope)
        );
    }

    #[test]
    fn the_nearer_side_wins_and_a_tie_goes_left() {
        let fx = Fx::new();
        // Mirror the on-line passer to the other side of the lane: the right side is
        // the nearer one when the ego stands on the left of the corridor centre.
        let mut sim = Sim::new(&fx, STRAIGHT_S, 45.0);
        let _ = sim.run_until(20, |_| false);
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
        // On the straight the line sits at t = -6.48. A corridor of [-6.05, 0.05] can be
        // cleared on both sides inside the limits (-9 .. +9): +6.53 m to the left or
        // +0.43 m to the right of the line.
        let centre = PassCorridor {
            id: 1,
            lo: -6.05,
            hi: 0.05,
        };
        let from_line = t.choose_side(&centre, 0.0).expect("a side exists");
        let from_left = t.choose_side(&centre, 5.0).expect("a side exists");
        assert_eq!(from_line.side, YieldSide::Right);
        assert_eq!(from_left.side, YieldSide::Left);
        // Strict comparison: an exact tie keeps the first (left) candidate.
        assert!(is_nearer(1.4, 1.5));
        assert!(!is_nearer(1.5, 1.5));
        assert!(!is_nearer(-1.5, 1.5));
        assert!(is_nearer(-1.4, 1.5));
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
        assert_eq!(sim.state(), YieldState::Hold);
        assert!(kept > 0, "ReturnBlocked was never reported");
        assert!(sim.status().counters.count(YieldReason::ReturnBlocked) >= kept);
        // The release is perceived after the delay, then the return starts.
        let back = sim.run_until(900, |s| {
            matches!(s.state(), YieldState::Return | YieldState::Idle)
        });
        assert!(back, "{:?}", sim.status());
    }

    #[test]
    fn a_limited_hold_geometry_lowers_the_cap_to_the_hold_limited_factor_with_the_same_ramp() {
        let fx = Fx::new();
        let mut sim = passer_sim(&fx);
        let hold = sim.run_until(600, |s| s.state() == YieldState::Hold);
        assert!(hold);
        // Let the cap reach 0.90 first.
        let settled = sim.run_until(600, |s| s.status().cap_factor == CAP_YIELD);
        assert!(settled, "cap never reached {CAP_YIELD}: {:?}", sim.status());
        // Keep the flag and put the held car on a tight stretch at high speed.
        sim.ego_s = 1880.0;
        sim.ego_v = 45.0;
        // The passer is 8 m behind: it overlaps longitudinally, so the Hold may continue.
        sim.cars[0].s = 1880.0 - 8.0;
        sim.cars[0].v = 45.0;
        let mut prev = sim.status().cap_factor;
        let mut limited = false;
        for _ in 0..600 {
            sim.step_with(Some(BlueFlagSignal {
                passer: 1,
                episode: 1,
                issue_tick: 0,
                valid_tick: sim.tick,
            }));
            let st = sim.status();
            let v_prof = fx.speed_profile.v_at(fx.track.wrap_s(sim.last_perceived.s));
            assert!(
                (st.cap_factor - prev).abs() * v_prof / SIM_DT <= CAP_RAMP_MPS2 + 1e-6,
                "ramp exceeded"
            );
            prev = st.cap_factor;
            if st.note == Some(YieldReason::HoldGeometryLimited) {
                limited = true;
            }
            if st.cap_factor == CAP_HOLD_LIMITED {
                break;
            }
        }
        assert!(limited, "HoldGeometryLimited never reported");
        assert_eq!(sim.status().cap_factor, CAP_HOLD_LIMITED);
        assert!(
            sim.status()
                .counters
                .count(YieldReason::HoldGeometryLimited)
                > 0
        );
        assert_eq!(sim.state(), YieldState::Hold, "no blind timeout, no abort");
    }

    // ------------------------------------------------------------------
    // Amendment 2 (2026-10-24)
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

    #[test]
    fn the_new_reasons_have_dense_indices_and_counters() {
        assert_eq!(YieldReason::COUNT, 14);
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
        let mut sim = Sim::new(&fx, STRAIGHT_S, 14.9).with_passer(80.0, 60.0);
        assert_eq!(
            after_delay(&mut sim),
            YieldState::Deferred(YieldReason::LowSpeed)
        );
        assert_eq!(sim.status().counters.count(YieldReason::LowSpeed), 1);
        // Ego exactly 15 m/s: the regime holds, the machine goes on to the next gates.
        let mut sim = Sim::new(&fx, STRAIGHT_S, 15.0).with_passer(80.0, 60.0);
        let state = after_delay(&mut sim);
        assert_ne!(
            state,
            YieldState::Deferred(YieldReason::LowSpeed),
            "{state:?}"
        );
        assert_eq!(sim.status().counters.count(YieldReason::LowSpeed), 0);
        // Passer just under 15 m/s: LowSpeed (it precedes the closing check).
        let mut sim = Sim::new(&fx, STRAIGHT_S, 45.0).with_passer(80.0, 14.9);
        assert_eq!(
            after_delay(&mut sim),
            YieldState::Deferred(YieldReason::LowSpeed)
        );
        // Passer exactly 15 m/s: not LowSpeed; it does not close on a 45 m/s ego.
        let mut sim = Sim::new(&fx, STRAIGHT_S, 45.0).with_passer(80.0, 15.0);
        assert_eq!(
            after_delay(&mut sim),
            YieldState::Pending(YieldReason::PasserNotClosing)
        );
        assert_eq!(sim.status().counters.count(YieldReason::LowSpeed), 0);
    }

    #[test]
    fn the_closing_speed_boundary_is_half_a_metre_per_second() {
        let fx = Fx::new();
        // 0.49 m/s: pending, and it is the closing condition (not the time to contact).
        let mut sim = Sim::new(&fx, STRAIGHT_S, 45.0).with_passer(16.0, 45.49);
        assert_eq!(
            after_delay(&mut sim),
            YieldState::Pending(YieldReason::PasserNotClosing)
        );
        let c = sim.status().counters;
        assert_eq!(
            (c.count(YieldReason::PasserNotClosing), c.ttc_waits),
            (1, 0)
        );
        // Exactly 0.5 m/s (45.5 - 45.0 is exact): the closing condition holds. The passer is
        // already within the contact margin, so the time to contact is not a reason to wait.
        let mut sim = Sim::new(&fx, STRAIGHT_S, 45.0).with_passer(16.0, 45.5);
        let state = after_delay(&mut sim);
        assert!(
            !matches!(state, YieldState::Pending(YieldReason::PasserNotClosing)),
            "{state:?}"
        );
        assert_eq!(
            sim.status().counters.count(YieldReason::PasserNotClosing),
            0
        );
        // A receding or equal-speed passer is never closing.
        for passer_v in [45.0, 40.0] {
            let mut sim = Sim::new(&fx, STRAIGHT_S, 45.0).with_passer(30.0, passer_v);
            assert_eq!(
                after_delay(&mut sim),
                YieldState::Pending(YieldReason::PasserNotClosing)
            );
        }
    }

    #[test]
    fn time_to_contact_and_its_limit_are_inclusive_at_the_boundary() {
        // (gap - 5 - 10) / 2 = 4.0 s and 100 / 50 + 2 = 4.0 s: exactly the limit.
        let ttc = time_to_contact(23.0, 5.0, 2.0);
        assert_eq!(ttc, 4.0);
        assert_eq!(time_to_contact_limit(100.0, 50.0), 4.0);
        assert!(ttc <= time_to_contact_limit(100.0, 50.0));
        // A hair farther: waits.
        assert!(time_to_contact(23.000001, 5.0, 2.0) > time_to_contact_limit(100.0, 50.0));
        // Overlapping already: a negative time to contact never waits.
        assert!(time_to_contact(10.0, 5.0, 2.0) < 0.0);
        // The limit shrinks with speed (shorter transition time) and grows with length.
        assert!(time_to_contact_limit(100.0, 25.0) > time_to_contact_limit(100.0, 50.0));
    }

    #[test]
    fn the_initiation_waits_until_the_time_to_contact_is_short_enough() {
        let fx = Fx::new();
        // 110 m behind and 15 m/s faster: the contact is about 6 s away.
        let mut sim = passer_sim(&fx);
        let waited = after_delay(&mut sim);
        assert_eq!(waited, YieldState::Pending(YieldReason::PasserNotClosing));
        let went = sim.run_until(300, |s| s.state() == YieldState::Outward);
        assert!(went, "{:?}", sim.status());
        let c = sim.status().counters;
        assert!(c.ttc_waits > 0, "{c:?}");
        // Every wait was a time-to-contact wait: the closing speed was always enough.
        assert_eq!(c.ttc_waits, c.count(YieldReason::PasserNotClosing));
        // It started well before the cars touch.
        assert!(!sim.overlap());
        let gap = fx.track.signed_delta_s(sim.cars[0].s, sim.ego_s);
        assert!(gap > 2.0 * fx.half_length, "gap {gap}");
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
    fn the_hold_distance_and_the_required_window_follow_the_formula() {
        // v = 50 -> v_cap = 45; (30 + 5 + 10 + 20) = 65; passer 60 -> 45 * 65 / 15 = 195.
        assert_eq!(hold_distance(50.0, 30.0, 5.0, 60.0), 195.0);
        assert_eq!(
            required_window(100.0, 195.0, 110.0),
            100.0 + 195.0 + 110.0 + 5.0
        );
        // A passer not faster than the capped ego never passes: infinite.
        assert_eq!(hold_distance(50.0, 30.0, 5.0, 45.0), f64::INFINITY);
        assert_eq!(hold_distance(50.0, 30.0, 5.0, 40.0), f64::INFINITY);
        // Just faster than the capped ego: huge but finite; monotone in the passer speed.
        let slow = hold_distance(50.0, 30.0, 5.0, 45.0 + 1e-3);
        assert!(slow.is_finite() && slow > hold_distance(50.0, 30.0, 5.0, 46.0));
        assert!(hold_distance(50.0, 60.0, 5.0, 60.0) > hold_distance(50.0, 30.0, 5.0, 60.0));
    }

    #[test]
    fn a_window_that_is_too_short_defers_with_geometry_and_a_long_one_initiates() {
        let fx = Fx::new();
        // The same cars, 80 m behind and 15 m/s faster: the long straight (the left offset
        // stays feasible to about 1040 m) holds the maneuver ...
        let mut sim = Sim::new(&fx, STRAIGHT_S, 45.0).with_passer(80.0, 60.0);
        assert_eq!(after_delay(&mut sim), YieldState::Outward);
        // ... 340 m later the window ends before the maneuver does.
        let mut sim = Sim::new(&fx, 700.0, 45.0).with_passer(80.0, 60.0);
        assert_eq!(
            after_delay(&mut sim),
            YieldState::Deferred(YieldReason::Geometry)
        );
        assert_eq!(sim.status().counters.count(YieldReason::Geometry), 1);
        // The flip is monotone along the straight: once the window is too short the maneuver is
        // not initiated farther on.
        let mut seen_geometry = false;
        let mut s = STRAIGHT_S;
        while s <= 800.0 {
            let mut sim = Sim::new(&fx, s, 45.0).with_passer(80.0, 60.0);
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

    /// A Hold reached on the straight, then moved to `ego_s` at `ego_v` with the passer at
    /// `passer_s`, the flag kept. Returns the simulation after `ticks` further ticks and
    /// the sequence of `(tick, state+note)` changes.
    fn relocated_hold<'a>(
        fx: &'a Fx,
        ego_s: f64,
        ego_v: f64,
        passer_s: f64,
        stopped_car: Option<f64>,
        ticks: usize,
    ) -> (Sim<'a>, Vec<(usize, String)>) {
        let mut sim = passer_sim(fx);
        assert!(sim.run_until(600, |s| s.state() == YieldState::Hold));
        assert!(sim.run_until(600, |s| s.status().cap_factor == CAP_YIELD));
        sim.ego_s = ego_s;
        sim.ego_v = ego_v;
        sim.cars[0].s = passer_s;
        // The passer keeps the ego's original lane (the reference line at the new place).
        sim.cars[0].t = fx.trajectory.t_at(ego_s);
        sim.cars[0].follow_line = true;
        if let Some(ahead) = stopped_car {
            sim.cars.push(Car {
                id: 2,
                s: ego_s + ahead,
                t: fx.trajectory.t_at(ego_s + ahead),
                v: 0.0,
                follow_line: false,
            });
            sim.declared_count = Some(3);
        }
        let mut log: Vec<(usize, String)> = Vec::new();
        for k in 0..ticks {
            sim.step_with(Some(BlueFlagSignal {
                passer: 1,
                episode: 1,
                issue_tick: 0,
                valid_tick: sim.tick,
            }));
            let st = sim.status();
            let label = format!("{:?}+{:?}", st.state, st.note);
            if log.last().map(|l| &l.1) != Some(&label) {
                log.push((k, label));
            }
        }
        (sim, log)
    }

    #[test]
    fn at_the_return_deadline_the_car_returns_when_gate_t_passes_without_the_exemption() {
        let fx = Fx::new();
        // 960 m: the left offset runs out of track within the return length + 5 m, the return
        // itself is feasible, and the passer is 400 m behind (no conflict even without the
        // exemption).
        let (sim, log) = relocated_hold(&fx, 960.0, 35.0, 560.0, None, 150);
        let c = sim.status().counters;
        assert_eq!((c.deadline_returns, c.forced_returns), (1, 0), "{log:?}");
        assert!(log.iter().any(|(_, l)| l.starts_with("Return")), "{log:?}");
        // The passer was not ahead and the flag was kept: the ordinary return conditions
        // could not have started it.
        assert!(c.hold_exempt_ticks > 0);
        // Earlier on the straight the same passer position does not start a Return.
        let (sim, log) = relocated_hold(&fx, 600.0, 35.0, 200.0, None, 150);
        let c = sim.status().counters;
        assert_eq!((c.deadline_returns, c.forced_returns), (0, 0), "{log:?}");
        assert_eq!(sim.state(), YieldState::Hold);
    }

    #[test]
    fn past_the_window_the_hold_continues_only_while_the_passer_overlaps() {
        let fx = Fx::new();
        // The overlap limit is the sum of the projected half lengths plus 10 m (about 15 m).
        // The passer 8 m behind overlaps: it cannot be ignored, the Hold is limited and
        // slows the car (cap 0.80) instead of returning.
        let (sim, log) = relocated_hold(&fx, 960.0, 35.0, 952.0, None, 40);
        let c = sim.status().counters;
        assert_eq!(sim.state(), YieldState::Hold, "{log:?}");
        assert_eq!((c.deadline_returns, c.forced_returns), (0, 0), "{log:?}");
        assert!(
            log.iter().any(|(_, l)| l.contains("HoldGeometryLimited")),
            "{log:?}"
        );
        assert!(c.count(YieldReason::HoldGeometryLimited) > 0);
        // 24 m behind does not overlap, but gate T without the exemption still sees the
        // passer: the machine does not hold past the window, it returns (forced).
        let (sim, log) = relocated_hold(&fx, 960.0, 35.0, 936.0, None, 40);
        let c = sim.status().counters;
        assert_eq!((c.deadline_returns, c.forced_returns), (0, 1), "{log:?}");
        assert!(log.iter().any(|(_, l)| l.starts_with("Return")), "{log:?}");
        assert!(
            !log.iter().any(|(_, l)| l.contains("HoldGeometryLimited")),
            "{log:?}"
        );
    }

    #[test]
    fn a_forced_return_is_not_handed_back_to_a_settling_hold() {
        let fx = Fx::new();
        // A stopped car on the return path blocks gate T, the passer is 24 m behind (no
        // overlap): the return is forced and gate T does not interrupt it afterwards.
        let (sim, log) = relocated_hold(&fx, 960.0, 35.0, 936.0, Some(60.0), 200);
        let c = sim.status().counters;
        assert_eq!(c.forced_returns, 1, "{log:?}");
        assert_eq!(c.interrupts_traffic, 0, "{log:?}");
        assert_eq!(c.settlings_installed, 0, "{log:?}");
        assert!(
            c.episodes_completed == 1 || sim.state() == YieldState::Return,
            "{log:?}"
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
        assert_eq!((c.deadline_returns, c.forced_returns), (0, 0));
    }
}
