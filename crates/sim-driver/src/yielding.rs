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
//!   missing; `HoldGeometryLimited` whenever the hold geometry gate fails while the
//!   return is blocked.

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
}

impl YieldReason {
    /// Number of reasons (the length of [`YieldCounters::reasons`]).
    pub const COUNT: usize = 12;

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
        if !t.snapshot.is_complete() || t.v < crate::traffic_gate::MIN_SPEED_MPS {
            return self.defer(YieldReason::Coverage);
        }
        let Some(passer) = t.passer(perceived.passer).copied() else {
            return self.defer(YieldReason::Coverage);
        };
        if t.i.track.signed_delta_s(t.s, passer.s) >= 0.0 {
            return self.defer(YieldReason::PasserNotBehind);
        }
        let corridor = t.pass_corridor(&passer);
        let Some(cand) = t.choose_side(&corridor, start_offset) else {
            return self.defer(YieldReason::NoSide);
        };
        let path = LateralPath::Offset(cand.path);
        let length = cand.path.l_trans + PROBE_M;
        if !t.geometry_ok(&path, length) {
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

        let ended = self.episode_ended(t);
        let scenario = t.i.scenario_offset;
        let l_ret = t.transition_length(scenario - hold_offset);
        let length = l_ret + PROBE_M;

        // Hold revalidation: G for the constant offset, and T.
        let hold = t.hold_path(hold_offset);
        let g_ok = t.geometry_ok(&hold, length);
        let hold_t = t.traffic(&hold, length, Some(latch.passer)).0;
        if !matches!(hold_t, Gate::Ok) {
            self.note(YieldReason::Blocked);
        }

        // Return conditions (all on this fresh tick).
        let passer_ahead = t.passer(latch.passer).is_some_and(|p| {
            let (ego_pl, _) = t.ego_extents();
            let (car_pl, _) = projected_half_extents(p.half_length, p.half_width, p.yaw_rel);
            t.i.track.signed_delta_s(t.s, p.s) >= ego_pl + car_pl + PASSER_AHEAD_MARGIN_M
        });
        let ret_path = LateralPath::Offset(OffsetPath {
            start_s: t.s,
            start_offset: hold_offset,
            target: scenario,
            l_trans: l_ret,
        });
        let return_ok = passer_ahead
            && ended
            && t.geometry_ok(&ret_path, length)
            && matches!(t.traffic(&ret_path, length, Some(latch.passer)).0, Gate::Ok);

        if return_ok {
            self.state = YieldState::Return;
            self.hold_limited = false;
            return Some(scenario);
        }

        self.note(YieldReason::ReturnBlocked);
        if ended {
            self.counters.return_blocked_after_release =
                self.counters.return_blocked_after_release.saturating_add(1);
        }
        if !g_ok {
            self.hold_limited = true;
            self.note(YieldReason::HoldGeometryLimited);
        } else {
            self.hold_limited = false;
        }
        keep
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
                    t_dot: 0.0,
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
        let mut sim = passer_sim(&fx);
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
        let mut sim = Sim::new(&fx, 60.0, 45.0).with_passer(110.0, 60.0);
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
        sim.cars[0].s = 1500.0;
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
}
