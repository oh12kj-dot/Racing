//! [`Driver`] — 4 層を順に回して [`ControlInput`] を 1 つ返す唯一の公開エントリ。
//!
//! `&mut self` を取る公開メソッドは [`Driver::update`] **だけ**
//! （`sim-vehicle` の `Vehicle::step` と同じ規律）。[`sim_vehicle::VehicleState`] は
//! `&` で受け取るのみで、書き換える経路を作らない。

use crate::attack::{next_corner_exit, power_limited};
use crate::blue_flag::{BlueFlagSignal, BlueFlagStatus, BlueFlagTransport};
use crate::controller::Controller;
use crate::dash::{DashDelay, DashReading};
use crate::decision::{
    bound_pedal, centreline_curvature, flagged, near_hazard, pedal_cut, queue_cap, time_gap,
    Decision, DriverIntent, EyePass, EyeSteer, HazardContext, NearHazard, RetireStop, CRAWL_MPS,
};
use crate::engagement::{
    AttackEnv, AttackOptions, EngagementBelief, EngagementInput, EngagementMachine,
    EngagementStatus, Pressure,
};
use crate::grip_belief::{fuel_only_plan, CompoundBrief, GripBelief, GripPlan};
use crate::interaction::{
    assess_with_fix, brake_accel, pair_without_waived, pressure_time_gap, reaction_lag,
    side_clearance_target_with_room, without_waived, EgoBody, GapLaw, PairReq, PathCtx,
};
use crate::lateral::{engagement_bounds, GridLane, PathOwner};
use crate::lock_release::LockRelease;
use crate::model::{DriverModel, DriverModelError, DriverState};
use crate::ownership::{OwnEgo, OwnTelemetry};
use crate::perception::{NeighbourTruth, PerceivedGap, PerceivedSelf, Perception};
use crate::pit::{PitInstruction, PitMachine};
use crate::planner::{
    corner_margin, offset_transition_length, pace_scale, tow_factor, FamilyCap, Plan, Planner,
};
use crate::predictive::PairExpect;
use crate::predictive::{LeadModel, PredictCtx, PredictiveStatus, UpdateCtx};
use crate::rejoin::{Rejoin, RejoinInput};
use crate::risk::{
    late_braking_factor, pair_d_pred, pair_k_b, pair_time_gap, risk_appetite, room_clearance_m,
    PairClearance,
};
use crate::room::{room_violated, RoomCtx, RoomTracker};
use crate::snapshot::{SnapshotBuffer, TrafficSnapshot};
use crate::traffic_view::TrafficView;
use crate::yielding::{YieldInput, YieldMachine};
use crate::SIM_DT;
use sim_line::{Corridor, PerformanceEnvelope, ProfileFamily, SpeedProfile, Trajectory};
use sim_math::DetMath;
use sim_math::{lerp, wrap_angle, Rng, Vec3};
use sim_track::{Track, TrackCoord};
use sim_vehicle::AeroWake;
use sim_vehicle::{ControlInput, VehicleParams, VehicleState, WheelIndex};
use std::collections::VecDeque;

/// 車体スリップ角がこの値（[rad]）を超えた tick は「クリーンでない」とみなす。
const CLEAN_SIDESLIP_MAX: f64 = 0.20;
/// `grip_usage_max` がこの値を超えた tick は「クリーンでない」とみなす。
const CLEAN_GRIP_MAX: f64 = 1.05;
/// `error_rate = 1.0` のときのミス発生率 [Hz]。
const MISTAKE_RATE_HZ: f64 = 0.30;
/// ミス発生時の操舵バイアスの標準偏差 [rad]（road wheel angle）。
const MISTAKE_STEER_SIGMA: f64 = 0.010;
/// ミス発生時のブレーキバイアスの標準偏差（`0..1` 相当）。
const MISTAKE_BRAKE_SIGMA: f64 = 0.05;
/// Overtaking v2 step 4 (docs/overtaking-v2.md 6.11): mistakes under pressure.
/// A car behind within this bumper time gap [s] and laterally within [`PRESSURE_DT_M`] presses.
const PRESSURE_GAP_S: f64 = 0.6;
/// Lateral reach of a pressing car [m].
const PRESSURE_DT_M: f64 = 3.0;
/// Time for the pressure level to rise from 0 to 1 [s].
const PRESSURE_RISE_S: f64 = 10.0;
/// Time for the pressure level to fall from 1 to 0 [s].
const PRESSURE_FALL_S: f64 = 5.0;
/// Overtaking v3 A2 (`docs/overtaking-v3-step5.md`): the corner-mistake probability per
/// braking-zone entry at `error_rate` and `consistency` 0.5, fresh tyres, no pressure (calibrated).
pub(crate) const CM_P0: f64 = 0.025;
/// A2: the rise of the probability over a 20-lap stint (estimate, not sourced) ...
pub(crate) const CM_K_WEAR: f64 = 0.5;
/// ... and at full pressure (estimate, not sourced).
pub(crate) const CM_K_PRESS: f64 = 1.0;

/// A2: a late-braking excess is scaled by `CM_LATE_REF_ZONE_M / zone length` in zones longer
/// than this [m] ...
pub(crate) const CM_LATE_REF_ZONE_M: f64 = 80.0;
/// ... scanning the zone ahead at most this far [m].
const CM_ZONE_SCAN_MAX_M: f64 = 600.0;

/// A2: how long an over-slowed corner lasts after the braking zone ends [s] (the apex and exit).
pub(crate) const CM_OVERSLOW_AFTER_S: f64 = 1.5;
/// Contract M1: an over-slowed corner keeps at least this share of its planned speed.
const CM_OVERSLOW_MIN: f64 = 0.5;

/// A2: one corner mistake (a cause; the physics decides its cost).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CornerMistake {
    /// The corner over-slowed: the target speed at this share of the planned speed, from the
    /// zone entry to `CM_OVERSLOW_AFTER_S` after its end (a GT3 car has ABS, so an over-braking
    /// error costs speed, not a lock).
    Overslow(f64),
    /// The zone's planned braking at this multiple of the deliverable (beyond the limit).
    LateBrake(f64),
    /// Late-brake contract LB1 (`docs/overtaking-inventory.md` J): the braking point misjudged
    /// by `late_m` metres (braking at the car's full deliverable decel), and the hot entry that
    /// follows: the driver must scrub speed to make the corner, the target at `scrub` times the
    /// limit from the zone entry to `CM_OVERSLOW_AFTER_S` after its end.
    HotEntry { late_m: f64, scrub: f64 },
}

/// HW1: a braking-zone entry closer than this to its apex is a zone starting again inside the
/// corner, not a braking point [m].
const CM_MIN_TO_APEX_M: f64 = 50.0;
/// LB1: the late braking distance at the smallest and largest draw, before the size [m]
/// (estimate: a misjudged braking point of a few car lengths).
const CM_HOT_LATE_M: (f64, f64) = (4.0, 12.0);
/// LB1: the scrub for an entry `x` times too fast is `1 - CM_HOT_K * (x - 1)` (calibrated by
/// the solo late-brake probe).
const CM_HOT_K: f64 = 0.5;

/// Budget an early-braking error by the extra work deliverable over the
/// misjudged distance, as for a late marker. A constant percentage alone
/// removes speed squared worth of energy, including on fast, mild bends.
/// The old factor is still the maximum severity, especially at low speed.
fn early_brake_scale(draw: f64, size: f64, entry_mps: f64, decel: f64) -> f64 {
    let (lo, hi) = CM_HOT_LATE_M;
    let early_m = (lo + (draw - 0.08) / 0.12 * (hi - lo)) * size;
    let work_limit = (1.0 - 2.0 * decel * early_m / entry_mps.max(1.0).powi(2))
        .max(0.0)
        .sqrt();
    (1.0 - draw * size).max(CM_OVERSLOW_MIN).max(work_limit)
}

/// How long the last complete [`TrafficView`] is kept, dead reckoned, while the delayed
/// snapshot is incomplete [ticks] (1.0 s; ADR-0011 audit N3). After that the speed target
/// is capped at the perceived speed until a complete view returns.
const VIEW_HOLD_TICKS: u32 = (1.0 / SIM_DT + 0.5) as u32;

/// 1 tick の観測。**すべて読み出し専用の借用**。
pub struct DriverObservation<'a> {
    /// Absolute simulation decision tick, shared with authority orchestration.
    pub sim_tick: u64,
    /// Discrete authority refresh; transport only until maneuver policy is frozen.
    pub blue_flag: Option<BlueFlagSignal>,
    /// トラック幾何。
    pub track: &'a Track,
    /// 走行可能域。
    pub corridor: &'a Corridor,
    /// 目標トラジェクトリ。
    pub trajectory: &'a Trajectory,
    /// 速度プロファイル。
    pub speed_profile: &'a SpeedProfile,
    /// 自車の物理状態（読み出しのみ）。
    pub state: &'a VehicleState,
    /// 呼び出し側（TASK-2-3 では `sim-core`）が `world_to_track` で求めた真値。
    pub coord: TrackCoord,
    /// 同一 tick の全車の真値（自車含む・TASK-3-8）。呼び出し側は自車を除く前処理を
    /// 行わず、そのまま渡してよい（遅延スナップショットが自車を ID で除く）。
    pub neighbours: &'a [NeighbourTruth],
    /// This car's identity among the race cars (`NeighbourTruth::id` of the ego).
    /// Used to exclude the ego from the full delayed traffic snapshot.
    pub ego_id: u32,
    /// Number of cars in the race, the bound and coverage target of the full
    /// delayed traffic snapshot (TASK-4-8 B2-2).
    pub race_car_count: u32,
    /// 基準線からの目標横オフセット [m]（TASK-4-4）。AI 出力の直接操作ではなく、
    /// Planner がこれを起点にオフセット経路の遷移を作る（原則 1 適合）。
    /// Phase 4 では常に `0.0`（TASK-4-7 で Decision 由来の値へ付け替える可能性あり）。
    pub target_offset_m: f64,
    /// Whether Avoidance (the lateral emergency move) may start. `false` leaves the
    /// longitudinal interaction law on and only switches the evasive move off.
    pub avoidance_enabled: bool,
    /// 自車半長 [m]（TASK-4-7b）。
    pub ego_half_length: f64,
    /// 自車半幅 [m]（TASK-4-7b）。
    pub ego_half_width: f64,
    /// The body centre ahead of the centre of gravity along ego's own axis [m] (own dimensions).
    pub ego_center_x: f64,
    /// 直前の物理 tick で自車へ実際に渡されたウェイク。TASK-4-6b では
    /// 縦方向の制動能力だけがこれを読む。
    pub own_aero_wake: AeroWake,
    /// Confirmed laps of every race car, indexed by `NeighbourTruth::id` (race-public
    /// timing data, Phase 5 Amendment 7). Read only to tell whether an opponent is a lap
    /// down (`laps_completed[id] < laps_completed[ego_id]`); an empty slice or a missing
    /// index means unknown, which counts as not lapped.
    pub laps_completed: &'a [u32],
    /// The dash reading (TPMS and fuel gauge; Phase 6A-3, `docs/phase-6-tyres-fuel.md` §3.6):
    /// the World's sensor output for this tick (quantised, 1 Hz sample-and-hold). `None`
    /// when consumables are off. The driver delays it by its perception delay
    /// ([`Driver::perceived_dash`]) and, with the compound brief and the profile family,
    /// forms the grip/mass belief `g_plan` / `m_plan` of the planner (Phase 6A-4).
    pub dash: Option<DashReading>,
    /// The `(grip, mass)` speed-profile family of this car's spec (built once per spec by
    /// the World, only when consumables are on). `None` otherwise: the planner then reads the
    /// reference `speed_profile` (the exact pre-6A path).
    pub profile_family: Option<&'a ProfileFamily>,
    /// The pit call (Phase 6B). `None` touches nothing. While `Some`, the corridor, trajectory
    /// and profiles above are the pit line's.
    pub pit: Option<PitInstruction>,
    /// Track hazard flags set by race control, indexed by `NeighbourTruth::id` (a retired car
    /// stopped on the track: `docs/stopped-car-on-track.md`). The ego's own flag makes it park
    /// by the track side; a flagged other car is a known hazard (yellow zone, stand-off,
    /// flagged Avoidance). An empty slice or a missing index means not flagged, and then no
    /// branch of that contract runs and the output is bitwise what it was.
    pub track_hazards: &'a [bool],
}

/// Whether car `id` is a lap down of the ego (`laps_completed[id] < laps_completed[ego_id]`);
/// unknown (an empty slice or a missing index) counts as not lapped.
pub(crate) fn lapped_by(laps_completed: &[u32], ego_id: u32, id: u32) -> bool {
    match (
        laps_completed.get(ego_id as usize),
        laps_completed.get(id as usize),
    ) {
        (Some(ego), Some(other)) => other < ego,
        _ => false,
    }
}

/// The ego's gap regulation law. The Pressure time gap applies behind the Engagement
/// opponent and, in the lapping approach (ADR-0012 Amendment 2), behind a lapped in-path
/// lead: a car that laps a backmarker closes up on it instead of settling at the normal
/// following gap. Safety stays `v_P` / `v_S`. Otherwise the normal following gap.
/// `pair_h` (Phase 5 GT-style design, G2) is the risk-scaled time gap behind the engagement
/// opponent (`0.20 s - 0.10 s r`), used across the whole engagement; without it the Pressure time
/// gap stays (tests, and the lapping approach below).
/// Overtaking v2 6.36 P: the least lateral target that counts as a set-up offset [m].
pub(crate) const P_SETUP_OFFSET_MIN_M: f64 = 2.0;
/// Overtaking v2 6.36 P: the reference curvature at which the lead has turned in [1/m].
pub(crate) const TURN_IN_KAPPA: f64 = 0.004;
/// Overtaking v2 6.41: the lead's turn-in `s_d` is this far before the station where the reference
/// curvature reaches `TURN_IN_KAPPA` (its body starts yawing earlier) [m].
pub(crate) const S_D_LEAD_M: f64 = 6.0;
/// Overtaking v2 6.21 T: the pair time gap in the slipstream at a power-limited station [s].
pub(crate) const H_TOW_S: f64 = 0.05;

/// Overtaking v3 step 1 (5.5): a braking zone is ahead when the speed profile this long ahead
/// (`s + PRESSURE_BRAKE_LOOK_S v`) ...
pub(crate) const PRESSURE_BRAKE_LOOK_S: f64 = 2.0;
/// ... is this much below the current speed [m/s].
pub(crate) const PRESSURE_BRAKE_DROP_MPS: f64 = 3.0;
/// 5.5b: the floor applies only while the ego closes on its opponent faster than this [m/s].
pub(crate) const PRESSURE_CLOSING_MPS: f64 = 0.5;

/// Overtaking v3 step 1 (5.5): the Pressure time gap with its braking-zone floor. Ahead of a
/// braking zone the gap is at least the driver's braking-onset latency (reaction time plus the
/// perception delay); elsewhere it is unchanged.
pub(crate) fn pressure_gap_with_floor(h: f64, brake_ahead: bool, latency_s: f64) -> f64 {
    if brake_ahead {
        h.max(latency_s)
    } else {
        h
    }
}

/// A new native-join hard source must be visible ahead in the actual delayed
/// view. Car centres are sufficient for a positive here; if an intervening
/// observed car could cover this ray we simply retain the prior policy.
fn native_front_in_view(
    obs: &DriverObservation<'_>,
    own: &PerceivedSelf,
    view: &TrafficView,
    id: u32,
) -> bool {
    let Some(who) = view
        .relative_cars(obs.track)
        .find(|b| b.id == id && b.ds > 0.0 && b.s_dot < own.speed)
    else {
        return false;
    };
    let me = obs.track.frame_at(own.s);
    let eye = me.position + me.lateral * own.t;
    let yaw = own.heading_error + obs.trajectory.heading_offset_at(own.s);
    let face = me.tangent * yaw.dcos() + me.lateral * yaw.dsin();
    let f = obs.track.frame_at(obs.track.wrap_s(own.s + who.ds));
    let ray = f.position + f.lateral * who.t - eye;
    let length = ray.length();
    if length <= 0.0 || ray.dot(face) <= 0.0 {
        return false;
    }
    let axis = ray * (1.0 / length);
    !view
        .relative_cars(obs.track)
        .filter(|b| b.id != id)
        .any(|b| {
            let f = obs.track.frame_at(obs.track.wrap_s(own.s + b.ds));
            let delta = f.position + f.lateral * b.t - eye;
            let along = delta.dot(axis);
            along > 0.0
                && along < length
                && (delta - axis * along).length() <= b.half_length.dhypot(b.half_width)
        })
}

pub(crate) fn select_gap_law(
    model: &DriverModel,
    pressure: Option<Pressure>,
    lead: Option<u32>,
    lapped: &dyn Fn(u32) -> bool,
    pair_h: Option<f64>,
) -> GapLaw {
    match (pressure, lead) {
        (Some(p), Some(id)) if id == p.opponent => GapLaw {
            h: pair_h.unwrap_or_else(|| pressure_time_gap(model.aggression)),
        },
        (_, Some(id)) if lapped(id) => GapLaw {
            h: pressure_time_gap(model.aggression),
        },
        _ => GapLaw { h: time_gap(model) },
    }
}

/// Last stage that changed a pedal from nominal feedback, or had explicit hold authority.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PedalRestriction {
    #[default]
    /// Nominal longitudinal feedback, unchanged by a later stage.
    Controller,
    /// Soft gap or start-yield coast suppressed the feedback braking demand.
    GapCoast,
    /// Available tyre grip reduced the feedback brake demand.
    TyreBrakeLimit,
    /// Trail braking or driver mistake adjusted the brake demand.
    TrailOrMistake,
    /// The in-path hard safety bound increased brake demand.
    SafetyFeedForward,
    /// Slide stabilization reduced throttle demand.
    SlideThrottleLimit,
    /// Available driven-axle traction reduced throttle demand.
    TractionLimit,
    /// The requested pedal exceeded the permitted change per update.
    PedalRateLimit,
    /// Racecraft v2: the throttle closed before a limit was reached.
    LiftAhead,
    /// A flagged incident, standing obstacle or queue cut a pedal.
    FlaggedHazard,
    /// The overlapping engagement safety bound cut a pedal.
    OverlapSafety,
    /// Green-flag passing preparation cut a pedal.
    GreenPreparation,
    /// Wheel lock feedback released the front brakes.
    FrontLockRelease,
    /// Off-track recovery wrote a pedal.
    Rejoin,
    /// Pit lane speed limiter cut throttle.
    PitLimiter,
    /// Pit crew authority forced the box hold.
    PitBoxHold,
    /// A test-only override limited throttle.
    TestThrottleCap,
}

/// Read-only provenance for the actual published pedals, separate from target telemetry.
/// Both channels can have different writers: e.g. a hazard lift and a lock-up brake release.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PedalRestrictions {
    /// Last observed throttle authority.
    pub throttle: PedalRestriction,
    /// Last observed brake authority.
    pub brake: PedalRestriction,
}

impl PedalRestrictions {
    fn record(&mut self, source: PedalRestriction, before: (f64, f64), input: &ControlInput) {
        if before.0.to_bits() != input.throttle.to_bits() {
            self.throttle = source;
        }
        if before.1.to_bits() != input.brake.to_bits() {
            self.brake = source;
        }
    }
}

/// Driver AI 本体。
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub struct Driver {
    blue_flag: BlueFlagTransport,
    model: DriverModel,
    /// The driver's own `pace`, once a pace bias has been set.
    pace_base: Option<f64>,
    state: DriverState,
    envelope: PerformanceEnvelope,
    perception: Perception,
    /// Full all-car delayed snapshot ring (B2-2): the exact source of the noisy
    /// [`TrafficView`]; draws no random numbers.
    snapshots: SnapshotBuffer,
    /// Blue-flag yielding state machine (B2-3). Idle and inert without a signal.
    yielding: YieldMachine,
    /// Phase 5 engagement belief (attacker Assess/Pressure). Inert (no output, no
    /// state touched) unless the driver is Following a lead.
    engagement: EngagementMachine,
    green_prep: crate::green_preparation::GreenPreparation,
    centre_grid: bool,
    passing_release: crate::launch_line::passing_release::History,
    road_grid: bool,
    /// The Pressure request of the previous tick (applied to the next tick's gap law).
    pressure: Option<Pressure>,
    /// The binding limiter of the previous tick was the engagement opponent's bound (the input
    /// of the advantage `A_str`; Phase 5 redesign §2.1).
    opp_bound: bool,
    /// `(v_safe, its car)` of the latest update (telemetry only).
    last_v_safe: (f64, Option<u32>),
    /// Upper power/mass estimate for a rival on the same Formula specification.
    grid_peer_power: f64,
    /// Telemetry only (safety bound observation): `(lead id, its actual (progress, speed) per
    /// tick)`; diagnosis only, the true future.
    safe_hs: Option<(u32, std::sync::Arc<Vec<(f64, f64)>>)>,
    /// Telemetry only: `[vc_used, vl_true, vsafe_truev, vsafe_hind, gap, a_brake, the same bound
    /// recomputed unchanged, paired, ds, projected hl of the lead, perception delay]` when the
    /// hindsight lead sets `v_safe` through the expected bound this tick.
    safe_diag: Option<[f64; 13]>,
    /// Safety bound contract C-d1/C-d2: `(delay, geometry)` corrections of the following gap
    /// (default off, bitwise).
    follow_gap_fix: (bool, bool),
    /// APP1 fix S (switch, `Driver::set_start_lanes`): hold the grid lane and follow at the
    /// minimum gap from the start until near the first corner. Default off (bitwise).
    start_lanes: bool,
    look: crate::look::Look,
    /// Racecraft v2 (`docs/driving/DESIGN-CONTRACT.md`). Off by default: nothing runs.
    racecraft: crate::racecraft::Racecraft,
    persona_battle: bool,
    /// The chequered flag has been shown to this driver ([`Driver::note_race_over`]).
    race_over: bool,
    /// APP1 fix S4: the start, from the first update with the switch on.
    start_phase: Option<StartPhase>,
    /// Telemetry only (APP1 S3 D1): `(wanted t, clamped t, final target offset)` of the side
    /// clearance on the latest update.
    diag_side: (f64, f64, f64),
    /// APP1 S8 telemetry: start-yield ticks and the last yield target.
    diag_yield: (u32, Option<u32>),
    /// APP1 S9 telemetry: ticks a wanted merge was blocked by gate (a) lead, (b) lag, (c) beside,
    /// and ticks in tuck-in.
    diag_gate: [u32; 4],
    /// APP1 S9: the start-yield range has been passed (latched).
    start_yield_over: bool,
    /// Contract AF1 (switch): the abort-feasible closing cap. Default off (bitwise).
    abort_feasible: bool,
    /// Contract AF1: the target car's perceived speed over the last ticks `(id, s_dot)`
    /// (the lead acceleration over 0.1 s). Only kept while the switch is on.
    af_hist: std::collections::VecDeque<(u32, f64)>,
    /// Contract AF1 (telemetry): the cap of the latest update (`inf` when none).
    last_af_cap: f64,
    /// Contract BP1 (switch): no out-braking before a Go. Default off (bitwise).
    brake_with_lead: bool,
    /// Contract BP1: the target's perceived speed over the last ticks `(id, s_dot)`
    /// (read only; kept every tick so the telemetry is identical with the switch on or off).
    bwl_hist: std::collections::VecDeque<(u32, f64)>,
    /// Contract BP1 (telemetry): `[v_hat_l, cap, window (0/1)]` of the latest update (`NaN`/`inf` when none).
    last_bwl: [f64; 3],
    /// Contract OV1 (telemetry): the hard bound of the latest update [m/s].
    last_v_hard: f64,
    /// The gap law of the latest update (telemetry): `(h, kind)`, kind 0 the normal following
    /// gap, 1 the Pressure pair gap, 2 the tow gap, 3 raised by the braking-zone floor.
    last_law: (f64, u8),
    /// Overtaking v2 6.36 1c telemetry: (`release_predicted`, `v_X`, mirror pair, lead id).
    last_p_debug: (Option<u32>, f64, bool, Option<u32>),
    /// Telemetry only (`docs/overtaking-inventory.md` Z, ego-bias measurement): the binding
    /// speed limiter of the latest update, `(kind, v_lim, v_free)`; kind 0 the free target, 1 the
    /// gap law, 2 the safety bound of a car, 3 the conflict bound `v_X`.
    last_limiter: (u8, f64, f64),
    /// Whether the engagement machine may commit an attack (Pressure to Attack). `false`
    /// keeps Assess/Pressure, the room obligation and every safety layer, and only removes the
    /// commit (the overtaking pause, phase-5-overtaking-study.md §4.2). Default `true`.
    attack_commits_enabled: bool,
    script_attack_without_gap_for_tests: bool,
    /// Overtaking v2 6.21 T: in Pressure at a power-limited station the pair time gap is the tow
    /// gap. Set only by [`Driver::set_attack_commits_enabled`] (default false, bitwise).
    tow_close: bool,
    brake_scale_for_tests: Option<Option<f64>>,
    /// LB1: 0 the A2 late braking (bitwise), 1 the hot entry ([`CornerMistake::HotEntry`]).
    late_brake_mode: u8,
    /// Contract HW1: the hot entry runs wide and the ownership prediction reads a hot lead
    /// (default false, bitwise).
    hot_wide: bool,
    /// A called car keeps its share of the road up to the pit entry (default false, bitwise).
    pit_call_keeps_room: bool,
    /// HW1: this tick's outward target offset of a hot entry [m] (0 without one).
    hot_wide_offset: f64,
    /// HW1: the wide line of the present hot entry, kept for its corner (not the mistake's time).
    hot_wide_cur: Option<crate::hot_wide::HotWide>,
    /// Contract PL1: power-limited by the grip, not the curvature (default false, bitwise).
    pl_by_grip: bool,
    /// LB1 probe (test hook): the next braking-zone entry draws this mistake kind for sure
    /// (0 over-slowed, 1 late braking), once.
    cm_force_for_tests: Option<u8>,
    /// Late-brake LB1 probe (test hook): the planner's entry overspeed scale, set every tick.
    entry_scale_for_tests: Option<Option<f64>>,
    /// Test hook (realistic R4 `broken_lead`): a power failure, the throttle output capped.
    throttle_cap_for_tests: Option<f64>,
    /// Overtaking v3 G2 (P row, test hook): evaluate the ownership predictions against this car
    /// every tick, and keep the first one taken at the braking onset.
    own_probe_for_tests: Option<u32>,
    own_probe_last: Option<OwnTelemetry>,
    own_probe_onset: Option<OwnTelemetry>,
    own_probe_zones: Option<Vec<crate::dive_limits::HeavyZone>>,
    /// Test hook: the ego's interaction with other cars is dropped (no gap law, no safety bound),
    /// while the view and the lead model stay (the prediction reads them).
    safety_off_for_tests: bool,
    /// The defender's room obligations (Phase 5 A+B, B2).
    room: RoomTracker,
    /// The risk appetite `r` of this driver (Amendment R1), fixed by the model.
    risk: f64,
    /// Pace estimates and anomaly flags of the other cars (ADR-0012). Built from the
    /// driver's own TrafficView only; draws no random numbers.
    lead_model: LeadModel,
    last_sim_tick: u64,
    decision: Decision,
    planner: Planner,
    controller: Controller,
    /// Front-lock release (tactile delay line + rule). Applied to the finished
    /// Controller brake only; draws no random numbers.
    lock_release: LockRelease,
    rear_lock: LockRelease,
    /// ... and of the rear wheels spinning.
    rear_spin: LockRelease,
    /// REJOIN-1 off-track rejoin (Phase 5 Amendment 4 §4).
    rejoin: Rejoin,
    /// The pit stop machine (Phase 6B). Inert without an instruction.
    pit: PitMachine,
    /// The retiring car's stop plan (`docs/stopped-car-on-track.md` 4.2), fixed on the first tick
    /// its own hazard flag is set. `None` (always, without a flag) touches nothing.
    retire_stop: Option<RetireStop>,
    /// The low-speed pass by eye round a standing flagged car (A1.3); idle without a flag.
    eye: EyePass,
    back_off: crate::back_off::BackOff,
    /// The track-frame tracker of the pass by eye and of the retiring car's park approach.
    eye_steer: EyeSteer,
    /// Read-only telemetry of the pass by eye (docs/stopped-car-on-track.md A3.8): the phase at the
    /// end of the tick (0 idle, 1 latched, 2 way back) and whether the track-frame tracker wrote the
    /// steering. Nothing in the control path reads it.
    diag_eye: (u8, bool),
    stab_buffer: VecDeque<PerceivedSelf>,
    stab_capacity: usize,
    rng_mistake: Rng,
    /// Perceived pressure from behind, 0..1.
    pressure_level: f64,
    /// Contract M1 (`docs/overtaking-inventory.md` F): a corner mistake's size grows by
    /// `1 + k * pressure_level`. Default 0 (bitwise the behaviour before).
    mistake_press_size_k: f64,
    /// Overtaking v3 A2 (`docs/overtaking-v3-step5.md`), default off.
    corner_mistakes_enabled: bool,
    rng_corner: Rng,
    cm_prev_zone: bool,
    cm_active: Option<(CornerMistake, u32)>,
    corner_mistakes: u32,
    /// Overtaking v3 step 1 (`docs/overtaking-v3-step1.md` 5.1, 5.4, 5.5), default off.
    pressure_hold_enabled: bool,
    /// Overtaking v3 A1 (`docs/overtaking-v3-step4.md`): the tyre skill in the grip belief,
    /// default off.
    tyre_skill_enabled: bool,
    flat_out_straights_enabled: bool,
    /// Overtaking v3 S4 (F1b): the pit-exit return waits while a car is alongside or closing.
    pit_return_check_enabled: bool,
    rng_precision: Rng,
    // --- 読み出しキャッシュ ---
    last_intent: DriverIntent,
    last_plan: Plan,
    last_perceived: PerceivedSelf,
    last_gap: Option<PerceivedGap>,
    last_view: TrafficView,
    last_input: ControlInput,
    last_pedal_restrictions: PedalRestrictions,
    /// Whether a complete view has been seen (before that, an incomplete snapshot is only
    /// the delay buffer filling up and nothing is held or capped).
    view_seen_complete: bool,
    /// Consecutive ticks the delayed snapshot has been incomplete since a complete one.
    view_lost_ticks: u32,
    /// The dash reading as perceived (delayed by the perception delay); draws no random numbers.
    dash_delay: DashDelay,
    last_dash: Option<DashReading>,
    /// The series' published compound data (Phase 6A-4). `None` (the default) keeps the
    /// planner on the reference profile: the grip belief needs it.
    compound_brief: Option<CompoundBrief>,
    /// The `c_feel` / slide-event state of the grip belief (Phase 6A-4).
    grip: GripBelief,
    /// The grip/mass belief of the latest tick (`None` when it was not formed).
    last_grip: Option<GripPlan>,
    /// Test-only (feature `grip-belief-override`): replaces `g_plan` after the belief is formed.
    #[cfg(feature = "grip-belief-override")]
    forced_g_plan: Option<f64>,
}

impl Driver {
    /// `VehicleParams` から [`PerformanceEnvelope`] を内部で 1 度だけ導出する。
    ///
    /// `rng` は「このドライバー個体の」系列（呼び出し側が `race.derive("driver:NN")`
    /// などで用意する）。ここから `derive` で 3 本の副系列へ分ける。他車の認知ノイズは
    /// `"perception"` 系列から引く（新しい系列は作らない）。**`update` の中では `derive` を呼ばない**（派生順非依存なので
    /// 生成順序を変えても系列は一致する。T-AI-08）。
    pub fn new(
        model: DriverModel,
        params: &VehicleParams,
        rng: Rng,
    ) -> Result<Driver, DriverModelError> {
        model.validate()?;
        let perception = Perception::new(&model, rng.derive("perception"));
        let decision = Decision::new();
        let controller = Controller::new(&model, params);
        let mut planner = Planner::new();
        planner.set_settle_bandwidth(controller.lateral_gains());
        planner.set_ego_half_width(0.5 * params.dimensions.width);
        let stab_capacity = perception.stabilisation_delay_ticks() + 1;
        let preview_delay = perception.preview_delay_ticks();
        let risk = risk_appetite(model.risk_tolerance, model.aggression);
        let mut racecraft = crate::racecraft::Racecraft::default();
        racecraft.set_line(model.cornering_skill, rng.derive("line_pref"));
        Ok(Driver {
            blue_flag: BlueFlagTransport::new(preview_delay),
            model,
            pace_base: None,
            state: DriverState::initial(),
            envelope: PerformanceEnvelope::from_params(params),
            perception,
            snapshots: SnapshotBuffer::new(preview_delay),
            yielding: YieldMachine::new(),
            green_prep: crate::green_preparation::GreenPreparation::new(),
            centre_grid: false,
            passing_release: crate::launch_line::passing_release::History::default(),
            road_grid: false,
            engagement: {
                let mut e = EngagementMachine::new();
                e.set_own_delay_s(preview_delay as f64 * SIM_DT);
                e
            },
            pressure: None,
            opp_bound: false,
            grid_peer_power: crate::launch_line::merge_choice::peer_power_per_kg(params),
            last_v_safe: (f64::INFINITY, None),
            safe_hs: None,
            safe_diag: None,
            follow_gap_fix: (false, false),
            start_lanes: false,
            look: crate::look::Look::default(),
            racecraft,
            persona_battle: false,
            race_over: false,
            start_phase: None,
            diag_side: (0.0, 0.0, 0.0),
            diag_yield: (0, None),
            diag_gate: [0; 4],
            start_yield_over: false,
            abort_feasible: false,
            af_hist: std::collections::VecDeque::new(),
            last_af_cap: f64::INFINITY,
            brake_with_lead: false,
            bwl_hist: std::collections::VecDeque::new(),
            last_bwl: [f64::NAN, f64::INFINITY, 0.0],
            last_v_hard: f64::INFINITY,
            last_law: (0.0, 0),
            last_p_debug: (None, f64::INFINITY, false, None),
            last_limiter: (0, f64::INFINITY, f64::INFINITY),
            attack_commits_enabled: true,
            script_attack_without_gap_for_tests: false,
            tow_close: false,
            brake_scale_for_tests: None,
            late_brake_mode: 0,
            hot_wide: false,
            pit_call_keeps_room: false,
            hot_wide_offset: 0.0,
            hot_wide_cur: None,
            pl_by_grip: false,
            cm_force_for_tests: None,
            entry_scale_for_tests: None,
            throttle_cap_for_tests: None,
            own_probe_for_tests: None,
            own_probe_zones: None,
            own_probe_last: None,
            own_probe_onset: None,
            safety_off_for_tests: false,
            room: RoomTracker::default(),
            risk,
            lead_model: LeadModel::new(),
            last_sim_tick: 0,
            decision,
            planner,
            controller,
            lock_release: LockRelease::new(),
            rear_lock: LockRelease::new(),
            rear_spin: LockRelease::new(),
            rejoin: Rejoin::default(),
            pit: PitMachine::new(params),
            retire_stop: None,
            eye: EyePass::default(),
            back_off: Default::default(),
            eye_steer: EyeSteer::new(params),
            diag_eye: (0, false),
            stab_buffer: VecDeque::with_capacity(stab_capacity),
            stab_capacity,
            rng_mistake: rng.derive("mistake"),
            pressure_level: 0.0,
            mistake_press_size_k: 0.0,
            corner_mistakes_enabled: false,
            rng_corner: rng.derive("corner_mistake"),
            cm_prev_zone: false,
            cm_active: None,
            corner_mistakes: 0,
            pressure_hold_enabled: false,
            tyre_skill_enabled: false,
            flat_out_straights_enabled: false,
            pit_return_check_enabled: false,
            rng_precision: rng.derive("precision"),
            last_intent: DriverIntent {
                mode: crate::DriverMode::FreeAir,
                target_gap: 0.0,
                avoidance: None,
            },
            last_plan: Plan::zeroed(),
            last_perceived: PerceivedSelf::zeroed(),
            last_gap: None,
            last_view: TrafficView::empty(),
            last_input: ControlInput::default(),
            last_pedal_restrictions: PedalRestrictions::default(),
            view_seen_complete: false,
            view_lost_ticks: 0,
            dash_delay: DashDelay::new(preview_delay),
            last_dash: None,
            compound_brief: None,
            grip: GripBelief::new(),
            last_grip: None,
            #[cfg(feature = "grip-belief-override")]
            forced_g_plan: None,
        })
    }

    /// **1 Simulation Tick（[`SIM_DT`] 固定）進める。`dt` を引数に取らない。**
    ///
    /// 内部順序（決定性のため固定）:
    /// 真値の組み立て → `Perception::update` → Decision → Planner → Controller
    /// → confidence / ミス更新 → 返却。
    pub fn update(&mut self, obs: &DriverObservation<'_>) -> ControlInput {
        self.blue_flag.update(obs.sim_tick, obs.blue_flag);
        // Full delayed traffic snapshot (B2-2): store-only, no RNG, no output effect.
        self.snapshots
            .push(obs.sim_tick, obs.ego_id, obs.race_car_count, obs.neighbours);
        self.last_sim_tick = obs.sim_tick;
        // Dash reading through the same perception delay (store-only in 6A-3).
        self.last_dash = self.dash_delay.push(obs.dash);
        let truth = self.assemble_truth(obs);
        // Pit machine (Phase 6B): `None` without an instruction, and then nothing below changes.
        let pit_cmd = self.pit.update(
            obs.pit.as_ref(),
            obs.track,
            (
                truth.s,
                truth.t,
                truth.speed,
                wrap_angle(truth.heading_error + obs.trajectory.heading_offset_at(truth.s)),
            ),
        );

        // A held car has parked in its own box. A racing manoeuvre cannot
        // survive the stop and steer it back across the apron on departure.
        if pit_cmd.is_some_and(|c| c.hold) {
            self.planner.cancel_parked_engagement();
        }
        // Perception: 予見経路（遅延 + 低域ノイズ）。他車は遅延済みスナップショットから
        // 作る唯一の認知経路 `TrafficView` だけ（ADR-0011 §1）。自車のノイズに続けて、同じ
        // 乱数系列から車 ID 昇順に車ごとのノイズを引く（他車ゼロなら乱数消費ゼロ）。
        let perceived = self.perception.update(&truth);
        let fresh_view = {
            let raw = self.snapshots.snapshot(obs.sim_tick);
            self.perception
                .observe_traffic(&raw, perceived.s, obs.track)
        };
        let view_fresh = fresh_view.is_complete();
        let v_p = perceived.speed.max(0.0);
        // 不完全なスナップショットは最後の完全な view を保持し（定速の推測航法、最長 1.0 s）、
        // それを超えたら知覚速度で速度目標を頭打ちにする（監査 N3。fail-open の是正）。
        let (view, stale_cap) = self.hold_view(fresh_view, perceived.s, v_p, obs.track);
        // Exit give-way (Phase 6B Amendment 2): `None` without a pit call.
        let give_way = if pit_cmd.is_some() || self.pit.give_way_after_call() {
            self.pit.give_way(
                view.relative_cars(obs.track),
                obs.track,
                obs.trajectory,
                &perceived,
                self.pit_return_check_enabled
                    .then_some((obs.ego_half_length, obs.ego_half_width)),
            )
        } else {
            None
        };
        // Lane bypass (procedure contract 7.4): `None` without a pit call.
        let bypass = pit_cmd.and_then(|_| {
            self.pit.bypass(
                view.relative_cars(obs.track),
                obs.track,
                obs.pit.as_ref(),
                &perceived,
                obs.ego_half_length,
                obs.ego_half_width,
            )
        });
        let scenario_offset = match give_way {
            Some(g) => obs.target_offset_m + g.offset,
            None => obs.target_offset_m,
        };
        // A car race control has retired on the track brakes moderately and pulls to the nearer
        // track edge (docs/stopped-car-on-track.md 4.2): a scenario-level offset toward the
        // park side and a speed cap to the stop point. Without the flag nothing here runs.
        let retire = if flagged(obs.track_hazards, obs.ego_id) {
            let stop = self.retire_stop.get_or_insert_with(|| {
                RetireStop::begin(
                    obs.track,
                    obs.corridor,
                    truth.s,
                    truth.t,
                    truth.speed.max(0.0),
                )
            });
            Some(stop.step(
                obs.track,
                obs.corridor,
                obs.trajectory,
                truth.s,
                truth.t,
                truth.speed,
                obs.ego_half_width,
                view.relative_cars(obs.track),
                obs.ego_half_length,
            ))
        } else {
            self.retire_stop = None;
            None
        };
        let scenario_offset = match retire {
            Some(r) => scenario_offset + r.offset,
            None => scenario_offset,
        };
        // 安定化経路: 遅延 0 の最新真値を短いバッファに通す（0.08 s 相当）。
        self.stab_buffer.push_front(self.perception.latest());
        while self.stab_buffer.len() > self.stab_capacity {
            self.stab_buffer.pop_back();
        }
        let stab_idx = self
            .perception
            .stabilisation_delay_ticks()
            .min(self.stab_buffer.len().saturating_sub(1));
        let stabilise = self.stab_buffer[stab_idx];

        // Grip/mass belief (Phase 6A-4, `docs/phase-6-tyres-fuel.md` §3.6): from the delayed
        // dash, the series' compound brief and the felt slide of the perceived self state
        // only. Formed only with the dash, the brief and the car's profile family; otherwise
        // `env_eff` is `None` and every consumer below reads the nominal envelope and the
        // reference profile exactly as before.
        // Overtaking v3 A2: corner mistakes (their causes act on this tick's plan and controls).
        if self.corner_mistakes_enabled {
            self.corner_mistake_step(obs, obs.track.wrap_s(perceived.s));
        }
        // HW1: the wide line of a hot entry (0 without one: the sum is unchanged bitwise only
        // when the switch is on; with it off nothing is added).
        let scenario_offset = if self.hot_wide {
            // HW1: from the turn-in, the outward offset clamped to the room left on the road at
            // every station; it ends where the line itself reaches the outside (the clamp leaves
            // nothing) after the tightest point, or at the corner's end.
            self.hot_wide_offset = 0.0;
            let s_w = obs.track.wrap_s(perceived.s);
            if let Some(w) = self.hot_wide_cur {
                if w.past(obs.track, s_w) {
                    self.hot_wide_cur = None;
                } else if w.started(obs.track, s_w) {
                    let look = offset_transition_length(
                        w.offset.abs(),
                        v_p,
                        self.model.reaction_time,
                        &self.envelope,
                    );
                    self.hot_wide_offset = w.offset_at(
                        obs.track,
                        obs.trajectory,
                        obs.corridor,
                        obs.ego_half_width,
                        s_w,
                        look,
                    );
                    if w.after_apex(obs.track, s_w)
                        && self.hot_wide_offset.abs() < crate::hot_wide::END_OFFSET_M
                    {
                        self.hot_wide_offset = 0.0;
                        self.hot_wide_cur = None;
                    }
                }
            }
            scenario_offset + self.hot_wide_offset
        } else {
            scenario_offset
        };
        if let Some(f) = self.brake_scale_for_tests {
            self.planner.set_mistake_brake_scale(f);
        }
        if let Some(f) = self.entry_scale_for_tests {
            self.planner.set_mistake_entry_scale(f);
        }
        let grip_plan = self.form_grip_belief(&perceived, obs.profile_family.is_some());
        self.last_grip = grip_plan;
        let env_eff = grip_plan.map(|p| scaled_envelope(&self.envelope, p.g_plan, p.m_plan));
        let envelope: &PerformanceEnvelope = env_eff.as_ref().unwrap_or(&self.envelope);
        let family_cap = match (grip_plan, obs.profile_family) {
            (Some(p), Some(family)) => Some(FamilyCap {
                family,
                g: p.g_plan,
                m: p.m_plan,
            }),
            _ => None,
        };
        // 他車との相互作用（ADR-0011 §2, §3）: 計画経路上（in-path）の先行車と安全上限
        // `v_S`、車間調整則（Pressure なら時間車間と追加車間が変わる）。
        let s_p = obs.track.wrap_s(perceived.s);
        // Any extension must be the route used by following, braking and
        // steering on this same observation, before assessing the traffic.
        let mut committed_offset = self.last_plan.offset.map(|o| o.lateral);
        if self.start_lanes
            && self.green_prep.enabled
            && !self.start_yield_over
            && !self.centre_grid
            && !self.road_grid
            && obs.track.name() == "Aoyama Ring"
            && self.engagement.clear_road_release
            && self
                .planner
                .may_extend_column(obs.track, s_p, perceived.speed)
            && view_fresh
            && view.is_complete()
            && pit_cmd.is_none()
            && retire.is_none()
            && !self.rejoin.active()
            && !self.yielding.is_active()
            && !obs.track_hazards.iter().any(|&h| h)
            && self.engagement.target_offset().is_none()
        {
            if let Some(crate::lateral::LateralPath::Lane(lane)) = committed_offset {
                if let Some(next) = crate::launch_line::column::extend(
                    obs,
                    &view,
                    &perceived,
                    lane,
                    envelope,
                    self.model.reaction_time,
                ) {
                    if self.planner.extend_grid_lane(lane, next) {
                        committed_offset = Some(crate::lateral::LateralPath::Lane(next));
                    }
                }
            }
        }
        // Overtaking v2 6.36 P: while the ego holds a set-up offset on the latched opponent and
        // that opponent has not turned in yet (its station's reference curvature below
        // `TURN_IN_KAPPA`), the opponent's predicted overlap does not put it in path; its current
        // overlap still does. Behind the overtaking switch.
        // APP1 fix S4: the start (the first update's tick) for the time-gap ramp.
        if self.start_lanes && self.start_phase.is_none() {
            self.start_phase = Some(StartPhase { t0: obs.sim_tick });
        }
        let release_predicted = if self.tow_close {
            self.engagement.belief().and_then(|b| {
                let target = self
                    .engagement
                    .target_offset()
                    .unwrap_or(obs.target_offset_m);
                if target.abs() < P_SETUP_OFFSET_MIN_M {
                    return None;
                }
                let opp = view.relative_cars(obs.track).find(|c| c.id == b.opponent)?;
                let s_c = obs.track.wrap_s(perceived.s + opp.ds);
                (opp.ds > 0.0
                    && obs
                        .trajectory
                        .curvature_at(obs.track.wrap_s(s_c + S_D_LEAD_M))
                        .abs()
                        < TURN_IN_KAPPA)
                    .then_some(b.opponent)
            })
        } else {
            None
        };
        let a_brake = brake_accel(
            envelope,
            v_p,
            obs.trajectory.curvature_at(s_p),
            self.model.braking_skill,
            obs.own_aero_wake,
        );
        // The two columns of the grid stay parallel until the exit of the first corner: over that
        // stretch the line crosses the road, and a field that leaves its columns there moves
        // diagonally all at once. The racecraft takes over where the hold ends: the lateral, the
        // pedals and what it expects of the cars ahead (contract 3.4).
        let in_grid_columns = self.start_lanes && self.planner.paired_hold(obs.track, perceived.s);
        let lift = self.racecraft.on(crate::racecraft::part::LIFT) && !in_grid_columns;
        if self.racecraft.on(crate::racecraft::part::LIFT) {
            self.planner.set_lift(lift);
        }
        if self.racecraft.on(crate::racecraft::part::RUNNING) {
            self.lead_model.set_running_not_broken(!in_grid_columns);
        }
        // Racecraft v2: the brakes weaken as the car slows (less downforce, less drag).
        if self.racecraft.on(crate::racecraft::part::BRAKES) {
            self.lead_model.set_brakes(Some(std::array::from_fn(|n| {
                brake_accel(
                    envelope,
                    (10.0 * n as f64).min(v_p.max(10.0)),
                    obs.trajectory.curvature_at(s_p),
                    self.model.braking_skill,
                    obs.own_aero_wake,
                )
            })));
        }
        // 直線の制動能力（`a_ref`）: 見る範囲（assess の horizon、監査 N2）を決める。
        let a_brake_straight = brake_accel(
            envelope,
            v_p,
            0.0,
            self.model.braking_skill,
            obs.own_aero_wake,
        );
        let tau = reaction_lag(self.model.reaction_time);
        // Racecraft v2 (contract 3.5 F): while any car is flagged, one that has stood for long is an
        // obstacle to go round as well, not the tail of a queue to wait behind for good.
        let stood_too: Vec<bool>;
        let hazards = if obs.track_hazards.iter().any(|&h| h)
            && self.racecraft.on(crate::racecraft::part::RUNNING)
        {
            stood_too = (0u32..)
                .zip(obs.track_hazards)
                .map(|(id, &h)| h || (id != obs.ego_id && self.lead_model.has_stood(id)))
                .collect();
            &stood_too[..]
        } else {
            obs.track_hazards
        };
        let hazard_ctx = HazardContext {
            track: obs.track,
            trajectory: obs.trajectory,
            corridor: obs.corridor,
            speed_profile: obs.speed_profile,
            envelope,
            committed_offset,
            scenario_offset,
            ego_half_length: obs.ego_half_length,
            ego_half_width: obs.ego_half_width,
            preview_delay_s: self.perception.preview_delay_ticks() as f64 * SIM_DT,
            avoidance_enabled: obs.avoidance_enabled,
            hazards,
            pit_queue: obs.pit.is_some()
                && self.pit.phase() == Some(crate::pit::PitPhase::Approach),
        };
        // Flagged cars (docs/stopped-car-on-track.md, Amendment 1): the path of the ego for the
        // approach cap and the pass by eye. Nothing below runs, and nothing is read, without a flag
        // in the observation.
        let any_hazard = obs.track_hazards.iter().any(|&h| h);
        let hz_planned_t =
            |s: f64| obs.trajectory.t_at(s) + committed_offset.map_or(0.0, |p| p.dt(obs.track, s));
        let hz_line_t = |s: f64| obs.trajectory.t_at(s);
        let hz_transition_len =
            |delta: f64| offset_transition_length(delta, v_p, self.model.reaction_time, envelope);
        let hz_entry_path = PathCtx {
            track: obs.track,
            ego_s: perceived.s,
            ego_t: perceived.t,
            ego_speed: v_p,
            ego_half_length: obs.ego_half_length,
            ego_half_width: obs.ego_half_width,
            planned_t: &hz_planned_t,
            line_t: &hz_line_t,
            transition_len: &hz_transition_len,
            release_predicted: None,
        };
        // REJOIN-1: off the track (or spun at low speed) the rejoin owns the steering and caps
        // the speed. `None` without an entry condition (bitwise unchanged).
        // In the pit's box area REJOIN is off (procedure contract section 6).
        let pit_box_area = pit_cmd.is_some_and(|c| c.box_area);
        if pit_box_area && self.rejoin.active() {
            self.rejoin.end_episode();
        }
        // Recovery uses short proprioceptive attitude only once it is
        // already active. Decisions and traffic still use the delayed view.
        let short_attitude =
            (self.rejoin.active() && view_fresh && pit_cmd.is_none() && retire.is_none())
                .then_some(&stabilise);
        // The driver feels a settled rollover directly, rather than deriving
        // it from what a wheel's downward suspension probe calls "grounded".
        // Outside the track only; do not take control from a pit or flagged stop.
        let overturn = if self.rejoin.watches_overturn() && pit_cmd.is_none() && retire.is_none() {
            Self::runoff_overturn_sample(
                obs.track,
                obs.corridor,
                obs.state,
                obs.coord,
                obs.ego_half_length,
                obs.ego_half_width,
            )
        } else {
            None
        };
        let gravel =
            overturn.is_some() && obs.track.surface_at(obs.coord) == sim_track::SurfaceKind::Gravel;
        let rejoin_cmd = self.rejoin.park_overturned(overturn, gravel).or_else(|| {
            (!pit_box_area)
                .then(|| {
                    self.rejoin.update_attitude(
                        &RejoinInput {
                            tick: obs.sim_tick,
                            grip: self.last_grip.map(|g| g.g_plan),
                            perceived: &perceived,
                            track: obs.track,
                            corridor: obs.corridor,
                            trajectory: obs.trajectory,
                            half_length: obs.ego_half_length,
                            half_width: obs.ego_half_width,
                            center_x: obs.ego_center_x,
                            rear_slip: obs.state.wheels[WheelIndex::RearLeft as usize]
                                .slip_ratio
                                .abs()
                                .max(
                                    obs.state.wheels[WheelIndex::RearRight as usize]
                                        .slip_ratio
                                        .abs(),
                                ),
                        },
                        view.relative_cars(obs.track),
                        short_attitude,
                    )
                })
                .flatten()
        });
        // The low-speed pass by eye (A1.3). The retiring car does not pass anything.
        // REJOIN owns the steering and the car's state when it is active (A3.5): the pass ends and
        // gives no command, no cap and no aim.
        let eye_cmd = if any_hazard && retire.is_none() && rejoin_cmd.is_none() {
            self.eye.step(
                &view,
                &perceived,
                &stabilise,
                &hz_entry_path,
                &hazard_ctx,
                &self.eye_steer,
                view_fresh,
                pit_cmd.is_none(),
            )
        } else {
            self.eye.reset();
            None
        };
        let eye_id = eye_cmd.and_then(|e| e.id);
        let back_off = if any_hazard
            && self.racecraft.on(crate::racecraft::part::RUNNING)
            && view_fresh
            && view.is_complete()
            && retire.is_none()
            && rejoin_cmd.is_none()
            && pit_cmd.is_none()
        {
            self.back_off.step(
                &crate::back_off::BackOffInput {
                    track: obs.track,
                    corridor: obs.corridor,
                    own: &stabilise,
                    psi: wrap_angle(
                        stabilise.heading_error + obs.trajectory.heading_offset_at(stabilise.s),
                    ),
                    half_length: obs.ego_half_length,
                    half_width: obs.ego_half_width,
                },
                view.relative_cars(obs.track),
                |id| flagged(hazards, id),
            )
        } else {
            self.back_off.reset();
            None
        };
        self.diag_eye = (self.eye.phase(), false);
        self.decision.set_eye_pass(eye_id);
        // Pace estimates and anomaly flags of the other cars (ADR-0012), from the same view
        // the consumers read. A view that is lost for good leaves the state as it was.
        if view.is_complete() {
            self.lead_model.update(
                view.relative_cars(obs.track),
                &UpdateCtx {
                    tick: obs.sim_tick,
                    track: obs.track,
                    profile: obs.speed_profile,
                    ego_s: perceived.s,
                    ego_speed: v_p,
                    hazard: &hazard_ctx,
                },
            );
        }
        let pred_ctx = PredictCtx {
            model: &self.lead_model,
            profile: obs.speed_profile,
            envelope: &self.envelope,
            trajectory: obs.trajectory,
        };
        // The conflict bound of an armed committed pass (Phase 5 redesign §2.3), from the
        // engagement state of the previous tick; `None` without a running attack.
        let conflict = self.engagement.conflict();
        // The engagement pair (G1): the latched opponent is expected to brake by the mirror braking
        // model and kept `d_pair` away; every other car stays under ADR-0012.
        // Overtaking v3 G2: a Go attack waives the predicted bounds against the opponent only (it leaves
        // the pair and the expected-bound scan below); every other car keeps every bound.
        let own_waiver = self.engagement.ownership_waiver();
        let pair_req = pair_without_waived(
            self.engagement.pair_opponent().map(|opp_id| PairReq {
                opp_id,
                expect: PairExpect {
                    k_b: pair_k_b(self.risk),
                    d_pair: pair_d_pred(self.risk),
                },
            }),
            own_waiver,
        );
        // Parked cars (procedure contract 7.3): `None` without a pit call.
        let parked_box_t = pit_cmd.and_then(|_| obs.track.pit_lane()).map(|p| p.box_t);
        let bypass_id = self.pit.bypass_id();
        let psi_p = wrap_angle(
            perceived.heading_error
                + obs
                    .trajectory
                    .heading_offset_at(obs.track.wrap_s(perceived.s)),
        );
        let gap_fix = crate::interaction::GapFix {
            delay_s: self
                .follow_gap_fix
                .0
                .then(|| self.perception.preview_delay_ticks() as f64 * SIM_DT),
            geom_ego_yaw: self.follow_gap_fix.1.then_some(psi_p),
            road_grid: self.road_grid,
            paired_compression: self.green_prep.enabled
                && self.engagement.clear_road_release
                && view_fresh
                && view.is_complete()
                && pit_cmd.is_none()
                && rejoin_cmd.is_none()
                && retire.is_none()
                && !any_hazard,
            foresee: lift,
            ease: view_fresh && view.is_complete(),
            lanes: None,
        };
        let gap_fix_used = gap_fix;
        let reaction = self.model.reaction_time;
        // One delayed observation frame, one assessor. The optional second query
        // changes the trajectory only; both see the same exclusions and tyre limits.
        let own_off = self.racecraft.off(obs.sim_tick);
        let sense_path = |path: Option<crate::lateral::LateralPath>, pit: &PitMachine| {
            let planned_t =
                |s: f64| obs.trajectory.t_at(s) + path.map_or(0.0, |p| p.dt(obs.track, s));
            let transition_len =
                |delta: f64| offset_transition_length(delta, v_p, reaction, envelope);
            let path_ctx = PathCtx {
                track: obs.track,
                ego_s: perceived.s,
                ego_t: perceived.t,
                ego_speed: v_p,
                ego_half_length: obs.ego_half_length,
                ego_half_width: obs.ego_half_width,
                planned_t: &planned_t,
                line_t: &|s: f64| obs.trajectory.t_at(s),
                transition_len: &transition_len,
                release_predicted,
            };
            // Racecraft v2 (contract 3.5 E): a racing car in a lane of its own sets no speed; the
            // room beside it is the racecraft's.
            let ground = crate::racecraft::Ground {
                track: obs.track,
                trajectory: obs.trajectory,
                corridor: obs.corridor,
                profile: obs.speed_profile,
                envelope,
                s: obs.track.wrap_s(perceived.s),
                v: v_p,
                reaction_time: reaction,
            };
            let half = |l, w, yaw| crate::traffic_gate::projected_half_extents(l, w, yaw);
            let ego = half(obs.ego_half_length, obs.ego_half_width, psi_p);
            // One car is asked about at several times in a row: its place is worked out once,
            // and so is the ego's error on its path.
            let last = std::cell::Cell::new(None);
            let error = std::cell::OnceCell::new();
            let lanes = |c: &crate::perception::PerceivedCar, tau: f64| {
                let (half_length, half_width) = half(c.half_length, c.half_width, c.yaw_rel);
                let body = crate::perception::PerceivedCar {
                    half_length,
                    half_width,
                    ..*c
                };
                let beside = match last.get() {
                    Some((of, n)) if of == *c => n,
                    _ => crate::racecraft::Neighbour::new(&ground, &body, ego),
                };
                last.set(Some((*c, beside)));
                let (at, wide) = beside.beside_path(
                    &ground,
                    |ds| {
                        path_ctx
                            .predicted_from(*error.get_or_init(|| path_ctx.tracking_error()), ds)
                    },
                    tau,
                );
                // The ego's own motion towards the car takes from the room, never adds to it.
                let less = (own_off.after(tau) * at.signum()).max(0.0);
                (at.signum() * (at.abs() - less).max(0.0), wide)
            };
            let mut gap_fix = gap_fix;
            if gap_fix.foresee && view_fresh && view.is_complete() {
                gap_fix.lanes = Some(&lanes);
            }
            assess_with_fix(
                without_waived(view.relative_cars(obs.track), own_waiver).filter(|c| {
                    bypass_id != Some(c.id)
                        && eye_id != Some(c.id)
                        && !parked_box_t.is_some_and(|box_t| {
                            let size = (obs.ego_half_length, obs.ego_half_width);
                            pit.path_clears(c, perceived.t, size).unwrap_or_else(|| {
                                crate::pit::parked_clear(box_t, c, (perceived.t, v_p, psi_p), size)
                            })
                        })
                }),
                v_p,
                a_brake,
                a_brake_straight,
                tau,
                &path_ctx,
                Some(&pred_ctx),
                conflict.as_ref(),
                pair_req.as_ref(),
                gap_fix,
            )
        };
        let mut interaction = sense_path(committed_offset, &self.pit);
        // Telemetry only (safety bound observation): the expected bound of the hindsight lead
        // again with its true speed, and with its actual trajectory.
        if let Some((lid, hs)) = &self.safe_hs {
            self.safe_diag = None;
            if interaction.v_safe_car == Some(*lid) && !pred_ctx.model.is_anomalous(*lid) {
                if let Some(c) = view.car(*lid, obs.track) {
                    let t0 = obs.sim_tick as usize;
                    let at = |j: usize| hs.get(j).or(hs.last()).copied().unwrap_or((0.0, 0.0));
                    let (p0, vl_true) = at(t0);
                    let gap = crate::interaction::bumper_gap(&c, obs.ego_half_length);
                    let ct = crate::perception::PerceivedCar {
                        s_dot: vl_true,
                        ..c
                    };
                    let paired = pair_req
                        .as_ref()
                        .filter(|q| q.opp_id == *lid)
                        .map(|q| q.expect);
                    let truev = crate::predictive::expected_bound(
                        &pred_ctx,
                        obs.track,
                        perceived.s,
                        &ct,
                        gap,
                        a_brake,
                        tau,
                        paired,
                    );
                    let mut xc = [0.0; crate::predictive::PREDICT_STEPS + 1];
                    for (k, x) in xc.iter_mut().enumerate() {
                        *x = at(t0 + 6 * k).0 - p0;
                    }
                    let hind = crate::predictive::expected_bound_xc(
                        &pred_ctx,
                        obs.track,
                        perceived.s,
                        &xc,
                        gap,
                        a_brake,
                        tau,
                        paired.map_or(crate::predictive::D_PRED_M, |p| p.d_pair),
                    );
                    let same = crate::predictive::expected_bound(
                        &pred_ctx,
                        obs.track,
                        perceived.s,
                        &c,
                        gap,
                        a_brake,
                        tau,
                        paired,
                    );
                    let (hl_c, _) = crate::traffic_gate::projected_half_extents(
                        c.half_length,
                        c.half_width,
                        c.yaw_rel,
                    );
                    // The gap and ds the safety bound used (the corrections of C-d1/C-d2).
                    let noop = |_: f64| 0.0;
                    let fctx = crate::interaction::PathCtx {
                        track: obs.track,
                        ego_s: perceived.s,
                        ego_t: perceived.t,
                        ego_speed: v_p,
                        ego_half_length: obs.ego_half_length,
                        ego_half_width: obs.ego_half_width,
                        planned_t: &noop,
                        line_t: &noop,
                        transition_len: &noop,
                        release_predicted: None,
                    };
                    let (c_u, gap_u) = gap_fix_used.apply(&fctx, &c, v_p, gap);
                    self.safe_diag = Some([
                        c.s_dot,
                        vl_true,
                        truev,
                        hind,
                        gap,
                        a_brake,
                        same,
                        f64::from(u8::from(paired.is_some())),
                        c.ds,
                        hl_c,
                        self.perception.preview_delay_ticks() as f64 * SIM_DT,
                        c_u.ds,
                        gap_u,
                    ]);
                }
            }
        }
        // Overtaking v2 C1 (docs/overtaking-v2.md 6.9): an attacker does not regulate a gap to
        // the car it is passing; the hard bounds (`v_safe`, ruling A) stay.
        if let Some(b) = self.engagement.belief() {
            if matches!(
                b.phase,
                crate::engagement::EngagementPhase::Attack
                    | crate::engagement::EngagementPhase::Alongside
            ) && interaction.lead.is_some_and(|l| l.id == b.opponent)
            {
                interaction.lead = None;
            }
        }
        // The two-car experiment can reproduce the attack's gap-law release once its
        // scripted path is separated. The interaction and its safety bounds were computed above.
        if self.script_attack_without_gap_for_tests {
            interaction.lead = None;
        }
        if self.safety_off_for_tests {
            interaction = crate::interaction::Interaction::none(a_brake, tau);
        }
        self.last_p_debug = (
            release_predicted,
            interaction.v_x,
            interaction.mirror_pair,
            interaction.lead.map(|l| l.id),
        );
        if interaction.mirror_pair {
            self.engagement.note_mirror_pair();
        }
        interaction.stale_cap = stale_cap;
        // The gap law (see [`select_gap_law`]); lapped = fewer confirmed laps, the race-public
        // data Engagement reads.
        let lead_lapped = |id: u32| lapped_by(obs.laps_completed, obs.ego_id, id);
        // Freeze the actual pressure/tow/start/brake-zone context at decision time. Changing
        // observed opponent may change its lawful headway; it cannot change the driver's past.
        let pressure = self.pressure;
        let (pair, pair_kind) = if pressure.is_some() {
            if self.tow_close && self.power_limited_at(obs, s_p) {
                (Some(H_TOW_S), 2u8)
            } else {
                (Some(pair_time_gap(self.risk)), 1)
            }
        } else {
            (None, 0)
        };
        let scale = self
            .start_phase
            .as_ref()
            .filter(|_| self.start_lanes)
            .map(|sp| sp.h_scale(obs.sim_tick));
        let hold = self.pressure_hold_enabled;
        let ego = perceived.speed.max(0.);
        let zone = obs
            .speed_profile
            .v_at(obs.track.wrap_s(s_p + PRESSURE_BRAKE_LOOK_S * ego))
            < ego - PRESSURE_BRAKE_DROP_MPS;
        let delay =
            self.model.reaction_time + self.perception.preview_delay_ticks() as f64 * SIM_DT;
        macro_rules! observed_gap_law {
            ($leader:expr) => {{
                let l: Option<crate::interaction::Lead> = $leader;
                let mut law =
                    select_gap_law(&self.model, pressure, l.map(|r| r.id), &lead_lapped, pair);
                if let Some(scale) = scale {
                    law.h *= scale;
                }
                let mut kind = pair_kind;
                if let (true, Some(p), Some(lead)) = (hold, pressure, l) {
                    if p.opponent == lead.id {
                        let prev = law.h;
                        law.h = pressure_gap_with_floor(
                            law.h,
                            zone && ego - lead.speed > PRESSURE_CLOSING_MPS,
                            delay,
                        );
                        if law.h > prev {
                            kind = 3;
                        }
                    }
                }
                if pressure.is_none_or(|p| l.is_none_or(|a| a.id != p.opponent)) {
                    kind = 0;
                }
                (law, kind)
            }};
        }
        let (law, law_kind) = observed_gap_law!(interaction.lead);
        self.last_law = (law.h, law_kind);

        // Decision → Planner → Controller。
        self.decision
            .set_path_interruptible(self.planner.interruptible());
        let intent = self.decision.update(
            &self.model,
            &perceived,
            &view,
            &interaction,
            &law,
            &hazard_ctx,
        );
        // Flagged cars near the ego (docs/stopped-car-on-track.md 4.4, A1.2): the approach cap
        // behind a hazard the ego is not passing by eye, the yellow cap and no racing in the
        // yellow zone. `None` without a flag in the observation.
        let near_hazard = any_hazard
            .then(|| near_hazard(&view, s_p, v_p, tau, &hz_entry_path, &hazard_ctx, eye_id))
            .map(|h| NearHazard {
                // Racecraft v2: the way past is free for a crawl.
                cap: if eye_cmd.is_some_and(|e| e.free) {
                    h.cap.map(|c| c.max(CRAWL_MPS))
                } else {
                    h.cap
                },
                ..h
            });
        // No passing in a yellow zone (A2.3): every car ahead in the zone is followed under a
        // worst-case law, at any lateral position. The retiring car follows nobody.
        let queue_cap = (any_hazard && retire.is_none())
            .then(|| queue_cap(&view, s_p, v_p, tau, perceived.t, obs.ego_id, &hazard_ctx))
            .flatten();
        // BlueFlag yielding state machine (B2-3). Without a signal it is Idle and
        // returns `YieldOutput::NONE` without touching anything.
        let view_snapshot = view.snapshot();
        let snapshot_fn = || view_snapshot.clone();
        let yield_out = self.yielding.step(
            &YieldInput {
                tick: obs.sim_tick,
                signal: self.blue_flag.status(),
                delay_ticks: self.perception.preview_delay_ticks(),
                avoidance_active: intent.avoidance.is_some(),
                track: obs.track,
                corridor: obs.corridor,
                trajectory: obs.trajectory,
                speed_profile: obs.speed_profile,
                envelope,
                perceived: &perceived,
                snapshot: &snapshot_fn,
                reaction_time: self.model.reaction_time,
                ego_half_length: obs.ego_half_length,
                ego_half_width: obs.ego_half_width,
                scenario_offset,
            },
            &mut self.planner,
        );
        // Engagement (ADR-0011 §5, Phase 5 P5-B): attacker Assess, Pressure and the attack.
        // Suppressed whenever a higher-priority lateral owner is active or could become so
        // (Avoidance, any non-Idle blue-flag state). Its Pressure request applies to the next
        // tick's gap law; its lateral target is arbitrated below.
        // Only a real, independent GT3 braking hazard can hand a physically
        // occupied side-by-side lane to ordinary room arbitration. Recovery
        // and the pit/flag authorities never consent to that handoff.
        let brake_hazard = ((self.engagement.clear_road_release
            || self.green_prep.wet_return_room)
            && intent.avoidance.is_some_and(|a| a.lateral_target.is_none())
            && rejoin_cmd.is_none()
            && perceived.within_limits
            && !self.yielding.is_active()
            && pit_cmd.is_none()
            && retire.is_none()
            && !near_hazard.is_some_and(|h| h.yellow))
        .then(|| self.decision.brake_watch_car())
        .flatten();
        self.pressure = self.engagement.step_with_brake_hazard(
            brake_hazard,
            &EngagementInput {
                tick: obs.sim_tick,
                early_field: obs
                    .laps_completed
                    .get(obs.ego_id as usize)
                    .copied()
                    .unwrap_or(0)
                    < 2,
                mode: intent.mode,
                lead: interaction.lead.map(|l| l.id),
                suppressed: (intent.avoidance.is_some()
                    && !self.decision.brake_watch_car().is_some_and(|id| {
                        self.lead_model.is_running(id) && view.car(id, obs.track).is_some()
                    }))
                    || self.yielding.is_active()
                    || pit_cmd.is_some()
                    || retire.is_some()
                    || near_hazard.is_some_and(|h| h.yellow),
                scenario_move: pit_cmd.is_some() || retire.is_some(),
                view: &view,
                perceived: &perceived,
                track: obs.track,
                speed_profile: obs.speed_profile,
                gap_speeds: self.planner.gap_speeds(),
                held_up_speeds: self.planner.held_up_speeds(),
                opp_bound: self.opp_bound,
                law_h: if law_kind != 0 { law.h } else { 0.0 },
                cd_mult: obs.own_aero_wake.cd_mult,
                opponent_laps_down: &lead_lapped,
                // Racecraft v2 (contract 3.3): it goes round the others itself; a second mechanism
                // would hold its fixed offset into the next corners.
                attack: ((self.attack_commits_enabled
                    && !self.racecraft.on(crate::racecraft::part::ATTACK))
                    || self.engagement.needs_return())
                .then_some(AttackEnv {
                    corridor: obs.corridor,
                    trajectory: obs.trajectory,
                    envelope,
                    reaction_time: self.model.reaction_time,
                    aggression: self.model.aggression,
                    ego_half_length: obs.ego_half_length,
                    ego_half_width: obs.ego_half_width,
                    scenario_offset,
                    lateral: self.planner.lateral_path(),
                    view_fresh,
                    pred: &pred_ctx,
                    a_brake,
                    tau,
                    risk: self.risk,
                    own: OwnEgo {
                        braking_skill: self.model.braking_skill,
                        skill_plan: self.planner.plan_skill(&self.model),
                        speed_scale: corner_margin(&self.model)
                            .min(pace_scale(&self.model, self.state.confidence)),
                        flat_out: self.flat_out_straights_enabled,
                        late_factor: late_braking_factor(self.risk),
                        // The engagement replaces it with the zone's baked limit.
                        dive_f: crate::dive_limits::DIVE_FACTOR_DEFAULT,
                        read_hot: self.hot_wide,
                    },
                }),
            },
        );
        // Overtaking v3 G2 (P row, test hook): the ownership predictions against a chosen car,
        // for a car that is not in an attack. Read-only; changes nothing.
        if let Some(opp_id) = self.own_probe_for_tests {
            if view.is_complete() {
                if let Some(opp) = view.relative_cars(obs.track).find(|c| c.id == opp_id) {
                    let path = self.planner.lateral_path().map(|(_, p)| p);
                    let t = crate::ownership::evaluate(
                        &crate::ownership::OwnInput {
                            track: obs.track,
                            corridor: obs.corridor,
                            pred: &pred_ctx,
                            ego: OwnEgo {
                                braking_skill: self.model.braking_skill,
                                skill_plan: self.planner.plan_skill(&self.model),
                                speed_scale: corner_margin(&self.model)
                                    .min(pace_scale(&self.model, self.state.confidence)),
                                flat_out: self.flat_out_straights_enabled,
                                late_factor: 1.0,
                                dive_f: probe_dive_factor(
                                    &mut self.own_probe_zones,
                                    &self.engagement,
                                    obs.track,
                                    obs.speed_profile,
                                    s_p,
                                ),
                                read_hot: false,
                            },
                            ego_s: perceived.s,
                            ego_v: perceived.speed.max(0.0),
                            ego_half_length: obs.ego_half_length,
                            ego_half_width: obs.ego_half_width,
                            path: path.as_ref(),
                            opp: &opp,
                            meet_margin: 0.0,
                            lead_kb: crate::ownership::K_C,
                            opp_delay_s: 0.0,
                            fix_extrap: false,
                            fix_pace_one: false,
                            extrap_speed_only: false,
                            cf_telemetry: false,
                            opp_x: None,
                            hindsight: None,
                        },
                        obs.sim_tick,
                    );
                    self.own_probe_last = Some(t);
                    if self.own_probe_onset.is_none()
                        && crate::ownership::at_braking_onset(
                            obs.track,
                            obs.speed_profile,
                            s_p,
                            perceived.speed,
                            self.model.reaction_time,
                        )
                    {
                        self.own_probe_onset = Some(t);
                    }
                }
            }
        }
        // A1: the follower's look (mode 0: nothing runs).
        let look_target = if self.look_mode_on() {
            let blocked = intent.avoidance.is_some()
                || self.yielding.is_active()
                || pit_cmd.is_some()
                || retire.is_some()
                || near_hazard.is_some_and(|h| h.yellow)
                || self
                    .engagement
                    .belief()
                    .is_some_and(|b| b.phase.in_attack())
                || self.engagement.needs_return()
                || self.rejoin.active()
                || !view.is_complete();
            let cars: Vec<crate::perception::PerceivedCar> =
                view.relative_cars(obs.track).collect();
            let pressure_opponent = self
                .engagement
                .belief()
                .filter(|b| b.phase == crate::engagement::EngagementPhase::Pressure)
                .map(|b| b.opponent);
            self.look.step(&crate::look::LookInput {
                tick: obs.sim_tick,
                track: obs.track,
                trajectory: obs.trajectory,
                corridor: obs.corridor,
                profile: obs.speed_profile,
                s: perceived.s,
                t: perceived.t,
                v: perceived.speed,
                dt: crate::SIM_DT,
                ego_half_length: obs.ego_half_length,
                ego_half_width: obs.ego_half_width,
                overtaking_skill: self.model.overtaking_skill,
                reaction_time: self.model.reaction_time,
                envelope,
                pressure_opponent,
                blocked,
                cars: &cars,
                apex_end: self.engagement.setup_apex_end(),
            })
        } else {
            None
        };
        let defence_target = look_target;
        // 調停（R8）: Avoidance > BlueFlag > Engagement > (Defence) > Scenario。いずれも非活性なら
        // `obs.target_offset_m` がそのまま通る（原則 1 適合・AI 出力の直接操作ではない）。
        let green_prep = self.green_prep.update(
            pit_cmd.is_none()
                && rejoin_cmd.is_none()
                && retire.is_none()
                && !self.yielding.is_active()
                && self.engagement.target_offset().is_none(),
            view_fresh
                && !near_hazard.is_some_and(|h| h.yellow)
                && intent.avoidance.and_then(|a| a.lateral_target).is_none(),
            obs.sim_tick,
            &perceived,
            &view,
            &hazard_ctx,
            &interaction,
            self.model.reaction_time,
            self.planner.lateral_path(),
        );
        let (target_offset, target_owner) = arbitrate_lateral(
            green_prep
                .and_then(|p| p.offset)
                .or_else(|| intent.avoidance.and_then(|a| a.lateral_target)),
            yield_out.target,
            self.engagement.target_offset(),
            scenario_offset,
        );
        // Racecraft v2: compare the lateral options among the cars around, below every owner above.
        let racecraft_cars: Vec<crate::perception::PerceivedCar> =
            if self.racecraft.on(crate::racecraft::part::LATERAL) {
                view.relative_cars(obs.track).collect()
            } else {
                Vec::new()
            };
        let lead_model = &self.lead_model;
        let racecraft_decel = |id| lead_model.raw_decel_pace(id).map_or(0.0, |(d, _)| d);
        let racecraft_input = self.racecraft.on(crate::racecraft::part::LATERAL).then(|| {
            crate::racecraft::RacecraftInput {
                tick: obs.sim_tick,
                id: obs.ego_id,
                track: obs.track,
                trajectory: obs.trajectory,
                corridor: obs.corridor,
                profile: obs.speed_profile,
                envelope,
                s: perceived.s,
                v: v_p,
                half_length: obs.ego_half_length,
                half_width: obs.ego_half_width,
                reaction_time: self.model.reaction_time,
                delay: self.perception.preview_delay_ticks() as f64 * SIM_DT,
                own_scale: corner_margin(&self.model)
                    .min(pace_scale(&self.model, self.state.confidence)),
                risk_weight: crate::racecraft::risk_weight(
                    self.model.aggression,
                    self.model.risk_tolerance,
                ),
                defending: self.model.defending_skill,
                change_cost: crate::racecraft::change_cost(
                    self.model.overtaking_skill,
                    self.model.racecraft,
                ),
                pass_change_cost: self
                    .persona_battle
                    .then(|| crate::racecraft::passing_cost(self.model.overtaking_skill)),
                lateral: self.planner.lateral_path().map(|(_, p)| p),
                opening: obs
                    .laps_completed
                    .get(obs.ego_id as usize)
                    .is_some_and(|&n| n <= 1),
                cars: &racecraft_cars,
                decel: &racecraft_decel,
                frozen: !view_fresh
                    || !view.is_complete()
                    || near_hazard.is_some_and(|h| h.yellow || h.cap.is_some())
                    || (intent.avoidance.is_some()
                        && !self
                            .decision
                            .brake_watch_car()
                            .is_some_and(|id| self.lead_model.is_running(id))),
                blocked: self.race_over
                    || in_grid_columns
                    || target_owner != PathOwner::Scenario
                    || scenario_offset != 0.0
                    || self.yielding.is_active()
                    || pit_cmd.is_some()
                    || retire.is_some()
                    || rejoin_cmd.is_some()
                    || self
                        .engagement
                        .belief()
                        .is_some_and(|b| b.phase.in_attack())
                    || self.engagement.needs_return(),
            }
        });
        let racecraft = racecraft_input
            .as_ref()
            .map_or_else(Default::default, |i| self.racecraft.step(i));
        let (target_offset, target_owner) = match (target_owner, defence_target) {
            // The racecraft's own choice and the room beside a car come before the look for a tow.
            (PathOwner::Scenario, Some(d)) if self.racecraft.leaves_lateral(&racecraft) => {
                (d, PathOwner::Defence)
            }
            _ => (target_offset, target_owner),
        };
        // Side clearance (Phase 5 P5-A1, audit N6): whoever owns the lateral target, it keeps
        // the side clearance to every car in longitudinal overlap, on the side the ego is on.
        // Only the target is clamped (the Planner enters it through an OffsetPath); without an
        // overlapping car the target is returned unchanged.
        // The observer reports heading error against its *racing line*. Other bodies
        // use the track tangent. Project both footprints in that same coordinate frame.
        let body_yaw = if self.road_grid {
            wrap_angle(perceived.heading_error + obs.trajectory.heading_offset_at(s_p))
        } else {
            perceived.heading_error
        };
        let ego_body = EgoBody {
            half_length: obs.ego_half_length,
            half_width: obs.ego_half_width,
            yaw_rel: body_yaw,
        };
        // The room obligation (Phase 5 A+B, B2): a qualified attacker beside this car keeps the
        // room it needs to the end of the corner. Merged with the side clearance; the body-aware
        // limit bound applied below still wins.
        // G1 (ownership on): the defender's view of a follower on the inside.
        let g1_ctx = self
            .room
            .g1_enabled()
            .then(|| crate::ownership::DefenderCtx {
                track: obs.track,
                corridor: obs.corridor,
                pred: &pred_ctx,
                ego: OwnEgo {
                    braking_skill: self.model.braking_skill,
                    skill_plan: self.planner.plan_skill(&self.model),
                    speed_scale: corner_margin(&self.model)
                        .min(pace_scale(&self.model, self.state.confidence)),
                    flat_out: self.flat_out_straights_enabled,
                    late_factor: 1.0,
                    dive_f: crate::dive_limits::DIVE_FACTOR_DEFAULT,
                    read_hot: false,
                },
                dive_limits: self.engagement.dive_limits(),
                own_s: perceived.s,
                own_v: perceived.speed.max(0.0),
                own_t: perceived.t,
                own_yaw_rel: body_yaw,
                own_half_length: obs.ego_half_length,
                own_half_width: obs.ego_half_width,
                risk: self.risk,
                apex_end: self.engagement.setup_apex_end(),
            });
        let g1_eval = g1_ctx.as_ref().map(|c| {
            move |car: &crate::perception::PerceivedCar| crate::ownership::defender_eval(c, car)
        });
        let room = self.room.update(
            view.relative_cars(obs.track),
            &RoomCtx {
                track: obs.track,
                trajectory: obs.trajectory,
                ego_s: perceived.s,
                ego_t: perceived.t,
                ego: ego_body,
                room_clearance: room_clearance_m(self.risk),
                g1: g1_eval.as_ref().map(|f| {
                    f as &dyn Fn(&crate::perception::PerceivedCar) -> crate::ownership::G1Eval
                }),
            },
            &|| next_corner_exit(obs.track, obs.trajectory, obs.speed_profile, s_p),
        );
        if g1_ctx.is_some() {
            let counts = self.room.take_g1_counts();
            self.engagement.note_g1(counts, self.room.g1_active());
        }
        // The engagement pair (Amendment R1): the latched opponent during an attack and the cars
        // whose room obligation this car holds. Only they get the risk side clearance.
        let mut pair = PairClearance::new(self.risk);
        if let Some(b) = self.engagement.belief() {
            if b.phase.in_attack() {
                pair.push(b.opponent);
            }
        }
        for id in self.room.held_ids() {
            pair.push(id);
        }
        let (mut share_request, mut share_yield, mut yield_brakes) = (None, None, false);
        let (target_offset, target_owner) = {
            let t_ref = obs.trajectory.t_at(s_p);
            let wanted = t_ref + target_offset;
            let wet_pair = self.green_prep.wet_return_room && view_fresh && view.is_complete();
            let room_bounds = if wet_pair
                && !near_hazard.is_some_and(|h| h.yellow)
                && rejoin_cmd.is_none()
                && pit_cmd.is_none()
                && retire.is_none()
                && !self.yielding.is_active()
                && target_owner == PathOwner::Scenario
                && intent.avoidance.and_then(|a| a.lateral_target).is_none()
            {
                crate::wet_room::InsideLine {
                    track: obs.track,
                    view: &view,
                    ego: ego_body,
                    s: s_p,
                    t: perceived.t,
                    speed: v_p,
                }
                .bounds(obs.speed_profile.v_at(s_p), room.bounds)
            } else {
                room.bounds
            };
            // Among other cars the racecraft keeps the room itself, as a share of the road; at any
            // speed, and also while a flag or a stopped car keeps it from comparing.
            let called_on_track = self.pit_call_keeps_room
                && obs
                    .pit
                    .as_ref()
                    .is_some_and(|call| crate::pit::before_the_entry(call, obs.track, perceived.s));
            let own_room = racecraft_input.as_ref().filter(|_| {
                !self.race_over
                    && !in_grid_columns
                    && target_owner == PathOwner::Scenario
                    && scenario_offset == 0.0
                    && !self.yielding.is_active()
                    && (pit_cmd.is_none() || called_on_track)
                    && retire.is_none()
                    && rejoin_cmd.is_none()
            });
            let clamped = if own_room.is_some() {
                wanted
            } else {
                side_clearance_target_with_room(
                    view.relative_cars(obs.track),
                    &ego_body,
                    perceived.t,
                    perceived.speed,
                    wanted,
                    room_bounds,
                    &pair,
                )
            };
            let (target_offset, target_owner) = if let Some(i) = own_room {
                let asked = self
                    .racecraft
                    .room(i, &ego_body, perceived.t, racecraft.target);
                share_yield = asked.give_way;
                yield_brakes = asked.urgent;
                match asked.target {
                    None => (target_offset, target_owner),
                    Some(to) => {
                        let u = crate::share::place(obs.track, obs.trajectory, obs.corridor, s_p).0;
                        share_request = Some((to, asked.beside));
                        (crate::share::offset(to, u), PathOwner::Racecraft)
                    }
                }
            } else if clamped == wanted {
                (target_offset, target_owner)
            } else {
                let (t, owner) =
                    side_clamped(obs.corridor, s_p, obs.ego_half_width, clamped, target_owner);
                // The immediate track edge can force the aim inwards even
                // while a car alongside requires more room outwards. Keep
                // clipping the aim, but never convert that temporary edge
                // into an opposite sustained steering request on return.
                let formula_hold = !room.active
                    && self
                        .engagement
                        .protects_formula_release(clamped - wanted, perceived.t - t);
                let protect_return = wet_pair
                    || ((self.road_grid || formula_hold) && view_fresh && view.is_complete());
                if protect_return
                    && owner == PathOwner::Engagement
                    && self.engagement.status().return_decision != "-"
                    && crate::interaction::reversed_by_limit(wanted, clamped, t)
                {
                    // Keep the offset; the planner clips the realised aim at each station.
                    (target_offset, owner)
                } else {
                    (t - t_ref, owner)
                }
            };
            self.diag_side = (wanted, clamped, target_offset);
            if room.active {
                // The limit bound overriding the obligation is a conflict.
                let t_final = t_ref + target_offset;
                self.engagement
                    .note_room(room_violated(t_final, room.bounds));
            }
            (target_offset, target_owner)
        };
        // 新規開始する横経路の所有者タグ（値・分岐には影響しない。TASK-4-8 B2-1）。
        let (target_offset, target_owner) =
            if let Some(handoff) = self.engagement.take_scenario_handoff() {
                let offset = handoff.target.target();
                let wanted = obs.trajectory.t_at(s_p) + offset;
                // Stock arbitration has already run. A competing owner or room
                // obligation beats this optional setup; do not retarget the certified path.
                pair.push(handoff.opponent);
                let permitted = target_owner == PathOwner::Scenario
                    && target_offset == 0.0
                    && !room.active
                    && !self.yielding.is_active()
                    && side_clearance_target_with_room(
                        view.relative_cars(obs.track),
                        &ego_body,
                        perceived.t,
                        perceived.speed,
                        wanted,
                        room.bounds,
                        &pair,
                    ) == wanted;
                if permitted
                    && self
                        .planner
                        .accept_scenario_handoff(handoff.source, handoff.target)
                {
                    self.engagement
                        .commit_scenario_handoff(handoff, obs.sim_tick);
                    self.diag_side = (wanted, wanted, offset);
                    (offset, PathOwner::Engagement)
                } else {
                    self.engagement.reject_scenario_handoff();
                    (target_offset, target_owner)
                }
            } else {
                (target_offset, target_owner)
            };
        self.planner.set_target_owner(target_owner);
        self.planner
            .set_share_request(share_request, share_yield, yield_brakes);
        if self.start_lanes && racecraft.active {
            // Among other cars the merge is one of the compared options: neither its speed or
            // distance trigger nor the yield to an imagined merge is used (contract 3.4).
            self.planner.set_lane_release(None);
            self.planner.set_start_yield_cap(None);
            self.planner.set_start_yield_coast(false);
            self.start_yield_over |= self
                .planner
                .start_distance(obs.track, perceived.s)
                .is_some_and(|x| x >= START_YIELD_RANGE_M);
        } else if self.start_lanes {
            // The paired corridor is authored for Aoyama's start; do not
            // substitute its geometry on other circuits or legacy presets.
            let grid = if self.centre_grid {
                GridLane::CentrePaired
            } else if (self.green_prep.enabled || self.road_grid)
                && obs.track.name() == "Aoyama Ring"
            {
                GridLane::Paired
            } else {
                GridLane::Reference
            };
            let paired_start = grid != GridLane::Reference;
            self.planner.set_grid_lane(grid);
            // APP1 S10 (Opus 2026-12-09). A triggered lane merge starts only when nothing is beside
            // it ([`start_merge_clear`]). The S8a yield (v >= 30) runs while the car is within
            // 1000 m of its slot.
            let v = perceived.speed.max(0.0);
            let t_line = |ds: f64| obs.trajectory.t_at(obs.track.wrap_s(perceived.s + ds));
            let merge_span = self.planner.lane_merge_span(
                obs.track,
                obs.trajectory,
                perceived.s,
                perceived.t,
                v,
                self.model.reaction_time,
                envelope,
            );
            let clear = match merge_span {
                None => true,
                Some(span) => {
                    let clear = start_merge_clear(
                        v,
                        obs.ego_half_length,
                        obs.ego_half_width,
                        span,
                        view.relative_cars(obs.track),
                    );
                    if !clear && self.planner.lane_merge_wanted(obs.track, perceived.s, v) {
                        self.diag_gate[2] += 1;
                    }
                    clear
                }
            };
            // An open slot is still a normal merge except on the mixed-pace
            // road grid. A Formula car may instead continue an existing
            // side-by-side fight: its paired lanes share a lateral origin,
            // unlike the row-dependent corrections on staggered grids.
            let handover = (self.road_grid || (self.centre_grid && !self.start_yield_over))
                && paired_start
                && view_fresh
                && view.is_complete()
                && merge_span.is_some()
                && self.planner.lane_merge_wanted(obs.track, s_p, v);
            let shoulder = if handover
                && ((self.road_grid && target_owner == PathOwner::Scenario && target_offset == 0.0)
                    || (!clear && target_owner == PathOwner::SideClearance))
                && intent.avoidance.is_none()
                && pit_cmd.is_none()
                && rejoin_cmd.is_none()
                && retire.is_none()
                && !self.yielding.is_active()
                && !near_hazard.is_some_and(|h| h.yellow)
            {
                self.planner.lateral_path().and_then(|(_, path)| {
                    let crate::lateral::LateralPath::Lane(lane) = path else {
                        return None;
                    };
                    crate::launch_line::choose(
                        obs,
                        &view,
                        &perceived,
                        &lane,
                        envelope,
                        self.model.reaction_time,
                        if self.road_grid {
                            crate::launch_line::Slot::Road(merge_span.filter(|_| !clear))
                        } else {
                            crate::launch_line::Slot::Column(merge_span?)
                        },
                    )
                    .filter(|q| {
                        target_offset == 0.0
                            || (q.signum() == target_offset.signum()
                                && q.abs() >= target_offset.abs())
                    })
                })
            } else {
                None
            };
            let clear = clear
                && !(self.road_grid
                    && handover
                    && shoulder.is_none()
                    && self.planner.lateral_path().is_some_and(|(_, path)| {
                        let crate::lateral::LateralPath::Lane(lane) = path else {
                            return false;
                        };
                        crate::launch_line::rear_arrival(
                            obs,
                            &view,
                            &perceived,
                            &lane,
                            envelope,
                            self.model.reaction_time,
                        )
                    }));
            // The original span check remains necessary. A closing rear
            // neighbour can also reach a previously extended return.
            let clear = clear
                && !self.planner.lateral_path().is_some_and(|(_, path)| {
                    let crate::lateral::LateralPath::Lane(lane) = path else {
                        return false;
                    };
                    lane.extended
                        && lane.merge.is_none()
                        && (!view_fresh
                            || !view.is_complete()
                            || !crate::launch_line::column::return_clear(
                                obs,
                                &view,
                                &perceived,
                                lane,
                                envelope,
                                self.model.reaction_time,
                            ))
                });
            // An available merge need not be a good choice. A Formula car may continue its
            // occupied ribbon only after all ordinary room, yellow and path ownership checks.
            let prefer_ribbon = clear
                && handover
                && shoulder.is_none()
                && self.centre_grid
                && !self.road_grid
                && !room.active
                && !any_hazard
                && !near_hazard.is_some_and(|h| h.yellow)
                && pit_cmd.is_none()
                && retire.is_none()
                && rejoin_cmd.is_none()
                && !self.yielding.is_active()
                && intent.avoidance.and_then(|a| a.lateral_target).is_none()
                && self
                    .engagement
                    .belief()
                    .is_none_or(|b| !b.phase.in_attack())
                && target_owner == PathOwner::Scenario
                && target_offset == 0.0
                && self.planner.lateral_path().is_some_and(|(_, path)| {
                    let crate::lateral::LateralPath::Lane(lane) = path else {
                        return false;
                    };
                    crate::launch_line::merge_choice::prefer_ribbon(
                        obs,
                        &view,
                        &perceived,
                        lane,
                        envelope,
                        self.model.reaction_time,
                        self.model.braking_skill,
                        a_brake,
                        a_brake_straight,
                        tau,
                        &pred_ctx,
                        gap_fix_used,
                        self.grid_peer_power,
                    )
                });
            let release = shoulder.or_else(|| (clear && !prefer_ribbon).then_some(0.0));
            self.planner.set_lane_release(release);
            if view_fresh
                && view.is_complete()
                && self.planner.lane_merge_wanted(obs.track, s_p, v)
                && interaction.v_safe >= v
                && v > 0.0
                && stale_cap.is_none()
                && pit_cmd.is_none()
                && rejoin_cmd.is_none()
                && retire.is_none()
                && give_way.is_none()
                && !self.yielding.is_active()
                && !any_hazard
                && obs.blue_flag.is_none()
                && near_hazard.is_none_or(|h| !h.yellow && h.cap.is_none())
                && intent.avoidance.is_none()
                && own_waiver.is_none()
                && self
                    .engagement
                    .belief()
                    .is_none_or(|b| !b.phase.in_attack())
                && !self.safety_off_for_tests
                && !self.script_attack_without_gap_for_tests
            {
                if let Some(path) = release.and_then(|target| {
                    self.planner.preview_lane_join(
                        obs.track,
                        s_p,
                        v,
                        self.model.reaction_time,
                        envelope,
                        target,
                    )
                }) {
                    let chosen =
                        sense_path(Some(crate::lateral::LateralPath::Lane(path)), &self.pit);
                    let visible_slower = |id: u32| {
                        view.car(id, obs.track)
                            .is_some_and(|r| r.ds > 0.0 && r.s_dot < v)
                            && native_front_in_view(obs, &perceived, &view, id)
                    };
                    if let Some(id) = chosen.v_safe_car.filter(|id| {
                        chosen.v_safe < v
                            && chosen.v_safe < interaction.v_safe
                            && visible_slower(*id)
                    }) {
                        self.planner.stage_native_hard(path, chosen.v_safe, id);
                    } else if intent.mode == crate::decision::DriverMode::Following
                        && interaction.v_safe >= v.max(stabilise.speed)
                        && chosen.v_safe >= v.max(stabilise.speed)
                    {
                        if let Some(lead) = chosen.lead.filter(|lead| visible_slower(lead.id)) {
                            let (new_law, kind) = observed_gap_law!(Some(lead));
                            let candidate = self.planner.follow_speed(lead, v, &new_law);
                            let prior = interaction.lead.map_or(f64::INFINITY, |old| {
                                self.planner.follow_speed(old, v, &law)
                            });
                            if candidate < v && candidate < prior && prior >= v.max(stabilise.speed)
                            {
                                self.planner.stage_native_follow(
                                    path,
                                    lead,
                                    new_law,
                                    kind,
                                    v.max(stabilise.speed),
                                );
                            }
                        }
                    }
                }
            }
            // The yield range is latched off once passed (the wrapped distance would restart it
            // after half a lap).
            if self
                .planner
                .start_distance(obs.track, perceived.s)
                .is_some_and(|x| x >= START_YIELD_RANGE_M)
            {
                self.start_yield_over = true;
            }
            // There is no crossing merge to yield to while both cars are
            // holding their launch lanes. Standard lead/avoidance still runs.
            let mut yield_is_parallel = false;
            let yield_cap = if !self.planner.paired_hold(obs.track, perceived.s)
                && !self.start_yield_over
                && self
                    .planner
                    .start_distance(obs.track, perceived.s)
                    .is_some()
            {
                // Y1: the ego's own lateral speed (perceived state only; +t is left).
                let ego_t_dot = {
                    let psi = wrap_angle(
                        perceived.heading_error
                            + obs
                                .trajectory
                                .heading_offset_at(obs.track.wrap_s(perceived.s)),
                    );
                    v * psi.dsin()
                };
                let crossing: Option<f64> = None;
                let _ = ego_t_dot;
                let result = start_yield(
                    perceived.t,
                    v,
                    obs.ego_half_length,
                    obs.ego_half_width,
                    view.relative_cars(obs.track),
                    t_line,
                    crossing,
                );
                // The legacy coasting waiver forecasts a solo-line
                // return only. A challenge keeps ordinary brake authority.
                if paired_start && shoulder.is_none() {
                    yield_is_parallel = result.is_some_and(|(_, id)| {
                        let Some(car) = view.relative_cars(obs.track).find(|c| c.id == id) else {
                            return false;
                        };
                        if !parallel_launch_neighbour(
                            perceived.t,
                            ego_t_dot,
                            v,
                            obs.ego_half_length,
                            obs.ego_half_width,
                            &car,
                        ) {
                            return false;
                        }
                        // Preserve the original isolated-pair release.
                        // Extend it only to bodies genuinely abreast: a
                        // neighbouring car already ahead could still cross.
                        let ego_yaw = wrap_angle(
                            perceived.heading_error + obs.trajectory.heading_offset_at(s_p),
                        );
                        let ego_extent = crate::traffic_gate::projected_half_extents(
                            obs.ego_half_length,
                            obs.ego_half_width,
                            ego_yaw,
                        );
                        let open_ahead = !view
                            .relative_cars(obs.track)
                            .any(|c| c.id != id && c.ds > 0.0 && c.ds <= v + obs.ego_half_length);
                        let isolated = after_first_corner(obs.track, perceived.s) && open_ahead;
                        isolated
                            || (view_fresh
                                && view.is_complete()
                                && pit_cmd.is_none()
                                && rejoin_cmd.is_none()
                                && retire.is_none()
                                && intent.avoidance.is_none()
                                && !near_hazard.is_some_and(|h| h.yellow)
                                && interaction.v_safe >= v
                                && self.planner.lateral_path().is_some_and(|(_, path)| {
                                    let crate::lateral::LateralPath::Lane(lane) = path else {
                                        return false;
                                    };
                                    if lane.merge.is_some() {
                                        return false;
                                    }
                                    let err = perceived.t - lane.lane_t(lane.x(obs.track, s_p));
                                    launch_parallel_sweep_clear(
                                        v,
                                        ego_extent,
                                        &car,
                                        || view.relative_cars(obs.track),
                                        |dt| {
                                            let at = obs.track.wrap_s(s_p + v * dt);
                                            let held = lane.lane_t(lane.x(obs.track, at)) + err;
                                            // A permitted merge might take us further *away* from the
                                            // adjacent car. Check the entire possible lateral sweep.
                                            let aim =
                                                if clear { obs.trajectory.t_at(at) } else { held };
                                            let (lo, hi) = (held.min(aim), held.max(aim));
                                            // The white corridor is already shrunk by half-width and
                                            // margin. Add the extra yawed width and check both bumpers'
                                            // longitudinal neighbourhood rather than the centre only.
                                            let extra =
                                                (ego_extent.1 - obs.ego_half_width).max(0.0);
                                            [-ego_extent.0, 0.0, ego_extent.0]
                                                .into_iter()
                                                .all(|ds| {
                                                    let (right, left) = obs
                                                        .corridor
                                                        .white_bounds(obs.track.wrap_s(at + ds));
                                                    lo - extra >= right && hi + extra <= left
                                                })
                                                .then_some((lo, hi))
                                        },
                                    )
                                }))
                    });
                }
                result
            } else {
                None
            };
            // A known pass need not turn into following-distance braking just
            // because the passing car moved past one vehicle length. Only a
            // fresh observation of the same rival and a separated reachable
            // envelope can remove this one anticipatory brake request.
            if self.centre_grid && !self.start_yield_over && view_fresh && view.is_complete() {
                let react = self.model.reaction_time;
                if !yield_is_parallel {
                    if let Some((_, id)) = yield_cap.filter(|_| {
                        !self.yielding.is_active()
                            && pit_cmd.is_none()
                            && rejoin_cmd.is_none()
                            && retire.is_none()
                            && intent.avoidance.is_none()
                            && queue_cap.is_none()
                            && !near_hazard.is_some_and(|h| h.yellow || h.cap.is_some())
                            && interaction.v_safe >= v
                    }) {
                        if let Some((owner, path @ crate::lateral::LateralPath::Offset(_))) =
                            self.planner.lateral_path()
                        {
                            if matches!(owner, PathOwner::Scenario | PathOwner::SideClearance) {
                                yield_is_parallel = self.passing_release.certify_pass(
                                    obs,
                                    &view,
                                    &perceived,
                                    envelope,
                                    react,
                                    id,
                                    path,
                                    target_offset,
                                    tau,
                                );
                            }
                        }
                    }
                }
                self.passing_release.observe(obs, &view, &perceived, react);
            } else {
                self.passing_release.clear();
            }
            if let Some((_, id)) = yield_cap {
                self.diag_yield.0 += 1;
                self.diag_yield.1 = Some(id);
            }
            self.planner.set_start_yield_cap(yield_cap);
            self.planner.set_start_yield_coast(yield_is_parallel);
        }
        use crate::TargetRestriction as T;
        let rejoin_cap = rejoin_cmd.filter(|c| !c.settle).map(|c| c.speed_cap);
        let speed_cap = match rejoin_cap {
            Some(cap) => Some(yield_out.cap.map_or(cap, |y| y.min(cap))),
            // Settle (docs/rejoin-fix.md 3.2) sets no cap of its own.
            None => yield_out.cap,
        };
        // Contract AF1: before a committed Go, closing on the target only as fast as can still be
        // taken back (a planner target, never the pedals).
        let af = if self.abort_feasible {
            Self::abort_feasible_cap(
                &mut self.af_hist,
                &self.engagement,
                &view,
                obs,
                &perceived,
                v_p,
            )
        } else {
            None
        };
        self.last_af_cap = af.unwrap_or(f64::INFINITY);
        // Contract BP1 (revised): the lead-speed estimate and cap are computed every tick
        // (telemetry); the cap is used only with the switch on and only while ownership is
        // Pending (not in plain following, after a Go, or on No-Go return).
        let bwl =
            Self::brake_with_lead_cap(&mut self.bwl_hist, &self.engagement, &view, obs, &perceived);
        self.last_bwl = bwl.map_or([f64::NAN, f64::INFINITY, 0.0], |(v, c, w)| {
            [v, c.unwrap_or(f64::INFINITY), f64::from(u8::from(w))]
        });
        let bwl_pending = matches!(
            self.engagement.status().own_phase,
            Some(crate::engagement::OwnPhase::Pending)
        );
        let bwl_cap = if self.brake_with_lead && bwl_pending {
            bwl.and_then(|(_, c, _)| c)
        } else {
            None
        };
        // If our grid shoulder runs out of width during a projected
        // overlap, keep a return open while still behind. No faster
        // approach, brake or side-clearance law is waived.
        let shoulder_cap = self.planner.challenge_offset().and_then(|q| {
            if !view_fresh
                || !view.is_complete()
                || target_owner != PathOwner::SideClearance
                || rejoin_cmd.is_some()
                || retire.is_some()
                || pit_cmd.is_some()
                || self.yielding.is_active()
                || intent.avoidance.is_some()
                || near_hazard.is_some_and(|h| h.yellow)
            {
                return None;
            }
            crate::launch_line::closing_cap(obs, &view, &perceived, q, a_brake, tau)
        });
        let column_cap = committed_offset.and_then(|path| {
            let crate::lateral::LateralPath::Lane(lane) = path else {
                return None;
            };
            if !lane.extended || !view_fresh || !view.is_complete() {
                return None;
            }
            crate::launch_line::column::closing_cap(obs, &view, &perceived, path, a_brake, tau)
        });
        let auxiliary_caps = [
            (T::LeadBraking, column_cap),
            (T::LeadBraking, shoulder_cap),
            (T::PitSpeed, pit_cmd.and_then(|c| c.speed_cap)),
            (T::AbortFeasibility, af),
            (T::LeadBraking, bwl_cap),
            (T::GiveWay, give_way.and_then(|g| g.cap)),
            (T::PitBypass, bypass.map(|b| b.cap)),
            // Overtaking v2 6.21 A: an Abort still overlapping drops behind first.
            // Racecraft v2 (contract 3.5 D): only while it is on the ego's path or beside.
            (
                T::EngagementAbort,
                self.engagement.abort_speed_cap().filter(|_| {
                    !lift
                        || self.engagement.belief().is_none_or(|b| {
                            view.car(b.opponent, obs.track).is_none_or(|c| {
                                let (in_path, overlapping) = hz_entry_path.relation(&c);
                                c.ds.abs() < obs.ego_half_length + c.half_length
                                    || (c.ds > 0.0 && (in_path || overlapping))
                            })
                        })
                }),
            ),
            // The retiring car's stop profile and the caps around a flagged hazard.
            (T::Retirement, retire.map(|r| r.cap)),
            (T::HazardEye, eye_cmd.and_then(|e| e.cap)),
            (T::LocalHazard, near_hazard.and_then(|h| h.cap)),
            (T::Queue, queue_cap),
        ];
        let pit_cap = auxiliary_caps
            .into_iter()
            .filter_map(|(_, cap)| cap)
            .reduce(f64::min);
        // The flagged caps alone (A3.6): the eye cap, the approach/yellow cap and the queue cap.
        let hz_pedal_cap = [
            eye_cmd.and_then(|e| e.cap),
            near_hazard.and_then(|h| h.cap),
            queue_cap,
        ]
        .into_iter()
        .flatten()
        .reduce(f64::min);
        let prep_cap = green_prep.and_then(|p| p.speed);
        let speed_cap = prep_cap.map_or(speed_cap, |v| Some(speed_cap.map_or(v, |c| c.min(v))));
        let cap = match pit_cap {
            Some(p) => Some(speed_cap.map_or(p, |c| c.min(p))),
            None => speed_cap,
        };
        let source = cap.map_or(T::Unavailable, |winner| {
            [
                (T::BlueFlag, yield_out.cap),
                (T::RejoinSpeed, rejoin_cap),
                (T::GreenPreparation, prep_cap),
            ]
            .into_iter()
            .chain(auxiliary_caps)
            .find(|(_, value)| *value == Some(winner))
            .map_or(T::ExplicitSpeedCap, |(source, _)| source)
        });
        self.planner.set_speed_cap_with_source(cap, source);
        let intent = match rejoin_cmd {
            Some(_) => DriverIntent {
                mode: crate::DriverMode::Recovering,
                ..intent
            },
            None => intent,
        };
        // Amendment R1: late braking on the attack line (Attack and Alongside only) scales the
        // planning decel, never `v_cap`. `None` outside an attack, bitwise.
        // Overtaking v3 G2 Amendment 2: the dive plans at the zone's baked limit (the planner's
        // `mistake_brake_scale` path); the late-braking factor does not apply while diving.
        self.planner
            .set_dive_brake_scale(self.engagement.dive_brake_scale());
        // Contract BP1: until a Go the follower does not brake later than the lead on its attack line.
        let bwl_pre_go = self.brake_with_lead
            && matches!(
                self.engagement.status().own_phase,
                Some(
                    crate::engagement::OwnPhase::Pending
                        | crate::engagement::OwnPhase::NoGo
                        | crate::engagement::OwnPhase::GaveUp
                )
            );
        let late = if self.engagement.dive_brake_scale().is_some() || bwl_pre_go {
            None
        } else {
            self.engagement
                .belief()
                .filter(|b| {
                    matches!(
                        b.phase,
                        crate::engagement::EngagementPhase::Attack
                            | crate::engagement::EngagementPhase::Alongside
                    )
                })
                .map(|_| late_braking_factor(self.risk))
                .filter(|f| *f != 1.0)
        };
        self.planner.set_late_braking(late);
        // Phase 5 A+B, A1: the felt slipstream raises the power-limited speed of the free target.
        // `None` (nothing felt, or not a power-limited station) changes nothing, bitwise.
        self.planner.set_tow_factor(tow_factor(
            obs.own_aero_wake.cd_mult,
            self.power_limited_at(obs, s_p),
        ));
        // Overtaking v3 F1: flat out where the car is power-limited.
        self.planner
            .set_flat_out(self.flat_out_straights_enabled && self.power_limited_at(obs, s_p));
        // Overtaking v3 A1: the tyre-saving level, tyre management times how hot the dash says
        // the tyres run (0 with the switch off or no reading: bitwise the previous driver).
        let tyre_save = match (self.tyre_skill_enabled, self.compound_brief, self.last_dash) {
            (true, Some(b), Some(d)) => {
                let hot = d.tyre_temp_c[0].max(d.tyre_temp_c[1])
                    - b.t_opt_c
                    - crate::grip_belief::MGMT_DT0_C;
                self.model.tyre_management.clamp(0.0, 1.0)
                    * (hot / b.d_t_hot_c.max(1e-9)).clamp(0.0, 1.0)
                    * crate::grip_belief::SAVE_SCALE
            }
            _ => 0.0,
        };
        self.planner.set_tyre_save(tyre_save);
        self.controller.set_tyre_save(tyre_save);
        let mut plan = self.planner.update_with_family(
            &intent,
            &perceived,
            obs.trajectory,
            obs.corridor,
            obs.speed_profile,
            family_cap,
            obs.track,
            envelope,
            &self.model,
            self.state.confidence,
            &interaction,
            &law,
            target_offset,
        );
        // The pre-handoff policy/soft law remains intact. Downstream safety feed-forward
        // and provenance receive exactly the same hard peer the planner just issued.
        if let Some((speed, id)) = self.planner.issued_native_hard() {
            interaction.v_safe = speed;
            interaction.v_safe_car = Some(id);
        }
        if let Some((lead, chosen_law, kind)) = self.planner.issued_follow {
            interaction.lead = Some(lead);
            self.last_law = (chosen_law.h, kind);
        }

        {
            // The binding limiter of this tick (read by the next tick's engagement step): the
            // minimum of the safety bound and the gap regulation, below the free target, and
            // from the engagement opponent. And the ticks on which `v_X` itself binds.
            let (v_free, v_gap) = self.planner.gap_speeds();
            self.last_v_safe = (interaction.v_safe, interaction.v_safe_car);
            self.racecraft.trace.need = interaction.need.unwrap_or(-1.0);
            self.racecraft.trace.fear = interaction.fear;
            let opp = self.engagement.belief().map(|b| b.opponent);
            let v_lim = interaction.v_safe.min(v_gap);
            self.opp_bound = opp.is_some_and(|o| {
                v_lim < v_free
                    && if interaction.v_safe <= v_gap {
                        interaction.v_safe_car == Some(o)
                    } else {
                        interaction.lead.is_some_and(|l| l.id == o)
                    }
            });
            if interaction.v_x.is_finite()
                && interaction.v_x <= interaction.v_safe
                && interaction.v_x < v_free
                && interaction.v_x <= v_gap
            {
                self.engagement.note_v_x_binding();
                self.last_limiter = (3, interaction.v_x, v_free);
            } else if v_lim < v_free {
                self.last_limiter = (
                    if interaction.v_safe <= v_gap { 2 } else { 1 },
                    v_lim,
                    v_free,
                );
            } else {
                self.last_limiter = (0, v_free, v_free);
            }
        }
        // A gap-law lift is usually enough. When a closing leader brakes
        // across both the current and predicted footprints, do not discard
        // the existing brake request if coasting consumes the stopping room.
        // No target, path, right of way or safety cap is relaxed here.
        // Racecraft v2 brakes by the need instead for a racing car (contract 3.5 E).
        let coasting = plan.gap_coast || plan.pedals.is_some_and(|(v, _)| v > plan.v_target);
        if coasting
            && view_fresh
            && view.is_complete()
            && pit_cmd.is_none()
            && retire.is_none()
            && rejoin_cmd.is_none()
            && matches!(
                self.planner.target_restriction(),
                T::FollowingGap | T::BrakingAvoidanceGap
            )
        {
            if let Some(lead) = interaction.lead {
                if let Some(car) = view.car(lead.id, obs.track) {
                    let yaw = perceived.heading_error + obs.trajectory.heading_offset_at(s_p);
                    let lateral = perceived.speed * (yaw - perceived.sideslip).dsin();
                    let side = car.t - perceived.t;
                    let width = obs.ego_half_width + car.half_width;
                    let decel = self.lead_model.decel(lead.id);
                    let by_need = plan.pedals.is_some() && interaction.need.is_some();
                    if !by_need
                        && side.abs() < width
                        && (side + (car.t_dot - lateral) * interaction.tau).abs() < width
                        && (interaction.closing_before_response(lead, perceived.speed, decel)
                            || ((self.road_grid || plan.pedals.is_some())
                                && interaction.coast_exhausts_gap(lead, perceived.speed, decel)))
                    {
                        plan.gap_coast = false;
                        if let Some((v_brake, _)) = &mut plan.pedals {
                            *v_brake = plan.v_target;
                        }
                    }
                }
            }
        }
        if pit_cmd.is_some()
            || retire.is_some()
            || rejoin_cmd.is_some()
            || intent.mode == crate::DriverMode::Recovering
        {
            self.controller.exit_grid_torque();
        }
        self.controller.observe_grid(obs.state);
        let tracking_bounds = plan
            .offset
            .as_ref()
            .filter(|p| self.road_grid && p.owner == PathOwner::Engagement)
            .map(|_| engagement_bounds(obs.corridor, stabilise.s, obs.ego_half_width));
        let retained = self.engagement.protect_alignment(plan.offset.as_ref());
        let tracking_bounds = if let Some(offset) = plan
            .offset
            .as_ref()
            .filter(|_| retained && view_fresh && view.is_complete() && !room.active)
        {
            let ego_body = EgoBody {
                yaw_rel: wrap_angle(
                    perceived.heading_error + obs.trajectory.heading_offset_at(s_p),
                ),
                ..ego_body
            };
            held_line_bounds(
                obs,
                &stabilise,
                offset,
                self.controller.lateral_response_s(stabilise.speed),
                crate::interaction::side_clearance_bounds(
                    view.relative_cars(obs.track),
                    &ego_body,
                    perceived.t,
                    perceived.speed,
                    room.bounds,
                    &pair,
                ),
            )
        } else {
            tracking_bounds
        };
        let mut input = self.controller.update_with_bounds(
            &plan,
            &perceived,
            &stabilise,
            obs.trajectory,
            obs.track,
            &self.state,
            &mut self.rng_precision,
            obs.own_aero_wake,
            tracking_bounds,
            retained,
        );
        use PedalRestriction as P;
        let mut pedal_source = self.controller.pedal_restrictions();
        // Flagged caps at the pedals (docs/stopped-car-on-track.md A3.6): the eye, approach/yellow
        // and queue caps are Planner targets; an overshoot is cut here, the way a driver lifts and
        // dabs the brake under a yellow. Not the retiring car, REJOIN or the pit. `None` (and
        // nothing touched) without a flag.
        if let Some(v_hz) = hz_pedal_cap {
            if rejoin_cmd.is_none() && pit_cmd.is_none() && retire.is_none() {
                let before = (input.throttle, input.brake);
                (input.throttle, input.brake) =
                    pedal_cut(stabilise.speed, v_hz, input.throttle, input.brake);
                pedal_source.record(P::FlaggedHazard, before, &input);
            }
        }
        // Contract OV1 P1: the hard speed bound (the safety bound, and an Abort's cap while the
        // bodies are laterally near) at the pedals. Not the retiring car, REJOIN or the pit.
        let v_hard = self
            .engagement
            .overlap_abort_cap()
            .map_or(interaction.v_safe, |c| c.min(interaction.v_safe));
        self.last_v_hard = v_hard;
        if self.engagement.overlap_track()
            && rejoin_cmd.is_none()
            && pit_cmd.is_none()
            && retire.is_none()
        {
            let before = (input.throttle, input.brake);
            (input.throttle, input.brake) =
                bound_pedal(stabilise.speed - v_hard, input.throttle, input.brake);
            pedal_source.record(P::OverlapSafety, before, &input);
        }
        if let Some(v) = green_prep.and_then(|p| p.speed) {
            let before = (input.throttle, input.brake);
            (input.throttle, input.brake) =
                pedal_cut(stabilise.speed, v, input.throttle, input.brake);
            pedal_source.record(P::GreenPreparation, before, &input);
        }
        // Front-lock release (docs/phase-4-lock-release.md): the driver feels a front
        // lock-up (true slip, read-only from the state, 3-tick tactile delay) and lifts
        // the pedal. Applied after every Controller cap / rate limit; only lowers.
        let front_slip = obs.state.wheels[WheelIndex::FrontLeft as usize]
            .slip_ratio
            .abs()
            .max(
                obs.state.wheels[WheelIndex::FrontRight as usize]
                    .slip_ratio
                    .abs(),
            );
        let before = (input.throttle, input.brake);
        input.brake = self
            .lock_release
            .apply(front_slip, stabilise.speed, input.brake);
        // Racecraft v2 (contract 3.5 G): among other cars the rear lock is felt as well. Braking
        // slip only: wheelspin is the throttle's.
        let rear_slip = [WheelIndex::RearLeft, WheelIndex::RearRight]
            .into_iter()
            .map(|w| -obs.state.wheels[w as usize].slip_ratio)
            .fold(0.0, f64::max);
        let felt = self.rear_lock.feel(rear_slip);
        let spin = [WheelIndex::RearLeft, WheelIndex::RearRight]
            .into_iter()
            .map(|w| obs.state.wheels[w as usize].slip_ratio)
            .fold(0.0, f64::max);
        let spin = self.rear_spin.feel(spin);
        if self.racecraft.on(crate::racecraft::part::BRAKES)
            && view.relative_cars(obs.track).next().is_some()
        {
            input.brake = crate::lock_release::release_rear(
                felt,
                stabilise.sideslip,
                stabilise.speed,
                input.brake,
            );
            input.throttle =
                crate::lock_release::ease_throttle(spin, stabilise.sideslip, input.throttle);
        }
        pedal_source.record(P::FrontLockRelease, before, &input);
        if let Some(c) = rejoin_cmd {
            let before = (input.throttle, input.brake);
            use crate::rejoin::Drive;
            if c.settle {
                // Settle: the Controller keeps the steering; lift and brake lightly.
                input.throttle = 0.0;
                input.brake = input.brake.min(crate::rejoin::REJOIN_SETTLE_BRAKE_MAX);
            } else {
                match c.drive {
                    Drive::Law => {
                        input.steer = c.steer;
                        input.throttle = input.throttle.min(c.throttle_cap);
                        input.clutch = input.clutch.min(crate::rejoin::REJOIN_CLUTCH_MAX);
                    }
                    Drive::Roll => {
                        use crate::rejoin::*;
                        input.steer = c.steer;
                        input.gear = 1;
                        input.clutch = REJOIN_CLUTCH_MAX;
                        input.throttle = roll_throttle(perceived.speed, c.throttle_cap);
                    }
                    Drive::Crawl => {
                        input.steer = c.steer;
                        input.gear = 1;
                        input.clutch = 0.0;
                        input.throttle = c.crawl_power;
                    }
                    Drive::BackOut | Drive::Arrest => {
                        input.steer = c.steer;
                        input.gear = -1;
                        input.clutch = 0.0;
                        input.throttle = c.throttle_cap;
                        input.brake = if c.drive == Drive::Arrest { 0.65 } else { 0.0 };
                    }
                    Drive::WaitForGap | Drive::ParkOverturned => {
                        input.steer = 0.0;
                        input.gear = 1;
                        input.clutch = 1.0;
                        input.throttle = 0.0;
                        input.brake = 0.65;
                    }
                    Drive::Beached => {
                        input.steer = 0.0;
                        input.gear = 1;
                        input.throttle = 0.0;
                        input.brake = 1.0;
                    }
                }
            }
            // Gravel (section 10.2): rolling drag alone slows the car; the Planner's brake
            // is allowed only for a perceived car overlapping laterally within 15 m ahead.
            if c.gravel
                && !matches!(
                    c.drive,
                    Drive::Beached | Drive::Arrest | Drive::ParkOverturned
                )
            {
                if c.overlap {
                    if input.brake > 0.0 {
                        input.throttle = 0.0;
                    }
                } else {
                    input.brake = 0.0;
                }
            }
            pedal_source.record(P::Rejoin, before, &input);
        }

        // Pit bay (Phase 6B): the driver steers into and out of the box by eye.
        if let Some(aim) = pit_cmd.and_then(|c| c.bay_t) {
            // The tracker reads the short-delay state and alone owns the steering here.
            let s = obs.track.wrap_s(stabilise.s);
            let psi = wrap_angle(stabilise.heading_error + obs.trajectory.heading_offset_at(s));
            input.steer = self.pit.steer_to(aim, &stabilise, psi);
            self.controller.sync_steer(input.steer);
        }
        // Lane bypass (procedure contract 7.4): the tracker alone steers the car past.
        if let Some(b) = bypass {
            let s = obs.track.wrap_s(stabilise.s);
            let psi = wrap_angle(stabilise.heading_error + obs.trajectory.heading_offset_at(s));
            if let Some(target_t) = b.target_t {
                input.steer = self.pit.steer_to_t(target_t, &stabilise, psi);
                self.controller.sync_steer(input.steer);
            }
        }
        // The track-frame tracker (docs/stopped-car-on-track.md A1.3, A1.4): the pass by eye round a
        // standing flagged car and the retiring car's approach to the park side. It alone steers
        // the car then, like the lane bypass. `None` without a flag.
        // REJOIN keeps the steering while it is active (A3.5).
        let track_aim = if rejoin_cmd.is_none() {
            retire.and_then(|r| r.aim_t).or(eye_cmd.map(|e| e.aim_t))
        } else {
            None
        };
        if let Some(aim) = track_aim {
            let s = obs.track.wrap_s(stabilise.s);
            let psi = wrap_angle(stabilise.heading_error + obs.trajectory.heading_offset_at(s));
            input.steer = eye_cmd.and_then(|e| e.escape_steer).unwrap_or_else(|| {
                self.eye_steer.steer(
                    aim,
                    centreline_curvature(obs.track, s),
                    stabilise.t,
                    stabilise.speed,
                    psi,
                )
            });
            self.controller.sync_steer(input.steer);
            self.diag_eye.1 = true;
        }
        if let Some(c) = back_off {
            use crate::back_off::BackOffCommand as B;
            let before = (input.throttle, input.brake);
            input.steer = 0.0;
            input.gear = -1;
            input.clutch = 0.0;
            (input.throttle, input.brake) = match c {
                B::Reverse(throttle) => (throttle, 0.0),
                B::Stop => (0.0, 0.65),
            };
            self.controller.sync_steer(input.steer);
            pedal_source.record(P::Rejoin, before, &input);
        }
        // Pit limiter (Phase 6B Amendment 2): no throttle at the limiter's speed.
        if let Some(c) = pit_cmd {
            let before = (input.throttle, input.brake);
            input.throttle = crate::pit::limited_throttle(input.throttle, truth.speed, c.limiter);
            pedal_source.record(P::PitLimiter, before, &input);
        }
        // Pit box hold (Phase 6B): the stationary-hold controls until the crew releases the car.
        if pit_cmd.is_some_and(|c| c.hold) {
            pedal_source = PedalRestrictions {
                throttle: P::PitBoxHold,
                brake: P::PitBoxHold,
            };
            input = ControlInput {
                steer: 0.0,
                throttle: 0.0,
                brake: 1.0,
                clutch: 1.0,
                gear: 1,
                drs: false,
            };
        }

        // confidence / ミス更新（次 tick 以降に効く。真値で判定する）。
        let clean = truth.within_limits
            && truth.grip_usage_max < CLEAN_GRIP_MAX
            && truth.sideslip.abs() < CLEAN_SIDESLIP_MAX;
        self.maybe_make_mistake();
        if self.corner_mistakes_enabled {
            self.update_pressure_level(&view, obs, &perceived);
        }
        self.state.advance(clean);

        self.last_intent = intent;
        self.last_plan = plan;
        self.last_perceived = perceived;
        self.last_gap = interaction.lead.map(|l| PerceivedGap {
            gap_s: l.ds,
            relative_speed: l.speed - perceived.speed,
        });
        self.last_view = view;
        let mut input = input;
        if let Some(cap) = self.throttle_cap_for_tests {
            let before = (input.throttle, input.brake);
            input.throttle = input.throttle.min(cap);
            pedal_source.record(P::TestThrottleCap, before, &input);
        }
        self.last_input = input;
        self.last_pedal_restrictions = pedal_source;
        input
    }

    /// The view the consumers read this tick and the fail-open cap (ADR-0011 audit N3).
    ///
    /// A complete `fresh` view is used as is. While the delayed snapshot is incomplete, the
    /// previous tick's view is kept and moved on by constant-speed dead reckoning for at
    /// most [`VIEW_HOLD_TICKS`]; after that the (empty) incomplete view is used and the
    /// speed target is capped at the perceived speed `v` until a complete view returns.
    /// Before the first complete view (the delay buffer filling at the start) nothing is
    /// held and nothing is capped, so a solo run is bitwise unchanged.
    fn hold_view(
        &mut self,
        fresh: TrafficView,
        ego_s: f64,
        v: f64,
        track: &Track,
    ) -> (TrafficView, Option<f64>) {
        if fresh.is_complete() {
            self.view_seen_complete = true;
            self.view_lost_ticks = 0;
            return (fresh, None);
        }
        if !self.view_seen_complete {
            return (fresh, None);
        }
        self.view_lost_ticks = self.view_lost_ticks.saturating_add(1);
        if self.view_lost_ticks <= VIEW_HOLD_TICKS && self.last_view.is_complete() {
            (self.last_view.dead_reckoned_one_tick(ego_s, track), None)
        } else {
            (fresh, Some(v))
        }
    }

    /// [`sim_vehicle::VehicleState`] と `coord` から「真値の [`PerceivedSelf`]」を組む。
    fn assemble_truth(&self, obs: &DriverObservation<'_>) -> PerceivedSelf {
        let s = obs.track.wrap_s(obs.coord.s);
        let speed = obs.state.forward_speed();

        // 車体ヨー誤差 = 車体ヨー − トラック接線ヨー − トラジェクトリ接線オフセット。
        let frame = obs.track.frame_at(s);
        let track_tan_yaw = (-frame.tangent.z).datan2(frame.tangent.x);
        // TASK-2-26 §3-6: `Trajectory::heading_offset_at` に一本化（Controller の
        // Pure Pursuit 変換と定義を共有する）。旧・逐語インライン式とビット一致。
        let traj_heading = obs.trajectory.heading_offset_at(s);
        let heading_error = wrap_angle(obs.state.yaw() - track_tan_yaw - traj_heading);

        // 車体スリップ角 beta。+ で「速度ベクトルが車体前方の右側」= 逆操舵は右（road angle 負）。
        let v: Vec3 = obs.state.velocity;
        let sideslip = if speed.abs() < 0.5 {
            0.0
        } else {
            let v_fwd = v.dot(obs.state.forward());
            let v_right = v.dot(obs.state.right());
            v_right.datan2(v_fwd.max(1e-3))
        };

        let grip_usage_max = WheelIndex::ALL
            .iter()
            .map(|&w| obs.state.wheels[w as usize].grip_usage)
            .fold(0.0_f64, f64::max);

        PerceivedSelf {
            s,
            t: obs.coord.t,
            speed,
            heading_error,
            sideslip,
            yaw_rate: obs.state.angular_velocity.y,
            grip_usage_max,
            within_limits: obs.track.is_within_limits(obs.coord),
        }
    }

    /// Feeds the felt slide channel and forms the grip/mass belief (Phase 6A-4). `None`
    /// unless the delayed dash, the compound brief and the car's profile family are all
    /// present, in which case the caller keeps the exact pre-6A path.
    fn form_grip_belief(
        &mut self,
        perceived: &PerceivedSelf,
        has_family: bool,
    ) -> Option<GripPlan> {
        let Some(brief) = self.compound_brief else {
            // Amendment 3 (B): no compound brief (tyre model off) but a fuel gauge and a
            // profile family: constant-grip belief with the gauge mass. Without a dash
            // (consumables off) this stays `None`, the exact pre-6A path.
            if !has_family {
                return None;
            }
            let dash = self.last_dash?;
            let plan = fuel_only_plan(&dash, self.envelope.mass_kg);
            #[cfg(feature = "grip-belief-override")]
            let plan = match self.forced_g_plan {
                Some(g) => GripPlan { g_plan: g, ..plan },
                None => plan,
            };
            return Some(plan);
        };
        self.grip.feel(perceived.sideslip);
        if !has_family {
            return None;
        }
        let dash = self.last_dash?;
        let skill = self
            .tyre_skill_enabled
            .then(|| crate::grip_belief::TyreSkill {
                read: 0.5 * (self.model.braking_skill + self.model.cornering_skill),
            });
        let plan = self
            .grip
            .plan_with(&brief, &dash, self.envelope.mass_kg, skill);
        #[cfg(feature = "grip-belief-override")]
        let plan = match self.forced_g_plan {
            Some(g) => GripPlan { g_plan: g, ..plan },
            None => plan,
        };
        Some(plan)
    }

    /// Test-only hook (feature `grip-belief-override`, off by default): while `Some(g)`, the
    /// formed belief reports `g_plan = g` (the mass belief and every other path are untouched).
    /// Used by the Phase 6A A6 discriminating check (`g_plan` forced to 1.0). With `None`, or
    /// with the feature off, nothing changes.
    #[cfg(feature = "grip-belief-override")]
    pub fn force_g_plan(&mut self, g: Option<f64>) {
        self.forced_g_plan = g;
    }

    /// `error_rate` の確率でミスバイアスを発生させる（「原因」への作用）。
    fn maybe_make_mistake(&mut self) {
        let p_tick =
            (self.model.error_rate.clamp(0.0, 1.0) * MISTAKE_RATE_HZ * SIM_DT).clamp(0.0, 1.0);
        if p_tick > 0.0 && self.rng_mistake.bool_with_probability(p_tick) {
            let spread = (1.0 - self.model.consistency).clamp(0.0, 1.0) + 0.25;
            self.state.mistake_steer_bias =
                self.rng_mistake.normal(0.0, MISTAKE_STEER_SIGMA * spread);
            self.state.mistake_brake_bias =
                self.rng_mistake.normal(0.0, MISTAKE_BRAKE_SIGMA * spread);
            self.state.ticks_since_mistake = 0;
        }
    }

    /// The pressure level (overtaking v2 step 4): a car close behind and nearly in line raises
    /// it over `PRESSURE_RISE_S`, it falls over `PRESSURE_FALL_S`.
    fn update_pressure_level(
        &mut self,
        view: &TrafficView,
        obs: &DriverObservation<'_>,
        perceived: &PerceivedSelf,
    ) {
        let pressed = view.relative_cars(obs.track).any(|c| {
            if c.ds >= 0.0 || (c.t - perceived.t).abs() >= PRESSURE_DT_M {
                return false;
            }
            let gap = -c.ds - obs.ego_half_length - c.half_length;
            gap / c.s_dot.max(1.0) <= PRESSURE_GAP_S
        });
        self.pressure_level = if pressed {
            (self.pressure_level + SIM_DT / PRESSURE_RISE_S).min(1.0)
        } else {
            (self.pressure_level - SIM_DT / PRESSURE_FALL_S).max(0.0)
        };
    }

    /// Overtaking v3 A2 (`docs/overtaking-v3-step5.md`): draw a corner mistake at a braking-zone
    /// entry and apply the active one through the plan's causes (an over-slowed corner, or the
    /// planned braking beyond the deliverable).
    fn corner_mistake_step(&mut self, obs: &DriverObservation<'_>, s_p: f64) {
        let in_zone = crate::attack::in_braking_zone(obs.track, obs.speed_profile, s_p);
        let entry = in_zone && !self.cm_prev_zone;
        // HW1 (failure 2): the braking zone falls out and starts again inside some corners, close
        // to the apex; that is not where a braking point is misjudged. With HW1 on, an entry with
        // the apex nearer than `CM_MIN_TO_APEX_M` draws nothing.
        let entry = entry
            && !(self.hot_wide
                && crate::ownership::apex_station(obs.track, obs.speed_profile, s_p)
                    .is_some_and(|a| obs.track.signed_delta_s(s_p, a) < CM_MIN_TO_APEX_M));
        let exit = !in_zone && self.cm_prev_zone;
        self.cm_prev_zone = in_zone;
        if entry && self.cm_active.is_none() {
            let stint = self.last_dash.map_or(0.0, |d| d.stint_laps as f64);
            let p = CM_P0
                * lerp(0.6, 1.4, self.model.error_rate.clamp(0.0, 1.0))
                * lerp(1.3, 0.7, self.model.consistency.clamp(0.0, 1.0))
                * (1.0 + CM_K_WEAR * (stint / 20.0).min(1.0))
                * (1.0 + CM_K_PRESS * self.pressure_level);
            let force = self.cm_force_for_tests.take();
            let p = if force.is_some() { 1.0 } else { p };
            if self.rng_corner.bool_with_probability(p.clamp(0.0, 1.0)) {
                // A less skilled braker errs further (estimate).
                let mut size = lerp(1.3, 1.0, self.model.braking_skill.clamp(0.0, 1.0));
                // Contract M1: a pressed driver overdrives and errs further. With k = 0 the
                // factor is exactly 1 and the floor below is never reached (bitwise as before).
                if self.mistake_press_size_k > 0.0 {
                    size *= 1.0 + self.mistake_press_size_k * self.pressure_level;
                }
                let over = self.rng_corner.bool_with_probability(0.5);
                if force.map_or(over, |k| k == 0) {
                    // Same random draw, skill, pressure, occurrence and duration.
                    // Only the affordable loss in entry speed differs.
                    let draw = self.rng_corner.range_f64(0.08, 0.20);
                    let f = if self.road_grid {
                        let v = obs.speed_profile.v_at(obs.track.wrap_s(s_p)).max(1.0);
                        let a = crate::controller::deliverable_brake_decel(
                            &self.envelope,
                            v,
                            0.0,
                            1.0,
                            1.0,
                        );
                        early_brake_scale(draw, size, v, a)
                    } else {
                        (1.0 - draw * size).max(CM_OVERSLOW_MIN)
                    };
                    self.cm_active = Some((CornerMistake::Overslow(f), u32::MAX));
                } else {
                    // The excess is smaller in a longer zone, so that the overshoot is about the
                    // same in a short and a long braking zone (a run of 2-3 s at the hairpin after
                    // the long straight is not the same error as a short stab).
                    let mut len = 0.0;
                    while len < CM_ZONE_SCAN_MAX_M
                        && crate::attack::in_braking_zone(obs.track, obs.speed_profile, s_p + len)
                    {
                        len += crate::attack::SCAN_STEP_M;
                    }
                    let shorten = (CM_LATE_REF_ZONE_M / len.max(CM_LATE_REF_ZONE_M)).min(1.0);
                    let u = self.rng_corner.range_f64(0.12, 0.25);
                    if self.late_brake_mode == 1 {
                        // LB1: the same draw maps onto the late distance; the scrub follows from
                        // the speed this distance would add at the zone's end (the apex).
                        let (lo, hi) = CM_HOT_LATE_M;
                        let late_m = (lo + (u - 0.12) / 0.13 * (hi - lo)) * size;
                        let v_apex = obs.speed_profile.v_at(obs.track.wrap_s(s_p + len)).max(1.0);
                        let a = crate::controller::deliverable_brake_decel(
                            &self.envelope,
                            v_apex,
                            0.0,
                            1.0,
                            1.0,
                        );
                        let x = (v_apex * v_apex + 2.0 * a * late_m).sqrt() / v_apex;
                        let scrub = (1.0 - CM_HOT_K * (x - 1.0)).max(CM_OVERSLOW_MIN);
                        // HW1: the same x runs the car wide at this corner, when the braking point
                        // was misjudged before the turn-in (not a zone that starts again inside it).
                        if self.hot_wide {
                            self.hot_wide_cur = crate::hot_wide::hot_wide(
                                obs.track,
                                obs.trajectory,
                                obs.corridor,
                                obs.ego_half_width,
                                s_p + len,
                                x,
                            )
                            .filter(|w| obs.track.signed_delta_s(s_p, w.s_turn_in) > 0.0);
                        }
                        self.cm_active =
                            Some((CornerMistake::HotEntry { late_m, scrub }, u32::MAX));
                    } else {
                        let f = 1.0 + u * size * shorten;
                        self.cm_active = Some((CornerMistake::LateBrake(f), u32::MAX));
                    }
                }
                self.corner_mistakes = self.corner_mistakes.saturating_add(1);
            }
        }
        if exit {
            match self.cm_active {
                Some((CornerMistake::LateBrake(_), _)) => self.cm_active = None,
                Some((m @ CornerMistake::Overslow(_), _)) => {
                    self.cm_active = Some((m, (CM_OVERSLOW_AFTER_S / SIM_DT).round() as u32));
                }
                // LB1: the late braking ends with the zone; the scrub runs on like an over-slowed corner.
                Some((CornerMistake::HotEntry { scrub, .. }, _)) => {
                    self.cm_active = Some((
                        CornerMistake::HotEntry { late_m: 0.0, scrub },
                        (CM_OVERSLOW_AFTER_S / SIM_DT).round() as u32,
                    ));
                }
                _ => {}
            }
        }
        let mut brake_scale = None;
        let mut speed_scale = None;
        let mut late = None;
        let mut scrub_f = None;
        if let Some((m, left)) = self.cm_active.as_mut() {
            match *m {
                CornerMistake::Overslow(f) => speed_scale = Some(f),
                CornerMistake::LateBrake(f) => brake_scale = Some(f),
                CornerMistake::HotEntry { late_m, scrub } => {
                    scrub_f = Some(scrub);
                    late = (late_m > 0.0).then_some(late_m);
                }
            }
            *left = left.saturating_sub(1);
            if *left == 0 {
                self.cm_active = None;
            }
        }
        self.planner.set_mistake_brake_scale(brake_scale);
        self.planner.set_mistake_speed_scale(speed_scale);
        self.planner.set_mistake_entry_scale(late);
        self.planner.set_mistake_scrub(scrub_f);
    }

    /// The driver's confidence, 0..1 (read-only telemetry, overtaking v2 Stage 0).
    pub fn confidence(&self) -> f64 {
        self.state.confidence
    }

    /// 能力値（読み出し）。
    pub fn model(&self) -> &DriverModel {
        &self.model
    }

    /// Optional persona policy: the driver's own passing initiative is distinct from generic lane changes.
    pub fn set_persona_battle(&mut self, on: bool) {
        self.persona_battle = on;
    }

    /// Effective policy used for legal pass candidates.
    pub fn persona_battle_enabled(&self) -> bool {
        self.persona_battle
    }

    /// Only the tactical values are replaced, leaving perception history, RNG, physical
    /// state, strategy, pace, mistakes and tyres unchanged at the comparison tick.
    #[cfg(feature = "persona-battle-diagnostics")]
    #[doc(hidden)]
    pub fn replace_battle_traits_for_tests(&mut self, traits: [f64; 5]) {
        assert!(traits.iter().all(|v| (0.0..=1.0).contains(v)));
        [
            self.model.aggression,
            self.model.risk_tolerance,
            self.model.overtaking_skill,
            self.model.defending_skill,
            self.model.racecraft,
        ] = traits;
        self.risk = risk_appetite(self.model.risk_tolerance, self.model.aggression);
    }

    /// A strategist's pace mode (Phase 6C): the model's `pace` becomes the driver's own plus
    /// `bias`, within `0..=1`. Only the target speed's scale reads it, under every existing cap.
    pub fn set_pace_bias(&mut self, bias: f64) {
        let base = *self.pace_base.get_or_insert(self.model.pace);
        self.model.pace = (base + bias).clamp(0.0, 1.0);
    }
    /// Latest discrete authority perception; no yielding/compliance assertion.
    pub fn blue_flag_status(&self) -> BlueFlagStatus {
        BlueFlagStatus {
            yielding: self.yielding.status(),
            ..self.blue_flag.status()
        }
    }
    /// 動的状態（読み出し）。
    pub fn driver_state(&self) -> &DriverState {
        &self.state
    }
    /// `(v_free, v_gap)` of the latest Planner update [m/s] (read-only telemetry; see
    /// `Planner::gap_speeds`).
    pub fn gap_speeds(&self) -> (f64, f64) {
        self.planner.gap_speeds()
    }
    /// The parts of the planner's free target, `[v_cap_eff, corner margin, v_horizon, v_pace,
    /// offset-path cap]` [m/s] (read-only telemetry).
    pub fn free_parts(&self) -> [f64; 5] {
        self.planner.free_parts()
    }
    /// The actual final Planner target restriction, independent of engagement's held-up signal.
    pub fn target_restriction(&self) -> crate::TargetRestriction {
        self.planner.target_restriction()
    }
    /// Peer responsible for the actual final Planner restriction, when directly known.
    /// Does not infer that the nearest or last-reported car caused a road or rules cap.
    pub fn target_restriction_peer(&self) -> Option<u32> {
        self.planner.target_restriction_peer()
    }

    /// Last writers of returned throttle and brake, from feedback through the final overrides.
    pub fn pedal_restrictions(&self) -> PedalRestrictions {
        self.last_pedal_restrictions
    }

    /// Read-only telemetry: the braking-only avoidance gap speed of the latest update, computed
    /// whether or not the switch applies it.
    pub fn avoid_gap_speed(&self) -> Option<f64> {
        self.planner.avoid_gap_speed()
    }
    /// `(h, kind)` of the latest gap law (read-only telemetry): kind 0 normal following gap,
    /// 1 Pressure pair gap, 2 tow gap, 3 raised by the braking-zone floor.
    pub fn gap_law_for_tests(&self) -> (f64, u8) {
        self.last_law
    }
    /// `(v_safe, the car that sets it)` of the latest update [m/s] (read-only telemetry).
    pub fn safe_bound(&self) -> (f64, Option<u32>) {
        self.last_v_safe
    }
    /// Telemetry only (safety bound observation): the lead `id`'s actual `(progress, speed)` per
    /// tick. Diagnosis only (the true future).
    pub fn set_safe_hindsight_for_tests(&mut self, id: u32, hs: std::sync::Arc<Vec<(f64, f64)>>) {
        self.safe_hs = Some((id, hs));
    }
    /// Telemetry only: `[vc_used, vl_true, vsafe_truev, vsafe_hind, gap, a_brake]` of this tick.
    pub fn safe_diag_for_tests(&self) -> Option<[f64; 13]> {
        self.safe_diag
    }
    /// The pass by eye of the latest update: `(phase, tracker wrote the steering)`, phase 0 idle,
    /// 1 latched on a flagged car, 2 way back to the line (read-only telemetry).
    pub fn eye_status(&self) -> (u8, bool) {
        self.diag_eye
    }
    /// Allow the tightly bounded shoulder reverse for a long car pinned at the edge.
    /// Defaults off; existing GT3 and road recovery envelopes are unchanged.
    pub fn set_close_runoff_escape(&mut self, enabled: bool) {
        self.rejoin.close_runoff_escape = enabled;
    }

    /// Enable a stationary retirement after a confirmed overturn in isolated runoff.
    pub fn enable_overturn_retirement(&mut self) {
        self.rejoin.enable_overturn_retirement();
    }

    /// The car in the runoff has braked to a stop on its roof; let race control classify it.
    pub fn overturned_at_rest(&self) -> bool {
        self.rejoin.overturned_at_rest()
    }

    fn runoff_overturn_sample(
        track: &Track,
        corridor: &Corridor,
        state: &VehicleState,
        coord: TrackCoord,
        half_length: f64,
        half_width: f64,
    ) -> Option<crate::rejoin::OverturnSample> {
        let frame = track.frame_at(coord.s);
        let up = state.up().dot(frame.normal);
        if up > crate::rejoin::OVERTURN_UP_DOT {
            return None;
        }
        let side = coord.t.signum();
        // Overestimate the swept footprint, including body roll/corner swing,
        // and keep several metres of runoff even during an inward skid.
        let radius = half_length + half_width + 0.50;
        let inward = (-side * state.velocity.dot(frame.lateral)).max(0.0);
        let reserve = radius + 5.0 + inward * 0.15 + inward * inward / 3.0;
        let clear = [-radius, 0.0, radius].into_iter().all(|ds| {
            let s = track.wrap_s(coord.s + ds);
            let (right, left) = corridor.limit_bounds(s);
            let f = track.frame_at(s);
            let edge = if side > 0.0 {
                left.max(f.width_left)
            } else {
                (-right).max(f.width_right)
            };
            coord.t.abs() > edge + reserve
        });
        clear.then(|| crate::rejoin::OverturnSample {
            up_dot_ground: up,
            angular_speed_sq: state.angular_velocity.length_squared(),
            speed_sq: state.velocity.length_squared(),
            vertical_speed: state.velocity.dot(frame.normal),
        })
    }

    /// Race control's current incident flag and tactile contact at one's own nose.
    /// The flag must stay active even after the nose has cleared the wall.
    pub fn set_divider_observation(&mut self, flagged: bool, touching: bool) {
        self.rejoin.divider_flagged = flagged;
        self.rejoin.divider_contact = flagged && touching;
    }

    /// Whether the REJOIN-1 off-track rejoin is active, and how many rejoins have started.
    pub fn rejoin_status(&self) -> (bool, u32) {
        (self.rejoin.active(), self.rejoin.episodes)
    }
    /// The Beached record (tick, first-Crawl tick, perceived grip), or `None`. Read-only
    /// telemetry and the 6B DNF input; nothing in the control path reads it.
    pub fn beached(&self) -> Option<crate::rejoin::BeachedInfo> {
        self.rejoin.beached()
    }
    /// Crawls started in the current REJOIN episode. Read-only telemetry.
    pub fn rejoin_crawls(&self) -> u32 {
        self.rejoin.crawls
    }
    /// REJOIN telemetry `(throttle ceiling, gate T blocked)` of the latest tick. Read-only.
    pub fn rejoin_telemetry(&self) -> (f64, bool) {
        self.rejoin.telemetry()
    }
    /// The Controller's steering state `(rate-limited, filtered, delta_hat)` (read-only).
    pub fn steer_state(&self) -> (f64, f64, f64) {
        self.controller.steer_state()
    }
    /// `(give-way holding, ticks left after the call)` (read-only telemetry).
    pub fn pit_give_way(&self) -> (bool, u32) {
        self.pit.give_way_status()
    }
    /// The pit machine's phase (read-only telemetry; `None` without a pit call).
    pub fn pit_phase(&self) -> Option<crate::pit::PitPhase> {
        self.pit.phase()
    }
    /// 直近の意図（読み出し）。
    pub fn intent(&self) -> &DriverIntent {
        &self.last_intent
    }
    /// 直近の計画（読み出し）。
    pub fn plan(&self) -> &Plan {
        &self.last_plan
    }
    /// Sets (or clears) the series' published compound data (Phase 6A-4): the temperature
    /// window and the nominal degradation the grip belief is built from. `None` (the
    /// default) leaves the planner on the reference profile. Called once at set-up, like
    /// [`Driver::set_attack_commits_enabled`].
    pub fn set_compound_brief(&mut self, brief: Option<CompoundBrief>) {
        self.compound_brief = brief;
    }
    /// The perceived grip factor `g_plan` of the latest tick (`0.60..=1.00`), or `None` when
    /// the belief was not formed (no dash, no compound brief or no profile family). Read-only
    /// telemetry.
    pub fn perceived_grip(&self) -> Option<f64> {
        self.last_grip.map(|p| p.g_plan)
    }
    /// The perceived mass `m_plan = m_dry + dash.fuel_kg` [kg] of the latest tick, or `None`
    /// as for [`Driver::perceived_grip`]. Read-only telemetry.
    pub fn perceived_mass(&self) -> Option<f64> {
        self.last_grip.map(|p| p.m_plan)
    }
    /// The feel factor `c_feel` of the grip belief (`0.92..=1.0`; Phase 6A-4). Read-only telemetry.
    pub fn grip_feel(&self) -> f64 {
        self.grip.c_feel()
    }
    /// Number of slide events felt so far (sustained sideslip; Phase 6A-4).
    pub fn slide_events(&self) -> u32 {
        self.grip.slide_events()
    }
    /// The dash reading as perceived (delayed by the perception delay; Phase 6A-3). Read-only
    /// telemetry; the grip belief reads it (6A-4).
    pub fn perceived_dash(&self) -> Option<DashReading> {
        self.last_dash
    }
    /// 直近の認知自車状態（読み出し）。
    pub fn perceived(&self) -> &PerceivedSelf {
        &self.last_perceived
    }
    /// 直近の in-path の先行車との関係（読み出しのみの要約・TASK-3-8）。制御はこれを読まない。
    pub fn gap(&self) -> Option<PerceivedGap> {
        self.last_gap
    }
    /// 直近の認知された他車（読み出し・ADR-0011 §1）。遅延済みスナップショットに認知
    /// ノイズを足した、他車の唯一の認知経路。
    pub fn traffic(&self) -> &TrafficView {
        &self.last_view
    }
    /// The full delayed all-car traffic snapshot for the latest decision tick
    /// (TASK-4-8 B2-2): every other car as it was exactly `preview_delay` ticks
    /// earlier, with explicit completeness, **without** perception noise. Read-only;
    /// [`Driver::traffic`] is the noisy view of the same data.
    pub fn traffic_snapshot(&self) -> TrafficSnapshot {
        self.snapshots.snapshot(self.last_sim_tick)
    }
    /// Attach the mixed-grid car's own tachometer without changing any driving rules.
    pub fn prepare_observed_grid_torque(&mut self, car: &sim_vehicle::VehicleParams) {
        self.controller.prepare_observed_grid_torque(car);
    }

    /// Initial setup for the paired standing start on the Formula route.
    pub fn prepare_formula_grid(&mut self, car: &sim_vehicle::VehicleParams) {
        self.centre_grid = true;
        self.engagement.formula_release = true;
        self.controller.prepare_grid(car, false);
    }

    /// Mixed production-car field, only armed when gridded by the session.
    pub fn prepare_road_grid(&mut self, car: &sim_vehicle::VehicleParams) {
        self.road_grid = true;
        self.engagement.production_release = true;
        self.controller.prepare_grid(car, true);
    }

    /// Enable early GT3 pass preparation.
    pub fn experimental_green_preparation(&mut self, enabled: bool) {
        self.green_prep.enabled = enabled;
    }
    /// Last pass-preparation diagnostics.
    pub fn green_preparation_status(&self) -> (bool, bool, bool) {
        self.green_prep.status
    }
    /// Select the dry spectator preset's pace recovery after an abandoned pass.
    pub fn set_clear_road_release(&mut self, enabled: bool) {
        self.engagement.clear_road_release = enabled;
    }

    /// Allow extra side room on a wet corner exit; off in stock drivers.
    pub fn set_wet_return_room(&mut self, enabled: bool) {
        self.green_prep.wet_return_room = enabled;
    }

    /// 直近の出力（読み出し）。
    pub fn last_input(&self) -> ControlInput {
        self.last_input
    }
    /// This driver's engagement belief (Phase 5, ADR-0009), if any. Read-only; built
    /// only from this driver's delayed perception.
    pub fn engagement(&self) -> Option<EngagementBelief> {
        self.engagement.belief()
    }
    /// Engagement telemetry: the belief, the held-up evidence, `c_corner` and the
    /// counters. Read-only.
    pub fn engagement_status(&self) -> EngagementStatus {
        self.engagement.status()
    }
    /// Predictive safety telemetry (ADR-0012): anomaly latches set and currently latched.
    /// Read-only; built only from this driver's delayed perception.
    pub fn predictive_status(&self) -> PredictiveStatus {
        self.lead_model.status()
    }
    /// Contract M2 (`docs/overtaking-inventory.md` G): a car ahead latched only for hard
    /// braking or slowness that still moves is a slow car, not a breakdown. Default off (bitwise).
    pub fn set_mistake_not_breakdown(&mut self, on: bool) {
        self.lead_model.set_mistake_not_breakdown(on);
    }

    /// Contract M3b (`docs/overtaking-inventory.md` I): 0 off (bitwise), 1 the detector "the car
    /// ahead is losing time" only, 2 the detector and the pull-out while it is on.
    pub fn set_loss_mode(&mut self, mode: u8) {
        self.engagement.set_loss_mode(mode);
    }

    /// Contract AA1 (`docs/overtaking-inventory.md` X): an aborting attacker that is entirely
    /// ahead of its opponent gets no drop-behind cap. Default off (bitwise).
    pub fn set_abort_ahead_free(&mut self, on: bool) {
        self.engagement.set_abort_ahead_free(on);
    }

    /// Contract AO1 (`docs/overtaking-inventory.md` Y): with ownership on, a plain attack commit
    /// passes the Position check and runs the ownership logic. Default off (bitwise).
    pub fn set_attack_ownership(&mut self, on: bool) {
        self.engagement.set_attack_ownership(on);
    }

    /// Contract MJ1 (`docs/overtaking-inventory.md` Z2): a meet that jumped earlier than the last
    /// evaluation's does not give up a Go. Default off (bitwise).
    pub fn set_meet_jump_guard(&mut self, on: bool) {
        self.engagement.set_meet_jump_guard(on);
    }

    /// Safety bound contract C-d1/C-d2 (`docs/overtaking-v3-realistic.md`): correct the following
    /// gap of the safety bound for the perception delay (`dr`) and for the curvature and the ego's
    /// yaw (`geom`). Default off (bitwise).
    pub fn set_follow_gap_fix(&mut self, dr: bool, geom: bool) {
        self.follow_gap_fix = (dr, geom);
    }

    /// APP1 fix S4 (rolling start): on its first update the planned path starts at the car's
    /// actual offset from the line (not only above 2.5 m), and its following time gap is 0 for
    /// [`START_H_HOLD_S`], then ramps to its value over [`START_H_RAMP_S`]. The safety bounds
    /// are unchanged. Default off (bitwise). Set before the first update.
    pub fn set_start_lanes(&mut self, on: bool) {
        self.start_lanes = on;
        self.planner.set_start_lane(on);
    }

    /// A1 (`docs/attack-defence-contract.md`): the follower's look. 0 off (bitwise), 1 evaluate and record
    /// only, 2 on.
    pub fn set_tow_look(&mut self, mode: u8) {
        self.look.set_mode(mode);
    }

    /// Racecraft v2 (`docs/driving/DESIGN-CONTRACT.md`): compare lateral options among other cars,
    /// treat a slow but racing car as racing. `false` (default) is bitwise the previous driver.
    pub fn set_racecraft_v2(&mut self, on: bool) {
        self.set_racecraft_parts(if on { crate::racecraft::part::ALL } else { 0 });
    }

    /// Test hook: only some parts of racecraft v2 ([`crate::racecraft::part`]).
    #[doc(hidden)]
    pub fn set_racecraft_parts(&mut self, parts: u32) {
        self.racecraft.set_parts(parts);
        self.lead_model
            .set_running_not_broken(parts & crate::racecraft::part::RUNNING != 0);
        self.lead_model
            .set_stood_is_obstacle(parts & crate::racecraft::part::RUNNING != 0);
        self.lead_model.set_brakes(None);
        self.planner
            .set_lift(parts & crate::racecraft::part::LIFT != 0);
        self.eye
            .set_pull_away(parts & crate::racecraft::part::RUNNING != 0);
        self.rejoin.standing_does_not_come = parts & crate::racecraft::part::RUNNING != 0;
    }

    /// The driver has taken the chequered flag. Read by racecraft v2 only: it no longer races.
    pub fn note_race_over(&mut self) {
        self.race_over = true;
    }

    /// Racecraft v2 telemetry.
    #[doc(hidden)]
    pub fn racecraft_counters(&self) -> crate::racecraft::RacecraftCounters {
        self.racecraft.counters
    }

    /// What racecraft v2 last thought (telemetry).
    #[doc(hidden)]
    pub fn racecraft_trace(&self) -> crate::racecraft::RacecraftTrace {
        self.racecraft.trace
    }

    fn look_mode_on(&self) -> bool {
        self.look.mode() != 0
    }

    /// A1 telemetry: counters and look events of this driver.
    pub fn look_counters(&self) -> &crate::look::LookCounters {
        &self.look.counters
    }

    /// A2 attribution telemetry: the commit refusals of this driver (read-only).
    pub fn commit_refusals(&self) -> &[crate::engagement::CommitRefusal] {
        &self.engagement.refusals
    }

    /// APP1 fix S2 (telemetry): `(latched ids, first update tick)`, `None` before the first
    /// True if the live driver owes another car side room even when its
    /// requested target is already legal and needs no geometric clamp.
    #[doc(hidden)]
    pub fn has_room_obligation(&self) -> bool {
        self.room.held_ids().next().is_some()
    }

    /// update or with the switch off.
    pub fn side_clearance_debug(&self) -> (f64, f64, f64) {
        self.diag_side
    }

    /// APP1 fix S6 (telemetry): the start lane's merge trigger `(x, v, reason)` and the ticks
    /// it was held off by a car alongside.
    pub fn lane_debug(&self) -> (Option<(f64, f64, u8)>, u32) {
        self.planner.lane_debug()
    }

    /// APP1 fix S8 (telemetry): `(ticks the start yield was active, last yield target)`.
    pub fn start_yield_debug(&self) -> (u32, Option<u32>) {
        self.diag_yield
    }

    /// APP1 fix S9 (telemetry): blocked ticks by gate (a) lead, (b) lag, (c) beside, and tuck-in
    /// ticks.
    pub fn start_gate_debug(&self) -> [u32; 4] {
        self.diag_gate
    }

    /// APP1 fix S4 (telemetry): the first update's tick.
    pub fn start_phase(&self) -> Option<u64> {
        self.start_phase.as_ref().map(|p| p.t0)
    }

    /// Contract AF1 (`docs/overtaking-v3-realistic.md`): the abort-feasible closing cap before a
    /// committed Go. Default off (bitwise).
    pub fn set_abort_feasible(&mut self, on: bool) {
        self.abort_feasible = on;
    }

    /// Contract F1 (`docs/overtaking-v3-realistic.md`): the set-up's heavy-zone drop is measured to the
    /// apex of the zone (a small rise in the profile no longer cuts the zone). Default off (bitwise).
    pub fn set_setup_apex_end(&mut self, on: bool) {
        self.engagement.set_setup_apex_end(on);
    }

    /// Contract F2-T3' (`docs/overtaking-v3-realistic.md`): the set-up pull-out is against the lead's
    /// lateral position at the meet. Default off (bitwise).
    pub fn set_setup_lead_relative(&mut self, on: bool) {
        self.engagement.set_setup_lead_relative(on);
    }

    /// Contract BP1 (`docs/overtaking-v3-realistic.md`): no out-braking before a Go. Default off.
    pub fn set_brake_with_lead(&mut self, on: bool) {
        self.brake_with_lead = on;
        self.engagement.set_brake_with_lead(on);
    }

    /// Contract BP1 (telemetry): `[v_hat_l, cap, window]` of the latest update.
    pub fn bwl_for_tests(&self) -> [f64; 3] {
        self.last_bwl
    }

    /// Contract BP1: the lead-speed estimate `v_hat_l` [m/s], its closing cap and whether the cap's
    /// window is open, for the engagement opponent while the cap applies (`af_applies`).
    /// `v_hat_l = min(perceived speed extrapolated over the perception delay at the measured
    /// lead decel `a_l`, reference profile at the lead's extrapolated station)`: the perceived
    /// speed is ~0.35 s old and a braking lead is far below both terms (P0: `v_hat_l` 92 % above
    /// truth, signed median +4.46 m/s), so the decel extrapolation removes the stale-speed part
    /// of that overestimate with the already-measured `a_l` (no new estimator). The cap is
    /// `Some` only in the window: the lead's station is in a braking zone, or it is seen
    /// braking hard. Straights are not capped (slipstream closing stays).
    fn brake_with_lead_cap(
        hist: &mut std::collections::VecDeque<(u32, f64)>,
        engagement: &EngagementMachine,
        view: &TrafficView,
        obs: &DriverObservation<'_>,
        perceived: &PerceivedSelf,
    ) -> Option<(f64, Option<f64>, bool)> {
        use crate::engagement::{af_applies, af_cap, AF_A_LEAD_BRAKE};
        let status = engagement.status();
        let target = match engagement.belief() {
            Some(b) if af_applies(b.phase, status.own_phase, engagement.abort_returned()) => {
                view.car(b.opponent, obs.track)
            }
            _ => None,
        };
        let Some(c) = target else {
            hist.clear();
            return None;
        };
        if hist.back().is_some_and(|&(id, _)| id != c.id) {
            hist.clear();
        }
        hist.push_back((c.id, c.s_dot));
        while hist.len() > 7 {
            hist.pop_front();
        }
        if c.ds <= 0.0 {
            return None;
        }
        let a_l = if hist.len() == 7 {
            (c.s_dot - hist[0].1) / (6.0 * SIM_DT)
        } else {
            0.0
        };
        let s = obs.track.wrap_s(perceived.s);
        let s_ext = obs
            .track
            .wrap_s(s + c.ds + c.s_dot.max(0.0) * engagement.own_delay_s());
        // BP1 revised 2: extrapolate the (stale) perceived speed over the perception delay at
        // the measured decel before the profile min, so a hard-braking lead is not estimated
        // at its pre-braking speed (P0 overestimate). `a_l` is 0 until the history fills.
        let v_perc_ext = (c.s_dot + a_l * engagement.own_delay_s()).max(0.0);
        let v_hat = v_perc_ext.min(obs.speed_profile.v_at(s_ext));
        let window = crate::attack::braking_ahead(obs.track, obs.speed_profile, s_ext).in_zone
            || a_l < AF_A_LEAD_BRAKE;
        let cap = window.then(|| {
            af_cap(
                v_hat,
                crate::interaction::bumper_gap(&c, obs.ego_half_length),
            )
        });
        Some((v_hat, cap, window))
    }

    /// Contract AF1 (telemetry): the cap of the latest update [m/s] (`inf` when none).
    pub fn af_cap_for_tests(&self) -> f64 {
        self.last_af_cap
    }

    /// Contract AF1: the cap for this tick, `None` when lifted (perceived values only).
    fn abort_feasible_cap(
        af_hist: &mut std::collections::VecDeque<(u32, f64)>,
        engagement: &EngagementMachine,
        view: &TrafficView,
        obs: &DriverObservation<'_>,
        perceived: &PerceivedSelf,
        v_p: f64,
    ) -> Option<f64> {
        use crate::engagement::{
            af_applies, af_cap, turn_in_station, AF_A_LEAD_BRAKE, AF_LAT_M, AF_T_S,
        };
        let status = engagement.status();
        let target = match engagement.belief() {
            Some(b) => {
                if af_applies(b.phase, status.own_phase, engagement.abort_returned()) {
                    view.car(b.opponent, obs.track)
                } else {
                    None
                }
            }
            None => view
                .relative_cars(obs.track)
                .filter(|c| {
                    let (_, hw_c) = crate::traffic_gate::projected_half_extents(
                        c.half_length,
                        c.half_width,
                        c.yaw_rel,
                    );
                    c.ds > 0.0 && (c.t - perceived.t).abs() < obs.ego_half_width + hw_c + AF_LAT_M
                })
                .min_by(|a, b| a.ds.total_cmp(&b.ds).then(a.id.cmp(&b.id))),
        };
        let Some(c) = target else {
            af_hist.clear();
            return None;
        };
        if af_hist.back().is_some_and(|&(id, _)| id != c.id) {
            af_hist.clear();
        }
        af_hist.push_back((c.id, c.s_dot));
        while af_hist.len() > 7 {
            af_hist.pop_front();
        }
        if c.ds <= 0.0 {
            return None;
        }
        let a_l = if af_hist.len() == 7 {
            (c.s_dot - af_hist[0].1) / (6.0 * SIM_DT)
        } else {
            0.0
        };
        let s = obs.track.wrap_s(perceived.s);
        let s_d = turn_in_station(obs.track, obs.trajectory, s);
        let to_turn_in = obs.track.signed_delta_s(s, s_d);
        let window = (0.0..=v_p * AF_T_S).contains(&to_turn_in) || a_l < AF_A_LEAD_BRAKE;
        if !window {
            return None;
        }
        Some(af_cap(
            c.s_dot,
            crate::interaction::bumper_gap(&c, obs.ego_half_length),
        ))
    }

    /// Contract OV1 (`docs/overtaking-v3-realistic.md`): the hard speed bound at the pedals and the
    /// overlap exit on a lateral threat. Default off (bitwise).
    pub fn set_overlap_track(&mut self, on: bool) {
        self.engagement.set_overlap_track(on);
    }

    /// Contract OV1 (telemetry): the hard bound of the latest update [m/s] (computed whatever
    /// the switch).
    pub fn hard_bound_for_tests(&self) -> f64 {
        self.last_v_hard
    }

    /// Contract OK1 (`docs/overtaking-v3-realistic.md`): the lead's mirror braking factor in the
    /// attacker's ownership prediction (`None`: `K_C`, bitwise as before).
    pub fn set_own_lead_kb(&mut self, kb: Option<f64>) {
        self.engagement.set_own_lead_kb(kb);
    }

    /// Contract OK2' (`docs/overtaking-v3-realistic.md`): in the attacker's ownership prediction,
    /// (a') extrapolate the perceived lead over the perception delay, (b) pace 1.0. Default off.
    pub fn set_own_pred_fix(&mut self, extrap: bool, pace_one: bool) {
        self.engagement.set_own_pred_fix(extrap, pace_one);
    }

    /// Telemetry only: the give-up counterfactual of the ownership prediction (`own_cf_lost` in
    /// the engagement status). Default off.
    pub fn set_own_cf(&mut self, on: bool) {
        self.engagement.set_own_cf(on);
    }

    /// Telemetry only (Go inventory): the opponent's actual unwrapped progress per tick, read
    /// by the hindsight entries of the give-up / Go counterfactual. Diagnosis only.
    pub fn set_own_hindsight_for_tests(&mut self, hs: Option<std::sync::Arc<Vec<f64>>>) {
        self.engagement.set_own_hindsight(hs);
    }

    /// Contract DI1-B (`docs/overtaking-v3-realistic.md`): a dive Go takes the inside line at the
    /// ownership window's entry and holds it to the apex. Default off (bitwise).
    pub fn set_dive_inside_hold(&mut self, on: bool) {
        self.engagement.set_dive_inside_hold(on);
    }

    /// Contract MM1 (`docs/overtaking-inventory.md` Z): the attacker's ownership meet needs the
    /// paths a margin inside `reach`. Default off (bitwise).
    pub fn set_meet_margin(&mut self, on: bool) {
        self.engagement.set_meet_margin(on);
    }

    /// Contract AA2 (`docs/overtaking-inventory.md` Y): an aborting attacker whose nose is ahead
    /// of its opponent gets no drop-behind cap. Default off (bitwise).
    pub fn set_abort_nose_ahead_free(&mut self, on: bool) {
        self.engagement.set_abort_nose_ahead_free(on);
    }

    /// Contract M3b telemetry: the detector is on this tick.
    pub fn lead_losing_for_tests(&self) -> bool {
        self.engagement.lead_losing()
    }

    /// Contract M3b telemetry: `(ego along-track speed, the car ahead's recorded speed here)`.
    pub fn loss_debug_for_tests(&self) -> (f64, Option<f64>) {
        self.engagement.loss_debug()
    }

    /// Contract M1 (`docs/overtaking-inventory.md` F): the pressure factor of a corner
    /// mistake's size, `1 + k * pressure_level`. 0 (default) is bitwise the behaviour before.
    pub fn set_mistake_press_size(&mut self, k: f64) {
        self.mistake_press_size_k = k.max(0.0);
    }

    /// Overtaking v3 A2 (`docs/overtaking-v3-step5.md`): corner mistakes. Default off; off is
    /// bitwise the previous driver.
    pub fn set_corner_mistakes_enabled(&mut self, enabled: bool) {
        self.corner_mistakes_enabled = enabled;
        // Switched off mid-race: an active mistake ends now (audit 2026-11-22, finding 1), or
        // the planner would keep its scales for the rest of the race.
        if !enabled {
            self.cm_active = None;
            self.planner.set_mistake_brake_scale(None);
            self.planner.set_mistake_speed_scale(None);
            self.planner.set_mistake_entry_scale(None);
            self.planner.set_mistake_scrub(None);
        }
    }

    /// Late-brake contract LB1 (`docs/overtaking-inventory.md` J): 0 the A2 late braking
    /// (default, bitwise), 1 the hot entry.
    pub fn set_late_brake_mode(&mut self, mode: u8) {
        self.late_brake_mode = mode;
    }

    /// 2026-12-28 (`docs/race-setup/2026-12-27/06-stage4-measurements.md`): a car called to the pits
    /// goes on leaving the cars beside it a share of the road until the pit entry begins. Off, the
    /// call changes that to a fixed offset, which does not follow the road where it gets narrower,
    /// and the car can run wide. Default off (bitwise); on in races of two classes. May go once
    /// every race has it on.
    pub fn set_pit_call_keeps_room(&mut self, on: bool) {
        self.pit_call_keeps_room = on;
    }

    /// Contract HW1 (`docs/overtaking-inventory.md` L): a hot entry runs wide, and the ownership
    /// prediction reads a lead above the reference profile as running wide. Default off (bitwise).
    pub fn set_hot_wide(&mut self, on: bool) {
        self.hot_wide = on;
    }

    /// Contract PL1 (`docs/overtaking-inventory.md` N): a flat-out kink counts as power-limited
    /// (full throttle, the slipstream target and gap). Default off (bitwise).
    pub fn set_power_limited_by_grip(&mut self, on: bool) {
        self.pl_by_grip = on;
    }

    /// The power-limited test of this driver at `s` (PL1 by the grip, else by the curvature).
    fn power_limited_at(&self, obs: &DriverObservation<'_>, s: f64) -> bool {
        if self.pl_by_grip {
            crate::attack::power_limited_by_grip(
                obs.track,
                obs.trajectory,
                obs.speed_profile,
                &self.envelope,
                s,
            )
        } else {
            power_limited(obs.track, obs.trajectory, obs.speed_profile, s)
        }
    }

    /// HW1 telemetry: this tick's outward target offset of a hot entry [m] (0 without one).
    pub fn hot_wide_offset(&self) -> f64 {
        self.hot_wide_offset
    }

    /// LB1 probe: the next braking-zone entry draws this mistake kind (0 over-slowed, 1 late).
    #[doc(hidden)]
    pub fn force_corner_mistake_for_tests(&mut self, kind: u8) {
        self.cm_force_for_tests = Some(kind);
    }
    /// Overtaking v3 A2: whether a corner mistake's planner scales are set (read-only).
    pub fn corner_mistake_active(&self) -> bool {
        self.planner.mistake_scales_set()
    }
    /// A2 corner mistakes made so far (read-only telemetry).
    pub fn corner_mistakes(&self) -> u32 {
        self.corner_mistakes
    }
    /// The active corner mistake (read-only telemetry): `(0, f)` over-slowed corner at `f` of
    /// the planned speed, `(1, f)` late braking at `f` times the deliverable.
    pub fn corner_mistake_kind(&self) -> Option<(u8, f64)> {
        self.cm_active.map(|(m, _)| match m {
            CornerMistake::Overslow(f) => (0, f),
            CornerMistake::LateBrake(f) => (1, f),
            CornerMistake::HotEntry { scrub, .. } => (1, scrub),
        })
    }
    /// Overtaking v3 step 1 (`docs/overtaking-v3-step1.md` 5.1, 5.4, 5.5): Pressure held by the
    /// normal-law evidence, paused by suppression, with the braking-zone gap floor. Default off;
    /// off is bitwise the previous behaviour.
    pub fn set_pressure_hold_enabled(&mut self, enabled: bool) {
        self.pressure_hold_enabled = enabled;
        self.engagement.set_pressure_hold(enabled);
    }
    /// Overtaking v3 A1 (`docs/overtaking-v3-step4.md`): tyre management and reading the wear
    /// in the grip belief. Default off; off is bitwise the previous belief.
    pub fn set_tyre_skill_enabled(&mut self, enabled: bool) {
        self.tyre_skill_enabled = enabled;
    }
    /// Overtaking v3 S2 (`docs/overtaking-v3-s2.md`): the car follows its line by the measured
    /// steady handling of its spec. `None` (default) is bitwise the previous driver.
    pub fn set_handling(&mut self, map: Option<std::sync::Arc<sim_line::HandlingMap>>) {
        self.controller.set_handling(map);
    }
    /// Overtaking v3 F1 (`docs/overtaking-v3-step7.md` 6): flat out where the car is
    /// power-limited. Default off; off is bitwise the previous driver.
    pub fn set_flat_out_straights_enabled(&mut self, enabled: bool) {
        self.flat_out_straights_enabled = enabled;
    }
    /// Select the tyre-only sprint bay approach and pull-out pace.
    pub fn set_brisk_pit_service(&mut self, enabled: bool) {
        self.pit.brisk_service = enabled;
    }

    /// Overtaking v3 S4 (F1b, `docs/overtaking-v3-s4.md`): when the pit-exit give-way lets go,
    /// the car keeps its offset while a car on the return side is alongside or closing within
    /// the return. Default off; off is bitwise the previous driver.
    pub fn set_pit_return_check_enabled(&mut self, enabled: bool) {
        self.pit_return_check_enabled = enabled;
    }
    /// Overtaking v3 A1 race run (P6, `docs/overtaking-v3-step4.md`): the gap law also holds in
    /// an avoidance with no lateral target. Default off; off is bitwise the previous driver.
    pub fn set_gap_law_braking_avoidance_enabled(&mut self, enabled: bool) {
        self.planner.set_gap_law_braking_avoidance(enabled);
    }

    /// Ego-bias measurement (read-only telemetry): `(kind, v_lim, v_free)` of the binding speed
    /// limiter of the latest update (kind 0 free, 1 gap law, 2 car safety bound, 3 `v_X`).
    pub fn limiter_debug(&self) -> (u8, f64, f64) {
        self.last_limiter
    }

    /// Overtaking v2 6.36 1c (read-only telemetry): `(release_predicted, v_X, mirror pair, lead
    /// id before C1)` of the latest update.
    pub fn p_debug(&self) -> (Option<u32>, f64, bool, Option<u32>) {
        self.last_p_debug
    }

    /// Lets a placed two-car test reproduce attack gap-law release after moving aside.
    /// Keeps current and predicted safety bounds active. Regular races leave this off.
    #[doc(hidden)]
    pub fn release_attack_gap_for_tests(&mut self, released: bool) {
        self.script_attack_without_gap_for_tests = released;
    }

    /// Overtaking v2 6.36 (test hook): pause only the attack commits, keeping the overtaking
    /// switch's other parts (T, S4, P, the mirror rule) as set.
    pub fn pause_attack_commits_for_tests(&mut self, paused: bool) {
        self.attack_commits_enabled = !paused;
    }

    /// The baked dive factors of this car's zones (set by the world with the ownership switch).
    pub fn set_dive_limits(&mut self, limits: crate::dive_limits::DiveLimits) {
        self.engagement.set_dive_limits(limits);
    }

    /// Overtaking v3 G2 (P row, test hook): evaluate the ownership predictions against car
    /// `opponent` every tick (`None` stops). Read-only telemetry.
    #[doc(hidden)]
    pub fn set_ownership_probe_for_tests(&mut self, opponent: Option<u32>) {
        self.own_probe_for_tests = opponent;
        self.own_probe_last = None;
        self.own_probe_onset = None;
    }

    /// The latest probe predictions and the first one taken at the braking onset.
    #[doc(hidden)]
    pub fn ownership_probe_for_tests(&self) -> (Option<OwnTelemetry>, Option<OwnTelemetry>) {
        (self.own_probe_last, self.own_probe_onset)
    }

    /// Test hook (overtaking v3 G2 rows): releases the lead model's anomaly latches (the start-up
    /// transient of a rolling spawn).
    #[doc(hidden)]
    /// Telemetry: the lead model's `(mean deceleration, pace)` of car `id`.
    #[doc(hidden)]
    pub fn lead_model_decel_pace_for_tests(&self, id: u32) -> Option<(f64, f64)> {
        self.lead_model.raw_decel_pace(id)
    }
    /// Test hook (the realistic two-car test): no car is marked anomalous while set.
    #[doc(hidden)]
    pub fn suspend_anomalies_for_tests(&mut self, on: bool) {
        self.lead_model.set_suspended(on);
    }
    /// Test hook (realistic R4 `broken_lead`): a power failure, the throttle output capped at
    /// `cap` (a cause; the vehicle state is untouched). `None` removes it.
    #[doc(hidden)]
    pub fn set_throttle_cap_for_tests(&mut self, cap: Option<f64>) {
        self.throttle_cap_for_tests = cap;
    }
    /// Test hook (contract M1, the two-car test): the pressure felt from behind, as if the
    /// follower had already been close for a while before the placed start.
    #[doc(hidden)]
    pub fn set_pressure_level_for_tests(&mut self, level: f64) {
        self.pressure_level = level.clamp(0.0, 1.0);
    }
    /// Test hook (the realistic two-car test): start in the gear for `speed` (a rolling spawn).
    #[doc(hidden)]
    pub fn select_gear_for_speed_for_tests(&mut self, speed: f64) {
        self.controller.select_gear_for_speed_for_tests(speed);
    }
    #[doc(hidden)]
    pub fn clear_anomalies_for_tests(&mut self) {
        self.lead_model.clear_anomalies();
    }

    /// Test hook (overtaking v3 G2 rows): the engagement machine starts in Pressure on `opponent`.
    #[doc(hidden)]
    pub fn force_pressure_for_tests(&mut self, opponent: u32) {
        self.engagement.force_pressure_for_tests(opponent);
    }

    /// Test hook: the ego ignores the other cars' safety bounds and gap law (the view is kept).
    #[doc(hidden)]
    pub fn set_safety_off_for_tests(&mut self, off: bool) {
        self.safety_off_for_tests = off;
    }

    /// Overtaking v2 6.33 L (test hook): every new lateral transition uses the fast set-up length.
    pub fn set_brake_scale_for_tests(&mut self, f: Option<f64>) {
        self.brake_scale_for_tests = Some(f);
    }
    /// Late-brake LB1 probe: the planner's entry overspeed scale (`None` clears it).
    #[doc(hidden)]
    pub fn set_entry_scale_for_tests(&mut self, f: Option<f64>) {
        self.entry_scale_for_tests = Some(f);
    }
    /// Whether the engagement machine may commit an attack (the overtaking pause switch).
    /// `false` leaves Assess/Pressure, the room obligation, REJOIN and every safety layer on.
    pub fn set_attack_commits_enabled(&mut self, enabled: bool) {
        self.set_attack_options(AttackOptions::coupled(enabled));
    }

    /// Sets current overtaking controls independently for controlled comparisons.
    pub fn set_attack_options(&mut self, options: AttackOptions) {
        self.attack_commits_enabled = options.commit;
        self.lead_model.set_slow_allowance(options.slow_allowance);
        self.lead_model.set_slow_accel_waiver(options.ownership);
        self.planner
            .set_gap_floor_at_lead(options.gap_floor_at_lead);
        self.planner.set_fast_speed(options.ownership);
        self.engagement.set_live_abort(options.live_abort);
        self.tow_close = options.tow_close;
        self.room.set_mirror_rule(options.mirror_rule);
        self.room.set_g1(options.ownership);
        self.engagement.set_ownership(options.ownership);
    }
    /// See [`Driver::set_attack_commits_enabled`].
    pub fn attack_commits_enabled(&self) -> bool {
        self.attack_commits_enabled
    }
}

/// The nominal envelope scaled to the grip/mass belief (Phase 6A-4): `mu = mu0 * g_plan`,
/// `mass_kg = m_plan`, and (as in `ProfileFamily` nodes) a constant brake force, so
/// `max_brake_decel * m_dry / m`. `m == m_dry` keeps the nominal brake figures untouched.
pub(crate) fn scaled_envelope(base: &PerformanceEnvelope, g: f64, m: f64) -> PerformanceEnvelope {
    let mut env = *base;
    env.mu = base.mu * g;
    if m != base.mass_kg {
        env.mass_kg = m;
        env.max_brake_decel = base.max_brake_decel * base.mass_kg / m;
    }
    env
}

/// Lateral target arbitration: Avoidance > BlueFlag > Engagement > Scenario. The first
/// present target wins; the scenario target is the fallback.
/// A target the side clearance changed (Phase 5 Amendment 5): bounded by the body-aware
/// limit bounds of Amendment 4 §1, which win over a side bound beyond them (§2(ii)), and a
/// Scenario owner tagged [`PathOwner::SideClearance`] so the Planner re-targets its transition
/// when the clamp moves or releases (§3). Other owners keep their tag.
pub(crate) fn side_clamped(
    corridor: &Corridor,
    s: f64,
    half_width: f64,
    clamped: f64,
    owner: PathOwner,
) -> (f64, PathOwner) {
    let (lo, hi) = engagement_bounds(corridor, s, half_width);
    let owner = if owner == PathOwner::Scenario {
        PathOwner::SideClearance
    } else {
        owner
    };
    (clamped.clamp(lo, hi), owner)
}

pub(crate) fn arbitrate_lateral(
    avoidance: Option<f64>,
    blue_flag: Option<f64>,
    engagement: Option<f64>,
    scenario: f64,
) -> (f64, PathOwner) {
    match (avoidance, blue_flag, engagement) {
        (Some(lt), _, _) => (lt, PathOwner::Avoidance),
        (None, Some(t), _) => (t, PathOwner::BlueFlag),
        (None, None, Some(t)) => (t, PathOwner::Engagement),
        (None, None, None) => (scenario, PathOwner::Scenario),
    }
}

/// The Dive factor of the zone whose apex is next ahead of `s` (the P row probe; the zones of the
/// profile are found once).
fn probe_dive_factor(
    zones: &mut Option<Vec<crate::dive_limits::HeavyZone>>,
    engagement: &crate::engagement::EngagementMachine,
    track: &sim_track::Track,
    profile: &sim_line::SpeedProfile,
    s: f64,
) -> f64 {
    let zones =
        zones.get_or_insert_with(|| crate::dive_limits::heavy_braking_zones(track, profile));
    let Some(apex) = crate::ownership::apex_station(track, profile, s) else {
        return crate::dive_limits::DIVE_FACTOR_DEFAULT;
    };
    match zones
        .iter()
        .find(|z| track.signed_delta_s(z.apex, apex).abs() < 1.0)
    {
        Some(z) => engagement.dive_factor(z.key),
        None => crate::dive_limits::DIVE_FACTOR_DEFAULT,
    }
}

/// Tracking a held attack offset literally can put a car through the outside
/// kerb as the reference curves away. Protect both position and tangent using
/// the existing tracking controller; a passing neighbour keeps priority.
fn held_line_bounds(
    obs: &DriverObservation<'_>,
    stabilise: &PerceivedSelf,
    offset: &crate::planner::PlanOffset,
    lag: f64,
    side: (f64, f64),
) -> Option<(f64, f64)> {
    let (lo, hi) = obs.corridor.white_bounds(stabilise.s);
    let reference = obs.trajectory.heading_offset_at(stabilise.s);
    let predicted = (reference.dtan() + offset.lateral.dt1(obs.track, stabilise.s)).datan();
    let yaw = stabilise.heading_error + reference;
    let (_, w) =
        crate::traffic_gate::projected_half_extents(obs.ego_half_length, obs.ego_half_width, yaw);
    let (_, w_ref) = crate::traffic_gate::projected_half_extents(
        obs.ego_half_length,
        obs.ego_half_width,
        predicted,
    );
    // White bounds already include the static half-width. Reserve
    // only the extra span of a yawed chassis plus lateral travel
    // over the same steering/tyre lag used for feed-forward.
    let travel = stabilise.speed.max(0.0) * lag;
    let ahead = obs.track.wrap_s(stabilise.s + travel);
    let heading = |s| {
        let tangent = obs.track.frame_at(s).tangent;
        (-tangent.z).datan2(tangent.x)
    };
    let road_turn = wrap_angle(heading(ahead) - heading(stabilise.s));
    let future_yaw = yaw + lag * stabilise.yaw_rate - road_turn;
    let (_, future_width) = crate::traffic_gate::projected_half_extents(
        obs.ego_half_length,
        obs.ego_half_width,
        future_yaw,
    );
    // Hold the observed yaw rate and sideslip for the rack response.
    // Integrate lateral velocity relative to the road across that sweep.
    let drift = 0.5
        * travel
        * ((yaw - stabilise.sideslip).dsin() + (future_yaw - stabilise.sideslip).dsin());
    let line = |s| obs.trajectory.t_at(s) + offset.lateral.dt(obs.track, s);
    let request = line(ahead) - line(stabilise.s);
    let pad = (w.max(w_ref).max(future_width) - obs.ego_half_width).max(0.0)
        + crate::lateral::ENGAGEMENT_LIMIT_MARGIN_M;
    let (lo, hi) = (
        lo + pad - drift.min(request).min(0.0),
        hi - pad - drift.max(request).max(0.0),
    );
    let frame = obs.track.frame_at(stabilise.s);
    let physical = (-frame.width_right + w, frame.width_left - w);
    alignment_window((lo, hi), physical, side)
}

/// A passing neighbour may use our extra steering reserve. Aim for the
/// nearest feasible point, not the unconstrained outside kerb. If there
/// is no room even without the reserve, defer to normal traffic handling.
fn alignment_window(
    preferred: (f64, f64),
    physical: (f64, f64),
    side: (f64, f64),
) -> Option<(f64, f64)> {
    let right = physical.0.max(side.0);
    let left = physical.1.min(side.1);
    if !(right <= left && preferred.0 <= preferred.1) {
        return None;
    }
    Some((
        preferred.0.clamp(right, left),
        preferred.1.clamp(right, left),
    ))
}

#[test]
fn formula_alignment_window_keeps_room_without_dropping_steering() {
    let window = |side| alignment_window((-3.8, 3.8), (-4.9, 4.9), side);
    let far = f64::INFINITY;
    assert_eq!(window((-far, far)), Some((-3.8, 3.8)));
    assert_eq!(window((1.0, far)), Some((1.0, 3.8)));
    assert_eq!(window((4.4, far)), Some((4.4, 4.4)));
    assert_eq!(window((-far, -4.4)), Some((-4.4, -4.4)));
    assert_eq!(window((4.95, far)), None);
    assert_eq!(window((-far, -4.95)), None);
    assert_eq!(window((0.2, -0.2)), None);
}

#[cfg(test)]
mod gap_law_tests {
    use super::*;

    fn h_of(pressure: Option<Pressure>, lead: Option<u32>, laps: &[u32], ego: u32) -> f64 {
        let m = DriverModel::balanced();
        select_gap_law(&m, pressure, lead, &|id| lapped_by(laps, ego, id), None).h
    }

    #[test]
    fn lapped_needs_fewer_confirmed_laps_and_unknown_is_not_lapped() {
        let laps = [5, 4, 5, 6];
        assert!(lapped_by(&laps, 0, 1));
        assert!(!lapped_by(&laps, 0, 2), "same lap");
        assert!(!lapped_by(&laps, 0, 3), "a lap ahead");
        assert!(!lapped_by(&laps, 0, 9), "missing index");
        assert!(!lapped_by(&[], 0, 1), "empty slice");
        assert!(!lapped_by(&laps, 9, 1), "missing ego index");
    }

    #[test]
    fn a_lapped_lead_gets_the_pressure_gap_and_a_same_lap_lead_the_normal_one() {
        let m = DriverModel::balanced();
        let normal = time_gap(&m);
        let press = pressure_time_gap(m.aggression);
        assert!(press < normal, "the premise: pressure is the closer gap");
        let laps = [5, 4, 5];
        assert_eq!(h_of(None, Some(1), &laps, 0), press, "lapped lead");
        assert_eq!(h_of(None, Some(2), &laps, 0), normal, "same-lap lead");
        assert_eq!(h_of(None, None, &laps, 0), normal, "no lead");
        // Unknown laps: not lapped.
        assert_eq!(h_of(None, Some(1), &[], 0), normal);
    }

    /// G2/G4 (ii): the pair gap law `h_pair = 0.20 - 0.10 r` applies behind the engagement
    /// opponent whenever the Pressure request is on (Pressure, Attack, Alongside, Abort) and nothing
    /// else; the Pressure `h` never binds behind it, whatever the lateral move is doing.
    #[test]
    fn the_pair_gap_law_applies_to_the_engagement_opponent_only_and_the_pressure_h_never_binds() {
        let m = DriverModel::balanced();
        let p = Some(Pressure { opponent: 2 });
        let press = pressure_time_gap(m.aggression);
        let law = |pr, id, h| select_gap_law(&m, pr, Some(id), &|_| false, h);
        for r in [0.0, 0.5, 1.0] {
            let h = pair_time_gap(r);
            assert_eq!(law(p, 2, Some(h)).h, h, "r {r}");
            assert_ne!(law(p, 2, Some(h)).h, press);
            // Another lead keeps the normal gap; no pressure request: unchanged.
            assert_eq!(
                law(p, 3, Some(h)),
                law(p, 3, None),
                "another lead: unchanged"
            );
            assert_eq!(
                law(None, 2, Some(h)),
                law(None, 2, None),
                "no pressure: unchanged"
            );
        }
        // The gap closes with the risk: 0.20 at r = 0 down to 0.10 at r = 1.
        assert!((pair_time_gap(0.0) - 0.20).abs() < 1e-12);
        assert!((pair_time_gap(1.0) - 0.10).abs() < 1e-12);
        assert!((pair_time_gap(0.5) - 0.15).abs() < 1e-12);
        // Only the soft v_G moves: a smaller desired gap gives a higher gap speed.
        let lead = crate::interaction::Lead {
            id: 2,
            gap: 30.0,
            ds: 35.0,
            speed: 50.0,
        };
        assert!(law(p, 2, Some(0.1)).speed(&lead, 60.0) > law(p, 2, Some(0.2)).speed(&lead, 60.0));
    }

    #[test]
    fn the_engagement_opponent_keeps_the_pressure_gap() {
        let m = DriverModel::balanced();
        let press = pressure_time_gap(m.aggression);
        let p = Some(Pressure { opponent: 2 });
        assert_eq!(h_of(p, Some(2), &[5, 5, 5], 0), press);
        // Pressure on another car does not change the gap behind this lead.
        assert_eq!(h_of(p, Some(1), &[5, 5, 5], 0), time_gap(&m));
    }
}

#[cfg(test)]
mod arbitration_tests {
    use super::*;

    #[test]
    fn priority_is_avoidance_blue_flag_engagement_scenario() {
        assert_eq!(
            arbitrate_lateral(Some(1.0), Some(2.0), Some(3.0), 4.0),
            (1.0, PathOwner::Avoidance)
        );
        assert_eq!(
            arbitrate_lateral(None, Some(2.0), Some(3.0), 4.0),
            (2.0, PathOwner::BlueFlag)
        );
        assert_eq!(
            arbitrate_lateral(None, None, Some(3.0), 4.0),
            (3.0, PathOwner::Engagement)
        );
        assert_eq!(
            arbitrate_lateral(None, None, None, 4.0),
            (4.0, PathOwner::Scenario)
        );
        // Every present subset: the winner is the highest-priority present one.
        for mask in 0u8..8 {
            let a = (mask & 1 != 0).then_some(10.0);
            let b = (mask & 2 != 0).then_some(20.0);
            let c = (mask & 4 != 0).then_some(30.0);
            let (t, owner) = arbitrate_lateral(a, b, c, 40.0);
            let expect = if a.is_some() {
                (10.0, PathOwner::Avoidance)
            } else if b.is_some() {
                (20.0, PathOwner::BlueFlag)
            } else if c.is_some() {
                (30.0, PathOwner::Engagement)
            } else {
                (40.0, PathOwner::Scenario)
            };
            assert_eq!((t, owner), expect, "mask {mask:03b}");
        }
    }
}

#[cfg(all(test, feature = "serde"))]
mod view_hold_tests {
    use super::*;
    use crate::traffic_view::TrafficNoise;
    use sim_track::load_track;

    fn track() -> Track {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json");
        load_track(path).expect("bundled circuit loads")
    }

    fn driver() -> Driver {
        let params = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        ))
        .expect("gt_proto_a loads");
        Driver::new(DriverModel::balanced(), &params, Rng::from_seed(3)).expect("model valid")
    }

    fn truth(id: u32, s: f64, s_dot: f64) -> NeighbourTruth {
        NeighbourTruth {
            withdrawn: false,
            s,
            t: 0.0,
            speed: s_dot,
            id,
            s_dot,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.4,
            half_width: 0.95,
        }
    }

    /// A complete view with one car, or an incomplete one (the sample is missing).
    fn view(track: &Track, complete: bool, ego_s: f64) -> TrafficView {
        let mut buf = SnapshotBuffer::new(if complete { 0 } else { 5 });
        buf.push(10, 0, 2, &[truth(1, 300.0, 40.0)]);
        let raw = buf.snapshot(10);
        assert_eq!(raw.is_complete(), complete);
        TrafficNoise::new([0.0; 5]).perceive(&raw, ego_s, track, &mut Rng::from_seed(1))
    }

    #[test]
    fn roof_and_footprint_are_relative_to_the_banked_racing_surface() {
        use sim_math::Quat;
        let mut def = sim_track::track_from_json_str(include_str!(
            "../../../assets/tracks/aoyama_ring.track.json"
        ))
        .unwrap();
        for section in &mut def.sections {
            section.banking = 0.45;
        }
        let track = Track::build(&def).unwrap();
        let params = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt3_crest.spec.json"
        ))
        .unwrap();
        let corridor = Corridor::from_track(&track, 2.0, 0.5 * params.dimensions.width, 0.20);
        let mut state = sim_vehicle::Vehicle::new(params, Vec3::ZERO, 0.0)
            .unwrap()
            .state()
            .clone();
        let s = 1571.17; // significant uphill gradient as well as bank
        let frame = track.frame_at(s);
        let axis = Vec3::Y.cross(frame.normal).try_normalize().unwrap();
        let sample = |state: &VehicleState, t| {
            Driver::runoff_overturn_sample(
                &track,
                &corridor,
                state,
                TrackCoord::new(s, t),
                2.40,
                1.025,
            )
        };
        state.orientation = Quat::from_axis_angle(axis, 2.60);
        assert!(state.up().y < crate::rejoin::OVERTURN_UP_DOT);
        assert!(
            sample(&state, 21.7).is_none(),
            "world-up alone would falsely trigger"
        );
        state.orientation = Quat::from_axis_angle(axis, -2.16);
        assert!(state.up().y > crate::rejoin::OVERTURN_UP_DOT);
        assert!(
            sample(&state, 21.7).is_some(),
            "roof-down relative to the bank"
        );
        assert!(
            sample(&state, -21.7).is_some(),
            "both sides of the racing surface"
        );
        assert!(
            sample(&state, 0.0).is_none(),
            "leave an on-course incident flagged"
        );
        assert!(
            sample(&state, frame.width_left + 3.0).is_none(),
            "no exposed hold at the edge"
        );
        state.velocity = -frame.lateral * 8.0;
        assert!(
            sample(&state, 21.7).is_none(),
            "sliding toward the course is not a protected stop"
        );
    }

    /// N3: a lost snapshot keeps the last complete view, dead reckoned at constant
    /// speed, for 1.0 s; afterwards the cap is the perceived speed until a complete view
    /// returns.
    #[test]
    fn a_lost_view_is_held_for_one_second_then_capped() {
        let track = track();
        let mut d = driver();
        // Before any complete view the delay buffer is just filling: nothing held or capped.
        let (v0, cap0) = d.hold_view(view(&track, false, 100.0), 100.0, 30.0, &track);
        assert!(!v0.is_complete() && cap0.is_none());

        let (first, cap) = d.hold_view(view(&track, true, 100.0), 100.0, 30.0, &track);
        assert!(first.is_complete() && cap.is_none());
        d.last_view = first.clone();

        // Held ticks 1..=60: the car (40 m/s) moves on by 40/60 m per tick, the view
        // refers to the ego's current station, and nothing is capped.
        for k in 1..=VIEW_HOLD_TICKS {
            let ego_s = 100.0 + k as f64;
            let (held, cap) = d.hold_view(view(&track, false, ego_s), ego_s, 30.0, &track);
            assert!(held.is_complete(), "tick {k}");
            assert_eq!(cap, None, "tick {k}");
            let c = held.cars()[0];
            assert!(
                (c.s - (300.0 + 40.0 * k as f64 / 60.0)).abs() < 1e-9,
                "tick {k}: s = {}",
                c.s
            );
            assert_eq!(held.ego_s(), ego_s);
            d.last_view = held;
        }

        // Tick 61: the hold has expired. No cars, and v_target is capped at the speed.
        let (lost, cap) = d.hold_view(view(&track, false, 200.0), 200.0, 30.0, &track);
        assert!(!lost.is_complete() && lost.cars().is_empty());
        assert_eq!(cap, Some(30.0));
        d.last_view = lost;
        let (_, cap) = d.hold_view(view(&track, false, 201.0), 201.0, 31.5, &track);
        assert_eq!(cap, Some(31.5), "the cap follows the perceived speed");

        // A complete view clears the cap and restarts the hold clock.
        let (back, cap) = d.hold_view(view(&track, true, 202.0), 202.0, 31.5, &track);
        assert!(back.is_complete() && cap.is_none());
        d.last_view = back;
        let (held, cap) = d.hold_view(view(&track, false, 203.0), 203.0, 31.5, &track);
        assert!(held.is_complete() && cap.is_none());
    }
}

/// Overtaking v3 step 1 (`docs/overtaking-v3-step1.md` 5.5): the braking-zone floor of the
/// Pressure gap.
#[cfg(test)]
mod pressure_gap_floor_tests {
    use super::*;

    #[test]
    fn the_floor_applies_only_ahead_of_a_braking_zone_and_never_shortens() {
        // Ahead of a braking zone the pair gap (0.15 s) rises to the latency (0.35 s).
        assert_eq!(pressure_gap_with_floor(0.15, true, 0.35), 0.35);
        // A gap already longer is kept.
        assert_eq!(pressure_gap_with_floor(0.50, true, 0.35), 0.50);
        // Elsewhere nothing changes, bitwise.
        assert_eq!(
            pressure_gap_with_floor(0.15, false, 0.35).to_bits(),
            0.15f64.to_bits()
        );
        assert_eq!(pressure_gap_with_floor(H_TOW_S, false, 0.35), H_TOW_S);
    }
}

#[cfg(test)]
mod corner_mistake_switch_tests {
    use super::*;

    #[test]
    fn early_mistake_keeps_the_draw_but_cannot_discard_impossible_energy() {
        // 60 m/s, 12 m late or early times 2.0 pressure; 12 m/s² deliverable.
        let f = early_brake_scale(0.20, 2.0, 60.0, 12.0);
        let energy_per_kg = 0.5 * 60.0_f64.powi(2) * (1.0 - f * f);
        assert!((energy_per_kg - 12.0 * 24.0).abs() < 1.0e-9);
        assert!(f > 0.60 && f < 1.0);
        assert!(early_brake_scale(0.08, 2.0, 60.0, 12.0) > f);
        assert!(early_brake_scale(0.20, 1.0, 60.0, 12.0) > f);
        assert!(early_brake_scale(0.20, 2.0, 60.0, 7.0) > f);
        assert_eq!(early_brake_scale(0.20, 2.0, 15.0, 12.0), 0.60);
        assert_eq!(early_brake_scale(0.20, 4.0, 0.0, 12.0), CM_OVERSLOW_MIN);
        assert_eq!(early_brake_scale(0.20, 4.0, 0.0, 0.0), 1.0);
    }

    /// Audit 2026-11-22 finding 1: switching corner mistakes off mid-race ends an active mistake.
    #[test]
    fn switching_corner_mistakes_off_clears_an_active_mistake() {
        let params = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        ))
        .expect("bundled spec");
        let mut d =
            Driver::new(DriverModel::balanced(), &params, Rng::from_seed(3)).expect("model valid");
        d.set_corner_mistakes_enabled(true);
        d.cm_active = Some((CornerMistake::Overslow(0.8), u32::MAX));
        d.planner.set_mistake_speed_scale(Some(0.8));
        d.planner.set_mistake_brake_scale(Some(1.2));
        assert!(d.corner_mistake_active());
        d.set_corner_mistakes_enabled(false);
        assert!(!d.corner_mistake_active());
        assert!(d.cm_active.is_none());
    }
}

/// APP1 fix S4: the following time gap is 0 for this long [s] after the first update.
/// APP1 fix S10: the beside gate of a start-lane merge: `true` when no car (on the line or not)
/// overlaps the absolute span `(lo, hi)` the merge sweeps, padded by both half widths and the
/// margin, within `|ds| <= L + 0.2 v`.
pub(crate) fn start_merge_clear(
    v: f64,
    half_length: f64,
    half_width: f64,
    span: (f64, f64),
    mut cars: impl Iterator<Item = crate::perception::PerceivedCar>,
) -> bool {
    let window = 2.0 * half_length + START_T_LAG_S * v.max(0.0);
    !cars.any(|c| {
        let band = half_width + c.half_width + START_PAD_M;
        c.ds.abs() <= window && c.t >= span.0 - band && c.t <= span.1 + band
    })
}

/// Aoyama's paired launch handover: a leading axle beside us is not yet
/// a car cutting in. Only permit lifting for this one legacy yield when
/// observed speeds keep the two body envelopes apart. All ordinary caps
/// and any actual crossing can still demand braking.
fn parallel_launch_neighbour(
    ego_t: f64,
    ego_t_dot: f64,
    ego_v: f64,
    half_length: f64,
    half_width: f64,
    car: &crate::perception::PerceivedCar,
) -> bool {
    let bumper = car.ds - half_length - car.half_length;
    let side = car.t - ego_t;
    let closing = ((ego_t_dot - car.t_dot) * side.signum()).max(0.0);
    car.ds > 0.0
        && bumper <= 2.4
        && (car.s_dot - ego_v).abs() <= 3.0
        && closing <= 0.45
        && side.abs() - 1.25 * closing > (half_width + car.half_width + 1.55).max(3.70)
}

/// Check one second of the held launch lane and a possible permitted merge.
/// The selected start-yield car has actually to overlap our longitudinal
/// footprint. A vehicle ahead, a converging peer, a blocked route or an
/// infeasible sweep keeps the original early caution.
fn launch_parallel_sweep_clear<I>(
    speed: f64,
    (ego_l, ego_w): (f64, f64),
    peer: &crate::perception::PerceivedCar,
    cars: impl Fn() -> I,
    sweep: impl Fn(f64) -> Option<(f64, f64)>,
) -> bool
where
    I: Iterator<Item = crate::perception::PerceivedCar>,
{
    let (peer_l, peer_w) = crate::traffic_gate::projected_half_extents(
        peer.half_length,
        peer.half_width,
        peer.yaw_rel,
    );
    // This exception describes comfort when doors are genuinely alongside,
    // not just a nose meeting the rear quarter of a car that can still cut in.
    peer.ds.abs() < 0.75 * ego_l.min(peer_l)
        && [0.0, 0.25, 0.50, 0.75, 1.0].into_iter().all(|dt| {
            let Some((lo, hi)) = sweep(dt) else {
                return false;
            };
            let separated = |t: f64, reach: f64| t < lo - reach || t > hi + reach;
            separated(peer.t + peer.t_dot * dt, ego_w + peer_w + 0.70)
                && !cars().filter(|c| c.id != peer.id).any(|c| {
                    let (l, w) = crate::traffic_gate::projected_half_extents(
                        c.half_length,
                        c.half_width,
                        c.yaw_rel,
                    );
                    let ds = c.ds + (c.s_dot - speed) * dt;
                    ds > -ego_l - l
                        && ds <= ego_l + l + 0.50 * speed
                        && !separated(c.t + c.t_dot * dt, ego_w + w + 0.50)
                })
        })
}

/// APP1 fix S8/S8a: the start-phase yield of a trailing car (only at `v >= 30 m/s`), `(speed cap, car id)` of the most
/// restrictive car ahead within `0 < ds <= L + v T_ACC + extra` that is not beside the ego and
/// must cross the ego's lateral position to reach the line (`t_line(ds)`): it is followed at the
/// bumper gap `L + v T_ACC` with the gap-law gain.
pub(crate) fn start_yield(
    ego_t: f64,
    v: f64,
    half_length: f64,
    half_width: f64,
    cars: impl Iterator<Item = crate::perception::PerceivedCar>,
    t_line: impl Fn(f64) -> f64,
    crossing: Option<f64>,
) -> Option<(f64, u32)> {
    // S8a: only once speed has built (the grid launch is never held).
    if v < START_V_YIELD_MPS {
        return None;
    }
    let reach = 2.0 * half_length + v.max(0.0) * START_T_ACC_S;
    let mut out: Option<(f64, u32)> = None;
    for c in cars {
        if c.ds <= 0.0 || c.ds > reach + START_YIELD_EXTRA_M {
            continue;
        }
        let widths = half_width + c.half_width;
        if (c.t - ego_t).abs() <= widths {
            continue; // beside or in path: the normal laws handle it
        }
        let tl = t_line(c.ds);
        // S9: the band includes the line strip (widths + the margin).
        let band = widths + START_PAD_M;
        let crosses =
            (c.t - tl).abs() > band && ego_t >= c.t.min(tl) - band && ego_t <= c.t.max(tl) + band;
        if !crosses {
            continue;
        }
        let gap = c.ds - half_length - c.half_length;
        if let Some(ego_t_dot) = crossing {
            // Y1a: its tail is ahead of the ego's nose.
            if gap <= 0.0 {
                continue;
            }
            // Y1b: it closes laterally on the ego and reaches it soon.
            let w = (c.t_dot - ego_t_dot) * (ego_t - c.t).signum();
            if w < START_YIELD_W_MIN_MPS
                || ((c.t - ego_t).abs() - widths) / w > START_YIELD_T_CROSS_S
            {
                continue;
            }
        }
        let cap = (c.s_dot + crate::interaction::GAP_GAIN * (gap - reach)).max(0.0);
        if out.map_or(true, |(y, _)| cap < y) {
            out = Some((cap, c.id));
        }
    }
    out
}

/// APP1 fix S8 (Opus 2026-12-09, pre-registered, not tuned): the start-phase time window [s],
/// the lateral margin [m] and the extra yield window [m].
const START_T_ACC_S: f64 = 0.4;
const START_PAD_M: f64 = 0.3;
const START_YIELD_EXTRA_M: f64 = 10.0;
/// APP1 fix S8a (Opus 2026-12-09, pre-registered): the yield runs only at or above this speed [m/s].
const START_V_YIELD_MPS: f64 = 30.0;
/// APP1 fix S9/S10 (Opus 2026-12-09, pre-registered, not tuned): the beside-window time [s] and the
/// yield range from the grid slot [m].
pub(crate) const START_T_LAG_S: f64 = 0.2;
const START_YIELD_RANGE_M: f64 = 1000.0;
/// After the first corner a car with nobody ahead does not yield for this distance [m].
const ISOLATED_EXIT_M: f64 = 65.0;

/// Whether station `s` is on that stretch, measured from the start/finish line.
fn after_first_corner(track: &Track, s: f64) -> bool {
    let from_line =
        sim_track::distance_from_start_finish(s, track.start_finish_s(), track.length());
    let exit = track.start_turn_exit_m();
    (exit..=exit + ISOLATED_EXIT_M).contains(&from_line)
}
const START_H_HOLD_S: f64 = 3.0;
/// APP1 fix Y1 (Opus 2026-12-09, pre-registered, not tuned): the lateral closing speed [m/s] and
/// the time to reach the ego [s] for the start yield.
const START_YIELD_W_MIN_MPS: f64 = 0.5;
const START_YIELD_T_CROSS_S: f64 = 2.5;
/// APP1 fix S4: then it ramps to its value over this time [s].
const START_H_RAMP_S: f64 = 7.0;

/// APP1 fix S4: the start of one car.
#[derive(Clone, Debug)]
struct StartPhase {
    /// The first update's tick.
    t0: u64,
}

impl StartPhase {
    fn h_scale(&self, tick: u64) -> f64 {
        let age = tick.saturating_sub(self.t0) as f64 * SIM_DT;
        ((age - START_H_HOLD_S) / START_H_RAMP_S).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod after_first_corner_tests {
    use super::*;

    #[test]
    fn the_stretch_is_measured_from_the_line() {
        let mut def = sim_track::track_from_json_str(include_str!(
            "../../../assets/tracks/aoyama_ring.track.json"
        ))
        .unwrap();
        for start_finish in [0.0, 0.3, 0.95] {
            def.start_finish = start_finish;
            let mut track = Track::build(&def).unwrap();
            track.set_start_turn_exit_m(280.0);
            for (metres, expected) in [(279.9, false), (280.1, true), (344.9, true), (345.1, false)]
            {
                let s = track.wrap_s(track.start_finish_s() + metres);
                assert_eq!(
                    after_first_corner(&track, s),
                    expected,
                    "start/finish {start_finish}, {metres} m after the line"
                );
            }
        }
    }
}

#[cfg(test)]
mod start_yield_tests {
    use super::*;
    use crate::perception::PerceivedCar;

    fn car(id: u32, ds: f64, t: f64, v: f64) -> PerceivedCar {
        PerceivedCar {
            id,
            ds,
            t,
            s_dot: v,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.3,
            half_width: 1.0,
        }
    }

    #[test]
    fn projected_abreast_pair_can_lift_only_with_clear_sweep() {
        let v = 34.0;
        let beside = car(1, 0.30, -0.40, 33.0);
        let away = |_| Some((-6.3, -4.5));
        assert!(launch_parallel_sweep_clear(
            v,
            (2.3, 1.0),
            &beside,
            || [beside].into_iter(),
            away
        ));
        let ahead = car(1, 5.37, -0.4, 33.0);
        assert!(!launch_parallel_sweep_clear(
            v,
            (2.3, 1.0),
            &ahead,
            || [ahead].into_iter(),
            away
        ));
        let rear_quarter = car(1, 2.48, -0.4, 33.0);
        assert!(!launch_parallel_sweep_clear(
            v,
            (2.3, 1.0),
            &rear_quarter,
            || [rear_quarter].into_iter(),
            away,
        ));
        let mut converging = beside;
        converging.t_dot = -1.9;
        assert!(!launch_parallel_sweep_clear(
            v,
            (2.3, 1.0),
            &converging,
            || [converging].into_iter(),
            away
        ));
        let slow_ahead = car(2, 21.5, -5.6, 22.0);
        assert!(!launch_parallel_sweep_clear(
            v,
            (2.3, 1.0),
            &beside,
            || [beside, slow_ahead].into_iter(),
            away
        ));
        let pinches = |dt| (dt < 0.75).then_some((-6.3, -4.5));
        assert!(!launch_parallel_sweep_clear(
            v,
            (2.3, 1.0),
            &beside,
            || [beside].into_iter(),
            pinches
        ));
    }

    /// APP1 S8: the pole ahead in the other lane must cross the trailing car's lane to reach
    /// the line: the trailing car yields (below the pole's speed at a short gap).
    #[test]
    fn s8_trailing_car_yields_to_a_car_ahead_that_must_cross_its_lane() {
        let pole = car(0, 8.0, 2.0, 40.0);
        let y = start_yield(-2.0, 40.0, 2.3, 1.0, [pole].into_iter(), |_| -4.0, None);
        let (cap, id) = y.expect("yield");
        assert_eq!(id, 0);
        assert!(cap < 40.0, "cap {cap}");
    }

    /// APP1 S10: a car beside in the merge corridor blocks (on the line or in its lane); a car
    /// on the far side, or beyond the beside window, does not.
    #[test]
    fn s10_beside_blocks_the_merge() {
        let span = (-6.5, -1.0);
        let c = |ds, t| [car(1, ds, t, 50.0)].into_iter();
        assert!(!start_merge_clear(50.0, 2.3, 1.0, span, c(2.0, -3.5)));
        assert!(
            !start_merge_clear(50.0, 2.3, 1.0, span, c(-8.0, -6.5)),
            "on the line, beside"
        );
        assert!(
            start_merge_clear(50.0, 2.3, 1.0, span, c(2.0, 3.0)),
            "far side"
        );
        // Window L + 0.2 v = 4.6 + 10 = 14.6 m.
        assert!(
            start_merge_clear(50.0, 2.3, 1.0, span, c(15.0, -6.5)),
            "ahead of the window"
        );
        assert!(start_merge_clear(50.0, 2.3, 1.0, span, std::iter::empty()));
    }

    /// APP1 S8a: on the grid and through the launch (below 30 m/s) there is no yield; the same
    /// geometry yields at 30 m/s.
    #[test]
    fn s8a_no_yield_below_30_mps() {
        let ahead = car(0, 8.0, 2.0, 25.0);
        assert!(start_yield(-2.0, 0.0, 2.3, 1.0, [ahead].into_iter(), |_| -4.0, None).is_none());
        assert!(start_yield(-2.0, 29.9, 2.3, 1.0, [ahead].into_iter(), |_| -4.0, None).is_none());
        assert!(start_yield(-2.0, 30.0, 2.3, 1.0, [ahead].into_iter(), |_| -4.0, None).is_some());
    }

    /// APP1 S8: no yield when the car ahead reaches the line without crossing the ego's lane,
    /// when it is beside the ego, when it is behind, or when it is beyond the window.
    #[test]
    fn s8_no_yield_without_a_crossing_car_ahead() {
        // The line is on the car's own side: it does not cross.
        assert!(start_yield(
            -2.0,
            40.0,
            2.3,
            1.0,
            [car(0, 8.0, 2.0, 40.0)].into_iter(),
            |_| 4.0,
            None
        )
        .is_none());
        // Beside (lateral overlap).
        assert!(start_yield(
            -2.0,
            40.0,
            2.3,
            1.0,
            [car(0, 8.0, -1.0, 40.0)].into_iter(),
            |_| -4.0,
            None
        )
        .is_none());
        // Behind.
        assert!(start_yield(
            -2.0,
            40.0,
            2.3,
            1.0,
            [car(0, -8.0, 2.0, 40.0)].into_iter(),
            |_| -4.0,
            None
        )
        .is_none());
        // Beyond L + v T_ACC + 10 m (4.6 + 16 + 10 = 30.6 m).
        assert!(start_yield(
            -2.0,
            40.0,
            2.3,
            1.0,
            [car(0, 31.0, 2.0, 40.0)].into_iter(),
            |_| -4.0,
            None
        )
        .is_none());
        // Already on the line (no crossing left).
        assert!(start_yield(
            -2.0,
            40.0,
            2.3,
            1.0,
            [car(0, 8.0, 2.0, 40.0)].into_iter(),
            |_| 2.0,
            None
        )
        .is_none());
    }

    fn moving(id: u32, ds: f64, t: f64, t_dot: f64) -> PerceivedCar {
        PerceivedCar {
            t_dot,
            ..car(id, ds, t, 40.0)
        }
    }

    #[test]
    fn paired_handoff_needs_a_separated_parallel_car() {
        let parallel = moving(12, 4.0, 2.2, -0.9);
        assert!(parallel_launch_neighbour(
            -2.9, -1.0, 41.0, 2.3, 1.0, &parallel
        ));
        let crossing = PerceivedCar {
            t_dot: -2.0,
            ..parallel
        };
        assert!(!parallel_launch_neighbour(
            -2.9, -1.0, 41.0, 2.3, 1.0, &crossing
        ));
        let too_close = PerceivedCar {
            t: 0.65,
            ..parallel
        };
        assert!(!parallel_launch_neighbour(
            -2.9, -1.0, 41.0, 2.3, 1.0, &too_close
        ));
        let slower = PerceivedCar {
            s_dot: 34.0,
            ..parallel
        };
        assert!(!parallel_launch_neighbour(
            -2.9, -1.0, 41.0, 2.3, 1.0, &slower
        ));
        let clear_ahead = PerceivedCar {
            ds: 14.0,
            ..parallel
        };
        assert!(!parallel_launch_neighbour(
            -2.9,
            -1.0,
            41.0,
            2.3,
            1.0,
            &clear_ahead
        ));
    }

    /// APP1 Y1: a car in the other lane running parallel is not yielded to with the switch on
    /// (it is with it off: the S8 behaviour).
    #[test]
    fn y1_parallel_car_is_not_yielded_to() {
        let c = || [moving(0, 8.0, 2.0, 0.0)].into_iter();
        assert!(
            start_yield(-2.0, 40.0, 2.3, 1.0, c(), |_| -4.0, None).is_some(),
            "off: S8 yields"
        );
        assert!(start_yield(-2.0, 40.0, 2.3, 1.0, c(), |_| -4.0, Some(0.0)).is_none());
    }

    /// APP1 Y1: a car ahead closing laterally at 1 m/s (2 m to go: 2 s <= 2.5 s) is yielded to;
    /// the ego's own lateral speed counts the same way (+t is left: the ego moving left closes
    /// on a car on its left).
    #[test]
    fn y1_closing_car_is_yielded_to() {
        assert!(start_yield(
            -2.0,
            40.0,
            2.3,
            1.0,
            [moving(0, 8.0, 2.0, -1.0)].into_iter(),
            |_| -4.0,
            Some(0.0)
        )
        .is_some());
        assert!(start_yield(
            -2.0,
            40.0,
            2.3,
            1.0,
            [moving(0, 8.0, 2.0, 0.0)].into_iter(),
            |_| -4.0,
            Some(1.0)
        )
        .is_some());
        // Too slow to arrive within 2.5 s (2 m at 0.6 m/s = 3.3 s).
        assert!(start_yield(
            -2.0,
            40.0,
            2.3,
            1.0,
            [moving(0, 8.0, 2.0, -0.6)].into_iter(),
            |_| -4.0,
            Some(0.0)
        )
        .is_none());
    }

    /// APP1 Y1: a car overlapping the ego lengthwise (gap <= 0) is not yielded to even when closing.
    #[test]
    fn y1_overlapping_car_is_not_yielded_to() {
        assert!(start_yield(
            -2.0,
            40.0,
            2.3,
            1.0,
            [moving(0, 4.0, 2.0, -1.0)].into_iter(),
            |_| -4.0,
            Some(0.0)
        )
        .is_none());
    }

    /// APP1 Y1: a car moving away laterally is not yielded to.
    #[test]
    fn y1_departing_car_is_not_yielded_to() {
        assert!(start_yield(
            -2.0,
            40.0,
            2.3,
            1.0,
            [moving(0, 8.0, 2.0, 1.0)].into_iter(),
            |_| -4.0,
            Some(0.0)
        )
        .is_none());
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;

#[cfg(feature = "snapshot-tools")]
#[doc(hidden)]
pub use checkpoint_schema::DriverCheckpointCodec;
