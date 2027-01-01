//! 固定タイムステップのシミュレーション本体。
//!
//! - [`World::step`] は **1 物理 tick**（`PHYSICS_DT`）を進める。`WasmWorld::step` と
//!   `core.rs` の T-CORE-01〜09 がこの意味に依存するため、挙動は変えない。
//! - [`World::step_sim_tick`] は **1 Simulation Tick**（`SIM_DT` = 60 Hz）を進める。
//!   Driver フェーズ（AI ごとに `Driver::update` を **1 回**）→ 物理フェーズ
//!   （同じ [`ControlInput`] を [`PHYSICS_TICKS_PER_SIM_TICK`] 物理 tick 保持 =
//!   zero-order hold）。`Driver::update` を物理 tick ごとに呼ぶと実時間あたりの
//!   操舵レートが 4 倍になり T-AI-02 の構造的保証が壊れる（TASK-2-3 契約 Part B）。

#[cfg(feature = "snapshot-tools")]
mod checkpoint;

use crate::consumables::{sense_dash, ConsumablesConfig, DASH_PERIOD_TICKS};
use crate::ground::TrackGround;
use crate::racing_line::RacingLine;
use sim_driver::{
    AttackOptions, BlueFlagSignal, CompoundBrief, DashReading, Driver, DriverModel,
    DriverModelError, DriverObservation, NeighbourTruth, PitInstruction,
    PHYSICS_TICKS_PER_SIM_TICK,
};
use sim_line::{
    default_grip_grid, default_mass_grid, Corridor, PerformanceEnvelope, ProfileFamily,
    SpeedProfile, Trajectory, TrajectoryKind,
};
use sim_math::DetMath;
use sim_math::{wrap_angle, Rng, Vec3};
use sim_track::surface::{SurfaceCondition, SurfaceKind};
use sim_track::{
    detect_lap_crossing, distance_from_start_finish, LapCrossing, LineCounter, PitLaneDef, Track,
    TrackCoord,
};
use sim_vehicle::{
    CombinedSlip, ControlInput, ServiceRequest, Vehicle, VehicleParams, VehicleParamsError,
    PHYSICS_DT,
};

// The five large construction-only values are wrapped only in proof builds.
// Their concrete structures contain owned scalars/Vecs and immutable shared
// data, with no interior mutable or externally mutable storage.
#[cfg(feature = "snapshot-tools")]
type ProofConstruction<T> = sim_snapshot::FrozenValue<T>;
#[cfg(not(feature = "snapshot-tools"))]
type ProofConstruction<T> = T;

#[cfg(feature = "snapshot-tools")]
fn proof_construction<T>(value: T) -> ProofConstruction<T> {
    sim_snapshot::FrozenValue::new(value)
}
#[cfg(not(feature = "snapshot-tools"))]
fn proof_construction<T>(value: T) -> ProofConstruction<T> {
    value
}

// Forecast and steering use nominal asphalt grip. Do not pass these params to the solver.
fn forecast_params(
    p: &VehicleParams,
    condition: SurfaceCondition,
    asphalt_grip: f64,
) -> std::borrow::Cow<'_, VehicleParams> {
    if condition == SurfaceCondition::Dry && asphalt_grip == 1.0 {
        std::borrow::Cow::Borrowed(p)
    } else {
        let mut p = p.clone();
        // Continuous estimates assume asphalt. Baked profiles and wheel contacts use their actual surfaces.
        p.tyre.mu0 *= condition.grip(SurfaceKind::Asphalt)
            / SurfaceKind::Asphalt.properties().grip_multiplier
            * asphalt_grip;
        std::borrow::Cow::Owned(p)
    }
}

/// The steady handling map of a spec, measured once per process and keyed by tyre parameters.
fn handling_of(p: &VehicleParams) -> std::sync::Arc<sim_line::HandlingMap> {
    use std::sync::{Arc, Mutex};
    static MAPS: Mutex<Vec<(String, Arc<sim_line::HandlingMap>)>> = Mutex::new(Vec::new());
    let key = format!("{p:?}");
    if let Some((_, m)) = MAPS.lock().unwrap().iter().find(|(k, _)| *k == key) {
        return m.clone();
    }
    let m = Arc::new(sim_line::HandlingMap::measure(p));
    MAPS.lock().unwrap().push((key, m.clone()));
    m
}

/// [`detect_lap_crossing`] にテレポートと判定させる、1 tick あたりの
/// **センターライン弧長 `s` の変化量**のしきい値 [m]。
///
/// 比較対象は `s`（センターライン弧長）の差であって世界空間の変位ではない。
/// オフセット `t` にいる車の経路長素片は `dl_path = (1 - κ t) · dl_center` なので、
/// カーブ内側では `ds_center = dl_path / (1 - κ t)` が `MAX_SPEED · dt`
/// （≈ 0.83 m）より大きくなりうる。Aoyama Ring の最悪ケース（コーナー進入の
/// 曲率オーバーシュートで κ ≈ 0.075 /m、コース半幅 t ≈ 8 m）で増幅率は
/// `1 / (1 - 0.075·8) ≈ 2.5`。これに余裕を見て係数 3 とする。
///
/// - 正当な前進跨ぎ（実測 0.1〜1.7 m/tick、理論最悪 ≈ 2.1 m/tick）は確実に通す
/// - リセット / テレポート（スタート位置へ戻す等、数十 m 以上のジャンプ）は
///   [`LapCrossing::Suspect`] にしてラップ加算を抑止する
pub const LAP_MAX_DS: f64 = sim_vehicle::vehicle::MAX_SPEED * PHYSICS_DT * 3.0;

/// 車両の識別子。[`World::vehicles`] / [`World::spawn`] の添字と一致する。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VehicleId(pub usize);

/// One spec's pit line (Phase 6B, `docs/phase-6b-pits.md` section 3): equal to its racing line
/// outside the road, and the profiles carry the lane limiter.
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
struct PitLine {
    corridor: Corridor,
    trajectory: Trajectory,
    speed: SpeedProfile,
    family: Option<ProfileFamily>,
}

/// [`World`] が保持する 1 台ぶんの**物理**状態。
///
/// Driver AI はここに入れない（`VehicleEntry` は物理の記録であって AI ではない。
/// また `&self.vehicles` を読みつつ `&mut driver` を取るために借用を分ける必要がある）。
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub struct VehicleEntry {
    /// 車両本体。状態を変えるのは [`Vehicle::step`] だけ。
    pub vehicle: Vehicle,
    /// 現在のトラック局所座標。毎 tick 更新される。
    pub coord: TrackCoord,
    /// 完了ラップ数。減ることはない。
    pub laps_completed: u32,
    /// S/F ラインを越えた回数。`laps_completed` はこの最高値が上がったときだけ増える。
    pub line_count: LineCounter,
    /// 直近のラップ跨ぎ判定。
    pub last_crossing: LapCrossing,
}

impl VehicleEntry {
    /// 新しいトラック局所座標を反映し、ラップ跨ぎを処理する。
    ///
    /// [`World::step`] が毎 tick 呼ぶ経路そのもの。テレポート相当の入力を
    /// 与えて [`LapCrossing::Suspect`] の抑止を確認できるよう公開している
    /// （[`World::step`] からは物理的に Suspect を発生させられないため）。
    ///
    /// - 跨ぎ判定は [`detect_lap_crossing`] に一本化する（自前の剰余計算をしない）
    /// - [`LapCrossing::Suspect`] のときはラップを加算しない
    pub fn sync_track_position(
        &mut self,
        track: &Track,
        new_coord: TrackCoord,
        max_ds: f64,
    ) -> LapCrossing {
        let crossing = detect_lap_crossing(track, self.coord.s, new_coord.s, max_ds);
        // 線を越え直しただけの前進では増えない（`LapTimer` と同じ数え方）。
        if self.line_count.record(crossing) {
            self.laps_completed += 1;
        }
        self.last_crossing = crossing;
        self.coord = new_coord;
        crossing
    }
}

/// 車を静止させたまま保持する制御入力。レースの手順を知らない「制御の事実」として
/// 置く（`sim-core` はレース状態機械を知らない。`CLAUDE.md` 原則 4）。
/// 実測: Aoyama Ring・`gt_proto_a` で 10 s 保持して変位 0.75 mm（TASK-3-5 Architect 裁定）。
///
/// - `brake = 1.0` が保持の本体（ブレーキ単独でも足りることを実測済み）
/// - `clutch = 1.0` で `engaged = 0` → `axle_torque` が厳密に 0。
///   クラッチ完全接続・ギア 1・スロットル 0 のときアイドルのエンジンブレーキトルクが
///   車を後退させる（10 s で 3 m）ことを実測済みなので、`clutch` を緩めてはならない
/// - `gear = 1` は**必須**。ギア 0 で保持すると解放時に `input.gear != pt.gear` が
///   成立して変速タイマーのトルクカットが入り、全車に同一の余計な遅延が乗る
pub const STATIONARY_HOLD: ControlInput = ControlInput {
    steer: 0.0,
    throttle: 0.0,
    brake: 1.0,
    clutch: 1.0,
    gear: 1,
    drs: false,
};

/// [`World::spawn`] / [`World::spawn_with_driver`] のエラー。
#[derive(Debug)]
pub enum WorldError {
    /// 車両パラメータの検証に失敗した。
    Params(VehicleParamsError),
    /// スポーン座標が非有限。
    InvalidSpawn {
        /// フィールド名（`start_s` / `start_t`）。
        field: &'static str,
        /// 実際の値。
        value: f64,
    },
    /// [`World::attach_racing_line`] を呼ぶ前に [`World::spawn_with_driver`] を呼んだ。
    NoRacingLine,
    /// [`DriverModel`] の検証に失敗した。
    Driver(DriverModelError),
}

impl core::fmt::Display for WorldError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            WorldError::Params(e) => write!(f, "vehicle params invalid: {e}"),
            WorldError::InvalidSpawn { field, value } => {
                write!(f, "spawn coordinate {field} must be finite (got {value})")
            }
            WorldError::NoRacingLine => {
                write!(
                    f,
                    "attach_racing_line must be called before spawn_with_driver"
                )
            }
            WorldError::Driver(e) => write!(f, "driver model invalid: {e:?}"),
        }
    }
}

impl std::error::Error for WorldError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            WorldError::Params(e) => Some(e),
            WorldError::InvalidSpawn { .. } | WorldError::NoRacingLine | WorldError::Driver(_) => {
                None
            }
        }
    }
}

impl From<VehicleParamsError> for WorldError {
    fn from(e: VehicleParamsError) -> Self {
        WorldError::Params(e)
    }
}

impl From<DriverModelError> for WorldError {
    fn from(e: DriverModelError) -> Self {
        WorldError::Driver(e)
    }
}

/// Rejected whole-batch discrete authority input; stored flags are cleared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlueFlagInputError {
    /// Batch length differs from fixed vehicle identities.
    Count,
    /// Passer for this yielding index is self or outside the world.
    Passer(usize),
    /// Episode for this yielding index is zero.
    Episode(usize),
    /// Issue/refresh clock for this yielding index is inconsistent.
    Tick(usize),
}

#[derive(Default)]
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
struct ContactCapture {
    scratch: Vec<crate::ContactPair>,
    samples: Vec<crate::ContactSubstep>,
    armed: bool,
    substep: u8,
    mismatch: bool,
}

/// A compound selection bound to exactly one future successful tyre fit.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PendingCompoundFit {
    id: u32,
    expected_fit: u32,
    params: sim_vehicle::TyreCompoundParams,
    ratio: f64,
    extra_per_lap: f64,
}

/// 固定タイムステップのシミュレーション世界。
///
/// トラックを所有し、複数の車両を [`sim_vehicle::PHYSICS_DT`] で進める。
/// レンダリング / カメラ / UI は知らない。**乱数状態を保持しない**
/// （Driver の乱数系列は呼び出し側が作って [`World::spawn_with_driver`] へ渡す）。
pub struct World {
    blue_flags: Vec<Option<BlueFlagSignal>>,
    track: ProofConstruction<Track>,
    surface_condition: SurfaceCondition,
    venue_walls: Option<crate::venue_wall::VenueWalls>,
    divider_recovery: bool,
    venue_surfaces: Option<sim_track::venue_surface::VenueSurfaces>,
    vehicles: Vec<VehicleEntry>,
    /// `vehicles` と**並行**な Driver 列。AI を持たない車は `None`。
    /// 長さは常に `vehicles.len()` と一致する。
    drivers: Vec<Option<Driver>>,
    /// 起動時に 1 回だけ生成して取り付ける走行計画。
    racing_line: ProofConstruction<Option<RacingLine>>,
    /// 車種別の走行計画 cache（`VehicleParams::name` をキーとする。ADR-0010）。既定は空で、
    /// 空の間は全車が `racing_line` を使う（単一 spec の World は従来とビット同一）。
    spec_lines: ProofConstruction<Vec<(String, RacingLine)>>,
    /// `vehicles` と並行。`Some(k)` ならその車の Driver は `spec_lines[k]` を使う。
    car_line: Vec<Option<usize>>,
    /// Driver フェーズが書き、物理フェーズが読む入力バッファ。毎 tick 再確保しない。
    input_buf: Vec<ControlInput>,
    /// [`World::step_sim_tick_with`] が overrides 配列を組み立てるための使い回しバッファ。
    override_scratch: Vec<Option<ControlInput>>,
    /// Driver フェーズが読む「同一 tick の全車の真値」（TASK-3-8）。毎 tick 再確保しない。
    neighbour_scratch: Vec<NeighbourTruth>,
    /// Scratch of confirmed laps per car for the observation (Phase 5 Amendment 7).
    laps_scratch: Vec<u32>,
    /// Laps credited to each car before the World's own crossing count (a mid-race
    /// start, as the authority wiring's `start_laps`). Default `0`; read-only input to
    /// the Driver observation's confirmed laps (Phase 5 Amendment 7).
    lap_credit: Vec<u32>,
    /// 車ごとの目標横オフセット [m]（TASK-4-4）。`vehicles` と並行・既定 `0.0`。
    /// シナリオ/テスト用の意図入力であり、AI 出力の直接操作ではない（原則 1 適合）。
    /// TASK-4-7 で Decision 由来の値へ付け替える可能性がある。
    lateral_offset_target: Vec<f64>,
    /// ウェイク（TASK-4-6）を計算するか。**既定 `true`**（TASK-4-6b・2026-09-30:
    /// Driver は自車へ実適用された wake を縦方向の制動能力へ反映する）。`false` は
    /// 回帰試験・比較用のスイッチで、`wake.rs`/`AeroWake` はそのまま保持する。
    aero_wake_enabled: bool,
    /// The wake's maximum drag reduction (overtaking v3 step 2); the default is the TASK-4-6
    /// value, bitwise.
    wake_drag_reduction: f64,
    /// Contract WT1 (`docs/overtaking-inventory.md` P): see [`World::set_wake_trail`].
    wake_trail: bool,
    /// 直近 tick で各車へ実際に渡した `AeroWake`。`vehicles` と並行。読み出し専用。
    last_aero_wakes: Vec<sim_vehicle::AeroWake>,
    last_vehicle_contact: Vec<Option<sim_vehicle::ContactWrench>>,
    contact_capture: Option<ContactCapture>,
    #[cfg(feature = "test-hooks")]
    battle_contact_samples: Option<Vec<(u64, usize, usize, f64)>>,
    // None keeps the unmodified contact/drive path; Some stores reused per-tick scratch.
    contact_consequence: Option<Vec<f64>>,
    /// Avoidance（緊急回避の横移動。ADR-0011 §4）を許すか。**既定 `true`**（回避既定有効化の
    /// 裁定・2026-09-27: 回避無効では、停止したハザードの後ろで後続が立ち往生する）。`false`
    /// は回帰試験・比較用のスイッチで、`set_traffic_avoidance_enabled(false)` で明示的に
    /// 無効化できる。縦の相互作用則（他車に当たらない速度）は無効にならない。試験用の
    /// スイッチであって AI 出力の直接操作ではない（原則 1 適合）。
    traffic_avoidance_enabled: bool,
    /// Whether the drivers' engagement machines may commit an attack. **Default `false`**: the
    /// overtaking pause (docs/phase-5-overtaking-study.md §4.2, 2026-10-29). The four Phase 5
    /// commit designs gave no overtakes and dive overshoots broke criterion 1, so races run
    /// with Assess/Pressure, the room obligation, REJOIN and the safety layers only.
    /// `set_attack_commits_enabled(true)` restores the commit (Phase 5 fixtures, studies).
    attack_options: AttackOptions,
    /// Overtaking v3 G2 Amendment 2: the baked dive limits that no car could be given (a hash mismatch: its
    /// track, spec, tyre or line has no entry). Such a car dives with 1.00 in every zone.
    dive_limit_errors: Vec<String>,
    /// The tyres' combined slip for every vehicle (`docs/overtaking-v3-s1.md`); `Scaled` default.
    combined_slip: CombinedSlip,
    /// Overtaking v3 S2 (`docs/overtaking-v3-s2.md`): drivers follow their line by the measured
    /// steady handling of their spec. Default `false`.
    line_tracking_enabled: bool,
    /// Overtaking v3 S3 (`docs/overtaking-v3-s3.md`): the attach functions use the baked time-optimal
    /// lines. Default `false`.
    optimal_lines_enabled: bool,
    /// Set by every attach of the baked Aoyama route (GT3, ROAD and Formula fields alike):
    /// the cars dive with the default limits, not the bonus baked for the legacy GT Proto A.
    baked_dive_bonus_disabled: bool,
    // A planning margin only; tyre forces continue to use each actual spec.
    spectator_planning_grip: Option<f64>,
    pressure_hold_enabled: bool,
    tyre_skill_enabled: bool,
    flat_out_straights_enabled: bool,
    pit_return_check_enabled: bool,
    gap_law_braking_avoidance: bool,
    corner_mistakes_enabled: bool,
    mistake_press_size_k: f64,
    mistake_not_breakdown: bool,
    /// Contract M3b: the loss detector / pull-out mode of every driver (0 off).
    loss_mode: u8,
    /// Late-brake contract LB1 (`docs/overtaking-inventory.md` J): see [`World::set_late_brake_mode`].
    late_brake_mode: u8,
    /// Contract HW1 (`docs/overtaking-inventory.md` L): see [`World::set_hot_wide`].
    hot_wide: bool,
    /// Contract PL1 (`docs/overtaking-inventory.md` N): see [`World::set_power_limited_by_grip`].
    pl_by_grip: bool,
    /// Contract AA1 (`docs/overtaking-inventory.md` X): see [`World::set_abort_ahead_free`].
    abort_ahead_free: bool,
    /// Contract AO1 (`docs/overtaking-inventory.md` Y): see [`World::set_attack_ownership`].
    attack_own: bool,
    /// Contract AA2 (`docs/overtaking-inventory.md` Y): see [`World::set_abort_nose_ahead_free`].
    abort_nose_ahead_free: bool,
    /// Contract MM1 (`docs/overtaking-inventory.md` Z): see [`World::set_meet_margin`].
    meet_margin: bool,
    /// Contract MJ1 (`docs/overtaking-inventory.md` Z2): see [`World::set_meet_jump_guard`].
    meet_jump_guard: bool,
    /// Contract DI1-B: see [`World::set_dive_inside_hold`].
    dive_inside_hold: bool,
    /// Contract OK1: see [`World::set_own_lead_kb`].
    own_lead_kb: Option<f64>,
    /// Contract OK2': see [`World::set_own_pred_fix`].
    own_pred_fix: (bool, bool),
    /// Telemetry only: see [`World::set_own_cf`].
    own_cf: bool,
    /// Safety bound contract C-d1/C-d2: see [`World::set_follow_gap_fix`].
    follow_gap_fix: (bool, bool),
    /// APP1 fix S: see [`World::set_start_lanes`].
    start_lanes: bool,
    /// A1: see [`World::set_tow_look`].
    tow_look: u8,
    /// Racecraft v2: see [`World::set_racecraft_v2`].
    racecraft_parts: u32,
    /// Contract OV1: see [`World::set_overlap_track`].
    overlap_track: bool,
    /// Contract AF1: see [`World::set_abort_feasible`].
    abort_feasible: bool,
    /// Contract BP1: see [`World::set_brake_with_lead`].
    brake_with_lead: bool,
    /// Contract F1: see [`World::set_setup_apex_end`].
    setup_apex_end: bool,
    /// Contract F2-T3': see [`World::set_setup_lead_relative`].
    setup_lead_relative: bool,
    /// Consumables (tyre heat/wear, fuel; Phase 6A). `None` (default) leaves the World
    /// bitwise as before: no `VehicleInit`, no dash, no profile family.
    consumables: Option<ConsumablesConfig>,
    /// Sample-and-held dash reading per car (`vehicles`-parallel). Always `None` while
    /// consumables are off.
    dash_held: Vec<Option<DashReading>>,
    /// The compound every car was spawned on, for its dash.
    car_compound: Vec<u32>,
    pending_compound_fits: Option<Vec<Option<PendingCompoundFit>>>,
    /// Per-spec `ProfileFamily` cache (keyed by `VehicleParams::name`, like `spec_lines`).
    /// Built lazily at spawn, only when consumables are on.
    families: ProofConstruction<Vec<(String, ProfileFamily)>>,
    /// `vehicles`-parallel. `Some(k)` is `families[k]` for that car's Driver.
    car_family: Vec<Option<usize>>,
    /// Per-spec pit lines (keyed by `VehicleParams::name`). Empty without a pit lane.
    pit_lines: ProofConstruction<Vec<(String, PitLine)>>,
    /// `vehicles`-parallel. `Some(k)` is `pit_lines[k]` for that car.
    car_pit_line: Vec<Option<usize>>,
    /// `vehicles`-parallel. The current pit call.
    pit_calls: Vec<Option<PitInstruction>>,
    /// Cars the marshals have cleared from the pit surface (procedure contract section 8).
    withdrawn: Vec<bool>,
    /// Test-only measurement hook: cars whose Drivers see no other car (see
    /// [`World::set_blind_for_tests`]). Wake and contact are unchanged.
    #[cfg(feature = "test-hooks")]
    blind_for_tests: Vec<bool>,
    /// Per-car track hazard flags set by race control (a retired car stopped on the track, a
    /// yellow-flag zone; `docs/stopped-car-on-track.md` 4.1). Passed unchanged to every Driver;
    /// the core does not interpret it. Empty (the default) means no flag.
    track_hazards: Vec<bool>,
    /// Per-car track incident flags (APP1 fix I, `World::set_track_incidents`): a spun, unretired
    /// car standing in the track limits. Every Driver except the incident car's own sees it as a
    /// flagged car (merged into its `track_hazards`); the incident car's own entry stays the race
    /// control flag, so it does not start the retire-and-park routine. Empty (the default): the
    /// Drivers get `track_hazards` unchanged, bit for bit.
    track_incidents: Vec<bool>,
    /// `vehicles`-parallel. Fits seen and the lap of the last fit (dash `stint_laps`).
    tyre_fit: Vec<(u32, u32)>,
    tick: u64,
    sim_tick: u64,
    /// Threads for the per-car phases (`docs/sim-speedup.md` section 9). `None` (default): the
    /// serial loops. Changes speed only: every car's update reads the same inputs and writes
    /// only its own slot, so the result is the same bits with any pool.
    step_pool: Option<std::sync::Arc<crate::pool::StepPool>>,
}

impl World {
    /// Reserve contact-observation storage before advancing any race state.
    pub fn prepare_contact_capture(&mut self) -> Result<(), crate::PairObservationError> {
        if self.contact_capture.as_ref().is_some_and(|c| c.mismatch) {
            return Err(crate::PairObservationError::WrenchMismatch);
        }
        let pairs = crate::contact::maximum_pairs(self.vehicles.len())?;
        let total = pairs
            .checked_mul(PHYSICS_TICKS_PER_SIM_TICK)
            .ok_or(crate::PairObservationError::Capacity)?;
        let capture = self
            .contact_capture
            .get_or_insert_with(ContactCapture::default);
        crate::contact::prepare_pair_storage(&mut capture.scratch, self.vehicles.len())?;
        capture
            .samples
            .try_reserve(total.saturating_sub(capture.samples.len()))
            .map_err(|_| crate::PairObservationError::Capacity)?;
        Ok(())
    }

    /// The contacts captured by the most recent observed simulation tick.
    pub fn last_contact_substeps(&self) -> &[crate::ContactSubstep] {
        self.contact_capture
            .as_ref()
            .map_or(&[], |c| c.samples.as_slice())
    }

    /// Advance one simulation tick and capture all four physics substeps.
    /// Capacity failure leaves the world and the previous capture unchanged.
    pub fn try_step_sim_tick_with_contact_capture(
        &mut self,
        overrides: &[Option<ControlInput>],
    ) -> Result<(), crate::PairObservationError> {
        self.prepare_contact_capture()?;
        let capture = self.contact_capture.as_mut().expect("capture prepared");
        capture.samples.clear();
        capture.substep = 0;
        capture.armed = true;
        self.step_sim_tick_with_overrides(overrides);
        let capture = self.contact_capture.as_mut().expect("capture retained");
        capture.armed = false;
        if capture.mismatch {
            Err(crate::PairObservationError::WrenchMismatch)
        } else {
            Ok(())
        }
    }
    /// Inputs actually held during the most recently completed simulation tick.
    /// Includes starting-grid and race-control overrides. Empty before tick 1.
    /// Observer only; no control or physics state is changed.
    pub fn last_tick_inputs(&self) -> &[ControlInput] {
        &self.input_buf
    }
    /// Strongest observed car-to-car solver contact for the last physics tick.
    #[cfg(feature = "test-hooks")]
    pub fn capture_battle_contacts_for_tests(&mut self) {
        self.battle_contact_samples = Some(Vec::new());
    }

    /// Actual pair forces at each of the preceding four physics ticks (diagnostics only).
    #[cfg(feature = "test-hooks")]
    pub fn battle_contacts_for_tests(&self) -> &[(u64, usize, usize, f64)] {
        self.battle_contact_samples.as_deref().unwrap_or(&[])
    }

    /// Largest contact force on this car in the last physics tick (not all four).
    pub fn last_vehicle_contact(&self, id: VehicleId) -> Option<sim_vehicle::ContactWrench> {
        self.last_vehicle_contact.get(id.0).copied().flatten()
    }

    /// Read-only sample of the same car-to-car penalty contact used by physics.
    /// Intended for offline diagnostics, not the simulation hot path.
    #[doc(hidden)]
    pub fn diagnostic_car_contact_force(&self, id: VehicleId) -> Option<f64> {
        self.vehicles.get(id.0)?;
        let forces =
            crate::contact::compute_external_forces(&self.track, &self.vehicles, &self.withdrawn);
        Some(forces[id.0].iter().map(|w| w.force.length()).sum())
    }

    /// Enable experimental static venue walls with validated track-local source data.
    /// Call only at initial setup. An absent source retains the legacy path.
    pub fn configure_venue_walls(&mut self, json: Option<&str>) -> Result<(), String> {
        let (walls, surfaces) = match json {
            None => (None, None),
            Some(text) => {
                let spec =
                    sim_track::venue::VenueSpec::from_json(text).map_err(|e| e.to_string())?;
                let strips = spec.bake(&self.track)?;
                let surfaces = spec.bake_surfaces(&self.track)?;
                (
                    Some(crate::venue_wall::VenueWalls::new(&strips)),
                    Some(surfaces),
                )
            }
        };
        self.venue_walls = walls;
        self.venue_surfaces = surfaces;
        Ok(())
    }

    /// トラックを渡して空の世界を作る。
    pub fn new(track: Track) -> Self {
        Self::with_surface_condition(track, SurfaceCondition::Dry)
    }

    /// Immutable for a session: wheel contacts, forecasts and loaded profiles share the same weather.
    pub fn with_surface_condition(mut track: Track, surface_condition: SurfaceCondition) -> Self {
        crate::start_turn::attach_course_values(&mut track);
        World {
            blue_flags: Vec::new(),
            track: proof_construction(track),
            surface_condition,
            vehicles: Vec::new(),
            drivers: Vec::new(),
            racing_line: proof_construction(None),
            spec_lines: proof_construction(Vec::new()),
            car_line: Vec::new(),
            input_buf: Vec::new(),
            override_scratch: Vec::new(),
            neighbour_scratch: Vec::new(),
            laps_scratch: Vec::new(),
            lap_credit: Vec::new(),
            lateral_offset_target: Vec::new(),
            aero_wake_enabled: true,
            wake_drag_reduction: crate::wake::DRAG_REDUCTION_MAX,
            wake_trail: false,
            last_aero_wakes: Vec::new(),
            last_vehicle_contact: Vec::new(),
            contact_capture: None,
            #[cfg(feature = "test-hooks")]
            battle_contact_samples: None,
            contact_consequence: None,
            traffic_avoidance_enabled: true,
            attack_options: AttackOptions::default(),
            dive_limit_errors: Vec::new(),
            combined_slip: CombinedSlip::Scaled,
            line_tracking_enabled: false,
            optimal_lines_enabled: false,
            baked_dive_bonus_disabled: false,
            spectator_planning_grip: None,
            pressure_hold_enabled: true,
            tyre_skill_enabled: true,
            flat_out_straights_enabled: false,
            pit_return_check_enabled: false,
            gap_law_braking_avoidance: true,
            corner_mistakes_enabled: true,
            mistake_press_size_k: 0.0,
            mistake_not_breakdown: false,
            loss_mode: 0,
            late_brake_mode: 0,
            hot_wide: false,
            pl_by_grip: false,
            abort_ahead_free: false,
            attack_own: false,
            abort_nose_ahead_free: false,
            meet_margin: false,
            meet_jump_guard: false,
            dive_inside_hold: false,
            own_lead_kb: None,
            own_pred_fix: (false, false),
            own_cf: false,
            follow_gap_fix: (false, false),
            start_lanes: false,
            tow_look: 0,
            racecraft_parts: 0,
            overlap_track: false,
            abort_feasible: false,
            brake_with_lead: false,
            setup_apex_end: false,
            setup_lead_relative: false,
            consumables: None,
            dash_held: Vec::new(),
            car_compound: Vec::new(),
            pending_compound_fits: None,
            families: proof_construction(Vec::new()),
            car_family: Vec::new(),
            pit_lines: proof_construction(Vec::new()),
            car_pit_line: Vec::new(),
            pit_calls: Vec::new(),
            withdrawn: Vec::new(),
            #[cfg(feature = "test-hooks")]
            blind_for_tests: Vec::new(),
            track_hazards: Vec::new(),
            track_incidents: Vec::new(),
            tyre_fit: Vec::new(),
            tick: 0,
            sim_tick: 0,
            step_pool: None,
            venue_walls: None,
            divider_recovery: false,
            venue_surfaces: None,
        }
    }

    /// Enable modest persistent high-speed power loss after severe vehicle contact.
    /// Select before stepping a new race; disabling does not repair any recorded damage.
    pub fn set_contact_consequence(&mut self, enabled: bool) {
        self.contact_consequence = enabled.then(Vec::new);
    }

    /// Runs the per-car phases of each step (the Driver phase and every car's vehicle step and
    /// projection) on `pool`; `None` restores the serial loops. Speed only: the result is
    /// bit-identical (`docs/sim-speedup.md` section 9). Contact, wake and everything that
    /// combines cars stay serial in index order.
    pub fn set_step_pool(&mut self, pool: Option<std::sync::Arc<crate::pool::StepPool>>) {
        self.step_pool = pool.filter(|p| p.threads() > 1);
    }

    /// 参照しているトラック。
    #[inline]
    pub fn track(&self) -> &Track {
        &self.track
    }

    /// 進んだ**物理** tick 数。
    #[inline]
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// 進んだ **Simulation** tick 数（60 Hz）。
    #[inline]
    pub fn sim_tick(&self) -> u64 {
        self.sim_tick
    }

    /// 全車両の状態。添字が [`VehicleId`] に一致する。
    #[inline]
    pub fn vehicles(&self) -> &[VehicleEntry] {
        &self.vehicles
    }

    /// 走行計画を取り付ける。AI 車をスポーンする前に 1 回呼ぶ。
    ///
    /// 2 回目以降の呼び出しは前の計画を置き換える（スポーン済みの車がいなければ安全）。
    pub fn attach_racing_line(&mut self, line: RacingLine) {
        self.racing_line = proof_construction(Some(line));
    }

    /// 取り付け済みの走行計画（読み出し）。
    #[inline]
    pub fn racing_line(&self) -> Option<&RacingLine> {
        self.racing_line.as_ref()
    }

    /// 車種（`VehicleParams::name`）別の走行計画を登録する（ADR-0010）。
    ///
    /// 同名の登録は置き換える。名前が登録済みの車種の車は [`World::spawn_with_driver`] で
    /// この計画を使い、未登録の車種は [`World::attach_racing_line`] の計画を使う。
    /// スポーン済みの車がいない状態で呼ぶこと。
    pub fn attach_spec_racing_line(&mut self, spec_name: &str, line: RacingLine) {
        if let Some(slot) = self.spec_lines.iter_mut().find(|(n, _)| n == spec_name) {
            slot.1 = line;
        } else {
            self.spec_lines.push((spec_name.to_owned(), line));
        }
    }

    /// 4 車種（[`crate::variants`]）の走行計画を A, B, C, D の順に生成して取り付ける。
    ///
    /// 既定の走行計画（`attach_racing_line`）には A の計画を使い、B/C/D を車種別 cache へ
    /// 登録する。混合フィールド用（単一 spec の World はこれを呼ばない）。
    pub fn attach_variant_racing_lines(&mut self, step_m: f64) {
        let a = crate::variants::variant_params(0);
        let line_a = self.line_for(&a, step_m);
        self.attach_racing_line(line_a);
        self.spec_lines.clear();
        for k in 1..crate::variants::VARIANT_COUNT {
            let p = crate::variants::variant_params(k);
            let line = self.line_for(&p, step_m);
            self.attach_spec_racing_line(&p.name, line);
        }
    }

    /// Overtaking v3 S3 (`docs/overtaking-v3-s3.md`): the attach functions after this call use the baked
    /// time-optimal line of each spec. **Default `false`**. A spec without a baked line for this track
    /// is an error (a panic at attach), not a fallback.
    pub fn set_optimal_lines_enabled(&mut self, enabled: bool) {
        self.optimal_lines_enabled = enabled;
    }

    fn line_for(&self, p: &VehicleParams, step_m: f64) -> RacingLine {
        if self.optimal_lines_enabled {
            RacingLine::generate_optimal(&self.track, p, step_m).unwrap_or_else(|e| panic!("{e}"))
        } else {
            RacingLine::generate(&self.track, p, step_m)
        }
    }

    /// Attach the accepted Aoyama route, with separately calculated speed profiles and
    /// conservative measured-limit policy (1.0) for the new spectator field.
    pub fn attach_spectator_gt3_lines(
        &mut self,
        specs: &[VehicleParams],
        step_m: f64,
    ) -> Result<(), String> {
        self.attach_baked_route_lines(specs, step_m)
    }

    /// The baked Aoyama route geometry (GT Proto A's baked line, `variant_params(0)`) with each
    /// spec's own speed profile, for every spectator class (GT3, and through
    /// [`World::attach_reserved_lines`] ROAD and Formula). Disables the legacy baked dive bonus.
    fn attach_baked_route_lines(
        &mut self,
        specs: &[VehicleParams],
        step_m: f64,
    ) -> Result<(), String> {
        let reference = crate::variants::variant_params(0);
        let lines = specs
            .iter()
            .map(|spec| {
                RacingLine::from_baked_geometry(&self.track, &reference, spec, step_m).map(|line| {
                    let line =
                        line.with_surface_condition(&self.track, spec, self.surface_condition);
                    (spec.name.as_str(), line)
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.install_route_profiles(lines)?;
        self.baked_dive_bonus_disabled = true;
        Ok(())
    }

    /// Install each model's measured route for a selected circuit. The optional
    /// planning reserve affects the speed profile and leaves the geometry key unchanged.
    /// Dry profiles require matching measured braking tables. In the rain the driver
    /// uses the unboosted braking limit because the tables were measured in the dry.
    pub fn attach_selected_course_lines(
        &mut self,
        geometry_fingerprint: &str,
        classes: &[(&[VehicleParams], Option<f64>)],
        step_m: f64,
    ) -> Result<(), String> {
        let measured = [
            crate::hayakaze_bakes::GEOMETRY_FINGERPRINT,
            crate::tsuzura_bakes::GEOMETRY_FINGERPRINT,
            crate::yamabiko_bakes::GEOMETRY_FINGERPRINT,
            crate::akarimachi_bakes::GEOMETRY_FINGERPRINT,
        ];
        if !measured.contains(&geometry_fingerprint) {
            return Err(format!(
                "no selected course line data for geometry {geometry_fingerprint}"
            ));
        }
        let track = &self.track;
        let surface = self.surface_condition;
        let lines = classes
            .iter()
            .flat_map(|(specs, grip)| {
                specs.iter().map(move |spec| {
                    let mut plan = spec.clone();
                    if let Some(grip) = grip {
                        plan.tyre.mu0 *= grip;
                    }
                    RacingLine::from_baked_geometry(track, spec, &plan, step_m).map(|line| {
                        let line = line.with_surface_condition(track, &plan, surface);
                        (spec.name.as_str(), line)
                    })
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.install_route_profiles(lines)?;
        self.baked_dive_bonus_disabled = self.surface_condition != SurfaceCondition::Dry;
        Ok(())
    }

    fn install_route_profiles(&mut self, lines: Vec<(&str, RacingLine)>) -> Result<(), String> {
        let mut lines = lines.into_iter();
        let (_, first) = lines.next().ok_or("empty spectator GT3 field")?;
        self.attach_racing_line(first);
        self.spec_lines.clear();
        for (name, line) in lines {
            self.attach_spec_racing_line(name, line);
        }
        Ok(())
    }

    /// Build production road plans with lateral/longitudinal reserve for
    /// cool tyres, body pitch, and braking while the car is alongside traffic.
    pub fn attach_spectator_road_lines(
        &mut self,
        specs: &[VehicleParams],
        step_m: f64,
    ) -> Result<(), String> {
        self.attach_reserved_lines(specs, step_m, 0.72)
    }

    /// The app's dry ROAD grid uses an 80% planning envelope. The legacy
    /// single-car probe and other venues keep their original 72% allowance.
    pub fn attach_road_grid_lines(
        &mut self,
        specs: &[VehicleParams],
        step_m: f64,
    ) -> Result<(), String> {
        self.attach_reserved_lines(specs, step_m, 0.80)
    }

    /// The single-seater needs room for simultaneous braking and turn-in:
    /// at speed, the steady-state line alone assumes too much lateral reserve.
    pub fn attach_spectator_formula_line(
        &mut self,
        car: &VehicleParams,
        step_m: f64,
    ) -> Result<(), String> {
        self.attach_reserved_lines(std::slice::from_ref(car), step_m, 0.88)
    }

    /// Lines for a field of several classes. Each entry has the specs of one class and the share of
    /// the grip its plans use: `None` for the measured limit (GT3), else what
    /// [`World::attach_road_grid_lines`] and its like reserve. Cars spawned next take theirs from
    /// [`World::set_planning_grip`].
    pub fn attach_class_lines(
        &mut self,
        classes: &[(&[VehicleParams], Option<f64>)],
        step_m: f64,
    ) -> Result<(), String> {
        let mut all = Vec::new();
        for (specs, grip) in classes {
            for spec in *specs {
                let mut cautious = spec.clone();
                cautious.tyre.mu0 *= grip.unwrap_or(1.0);
                all.push(cautious);
            }
        }
        self.attach_baked_route_lines(&all, step_m)
    }

    /// The share of the grip the plans of the cars spawned after this use, see
    /// [`World::attach_class_lines`].
    pub fn set_planning_grip(&mut self, grip: Option<f64>) {
        self.spectator_planning_grip = grip;
    }

    /// Runs `f` with only the drivers of `cars` in the World, so that every "for the field" setting
    /// reaches one class. Before the race only; `f` must not spawn or step.
    pub fn with_drivers_of(&mut self, cars: std::ops::Range<usize>, f: impl FnOnce(&mut World)) {
        let mut others: Vec<Option<Driver>> = Vec::with_capacity(self.drivers.len());
        for (i, d) in self.drivers.iter_mut().enumerate() {
            others.push(if cars.contains(&i) { None } else { d.take() });
        }
        f(self);
        for (d, other) in self.drivers.iter_mut().zip(others) {
            if other.is_some() {
                *d = other;
            }
        }
    }

    fn attach_reserved_lines(
        &mut self,
        specs: &[VehicleParams],
        step_m: f64,
        grip: f64,
    ) -> Result<(), String> {
        // Keep static line, loaded tyre/fuel families and driver envelopes
        // consistent. Do not change the cars' real grip or engine maps.
        let mut cautious = specs.to_vec();
        for spec in &mut cautious {
            spec.tyre.mu0 *= grip;
        }
        self.attach_baked_route_lines(&cautious, step_m)?;
        self.spectator_planning_grip = Some(grip);
        Ok(())
    }

    /// Like [`World::attach_variant_racing_lines`] for any set of specs: the first spec's line
    /// is the default, each other spec gets its own (overtaking v3 step 1, the BoP field).
    pub fn attach_field_racing_lines(&mut self, specs: &[VehicleParams], step_m: f64) {
        let first = self.line_for(&specs[0], step_m);
        self.attach_racing_line(first);
        self.spec_lines.clear();
        for p in &specs[1..] {
            let line = self.line_for(p, step_m);
            self.attach_spec_racing_line(&p.name, line);
        }
    }

    /// The racing line a spec uses (its registered one, else the default).
    pub fn racing_line_of_spec(&self, spec_name: &str) -> Option<&RacingLine> {
        match self.spec_lines.iter().find(|(n, _)| n == spec_name) {
            Some((_, l)) => Some(l),
            None => self.racing_line.as_ref(),
        }
    }

    /// その車の Driver が使う走行計画（車種別 cache、無ければ既定）。
    pub fn racing_line_of(&self, id: VehicleId) -> Option<&RacingLine> {
        match self.car_line.get(id.0).copied().flatten() {
            Some(k) => Some(&self.spec_lines[k].1),
            None => self.racing_line.as_ref(),
        }
    }

    /// Enables (`Some`) or disables (`None`, the default) the consumables model (Phase 6A,
    /// `docs/phase-6-tyres-fuel.md` §3.8). Call before spawning: it applies to cars spawned
    /// afterwards (each gets `Vehicle::new_with_init` with this compound, fuel and tyre
    /// temperature) and, with a driver, to that spec's `ProfileFamily`. With `None` nothing
    /// new runs and the World is bitwise unchanged.
    pub fn set_consumables(&mut self, config: Option<ConsumablesConfig>) {
        // Neither tyres nor fuel selected: identical to off (no dash, family or belief).
        self.consumables = config.filter(|c| c.compound.is_some() || c.start_fuel_kg.is_some());
    }

    /// The consumables configuration (read-only).
    #[inline]
    pub fn consumables(&self) -> Option<&ConsumablesConfig> {
        self.consumables.as_ref()
    }

    /// Tells the driver of `id` how much grip the tyres lose per lap beyond the usual
    /// (`extra_per_lap`): a series that fits faster-wearing tyres publishes it. The driver's own
    /// caution about worn tyres keeps the size it has on the usual tyres.
    pub fn set_brief_extra_wear(&mut self, id: VehicleId, extra_per_lap: f64) {
        let Some(p) = self.consumables.and_then(|c| c.compound) else {
            return;
        };
        if let Some(Some(driver)) = self.drivers.get_mut(id.0) {
            let m = driver.model();
            // 3.5 is `CAUTION` of `sim_driver::grip_belief`, private there: keep the two equal.
            let caution = 1.0 + 3.5 * (1.0 - 0.5 * (m.braking_skill + m.cornering_skill));
            let mut brief = CompoundBrief::from_series(&p);
            brief.deg_per_lap_nominal += extra_per_lap / caution;
            driver.set_compound_brief(Some(brief));
        }
    }

    /// The opt-in strategy recipe's published wear estimate at initial spawn.
    /// The tyre is already fitted by the existing per-car consumables spawn path.
    pub fn set_initial_compound_brief(&mut self, id: VehicleId, ratio: f64, extra_per_lap: f64) {
        let Some(p) = self
            .vehicles
            .get(id.0)
            .and_then(|e| e.vehicle.compound())
            .copied()
        else {
            return;
        };
        if let Some(Some(driver)) = self.drivers.get_mut(id.0) {
            let m = driver.model();
            let caution = 1.0 + 3.5 * (1.0 - 0.5 * (m.braking_skill + m.cornering_skill));
            let mut brief = CompoundBrief::from_series(&p);
            brief.deg_per_lap_nominal =
                brief.deg_per_lap_nominal * ratio + extra_per_lap * ratio / caution;
            driver.set_compound_brief(Some(brief));
        }
    }

    /// The fitted compound's identifier, including before the first dash sample.
    pub fn car_compound_id(&self, id: VehicleId) -> Option<u32> {
        self.car_compound.get(id.0).copied()
    }

    /// The car's dash reading as the World currently holds it (1 Hz sample-and-hold of the
    /// sensor model; before the Driver's perception delay). `None` while consumables are off
    /// or before the first sample. Read-only telemetry.
    #[inline]
    pub fn dash(&self, id: VehicleId) -> Option<DashReading> {
        self.dash_held.get(id.0).copied().flatten()
    }

    /// The `ProfileFamily` that car's Driver receives (`None` for cars without a driver or
    /// while consumables are off).
    pub fn profile_family_of(&self, id: VehicleId) -> Option<&ProfileFamily> {
        let k = self.car_family.get(id.0).copied().flatten()?;
        Some(&self.families[k].1)
    }

    /// Number of cached `ProfileFamily`s (one per spec name that has spawned a driver while
    /// consumables were on).
    #[inline]
    pub fn profile_family_count(&self) -> usize {
        self.families.len()
    }

    /// Enables the pit lane (Phase 6B, `docs/phase-6b-pits.md` section 3). Call after the racing
    /// lines and [`World::set_consumables`], before any spawn. `specs` lists every spec that
    /// will race (its line is the registered one, else the default). Builds one pit line per
    /// spec and then attaches the overlay. A World that never calls this is bitwise unchanged.
    pub fn enable_pit_lane(&mut self, def: PitLaneDef, specs: &[VehicleParams]) {
        let length = self.track.length();
        assert!(def.is_valid(length), "pit lane definition invalid");
        assert!(self.vehicles.is_empty(), "enable_pit_lane before any spawn");
        // The surface the pit profile reads includes the lane, so attach first. The base lines
        // already exist and are not regenerated.
        self.track.attach_pit_lane(def);
        let cap = move |s: f64| def.cap_at(s, length);
        for p in specs {
            if self.pit_lines.iter().any(|(n, _)| *n == p.name) {
                continue;
            }
            let line = match self.spec_lines.iter().find(|(n, _)| *n == p.name) {
                Some((_, l)) => l,
                None => self
                    .racing_line
                    .as_ref()
                    .expect("racing line attached before enable_pit_lane"),
            };
            let trajectory = Trajectory::derived(
                line.trajectory(),
                &self.track,
                TrajectoryKind::PitIn,
                |s, t0| {
                    let w = def.lane_weight(s, length);
                    if w == 0.0 {
                        t0
                    } else {
                        t0 + w * (def.lane_t - t0)
                    }
                },
            );
            let corridor = line.corridor().widened(|s| def.left_bound(s, length));
            let envelope = PerformanceEnvelope::from_params(p);
            let step = line.step_m();
            let speed = SpeedProfile::generate_capped_with_condition(
                &trajectory,
                &self.track,
                &envelope,
                step,
                &cap,
                self.surface_condition,
            );
            let family = self.consumables.map(|_| {
                ProfileFamily::generate_with_condition(
                    &trajectory,
                    &self.track,
                    &envelope,
                    step,
                    &default_grip_grid(),
                    &default_mass_grid(envelope.mass_kg, p.fuel.capacity_kg),
                    Some(&cap),
                    self.surface_condition,
                )
            });
            self.pit_lines.push((
                p.name.clone(),
                PitLine {
                    corridor,
                    trajectory,
                    speed,
                    family,
                },
            ));
        }
    }

    /// The marshals have cleared car `id` from the pit surface. It stays in `vehicles`, held by
    /// its race control, but takes part in no contact, no wake and no other car's perception.
    /// Writes no vehicle state. The view layer hides it.
    pub fn withdraw(&mut self, id: VehicleId) {
        if let Some(slot) = self.withdrawn.get_mut(id.0) {
            *slot = true;
        }
    }

    /// Whether car `id` has been withdrawn.
    pub fn is_withdrawn(&self, id: VehicleId) -> bool {
        self.withdrawn.get(id.0).copied().unwrap_or(false)
    }

    /// Sets or clears car `id`'s pit call. Make the call before the road and clear it after,
    /// where both lines agree. Race-control input, not an AI output (invariant 1).
    pub fn set_pit_call(&mut self, id: VehicleId, call: Option<PitInstruction>) {
        if let Some(slot) = self.pit_calls.get_mut(id.0) {
            *slot = call;
        }
    }

    /// A strategist's pace mode for car `id` (Phase 6C): a bias on the driver's own `pace`.
    /// Race-team input, not physics (invariant 1).
    pub fn set_pace_bias(&mut self, id: VehicleId, bias: f64) {
        if let Some(Some(d)) = self.drivers.get_mut(id.0) {
            d.set_pace_bias(bias);
        }
    }

    /// The car's current pit call (read-only).
    pub fn pit_call(&self, id: VehicleId) -> Option<PitInstruction> {
        self.pit_calls.get(id.0).copied().flatten()
    }

    /// Requests a pit service for car `id`. It runs inside `Vehicle::step` (invariant 8).
    pub fn request_service(&mut self, id: VehicleId, req: ServiceRequest) {
        // A replacement must be bound to an explicit compound ID and exact requested params.
        if req.compound.is_some() {
            return;
        }
        if let Some(pending) = self
            .pending_compound_fits
            .as_mut()
            .and_then(|p| p.get_mut(id.0))
        {
            *pending = None;
        }
        if let Some(entry) = self.vehicles.get_mut(id.0) {
            entry.vehicle.request_service(req);
        }
    }

    /// Requests a compound-changing service and binds the displayed identity to the successful fit.
    /// Returns false without touching the service or ID if any part of the recipe is invalid.
    pub fn request_strategy_service(
        &mut self,
        id: VehicleId,
        req: ServiceRequest,
        compound_id: u32,
        ratio: f64,
        extra_per_lap: f64,
    ) -> bool {
        let Some(p) = req.compound else {
            return false;
        };
        let n = self.vehicles.len();
        let Some(entry) = self.vehicles.get_mut(id.0) else {
            return false;
        };
        if compound_id == 0
            || !ratio.is_finite()
            || ratio <= 0.0
            || !extra_per_lap.is_finite()
            || extra_per_lap < 0.0
            || p.validate().is_err()
            || !req.tyre_time_s.is_some_and(|t| t.is_finite() && t > 0.0)
            || !req.fit_temp_c.is_finite()
            || entry.vehicle.compound().is_none()
            || entry.vehicle.service_active()
        {
            return false;
        }
        let Some(expected_fit) = entry.vehicle.tyre_fits().checked_add(1) else {
            return false;
        };
        entry.vehicle.request_service(req);
        if !entry.vehicle.service_active() {
            return false;
        }
        let pending = self
            .pending_compound_fits
            .get_or_insert_with(|| vec![None; n]);
        pending[id.0] = Some(PendingCompoundFit {
            id: compound_id,
            expected_fit,
            params: p,
            ratio,
            extra_per_lap,
        });
        true
    }

    fn commit_compound_fits(&mut self) {
        let Some(mut pending) = self.pending_compound_fits.take() else {
            return;
        };
        for (i, fit) in pending.iter_mut().enumerate() {
            let Some(p) = *fit else {
                continue;
            };
            let entry = &self.vehicles[i];
            let count = entry.vehicle.tyre_fits();
            if count == p.expected_fit && entry.vehicle.compound() == Some(&p.params) {
                self.car_compound[i] = p.id;
                self.set_initial_compound_brief(VehicleId(i), p.ratio, p.extra_per_lap);
                *fit = None;
            } else if count >= p.expected_fit || !entry.vehicle.service_active() {
                // A stale/cancelled request cannot publish an unrelated identity.
                *fit = None;
            }
        }
        if pending.iter().any(Option::is_some) {
            self.pending_compound_fits = Some(pending);
        }
    }

    /// AI を持つ車の直近の [`Driver`]（読み出しのみ）。
    #[inline]
    pub fn driver(&self, id: VehicleId) -> Option<&Driver> {
        self.drivers.get(id.0).and_then(|d| d.as_ref())
    }

    /// Mutable access to a car's [`Driver`] for test hooks only (Phase 6A A6': the
    /// `grip-belief-override` feature's `Driver::force_g_plan`). It is not a control path: the
    /// production runtime never calls it, and it exposes no Transform/Position/Velocity.
    #[doc(hidden)]
    #[cfg(feature = "test-hooks")]
    pub fn driver_mut_for_tests(&mut self, id: VehicleId) -> Option<&mut Driver> {
        self.drivers.get_mut(id.0).and_then(|d| d.as_mut())
    }

    /// Test-only: while set, car `id`'s Driver sees no other car, so it drives its free speed
    /// with no gap law and no safety bound (`docs/overtaking-v3-step7.md` step 1). It still takes
    /// the wake and contact. Not a race feature.
    #[cfg(feature = "test-hooks")]
    pub fn set_blind_for_tests(&mut self, id: VehicleId, blind: bool) {
        if self.blind_for_tests.len() <= id.0 {
            self.blind_for_tests.resize(id.0 + 1, false);
        }
        self.blind_for_tests[id.0] = blind;
    }

    /// The engagement log (Phase 5, ADR-0009): every driver's current
    /// [`sim_driver::EngagementBelief`], derived from the read-only beliefs when
    /// called. Nothing is stored and nothing is fed back to any driver.
    pub fn engagement_log(&self) -> crate::engagement::EngagementLog {
        crate::engagement::EngagementLog::derive(self)
    }

    /// 車の目標横オフセット [m] を設定する（TASK-4-4）。シナリオ/テスト用の意図入力
    /// であり、AI 出力の直接操作ではない（Planner がこれを起点にオフセット経路の
    /// 遷移を作る。原則 1 適合）。既定は `0.0`。`id` が範囲外なら無視する。
    pub fn set_lateral_offset_target(&mut self, id: VehicleId, m: f64) {
        if let Some(slot) = self.lateral_offset_target.get_mut(id.0) {
            *slot = m;
        }
    }

    /// Credits car `id` with `laps` confirmed laps before the World's own crossing count
    /// (a mid-race start, the same credit the authority wiring uses). Race-public timing
    /// data only: it feeds the Driver observation's `laps_completed` (so a car can tell a
    /// lapped opponent) and nothing else; it does not touch `VehicleEntry::laps_completed`
    /// or the standings. Out-of-range `id` is ignored.
    pub fn set_lap_credit(&mut self, id: VehicleId, laps: u32) {
        if let Some(slot) = self.lap_credit.get_mut(id.0) {
            *slot = laps;
        }
    }

    /// Replace the entire discrete authority batch for the next Driver tick.
    /// Invalid batches clear every stored signal. Core does not infer race flags.
    pub fn set_blue_flags(
        &mut self,
        flags: &[Option<BlueFlagSignal>],
    ) -> Result<(), BlueFlagInputError> {
        let result = (|| {
            if flags.len() != self.vehicles.len() {
                return Err(BlueFlagInputError::Count);
            }
            for (i, flag) in flags.iter().enumerate() {
                if let Some(flag) = flag {
                    if flag.passer as usize >= self.vehicles.len() || flag.passer as usize == i {
                        return Err(BlueFlagInputError::Passer(i));
                    }
                    if flag.episode == 0 {
                        return Err(BlueFlagInputError::Episode(i));
                    }
                    if flag.issue_tick > flag.valid_tick || flag.valid_tick != self.sim_tick {
                        return Err(BlueFlagInputError::Tick(i));
                    }
                }
            }
            Ok(())
        })();
        match result {
            Ok(()) => self.blue_flags.copy_from_slice(flags),
            Err(_) => self.blue_flags.fill(None),
        }
        result
    }

    /// Replaces the per-car track hazard flags (indexed by `VehicleId`; an empty slice means no
    /// car is flagged) for the next Driver tick. Race-control input
    /// (`docs/stopped-car-on-track.md` 4.1); the core only passes it on to the Drivers
    /// (invariant 4). Never read by physics, so it changes no vehicle state.
    pub fn set_track_hazards(&mut self, flags: &[bool]) {
        self.track_hazards.clear();
        self.track_hazards.extend_from_slice(flags);
    }

    /// Replaces the per-car track incident flags (APP1 fix I; indexed by `VehicleId`, empty means
    /// none). For every Driver but car `c`'s own, a set `incidents[c]` reads as a set
    /// `track_hazards[c]`: the others treat the car as a known hazard (yellow zone, flagged
    /// Avoidance, pass by eye). Car `c`'s own Driver sees only the race control flag. With no
    /// incident set the observation is exactly `track_hazards`. Changes no vehicle state.
    pub fn set_track_incidents(&mut self, flags: &[bool]) {
        self.track_incidents.clear();
        if flags.iter().any(|&f| f) {
            self.track_incidents.extend_from_slice(flags);
        }
    }

    /// 空力ウェイク（TASK-4-6）を計算するか。**既定 `true`**。`false` は
    /// 回帰試験・比較用に明示する（struct 定義の doc 参照）。
    pub fn set_aero_wake_enabled(&mut self, enabled: bool) {
        self.aero_wake_enabled = enabled;
    }

    /// The slipstream's maximum drag reduction (overtaking v3 step 2, exploration). The default
    /// is the TASK-4-6 value 0.15; the downforce loss is unchanged.
    pub fn set_wake_drag_reduction(&mut self, max: f64) {
        self.wake_drag_reduction = max;
    }

    /// Contract WT1 (`docs/overtaking-inventory.md` P): the wake's lateral offset is measured from
    /// the lead's path traced back to the follower's station, not from the lead's present `t`.
    /// Default off (bitwise).
    pub fn set_wake_trail(&mut self, on: bool) {
        self.wake_trail = on;
    }

    /// Avoidance（緊急回避の横移動）を許すか。**既定 `true`**（struct 定義の doc 参照）。
    /// `false` は回帰試験・比較用のスイッチで、AI 出力の直接操作ではない。
    pub fn set_traffic_avoidance_enabled(&mut self, enabled: bool) {
        self.traffic_avoidance_enabled = enabled;
    }

    /// Whether the drivers may commit an attack. **Default `false`** (the overtaking pause,
    /// struct definition doc). Applies to every driver spawned before and after the call.
    pub fn set_attack_commits_enabled(&mut self, enabled: bool) {
        self.set_attack_options(AttackOptions::coupled(enabled));
    }

    /// Overtaking v3 G2 (`docs/overtaking-v3-g2.md`): whether a set-up attack is committed, dived and
    /// given up by the predicted ownership of the corner. **Default `false`.** Applies to current and
    /// new drivers; it acts only with the live attack options on.
    pub fn set_dive_ownership_enabled(&mut self, enabled: bool) {
        let mut options = self.attack_options;
        options.ownership = enabled;
        self.set_attack_options(options);
    }

    /// Sets overtaking controls independently for all current and future drivers.
    pub fn set_attack_options(&mut self, options: AttackOptions) {
        self.attack_options = options;
        for driver in self.drivers.iter_mut().flatten() {
            driver.set_attack_options(options);
        }
        if options.ownership {
            for i in 0..self.drivers.len() {
                self.install_dive_limits(i);
            }
        }
    }

    /// Configure only the existing matched Formula field, before lights out.
    pub fn prepare_formula_grid(&mut self, car: &VehicleParams) {
        for driver in self.drivers.iter_mut().flatten() {
            driver.prepare_formula_grid(car);
        }
    }

    /// Share the observed powertrain map in mixed standing grids without
    /// arming dry-only chassis, warm-up, line or tyre calibrations.
    pub fn prepare_observed_grid_torque(&mut self) {
        for (entry, driver) in self.vehicles.iter().zip(&mut self.drivers) {
            if let Some(driver) = driver {
                driver.prepare_observed_grid_torque(entry.vehicle.params());
            }
        }
    }

    /// Read each car's real torque map and arm staging once at spawn.
    pub fn prepare_road_grid(&mut self) {
        for (entry, driver) in self.vehicles.iter_mut().zip(&mut self.drivers) {
            if let Some(driver) = driver {
                driver.prepare_road_grid(entry.vehicle.params());
                entry.vehicle.prepare_grid_launch();
            }
        }
    }

    /// Enable the green-flag pass preparation for the current spectator drivers.
    /// The session chooses when the native desktop race should use this controller.
    pub fn set_green_pass_preparation(&mut self, enabled: bool) {
        for driver in self.drivers.iter_mut().flatten() {
            driver.experimental_green_preparation(enabled);
            // Dry releases longitudinal yielding; rain instead anticipates side room.
            driver
                .set_clear_road_release(enabled && self.surface_condition == SurfaceCondition::Dry);
            driver.set_wet_return_room(
                enabled && self.surface_condition == SurfaceCondition::LightRainWithWets,
            );
        }
    }

    /// Arm the spectator GT3 incident response. A static divider must actually be
    /// present at the stopped car's nose, independently of this opt-in.
    pub fn enable_divider_recovery(&mut self) {
        self.divider_recovery = true;
    }

    /// Enable protected retirement after a settled rollover outside the race surface.
    pub fn enable_runoff_overturn_retirement(&mut self) {
        for driver in self.drivers.iter_mut().flatten() {
            driver.enable_overturn_retirement();
        }
    }

    /// Opt the current field into bounded narrow-runoff recovery.
    pub fn set_close_runoff_escape(&mut self, enabled: bool) {
        for driver in self.drivers.iter_mut().flatten() {
            driver.set_close_runoff_escape(enabled);
        }
    }

    /// Overtaking v3 G2 Amendment 2: gives car `i` the baked dive limits of its track, spec, tyre and line.
    /// A car without an entry (a hash mismatch) is recorded in [`World::dive_limit_errors`] and dives with
    /// 1.00 in every zone.
    fn install_dive_limits(&mut self, i: usize) {
        if self.baked_dive_bonus_disabled {
            // Do not use the legacy model's baked bonus on a car with different brakes.
            if let Some(Some(driver)) = self.drivers.get_mut(i) {
                driver.set_dive_limits(sim_driver::DiveLimits::default());
            }
            return;
        }
        if self.drivers.get(i).is_none_or(|d| d.is_none()) {
            return;
        }
        let line = match self.car_line.get(i).copied().flatten() {
            Some(k) => Some(&self.spec_lines[k].1),
            None => self.racing_line.as_ref(),
        };
        let Some(line) = line else { return };
        let limits = match crate::dive_limits(
            &self.track,
            self.vehicles[i].vehicle.params(),
            self.combined_slip,
            line,
        ) {
            Ok(l) => l,
            Err(e) => {
                self.dive_limit_errors.push(e);
                sim_driver::DiveLimits::default()
            }
        };
        if let Some(d) = self.drivers[i].as_mut() {
            d.set_dive_limits(limits);
        }
    }

    /// The baked dive limits no car could be given (empty when every car has its table): a hash mismatch of
    /// the track, spec, tyre or line. Meant for harnesses to assert on.
    pub fn dive_limit_errors(&self) -> &[String] {
        &self.dive_limit_errors
    }

    /// Enables S1-S4 for an opt-in evaluation. Call before attaching lines and spawning.
    pub fn enable_overtaking_foundation(&mut self) {
        self.set_similarity_tyre_enabled(true);
        self.set_line_tracking_enabled(true);
        self.set_optimal_lines_enabled(true);
        self.set_flat_out_straights_enabled(true);
        self.set_pit_return_check_enabled(true);
    }

    /// Overtaking v3 S1 (`docs/overtaking-v3-s1.md`): the tyres combine drive and side slip by
    /// similarity, for every vehicle present and spawned later. **Default `false`** (bitwise the
    /// behaviour before).
    pub fn set_similarity_tyre_enabled(&mut self, enabled: bool) {
        self.combined_slip = if enabled {
            CombinedSlip::Similarity
        } else {
            CombinedSlip::Scaled
        };
        for e in &mut self.vehicles {
            e.vehicle.set_combined_slip(self.combined_slip);
        }
        if self.attack_options.ownership {
            for i in 0..self.drivers.len() {
                self.install_dive_limits(i);
            }
        }
        self.refresh_handling();
    }

    /// Overtaking v3 S2 (`docs/overtaking-v3-s2.md`): every driver follows its line by the steady
    /// handling measured for its spec. **Default `false`** (bitwise the behaviour before). The map of
    /// a spec is measured once per process (about 0.3 s). Meant for the S1 tyre.
    pub fn set_line_tracking_enabled(&mut self, enabled: bool) {
        self.line_tracking_enabled = enabled;
        self.refresh_handling();
    }

    fn refresh_handling(&mut self) {
        for (e, d) in self.vehicles.iter().zip(&mut self.drivers) {
            if let Some(d) = d {
                d.set_handling(if self.line_tracking_enabled {
                    Some(handling_of(&forecast_params(
                        e.vehicle.params(),
                        self.surface_condition,
                        self.track.asphalt_grip(),
                    )))
                } else {
                    None
                });
            }
        }
    }

    /// Overtaking v3 step 1 (`docs/overtaking-v3-step1.md` section 5): Pressure held by the
    /// normal-law evidence, paused by suppression, with the braking-zone gap floor, for every
    /// driver. **Default `true`** since run 4 (`docs/overtaking-v3-step1.md` 5.8); `false` is
    /// bitwise the behaviour before it. Applies to drivers spawned before and after the call.
    pub fn set_pressure_hold_enabled(&mut self, enabled: bool) {
        self.pressure_hold_enabled = enabled;
        for d in self.drivers.iter_mut().flatten() {
            d.set_pressure_hold_enabled(enabled);
        }
    }

    /// Contract M2 (`docs/overtaking-inventory.md` G): a car ahead latched only for hard braking
    /// or slowness that still moves is a slow car, not a breakdown. Default `false` (bitwise).
    /// Applies to drivers spawned before and after the call.
    pub fn set_mistake_not_breakdown(&mut self, on: bool) {
        self.mistake_not_breakdown = on;
        for d in self.drivers.iter_mut().flatten() {
            d.set_mistake_not_breakdown(on);
        }
    }

    /// Contract M3b (`docs/overtaking-inventory.md` I): 0 off (bitwise), 1 the detector "the car
    /// ahead is losing time" only, 2 the detector and the pull-out. Applies to drivers spawned
    /// before and after the call.
    pub fn set_loss_mode(&mut self, mode: u8) {
        self.loss_mode = mode;
        for d in self.drivers.iter_mut().flatten() {
            d.set_loss_mode(mode);
        }
    }

    /// Late-brake contract LB1 (`docs/overtaking-inventory.md` J): 0 the A2 late braking
    /// (default, bitwise), 1 the hot entry (a misjudged braking point and the scrub it forces).
    /// Applies to drivers spawned before and after the call.
    pub fn set_late_brake_mode(&mut self, mode: u8) {
        self.late_brake_mode = mode;
        for d in self.drivers.iter_mut().flatten() {
            d.set_late_brake_mode(mode);
        }
    }

    /// Contract PL1 (`docs/overtaking-inventory.md` N): a flat-out kink counts as power-limited
    /// (full throttle, the slipstream target and gap), judged by the grip instead of the curvature.
    /// Default off (bitwise). Applies to drivers spawned before and after the call.
    pub fn set_power_limited_by_grip(&mut self, on: bool) {
        self.pl_by_grip = on;
        for d in self.drivers.iter_mut().flatten() {
            d.set_power_limited_by_grip(on);
        }
    }

    /// Contract AA1 (`docs/overtaking-inventory.md` X): an aborting attacker that is entirely
    /// ahead of its opponent gets no drop-behind cap (the cap held both cars to a standstill).
    /// Default off (bitwise). Applies to drivers spawned before and after the call.
    pub fn set_abort_ahead_free(&mut self, on: bool) {
        self.abort_ahead_free = on;
        for d in self.drivers.iter_mut().flatten() {
            d.set_abort_ahead_free(on);
        }
    }

    /// Contract AO1 (`docs/overtaking-inventory.md` Y): with ownership on, a plain attack commit
    /// (dive window or straight) passes the set-up's Position check and runs the ownership logic
    /// (Go, the dive, the give-up); a No-Go ends it at once. Default off (bitwise). Applies to
    /// drivers spawned before and after the call.
    pub fn set_attack_ownership(&mut self, on: bool) {
        self.attack_own = on;
        for d in self.drivers.iter_mut().flatten() {
            d.set_attack_ownership(on);
        }
    }

    /// Contract MJ1 (`docs/overtaking-inventory.md` Z2): a meet that jumped earlier than the last
    /// evaluation's does not give up a Go. Default off (bitwise); applies to existing and later drivers.
    pub fn set_meet_jump_guard(&mut self, on: bool) {
        self.meet_jump_guard = on;
        for d in self.drivers.iter_mut().flatten() {
            d.set_meet_jump_guard(on);
        }
    }

    /// Contract DI1-B (`docs/overtaking-v3-realistic.md`): a dive Go takes the inside line at the
    /// ownership window's entry and holds it to the apex. Default off (bitwise); applies to
    /// existing and later drivers.
    pub fn set_dive_inside_hold(&mut self, on: bool) {
        self.dive_inside_hold = on;
        for d in self.drivers.iter_mut().flatten() {
            d.set_dive_inside_hold(on);
        }
    }

    /// Contract OK1 (`docs/overtaking-v3-realistic.md`): the mirror braking factor of the lead in
    /// the attacker's ownership prediction (`None`: `K_C`, bitwise as before). Applies to
    /// existing and later drivers.
    pub fn set_own_lead_kb(&mut self, kb: Option<f64>) {
        self.own_lead_kb = kb;
        for d in self.drivers.iter_mut().flatten() {
            d.set_own_lead_kb(kb);
        }
    }

    /// Safety bound contract C-d1/C-d2 (`docs/overtaking-v3-realistic.md`): the following-gap
    /// corrections of the safety bound, delay (`dr`) and geometry (`geom`). Default off (bitwise);
    /// applies to existing and later drivers.
    pub fn set_follow_gap_fix(&mut self, dr: bool, geom: bool) {
        self.follow_gap_fix = (dr, geom);
        for d in self.drivers.iter_mut().flatten() {
            d.set_follow_gap_fix(dr, geom);
        }
    }

    /// APP1 fix S (`Driver::set_start_lanes`): each car holds its grid lane and follows at the
    /// minimum gap from the start until near the first corner. Default off (bitwise); set before
    /// the first step (applies to existing and later drivers).
    pub fn set_start_lanes(&mut self, on: bool) {
        self.start_lanes = on;
        for d in self.drivers.iter_mut().flatten() {
            d.set_start_lanes(on);
        }
    }

    /// Racecraft v2 (`docs/driving/DESIGN-CONTRACT.md`): the drivers compare their lateral options
    /// among other cars. `false` (default) is bitwise the previous behaviour. Applies to existing
    /// and later drivers.
    pub fn set_racecraft_v2(&mut self, on: bool) {
        self.set_racecraft_parts(if on { u32::MAX } else { 0 });
    }

    /// Enable the personalized battle policy for the completed grid. Called by the session
    /// only after all drivers are spawned; it changes neither their models nor the physical state.
    pub fn enable_persona_battle_for_grid(&mut self) {
        for driver in self.drivers.iter_mut().flatten() {
            driver.set_persona_battle(true);
        }
    }

    /// Car `id` has taken the chequered flag. Only racecraft v2 reads it (it stops racing).
    pub fn note_race_over(&mut self, id: VehicleId) {
        if let Some(Some(d)) = self.drivers.get_mut(id.0) {
            d.note_race_over();
        }
    }

    /// Test hook: only some parts of racecraft v2.
    #[doc(hidden)]
    pub fn set_racecraft_parts(&mut self, parts: u32) {
        self.racecraft_parts = parts;
        for d in self.drivers.iter_mut().flatten() {
            d.set_racecraft_parts(parts);
        }
    }

    /// A1 (`docs/attack-defence-contract.md`): the follower's look. 0 off (bitwise), 1 evaluate and record
    /// only, 2 on. Applies to existing and later drivers.
    pub fn set_tow_look(&mut self, mode: u8) {
        self.tow_look = mode;
        for d in self.drivers.iter_mut().flatten() {
            d.set_tow_look(mode);
        }
    }

    /// Contract AF1 (`docs/overtaking-v3-realistic.md`): the abort-feasible closing cap before a
    /// committed Go. Default off (bitwise); applies to existing and later drivers.
    pub fn set_abort_feasible(&mut self, on: bool) {
        self.abort_feasible = on;
        for d in self.drivers.iter_mut().flatten() {
            d.set_abort_feasible(on);
        }
    }

    /// Contract F2-T3' (`docs/overtaking-v3-realistic.md`): the set-up pull-out is against the lead's
    /// lateral position. Default off (bitwise); applies to existing and later drivers.
    pub fn set_setup_lead_relative(&mut self, on: bool) {
        self.setup_lead_relative = on;
        for d in self.drivers.iter_mut().flatten() {
            d.set_setup_lead_relative(on);
        }
    }

    /// Contract F1 (`docs/overtaking-v3-realistic.md`): the set-up's heavy-zone drop is measured to the
    /// zone's apex. Default off (bitwise); applies to existing and later drivers.
    pub fn set_setup_apex_end(&mut self, on: bool) {
        self.setup_apex_end = on;
        for d in self.drivers.iter_mut().flatten() {
            d.set_setup_apex_end(on);
        }
    }

    /// Contract BP1 (`docs/overtaking-v3-realistic.md`): no out-braking before a Go. Default off
    /// (bitwise); applies to existing and later drivers.
    pub fn set_brake_with_lead(&mut self, on: bool) {
        self.brake_with_lead = on;
        for d in self.drivers.iter_mut().flatten() {
            d.set_brake_with_lead(on);
        }
    }

    /// Contract OV1 (`docs/overtaking-v3-realistic.md`): the hard speed bound at the pedals and the
    /// overlap exit on a lateral threat. Default off (bitwise); applies to existing and later drivers.
    pub fn set_overlap_track(&mut self, on: bool) {
        self.overlap_track = on;
        for d in self.drivers.iter_mut().flatten() {
            d.set_overlap_track(on);
        }
    }

    /// Contract OK2' (`docs/overtaking-v3-realistic.md`): in the attacker's ownership prediction,
    /// (a') extrapolate the perceived lead over the perception delay, (b) pace 1.0. Default off
    /// (bitwise); applies to existing and later drivers.
    pub fn set_own_pred_fix(&mut self, extrap: bool, pace_one: bool) {
        self.own_pred_fix = (extrap, pace_one);
        for d in self.drivers.iter_mut().flatten() {
            d.set_own_pred_fix(extrap, pace_one);
        }
    }

    /// Telemetry only: the give-up counterfactual of the ownership prediction. Default off;
    /// applies to existing and later drivers.
    pub fn set_own_cf(&mut self, on: bool) {
        self.own_cf = on;
        for d in self.drivers.iter_mut().flatten() {
            d.set_own_cf(on);
        }
    }

    /// Contract MM1 (`docs/overtaking-inventory.md` Z): the attacker's ownership meet needs the
    /// paths `MEET_MARGIN_M` inside `reach`. Default off (bitwise); applies to existing and later drivers.
    pub fn set_meet_margin(&mut self, on: bool) {
        self.meet_margin = on;
        for d in self.drivers.iter_mut().flatten() {
            d.set_meet_margin(on);
        }
    }

    /// Contract AA2 (`docs/overtaking-inventory.md` Y): an aborting attacker whose nose is ahead
    /// of its opponent (`ds < 0`) gets no drop-behind cap (the half-overlapped standstill).
    /// Default off (bitwise). Applies to drivers spawned before and after the call.

    pub fn set_abort_nose_ahead_free(&mut self, on: bool) {
        self.abort_nose_ahead_free = on;
        for d in self.drivers.iter_mut().flatten() {
            d.set_abort_nose_ahead_free(on);
        }
    }

    /// Contract HW1 (`docs/overtaking-inventory.md` L): a hot entry (LB1 mode 1) runs wide, and
    /// the ownership prediction reads a lead above the reference profile as running wide.
    /// Default off (bitwise). Applies to drivers spawned before and after the call.
    pub fn set_hot_wide(&mut self, on: bool) {
        self.hot_wide = on;
        for d in self.drivers.iter_mut().flatten() {
            d.set_hot_wide(on);
        }
    }

    /// Contract M1 (`docs/overtaking-inventory.md` F): a corner mistake's size grows with the
    /// pressure from behind, `1 + k * pressure_level`. Default 0 (bitwise the behaviour before).
    /// Applies to drivers spawned before and after the call.
    pub fn set_mistake_press_size(&mut self, k: f64) {
        self.mistake_press_size_k = k;
        for d in self.drivers.iter_mut().flatten() {
            d.set_mistake_press_size(k);
        }
    }

    /// Overtaking v3 A2 (`docs/overtaking-v3-step5.md`): corner mistakes of realistic size for
    /// every driver. Default `false`; `false` is bitwise the behaviour before. Applies to drivers
    /// spawned before and after the call.
    pub fn set_corner_mistakes_enabled(&mut self, enabled: bool) {
        self.corner_mistakes_enabled = enabled;
        for d in self.drivers.iter_mut().flatten() {
            d.set_corner_mistakes_enabled(enabled);
        }
    }

    /// Overtaking v3 A1 race run (P6, `docs/overtaking-v3-step4.md`): every driver's gap law
    /// also holds in an avoidance with no lateral target (braking only). **Default `true`**;
    /// `false` is bitwise the behaviour before. Applies to drivers spawned before and after.
    pub fn set_gap_law_braking_avoidance_enabled(&mut self, enabled: bool) {
        self.gap_law_braking_avoidance = enabled;
        for d in self.drivers.iter_mut().flatten() {
            d.set_gap_law_braking_avoidance_enabled(enabled);
        }
    }

    /// Overtaking v3 F1 (`docs/overtaking-v3-step7.md` 6): every driver is flat out where the car
    /// is power-limited. Default `false`; `false` is bitwise the behaviour before. Applies to
    /// drivers spawned before and after the call.
    pub fn set_flat_out_straights_enabled(&mut self, enabled: bool) {
        self.flat_out_straights_enabled = enabled;
        for d in self.drivers.iter_mut().flatten() {
            d.set_flat_out_straights_enabled(enabled);
        }
    }

    /// `Driver::set_pit_call_keeps_room` for every car on the grid, after they have spawned.
    /// Without the call nothing changes (bitwise).
    pub fn use_road_share_until_pit_entry_for_field(&mut self) {
        for d in self.drivers.iter_mut().flatten() {
            d.set_pit_call_keeps_room(true);
        }
    }

    /// Select brisk tyre-only bay pace after the entire race grid has spawned.
    pub fn use_brisk_pit_service_for_field(&mut self) {
        for d in self.drivers.iter_mut().flatten() {
            d.set_brisk_pit_service(true);
        }
    }

    /// Overtaking v3 S4 (F1b, `docs/overtaking-v3-s4.md`): the pit-exit return waits while a car
    /// is alongside or closing. Default `false` (bitwise the behaviour before); applies to drivers
    /// spawned before and after the call.
    pub fn set_pit_return_check_enabled(&mut self, enabled: bool) {
        self.pit_return_check_enabled = enabled;
        for d in self.drivers.iter_mut().flatten() {
            d.set_pit_return_check_enabled(enabled);
        }
    }

    /// Overtaking v3 A1 (`docs/overtaking-v3-step4.md`): tyre management and reading the wear
    /// in every driver's grip belief. **Default `true`** (the user accepted run a1d, 2026-11-21); `false` is
    /// bitwise the behaviour before.
    /// Applies to drivers spawned before and after the call.
    pub fn set_tyre_skill_enabled(&mut self, enabled: bool) {
        self.tyre_skill_enabled = enabled;
        for d in self.drivers.iter_mut().flatten() {
            d.set_tyre_skill_enabled(enabled);
        }
    }

    /// 直近 tick でその車へ実際に渡した `AeroWake`（TASK-4-6）。1 tick も
    /// 進めていなければ `None`。読み出し専用。
    #[inline]
    pub fn aero_wake(&self, id: VehicleId) -> Option<sim_vehicle::AeroWake> {
        if self.tick == 0 {
            return None;
        }
        self.last_aero_wakes.get(id.0).copied()
    }

    /// トラック局所座標で車両を配置する（AI なし・静的つり合いの車高）。
    ///
    /// `start_s` は [`Track::wrap_s`] で正規化される。ヨーはセンターラインの
    /// 接線（`+s` 方向）から導く。車両は静止状態で構築される。
    pub fn spawn(
        &mut self,
        params: VehicleParams,
        start_s: f64,
        start_t: f64,
    ) -> Result<VehicleId, WorldError> {
        let (vehicle, coord) = self.build_vehicle(params, start_s, start_t)?;
        Ok(self.push_entry(vehicle, coord, None))
    }

    /// AI 付きで車両を配置する。
    ///
    /// `rng` は「この個体の」Driver 系列（`crate::rng::driver_rng` で用意する）。
    /// [`World::attach_racing_line`] 未実施なら [`WorldError::NoRacingLine`]。
    /// `model` の検証に失敗したら [`WorldError::Driver`]。
    pub fn spawn_with_driver(
        &mut self,
        params: VehicleParams,
        start_s: f64,
        start_t: f64,
        model: DriverModel,
        rng: Rng,
    ) -> Result<VehicleId, WorldError> {
        let spec_line = self.spec_lines.iter().position(|(n, _)| *n == params.name);
        let pit_line = self.pit_lines.iter().position(|(n, _)| *n == params.name);
        if self.racing_line.is_none() && spec_line.is_none() {
            return Err(WorldError::NoRacingLine);
        }
        // Driver::new は PerformanceEnvelope / Controller に params を要するので先に複製する。
        let mut forecast =
            forecast_params(&params, self.surface_condition, self.track.asphalt_grip());
        if let Some(grip) = self.spectator_planning_grip {
            forecast.to_mut().tyre.mu0 *= grip;
        }
        let mut driver = Driver::new(model, &forecast, rng)?;
        // Phase 6A-4: the series' published compound data the grip belief is built from
        // (consumables on only; a driver without it stays on the reference profile).
        if let Some(p) = self.consumables.and_then(|c| c.compound) {
            driver.set_compound_brief(Some(CompoundBrief::from_series(&p)));
        }
        // Phase 6A-3: the spec's family inputs, taken before `params` moves (consumables on only).
        let family_spec = self.consumables.map(|_| {
            let mut envelope = PerformanceEnvelope::from_params(&params);
            if let Some(grip) = self.spectator_planning_grip {
                envelope.mu *= grip;
            }
            (params.name.clone(), envelope, params.fuel.capacity_kg)
        });
        let (vehicle, coord) = self.build_vehicle(params, start_s, start_t)?;
        let id = self.push_entry(vehicle, coord, Some(driver));
        self.car_line[id.0] = spec_line;
        self.car_pit_line[id.0] = pit_line;
        if self.attack_options.ownership {
            self.install_dive_limits(id.0);
        }
        if let Some((name, envelope, capacity_kg)) = family_spec {
            self.car_family[id.0] =
                Some(self.ensure_family(name, &envelope, capacity_kg, spec_line));
        }
        Ok(id)
    }

    /// Index of the cached `ProfileFamily` for `name`, generating it once from the spec's
    /// racing line (`spec_line`, else the default line) if absent (ADR-0010 style cache).
    fn ensure_family(
        &mut self,
        name: String,
        envelope: &PerformanceEnvelope,
        capacity_kg: f64,
        spec_line: Option<usize>,
    ) -> usize {
        if let Some(k) = self.families.iter().position(|(n, _)| *n == name) {
            return k;
        }
        let line = match spec_line {
            Some(k) => &self.spec_lines[k].1,
            None => self
                .racing_line
                .as_ref()
                .expect("racing line present when a driver exists"),
        };
        let family = ProfileFamily::generate_with_condition(
            line.trajectory(),
            &self.track,
            envelope,
            line.step_m(),
            &sim_line::default_grip_grid(),
            &default_mass_grid(envelope.mass_kg, capacity_kg),
            None,
            self.surface_condition,
        );
        self.families.push((name, family));
        self.families.len() - 1
    }

    /// [`World::spawn_with_driver`] with an initial forward speed [m/s] (a rolling start; the
    /// wheels are initialised rolling, see `Vehicle::new_with_velocity`). For harnesses that need
    /// a stated release state; `0.0` is exactly [`World::spawn_with_driver`].
    pub fn spawn_with_driver_rolling(
        &mut self,
        params: VehicleParams,
        start_s: f64,
        start_t: f64,
        model: DriverModel,
        rng: Rng,
        speed: f64,
    ) -> Result<VehicleId, WorldError> {
        self.spawn_with_driver_rolling_heading(params, start_s, start_t, model, rng, speed, 0.0)
    }

    /// [`World::spawn_with_driver_rolling`] with the car (and its velocity) turned `yaw_offset`
    /// [rad] from the track's heading (positive to the left, `+t`): a car placed on a line that
    /// crosses the track starts along that line. `0.0` is exactly the plain rolling spawn.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_with_driver_rolling_heading(
        &mut self,
        params: VehicleParams,
        start_s: f64,
        start_t: f64,
        model: DriverModel,
        rng: Rng,
        speed: f64,
        yaw_offset: f64,
    ) -> Result<VehicleId, WorldError> {
        let id = self.spawn_with_driver(params, start_s, start_t, model, rng)?;
        if speed != 0.0 {
            let entry = &mut self.vehicles[id.0];
            let state = entry.vehicle.state();
            let yaw = if yaw_offset == 0.0 {
                state.yaw()
            } else {
                state.yaw() + yaw_offset
            };
            let position = state.position;
            let forward = Vec3::new(yaw.dcos(), 0.0, -yaw.dsin());
            let params = entry.vehicle.params().clone();
            entry.vehicle = match self.consumables {
                None => Vehicle::new_with_velocity(params, position, yaw, forward * speed)?,
                Some(c) => Vehicle::new_with_init(
                    params,
                    position,
                    yaw,
                    forward * speed,
                    c.vehicle_init(),
                )?,
            };
        }
        Ok(id)
    }

    /// スポーン座標を検証し、静的つり合いの車高で [`Vehicle`] を構築する。
    fn build_vehicle(
        &self,
        params: VehicleParams,
        start_s: f64,
        start_t: f64,
    ) -> Result<(Vehicle, TrackCoord), WorldError> {
        if !start_s.is_finite() {
            return Err(WorldError::InvalidSpawn {
                field: "start_s",
                value: start_s,
            });
        }
        if !start_t.is_finite() {
            return Err(WorldError::InvalidSpawn {
                field: "start_t",
                value: start_t,
            });
        }

        let s = self.track.wrap_s(start_s);
        let frame = self.track.frame_at(s);

        // 重心のワールド座標。路面点（position + lateral*t、banking は lateral.y に内包）
        // から鉛直に cg_height だけ持ち上げる。こう置くと初 step で各輪の縮み量が
        // ちょうど static_compression になり、偽の過渡が出ない（sim-vehicle の
        // wheel_mount_local が静的つり合いを幾何で作り込んでいるため）。
        let surface = frame.position + frame.lateral * start_t;
        let position = surface + Vec3::Y * params.mass.cg_height;

        // ヨーは接線の水平成分から。VehicleState::yaw() と同じ式。
        let yaw = (-frame.tangent.z).datan2(frame.tangent.x);

        let vehicle = match self.consumables {
            None => Vehicle::new(params, position, yaw)?,
            Some(c) => Vehicle::new_with_init(params, position, yaw, Vec3::ZERO, c.vehicle_init())?,
        };
        Ok((vehicle, TrackCoord::new(s, start_t)))
    }

    /// 構築済みの [`Vehicle`] と Driver を並行列へ追加する。
    fn push_entry(
        &mut self,
        vehicle: Vehicle,
        coord: TrackCoord,
        mut driver: Option<Driver>,
    ) -> VehicleId {
        if let Some(d) = driver.as_mut() {
            d.set_attack_options(self.attack_options);
            d.set_pressure_hold_enabled(self.pressure_hold_enabled);
            d.set_tyre_skill_enabled(self.tyre_skill_enabled);
            d.set_flat_out_straights_enabled(self.flat_out_straights_enabled);
            d.set_pit_return_check_enabled(self.pit_return_check_enabled);
            d.set_gap_law_braking_avoidance_enabled(self.gap_law_braking_avoidance);
            d.set_corner_mistakes_enabled(self.corner_mistakes_enabled);
            d.set_mistake_press_size(self.mistake_press_size_k);
            d.set_mistake_not_breakdown(self.mistake_not_breakdown);
            d.set_loss_mode(self.loss_mode);
            d.set_late_brake_mode(self.late_brake_mode);
            d.set_hot_wide(self.hot_wide);
            d.set_power_limited_by_grip(self.pl_by_grip);
            d.set_abort_ahead_free(self.abort_ahead_free);
            d.set_attack_ownership(self.attack_own);
            d.set_abort_nose_ahead_free(self.abort_nose_ahead_free);
            d.set_meet_margin(self.meet_margin);
            d.set_meet_jump_guard(self.meet_jump_guard);
            d.set_dive_inside_hold(self.dive_inside_hold);
            d.set_own_lead_kb(self.own_lead_kb);
            d.set_own_pred_fix(self.own_pred_fix.0, self.own_pred_fix.1);
            d.set_own_cf(self.own_cf);
            d.set_follow_gap_fix(self.follow_gap_fix.0, self.follow_gap_fix.1);
            if self.start_lanes {
                d.set_start_lanes(true);
            }
            if self.racecraft_parts != 0 {
                d.set_racecraft_parts(self.racecraft_parts);
            }
            if self.tow_look != 0 {
                d.set_tow_look(self.tow_look);
            }
            d.set_overlap_track(self.overlap_track);
            d.set_abort_feasible(self.abort_feasible);
            d.set_brake_with_lead(self.brake_with_lead);
            d.set_setup_apex_end(self.setup_apex_end);
            d.set_setup_lead_relative(self.setup_lead_relative);
        }
        let mut vehicle = vehicle;
        if self.combined_slip == CombinedSlip::Similarity {
            vehicle.set_combined_slip(self.combined_slip);
        }
        if self.line_tracking_enabled {
            if let Some(d) = driver.as_mut() {
                d.set_handling(Some(handling_of(&forecast_params(
                    vehicle.params(),
                    self.surface_condition,
                    self.track.asphalt_grip(),
                ))));
            }
        }
        let id = VehicleId(self.vehicles.len());
        self.vehicles.push(VehicleEntry {
            vehicle,
            coord,
            laps_completed: 0,
            line_count: LineCounter::default(),
            last_crossing: LapCrossing::None,
        });
        self.drivers.push(driver);
        self.car_line.push(None);
        self.car_family.push(None);
        self.car_pit_line.push(None);
        self.pit_calls.push(None);
        self.withdrawn.push(false);
        self.tyre_fit.push((0, 0));
        self.dash_held.push(None);
        self.car_compound
            .push(self.consumables.map_or(0, |c| c.compound_id));
        self.blue_flags.push(None);
        self.lap_credit.push(0);
        self.lateral_offset_target.push(0.0);
        self.last_aero_wakes.push(sim_vehicle::AeroWake::NEUTRAL);
        id
    }

    /// 1 物理 tick 進める。`inputs[i]` が [`VehicleId`]`(i)` に対応する。
    ///
    /// `dt` は [`sim_vehicle::PHYSICS_DT`] 固定で、引数に取らない。
    /// `inputs` が車両数より短ければ、足りない分は [`ControlInput::default`]。
    ///
    /// 1 台ぶんの順序は固定（決定性のため変えない）:
    /// ヒント更新 → [`Vehicle::step_with_wake`] → `world_to_track` で `coord` 更新
    /// → [`detect_lap_crossing`] → ラップ加算。
    pub fn step(&mut self, inputs: &[ControlInput]) {
        self.step_observed(inputs, &mut |_, _, _, _| {});
    }

    fn step_observed<F>(&mut self, inputs: &[ControlInput], observer: &mut F)
    where
        F: FnMut(u64, &Track, &[VehicleEntry], &[sim_vehicle::AeroWake]),
    {
        if self.contact_capture.as_ref().is_some_and(|c| c.mismatch) {
            return;
        }
        // track と vehicles を分離して借りる（TrackGround が &track を持つ間に
        // vehicles を可変で回すため）。
        let World {
            track,
            vehicles,
            aero_wake_enabled,
            wake_drag_reduction,
            wake_trail,
            last_aero_wakes,
            last_vehicle_contact,
            contact_capture,
            #[cfg(feature = "test-hooks")]
            battle_contact_samples,
            contact_consequence,
            tick,
            withdrawn,
            step_pool,
            venue_walls,
            venue_surfaces,
            ..
        } = self;

        let walls = venue_walls
            .as_ref()
            .map(|walls| walls as &dyn sim_vehicle::contact::ChassisConstraint);
        let surfaces = venue_surfaces.as_ref();

        // 車車間接触（TASK-3-7b）。前 tick 終了時点の位置・速度から今 tick 分を
        // まとめて計算する（`docs/phase-3-contact.md` §1・§5）。車が 1 台以下なら
        // 空スライスのみで、既存の単独走行経路とビット単位で不変。
        let observe_pair = |a, b, force| {
            #[cfg(feature = "test-hooks")]
            if let Some(samples) = battle_contact_samples.as_mut() {
                samples.push((*tick, a, b, force));
            }
            #[cfg(not(feature = "test-hooks"))]
            let _ = (a, b, force);
        };
        let external_forces = crate::prof::time(crate::prof::Slot::Contact, || {
            if let Some(loss) = contact_consequence.as_mut() {
                loss.resize(vehicles.len(), 0.0);
                loss.fill(0.0);
                let forces = if let Some(capture) = contact_capture.as_mut().filter(|c| c.armed) {
                    crate::contact::compute_external_forces_with_pairs_observed(
                        track,
                        vehicles,
                        withdrawn,
                        Some(loss),
                        &mut capture.scratch,
                        observe_pair,
                    )
                    .expect("contact capacity reserved before simulation tick")
                } else {
                    crate::contact::compute_external_forces_pairs(
                        track,
                        vehicles,
                        withdrawn,
                        Some(loss),
                        observe_pair,
                    )
                };
                for (entry, &target) in vehicles.iter_mut().zip(loss.iter()) {
                    if target > 0.0 {
                        entry.vehicle.record_contact_power_loss(target);
                    }
                }
                forces
            } else {
                if let Some(capture) = contact_capture.as_mut().filter(|c| c.armed) {
                    crate::contact::compute_external_forces_with_pairs_observed(
                        track,
                        vehicles,
                        withdrawn,
                        None,
                        &mut capture.scratch,
                        observe_pair,
                    )
                    .expect("contact capacity reserved before simulation tick")
                } else {
                    crate::contact::compute_external_forces_pairs(
                        track,
                        vehicles,
                        withdrawn,
                        None,
                        observe_pair,
                    )
                }
            }
        });
        last_vehicle_contact.resize(vehicles.len(), None);
        for (latest, contacts) in last_vehicle_contact.iter_mut().zip(&external_forces) {
            *latest = contacts.iter().copied().max_by(|a, b| {
                a.force
                    .length_squared()
                    .total_cmp(&b.force.length_squared())
            });
        }
        if let Some(capture) = contact_capture.as_mut().filter(|c| c.armed) {
            if capture.scratch.iter().any(|p| {
                p.force_n.to_bits() != p.wrench_a.force.length().to_bits()
                    || p.force_n.to_bits() != p.wrench_b.force.length().to_bits()
            }) {
                capture.mismatch = true;
                return;
            }
            for (car, actual) in last_vehicle_contact.iter().enumerate() {
                let recorded = capture
                    .scratch
                    .iter()
                    .filter_map(|p| {
                        if p.a == car {
                            Some(p.wrench_a)
                        } else if p.b == car {
                            Some(p.wrench_b)
                        } else {
                            None
                        }
                    })
                    .max_by(|a, b| {
                        a.force
                            .length_squared()
                            .total_cmp(&b.force.length_squared())
                    });
                let equal = match (*actual, recorded) {
                    (None, None) => true,
                    (Some(a), Some(b)) => [
                        a.force.x, a.force.y, a.force.z, a.point.x, a.point.y, a.point.z,
                    ]
                    .into_iter()
                    .zip([
                        b.force.x, b.force.y, b.force.z, b.point.x, b.point.y, b.point.z,
                    ])
                    .all(|(x, y)| x.to_bits() == y.to_bits()),
                    _ => false,
                };
                if !equal {
                    capture.mismatch = true;
                    return;
                }
            }
            capture
                .samples
                .extend(
                    capture
                        .scratch
                        .iter()
                        .copied()
                        .map(|pair| crate::ContactSubstep {
                            substep: capture.substep,
                            pair,
                        }),
                );
            capture.substep += 1;
        }

        // 空力ウェイク（TASK-4-6）。接触外力と同じく tick 先頭のスナップショットから
        // 全車ぶんを一括計算し、車ループ内で逐次更新しない（決定性・処理順非依存）。
        *last_aero_wakes = if *aero_wake_enabled {
            crate::prof::time(crate::prof::Slot::Wake, || {
                crate::wake::compute_aero_wakes_masked(
                    track,
                    vehicles,
                    withdrawn,
                    *wake_drag_reduction,
                    *wake_trail,
                )
            })
        } else {
            vec![sim_vehicle::AeroWake::NEUTRAL; vehicles.len()]
        };

        observer(*tick, track, vehicles, last_aero_wakes);

        if let Some(pool) = step_pool.as_ref() {
            // docs/sim-speedup.md section 9: car `i` reads its own entry, `inputs[i]` and the
            // tick-start forces and wakes computed above, and writes only `vehicles[i]`; the
            // serial loop below gives each car the same ground (a fresh hint of its own `s`).
            let track: &Track = track;
            let external_forces = &external_forces;
            let wakes: &[sim_vehicle::AeroWake] = last_aero_wakes;
            let n = vehicles.len();
            debug_assert_eq!(n, external_forces.len());
            pool.run_slots(vehicles, &|i, entry| {
                let input = inputs.get(i).copied().unwrap_or_default();
                let prev_s = entry.coord.s;
                let mut ground =
                    TrackGround::with_condition(track, surfaces, self.surface_condition);
                ground.set_hint(prev_s);
                entry.vehicle.step_with_constraint(
                    &input,
                    &ground,
                    &external_forces[i],
                    wakes[i],
                    PHYSICS_DT,
                    walls,
                );
                let new_coord = track.world_to_track(entry.vehicle.state().position, Some(prev_s));
                entry.sync_track_position(track, new_coord, LAP_MAX_DS);
            });
            *tick += 1;
            return;
        }

        let mut ground = TrackGround::with_condition(track, surfaces, self.surface_condition);

        for (i, entry) in vehicles.iter_mut().enumerate() {
            let input = inputs.get(i).copied().unwrap_or_default();

            let prev_s = entry.coord.s;
            ground.set_hint(prev_s);
            crate::prof::time(crate::prof::Slot::VehicleStep, || {
                entry.vehicle.step_with_constraint(
                    &input,
                    &ground,
                    &external_forces[i],
                    last_aero_wakes[i],
                    PHYSICS_DT,
                    walls,
                )
            });

            crate::prof::time(crate::prof::Slot::Project, || {
                let new_coord = track.world_to_track(entry.vehicle.state().position, Some(prev_s));
                entry.sync_track_position(track, new_coord, LAP_MAX_DS);
            });
        }

        *tick += 1;
    }

    /// **1 Simulation Tick（[`SIM_DT`](sim_driver::SIM_DT) 固定）進める。`dt` を引数に取らない。**
    ///
    /// [`World::step_sim_tick_with`]`(&[])` と厳密に等価。
    pub fn step_sim_tick(&mut self) {
        self.step_sim_tick_with(&[]);
    }

    /// Advance a normal simulation tick while observing each physics tick's
    /// initial geometry and the exact wake multipliers about to be applied.
    /// Both borrowed slices use VehicleId indexing. The callback runs four times,
    /// before any vehicle advances; its tick is the zero-based physics tick.
    /// A callback panic aborts stepping. Intended for read-only diagnostics.
    pub fn step_sim_tick_observed<F>(&mut self, mut observer: F)
    where
        F: FnMut(u64, &Track, &[VehicleEntry], &[sim_vehicle::AeroWake]),
    {
        self.step_sim_tick_manual_observed(&[], &mut observer);
    }

    /// `overrides[i] == Some(input)` の車は、この sim tick は `input` をそのまま適用し
    /// **Driver フェーズを実行しない**（`Driver::update` を呼ばない = Driver の内部状態も
    /// 乱数系列も進まない）。`None`（または `overrides` が短い）は従来どおり
    /// （AI 車は `Driver::update`、AI なし車は [`ControlInput::default`]）。
    ///
    /// 実行順序（決定性のため固定・変えない）:
    /// 1. Driver フェーズ（60 Hz・[`VehicleId`] 昇順に 1 回ずつ。override がある車は飛ばす）
    /// 2. 物理フェーズ（240 Hz・[`PHYSICS_TICKS_PER_SIM_TICK`] 回・同じ入力を保持 = zero-order hold）
    /// 3. `sim_tick += 1`
    ///
    /// 決定性について: 各 Driver の乱数系列は `Driver::update` を呼んだ回数だけ進む。
    /// override で呼び出しを飛ばした tick 数は `overrides` の履歴が決める決定的な量
    /// なので、同一 seed 列・同一 override 列 → 完全再現は保たれる。
    pub fn step_sim_tick_with_overrides(&mut self, overrides: &[Option<ControlInput>]) {
        self.step_sim_tick_overrides_observed(overrides, false, &mut |_, _, _, _| {});
    }

    /// Like [`World::step_sim_tick_with_overrides`], but the Drivers of the commanded cars still
    /// run (they perceive, plan and keep their state and random series) and their output is
    /// discarded for the command. For harnesses that pace cars while the Drivers observe (a paced
    /// lap). A car without a command is driven as usual.
    pub fn step_sim_tick_with_commands(&mut self, commands: &[Option<ControlInput>]) {
        self.step_sim_tick_overrides_observed(commands, true, &mut |_, _, _, _| {});
    }

    /// Test fixtures only (`test-hooks` feature): steps like
    /// [`World::step_sim_tick_with_commands`] and counts the physics ticks with more than 1 N of
    /// car-to-car contact force on `ego`. The count recomputes the contact without the withdrawn
    /// mask (every car counts), unlike the step itself.
    #[doc(hidden)]
    #[cfg(feature = "test-hooks")]
    pub fn fixture_commands_contacts<F>(
        &mut self,
        commands: &[Option<ControlInput>],
        ego: VehicleId,
        mut observe: F,
    ) -> (u32, f64)
    where
        F: FnMut(&Track, &[VehicleEntry]),
    {
        let (mut n, mut impulse) = (0, 0.);
        self.step_sim_tick_overrides_observed(commands, true, &mut |_, track, vehicles, _| {
            observe(track, vehicles);
            let forces = crate::contact::compute_external_forces(track, vehicles, &[]);
            let f: f64 = forces[ego.0].iter().map(|w| w.force.length()).sum();
            if f > 1. {
                n += 1;
                impulse += f / 240.;
            }
        });
        (n, impulse)
    }
    fn step_sim_tick_overrides_observed<F>(
        &mut self,
        overrides: &[Option<ControlInput>],
        keep_driver_updates: bool,
        observer: &mut F,
    ) where
        F: FnMut(u64, &Track, &[VehicleEntry], &[sim_vehicle::AeroWake]),
    {
        if self.contact_capture.as_ref().is_some_and(|c| c.mismatch) {
            return;
        }
        // 入力バッファをいったん取り出す（Driver フェーズで &mut drivers と
        // &vehicles / &track を同時に借りるため、self からフィールドを分けて借りる）。
        let mut inputs = std::mem::take(&mut self.input_buf);
        inputs.clear();
        inputs.reserve(self.vehicles.len());

        // Driver フェーズが参照する「同一 tick の全車の真値」（TASK-3-8）。自車を除く
        // 前処理はしない——`sim_driver::Perception` の符号フィルタが自車・後方車を
        // 自然に除外する（`crates/sim-driver/src/perception.rs::NeighbourTruth` 参照）。
        let mut neighbours = std::mem::take(&mut self.neighbour_scratch);
        neighbours.clear();
        neighbours.reserve(self.vehicles.len());
        for (i, entry) in self.vehicles.iter().enumerate() {
            let s = self.track.wrap_s(entry.coord.s);
            let frame = self.track.frame_at(s);
            let v = entry.vehicle.state().velocity;
            let body = entry.vehicle.params().collision_box();
            neighbours.push(NeighbourTruth {
                withdrawn: self.withdrawn[i],
                id: i as u32,
                s,
                t: entry.coord.t,
                speed: entry.vehicle.state().forward_speed(),
                s_dot: v.dot(frame.tangent),
                t_dot: v.dot(frame.lateral),
                yaw_rel: wrap_angle(
                    entry.vehicle.state().yaw() - (-frame.tangent.z).datan2(frame.tangent.x),
                ),
                half_length: body.length * 0.5,
                half_width: body.width * 0.5,
            });
        }

        // Confirmed laps per car (race-public timing data; Phase 5 Amendment 7).
        let mut laps_scratch = std::mem::take(&mut self.laps_scratch);
        laps_scratch.clear();
        laps_scratch.extend(
            self.vehicles
                .iter()
                .zip(&self.lap_credit)
                .map(|(e, credit)| e.laps_completed + credit),
        );

        let avoidance_enabled = self.traffic_avoidance_enabled;

        // Dash sensor (Phase 6A-3): 1 Hz sample-and-hold of the quantised truth, taken before
        // the Driver phase (a fresh car is sampled at once). Not run while consumables are off.
        if let Some(cfg) = self.consumables {
            let resample = self.sim_tick % DASH_PERIOD_TICKS == 0;
            for (((entry, held), fit), compound) in self
                .vehicles
                .iter()
                .zip(self.dash_held.iter_mut())
                .zip(self.tyre_fit.iter_mut())
                .zip(&self.car_compound)
            {
                // Phase 6B: `stint_laps` counts from the last fit. No fit: the 6A value.
                if entry.vehicle.tyre_fits() != fit.0 {
                    *fit = (entry.vehicle.tyre_fits(), entry.laps_completed);
                }
                let stint_laps = if fit.0 == 0 {
                    entry.laps_completed + cfg.start_stint_laps
                } else {
                    entry.laps_completed - fit.1
                };
                if resample || held.is_none() {
                    *held = sense_dash(entry.vehicle.state(), stint_laps, *compound);
                }
            }
        }

        {
            let World {
                track,
                vehicles,
                drivers,
                racing_line,
                spec_lines,
                car_line,
                lateral_offset_target,
                aero_wake_enabled,
                last_aero_wakes,
                blue_flags,
                track_hazards,
                track_incidents,
                venue_walls,
                divider_recovery,
                sim_tick,
                dash_held,
                families,
                car_family,
                pit_lines,
                car_pit_line,
                pit_calls,
                step_pool,
                #[cfg(feature = "test-hooks")]
                blind_for_tests,
                ..
            } = &mut *self;
            #[cfg(feature = "test-hooks")]
            let blind_for_tests = &*blind_for_tests;
            let track: &Track = track;
            let (vehicles, racing_line, spec_lines, car_line, lateral_offset_target) = (
                &*vehicles,
                &*racing_line,
                &*spec_lines,
                &*car_line,
                &*lateral_offset_target,
            );
            let (aero_wake_enabled, last_aero_wakes, blue_flags, sim_tick, dash_held) = (
                &*aero_wake_enabled,
                &*last_aero_wakes,
                &*blue_flags,
                &*sim_tick,
                &*dash_held,
            );
            let (families, car_family, pit_lines, car_pit_line, pit_calls) = (
                &*families,
                &*car_family,
                &*pit_lines,
                &*car_pit_line,
                &*pit_calls,
            );
            let (neighbours, laps_scratch) = (&neighbours, &laps_scratch);
            let track_hazards: &[bool] = track_hazards;
            let track_incidents: &[bool] = track_incidents;
            let divider = venue_walls.as_ref().filter(|_| *divider_recovery);
            // No car with an off-centre box: every driver reads the shared list as it is.
            let off_centre = vehicles
                .iter()
                .any(|e| e.vehicle.params().collision_box().center_x != 0.0);

            // One car's Driver phase. Reads only the shared tick-start data above and writes only
            // `driver_slot`, so the serial loop and the pool give the same bits
            // (docs/sim-speedup.md section 9).
            let drive = |i: usize, driver_slot: &mut Option<Driver>| -> ControlInput {
                let over = overrides.get(i).copied().flatten();
                let input = if let (Some(over), false) = (over, keep_driver_updates) {
                    over
                } else {
                    let driven = match driver_slot {
                        Some(driver) => {
                            // AI 付きの車が存在するなら racing_line は必ず取り付け済み
                            // （spawn_with_driver が保証する）。防御的に unwrap しない。
                            let line = match car_line[i] {
                                Some(k) => &spec_lines[k].1,
                                None => racing_line
                                    .as_ref()
                                    .expect("racing line present when a driver exists"),
                            };
                            let entry = &vehicles[i];
                            let body = entry.vehicle.params().collision_box();
                            // Phase 6B: a called car drives its spec's pit line.
                            let pit = pit_calls[i];
                            let pit_line = match (pit, car_pit_line[i]) {
                                (Some(_), Some(k)) => Some(&pit_lines[k].1),
                                _ => None,
                            };
                            let centred: Vec<NeighbourTruth>;
                            let neighbours = if off_centre {
                                centred = box_centred(track, vehicles, neighbours, i);
                                &centred
                            } else {
                                neighbours
                            };
                            #[cfg(feature = "test-hooks")]
                            let unseen: Vec<NeighbourTruth>;
                            #[cfg(feature = "test-hooks")]
                            let neighbours = if blind_for_tests.get(i).copied().unwrap_or(false) {
                                unseen = neighbours
                                    .iter()
                                    .enumerate()
                                    .map(|(j, n)| NeighbourTruth {
                                        withdrawn: n.withdrawn || j != i,
                                        ..*n
                                    })
                                    .collect();
                                &unseen
                            } else {
                                neighbours
                            };
                            // APP1 fix I: another car's incident reads as its hazard flag;
                            // the ego's own entry stays race control's.
                            let merged: Vec<bool>;
                            let track_hazards = if track_incidents.is_empty() {
                                track_hazards
                            } else {
                                let n = track_hazards.len().max(track_incidents.len());
                                merged = (0..n)
                                    .map(|c| {
                                        track_hazards.get(c).copied().unwrap_or(false)
                                            || (c != i
                                                && track_incidents.get(c).copied().unwrap_or(false))
                                    })
                                    .collect();
                                &merged
                            };
                            // Contact at one's own nose is tactile. No peer positions or
                            // intentions are supplied outside the driver's delayed view.
                            let flagged_divider = divider.filter(|_| {
                                track_incidents.get(i) == Some(&true)
                                    && pit.is_none()
                                    && over.is_none()
                            });
                            driver.set_divider_observation(
                                flagged_divider.is_some(),
                                flagged_divider
                                    .is_some_and(|walls| walls.at_divider_nose(&entry.vehicle)),
                            );
                            let obs = DriverObservation {
                                sim_tick: *sim_tick,
                                blue_flag: blue_flags[i],
                                track_hazards,
                                track,
                                corridor: pit_line.map_or(line.corridor(), |p| &p.corridor),
                                trajectory: pit_line.map_or(line.trajectory(), |p| &p.trajectory),
                                speed_profile: pit_line.map_or(line.speed_profile(), |p| &p.speed),
                                state: entry.vehicle.state(),
                                coord: entry.coord,
                                neighbours,
                                ego_id: i as u32,
                                race_car_count: neighbours.len() as u32,
                                target_offset_m: lateral_offset_target
                                    .get(i)
                                    .copied()
                                    .unwrap_or(0.0),
                                avoidance_enabled,
                                ego_half_length: body.length * 0.5,
                                ego_half_width: body.width * 0.5,
                                ego_center_x: body.center_x,
                                own_aero_wake: if *aero_wake_enabled {
                                    last_aero_wakes
                                        .get(i)
                                        .copied()
                                        .unwrap_or(sim_vehicle::AeroWake::NEUTRAL)
                                } else {
                                    sim_vehicle::AeroWake::NEUTRAL
                                },
                                laps_completed: laps_scratch,
                                dash: dash_held[i],
                                profile_family: match pit_line {
                                    Some(p) => p.family.as_ref(),
                                    None => car_family[i].map(|k| &families[k].1),
                                },
                                pit: pit_line.and(pit),
                            };
                            crate::prof::time(crate::prof::Slot::Driver, || driver.update(&obs))
                        }
                        None => ControlInput::default(),
                    };
                    over.unwrap_or(driven)
                };
                input
            };

            match step_pool.as_ref() {
                None => {
                    for (i, driver_slot) in drivers.iter_mut().enumerate() {
                        inputs.push(drive(i, driver_slot));
                    }
                }
                Some(pool) => {
                    let n = drivers.len();
                    inputs.resize(n, ControlInput::default());
                    pool.run_slots2(drivers, &mut inputs, &|i, slot, input| {
                        *input = drive(i, slot)
                    });
                }
            }
        }

        #[cfg(feature = "test-hooks")]
        if let Some(samples) = self.battle_contact_samples.as_mut() {
            samples.clear();
        }
        // 物理フェーズ: 同じ ControlInput を PHYSICS_TICKS_PER_SIM_TICK 物理 tick 保持する。
        for _ in 0..PHYSICS_TICKS_PER_SIM_TICK {
            self.step_observed(&inputs, observer);
            if self
                .contact_capture
                .as_ref()
                .is_some_and(|c| c.armed && c.mismatch)
            {
                break;
            }
        }

        if !self
            .contact_capture
            .as_ref()
            .is_some_and(|c| c.armed && c.mismatch)
        {
            self.commit_compound_fits();
            self.sim_tick += 1;
        }
        self.input_buf = inputs;
        self.neighbour_scratch = neighbours;
        self.laps_scratch = laps_scratch;
    }

    /// AI を持たない車へ手動入力を与えつつ 1 Simulation Tick 進める。
    ///
    /// `manual[i]` は [`VehicleId`]`(i)` に対応し、**AI 付きの車では無視される**。
    /// [`World::step_sim_tick_with_overrides`] への薄いラッパ（AI なし車に
    /// `Some(manual[i])`、AI 車に `None` を渡す）。挙動はビット一致。
    pub fn step_sim_tick_with(&mut self, manual: &[ControlInput]) {
        self.step_sim_tick_manual_observed(manual, &mut |_, _, _, _| {});
    }

    fn step_sim_tick_manual_observed<F>(&mut self, manual: &[ControlInput], observer: &mut F)
    where
        F: FnMut(u64, &Track, &[VehicleEntry], &[sim_vehicle::AeroWake]),
    {
        if self.contact_capture.as_ref().is_some_and(|c| c.mismatch) {
            return;
        }
        let mut overrides = std::mem::take(&mut self.override_scratch);
        overrides.clear();
        overrides.reserve(self.vehicles.len());
        for (i, driver_slot) in self.drivers.iter().enumerate() {
            overrides.push(if driver_slot.is_none() {
                Some(manual.get(i).copied().unwrap_or_default())
            } else {
                None
            });
        }

        self.step_sim_tick_overrides_observed(&overrides, false, observer);

        self.override_scratch = overrides;
    }

    /// 順位（先頭が首位）。**`(laps_completed, s)` の辞書順の降順のみ**で決まる。
    /// `s` は S/F ラインからの前進距離（[`distance_from_start_finish`]。S/F が 0 のコースでは
    /// `coord.s` そのもの）。ワールド距離では並べない。同着はスポーン順を保つ（安定ソート）。
    pub fn standings(&self) -> Vec<VehicleId> {
        let (sf, length) = (self.track.start_finish_s(), self.track.length());
        let from_line = |s: f64| distance_from_start_finish(s, sf, length);
        let mut ids: Vec<VehicleId> = (0..self.vehicles.len()).map(VehicleId).collect();
        ids.sort_by(|&VehicleId(a), &VehicleId(b)| {
            let ea = &self.vehicles[a];
            let eb = &self.vehicles[b];
            eb.laps_completed.cmp(&ea.laps_completed).then_with(|| {
                // A car whose `s` is NaN goes behind the others of its lap count (`nan_last`).
                let (sa, sb) = (from_line(ea.coord.s), from_line(eb.coord.s));
                crate::contact::nan_last(sa, sb, || {
                    sb.partial_cmp(&sa).unwrap_or(core::cmp::Ordering::Equal)
                })
            })
        });
        ids
    }

    /// Fill a pre-reserved buffer with the same live order as `standings`.
    /// Returns false without changing the buffer when its capacity is too small.
    pub fn standings_into(&self, ids: &mut Vec<VehicleId>) -> bool {
        if ids.capacity() < self.vehicles.len() {
            return false;
        }
        ids.clear();
        ids.extend((0..self.vehicles.len()).map(VehicleId));
        self.standings_slice(ids)
    }

    /// Allocation-free standings for caller-owned fixed buffers.
    pub fn standings_slice(&self, ids: &mut [VehicleId]) -> bool {
        if ids.len() != self.vehicles.len() {
            return false;
        }
        for (i, id) in ids.iter_mut().enumerate() {
            *id = VehicleId(i);
        }
        let (sf, length) = (self.track.start_finish_s(), self.track.length());
        ids.sort_unstable_by(|&VehicleId(a), &VehicleId(b)| {
            let ea = &self.vehicles[a];
            let eb = &self.vehicles[b];
            eb.laps_completed
                .cmp(&ea.laps_completed)
                .then_with(|| {
                    let sa = distance_from_start_finish(ea.coord.s, sf, length);
                    let sb = distance_from_start_finish(eb.coord.s, sf, length);
                    crate::contact::nan_last(sa, sb, || {
                        sb.partial_cmp(&sa).unwrap_or(core::cmp::Ordering::Equal)
                    })
                })
                .then(a.cmp(&b))
        });
        true
    }
}

/// The cars as driver `ego` measures them. A driver takes the distance between two CGs and subtracts
/// the half lengths, which is the clear gap only when both bodies are centred on their CG. Moving
/// each other car by the difference of the two box offsets makes that distance the one between the
/// box centres. The ego's own entry is unchanged (its driver steers the CG).
fn box_centred(
    track: &Track,
    vehicles: &[VehicleEntry],
    neighbours: &[NeighbourTruth],
    ego: usize,
) -> Vec<NeighbourTruth> {
    let offset = |k: usize| {
        let x = vehicles[k].vehicle.params().collision_box().center_x;
        let yaw = neighbours[k].yaw_rel;
        (x * yaw.dcos(), x * yaw.dsin())
    };
    let (ego_s, ego_t) = offset(ego);
    neighbours
        .iter()
        .enumerate()
        .map(|(k, n)| {
            if k == ego {
                return *n;
            }
            let (s, t) = offset(k);
            NeighbourTruth {
                s: track.wrap_s(n.s + s - ego_s),
                t: n.t + t - ego_t,
                ..*n
            }
        })
        .collect()
}

#[cfg(test)]
mod observer_tests {
    use super::*;

    #[test]
    fn contact_capture_records_four_substeps_without_changing_world() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json");
        let params = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt3_crest.spec.json"
        ))
        .unwrap();
        for consequence in [false, true] {
            let make = || {
                let mut w = World::new(sim_track::load_track(&path).unwrap());
                w.set_contact_consequence(consequence);
                w.spawn(params.clone(), 100.0, 0.0).unwrap();
                w.spawn(params.clone(), 100.1, 0.0).unwrap();
                w
            };
            let mut off = make();
            let mut on = make();
            off.capture_battle_contacts_for_tests();
            on.capture_battle_contacts_for_tests();
            let mut too_small = Vec::new();
            assert!(!on.standings_into(&mut too_small));
            let mut order = Vec::with_capacity(2);
            assert!(on.standings_into(&mut order));
            assert_eq!(order, on.standings());
            off.step_sim_tick_with_overrides(&[]);
            on.try_step_sim_tick_with_contact_capture(&[]).unwrap();
            let samples = on.last_contact_substeps();
            assert_eq!(
                off.battle_contacts_for_tests(),
                on.battle_contacts_for_tests()
            );
            assert_eq!(samples.len(), on.battle_contacts_for_tests().len());
            for (sample, battle) in samples.iter().zip(on.battle_contacts_for_tests()) {
                assert_eq!((sample.pair.a, sample.pair.b), (battle.1, battle.2));
                assert_eq!(sample.pair.force_n.to_bits(), battle.3.to_bits());
            }
            assert!(!samples.is_empty());
            assert!(samples
                .iter()
                .all(|s| s.substep < 4 && s.pair.a == 0 && s.pair.b == 1));
            assert!(samples.windows(2).all(|s| s[0].substep < s[1].substep));
            let mut reference = make();
            for substep in 0..4 {
                reference.step(&[]);
                let recorded = samples.iter().find(|sample| sample.substep == substep);
                for car in 0..2 {
                    let expected = reference.last_vehicle_contact(VehicleId(car));
                    let observed = recorded.map(|sample| {
                        if car == 0 {
                            sample.pair.wrench_a
                        } else {
                            sample.pair.wrench_b
                        }
                    });
                    assert_eq!(expected.is_some(), observed.is_some());
                    if let (Some(a), Some(b)) = (expected, observed) {
                        for (x, y) in [
                            (a.force.x, b.force.x),
                            (a.force.y, b.force.y),
                            (a.force.z, b.force.z),
                            (a.point.x, b.point.x),
                            (a.point.y, b.point.y),
                            (a.point.z, b.point.z),
                        ] {
                            assert_eq!(x.to_bits(), y.to_bits());
                        }
                    }
                }
            }
            for id in 0..2 {
                let a = off.vehicles[id].vehicle.state();
                let b = on.vehicles[id].vehicle.state();
                for (x, y) in [
                    (a.position.x, b.position.x),
                    (a.position.y, b.position.y),
                    (a.position.z, b.position.z),
                    (a.velocity.x, b.velocity.x),
                    (a.velocity.y, b.velocity.y),
                    (a.velocity.z, b.velocity.z),
                ] {
                    assert_eq!(x.to_bits(), y.to_bits());
                }
                let x = off.last_vehicle_contact(VehicleId(id));
                let y = on.last_vehicle_contact(VehicleId(id));
                assert_eq!(x.is_some(), y.is_some());
                if let (Some(x), Some(y)) = (x, y) {
                    for (a, b) in [
                        (x.force.x, y.force.x),
                        (x.force.y, y.force.y),
                        (x.force.z, y.force.z),
                        (x.point.x, y.point.x),
                        (x.point.y, y.point.y),
                        (x.point.z, y.point.z),
                    ] {
                        assert_eq!(a.to_bits(), b.to_bits());
                    }
                }
            }
            #[cfg(feature = "snapshot-tools")]
            {
                assert!(on.snapshot_contact_capture_completed());
                on.snapshot_validate_contact_capture().unwrap();
                let mut incomplete = on.copy_for_snapshot();
                let capture = incomplete.contact_capture.as_mut().unwrap();
                capture.substep = 0;
                capture.scratch.clear();
                capture.samples.clear();
                assert!(!incomplete.snapshot_contact_capture_completed());
                assert!(incomplete.snapshot_validate_contact_capture().is_err());

                let mut bad = on.copy_for_snapshot();
                let capture = bad.contact_capture.as_mut().unwrap();
                if let Some(p) = capture.scratch.first_mut() {
                    p.force_n *= 1.01;
                } else {
                    capture.scratch.push(capture.samples[0].pair);
                }
                assert!(bad.snapshot_validate_contact_capture().is_err());
            }
        }
    }

    #[test]
    fn wrench_mismatch_latches_and_prevents_further_world_steps() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json");
        let params = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt3_crest.spec.json"
        ))
        .unwrap();
        let mut w = World::new(sim_track::load_track(path).unwrap());
        w.spawn(params, 100.0, 0.0).unwrap();
        w.prepare_contact_capture().unwrap();
        w.contact_capture.as_mut().unwrap().mismatch = true;
        let before = (
            w.tick(),
            w.sim_tick(),
            w.vehicles[0].vehicle.state().position,
        );
        assert_eq!(
            w.try_step_sim_tick_with_contact_capture(&[]),
            Err(crate::PairObservationError::WrenchMismatch)
        );
        w.step(&[]);
        w.step_sim_tick_with_overrides(&[]);
        assert_eq!(
            (
                w.tick(),
                w.sim_tick(),
                w.vehicles[0].vehicle.state().position
            ),
            before
        );
    }

    #[test]
    fn standings_into_matches_existing_order_for_ties_and_nan() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json");
        let params = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt3_crest.spec.json"
        ))
        .unwrap();
        let mut w = World::new(sim_track::load_track(path).unwrap());
        for _ in 0..4 {
            w.spawn(params.clone(), 100.0, 0.0).unwrap();
        }
        w.vehicles[1].coord.s = f64::NAN;
        w.vehicles[2].coord.s = f64::NAN;
        w.vehicles[3].laps_completed = 1;
        let mut ids = Vec::with_capacity(4);
        assert!(w.standings_into(&mut ids));
        assert_eq!(ids, w.standings());
        w.vehicles[1].coord.s = 100.0;
        w.vehicles[2].coord.s = 100.0;
        assert!(w.standings_into(&mut ids));
        assert_eq!(ids, w.standings());
    }

    /// Stage 2 V3: what a driver computes from the list (distance minus the half lengths) is the
    /// clear gap between the two bodies, for every ordered pair of different cars.
    #[test]
    fn drivers_see_the_clear_gap_between_off_centre_bodies() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json");
        let track = sim_track::load_track(path).unwrap();
        let cars = crate::contact::tests::bundled();
        let entry = |p: &VehicleParams, s: f64| VehicleEntry {
            vehicle: Vehicle::new(p.clone(), Vec3::ZERO, 0.0).unwrap(),
            coord: TrackCoord::new(track.wrap_s(s), 0.0),
            laps_completed: 0,
            line_count: sim_track::LineCounter::default(),
            last_crossing: sim_track::LapCrossing::None,
        };
        let seen = |p: &VehicleParams, id: u32, s: f64, yaw_rel: f64| NeighbourTruth {
            withdrawn: false,
            s: track.wrap_s(s),
            t: 0.0,
            speed: 30.0,
            id,
            s_dot: 30.0,
            t_dot: 0.0,
            yaw_rel,
            half_length: p.collision_box().length * 0.5,
            half_width: p.collision_box().width * 0.5,
        };
        // The second start puts the pair across the start/finish line.
        for start in [100.0, track.length() - 3.0] {
            for (i, a) in cars.iter().enumerate() {
                let b = &cars[(i + 1) % cars.len()];
                let (ba, bb) = (a.collision_box(), b.collision_box());
                for (yaw, sign) in [(0.0, 1.0), (std::f64::consts::PI, -1.0)] {
                    let apart = 9.0;
                    let vehicles = [entry(a, start), entry(b, start + apart)];
                    let list = [seen(a, 0, start, 0.0), seen(b, 1, start + apart, yaw)];
                    let view = box_centred(&track, &vehicles, &list, 0);
                    assert_eq!(view[0].s.to_bits(), list[0].s.to_bits());
                    let ds = track.signed_delta_s(view[0].s, view[1].s);
                    let gap = ds - view[0].half_length - view[1].half_length;
                    let nose = ba.center_x + 0.5 * ba.length;
                    let near_end = apart + sign * bb.center_x - 0.5 * bb.length;
                    assert!(
                        (gap - (near_end - nose)).abs() < 1.0e-9,
                        "{} {}",
                        a.name,
                        b.name
                    );
                }
                // Turned bodies: +t is left, and each car's own yaw turns its own offset.
                let (yaw_a, yaw_b) = (0.5 * std::f64::consts::PI, std::f64::consts::PI / 6.0);
                let vehicles = [entry(a, start), entry(b, start + 9.0)];
                let list = [seen(a, 0, start, yaw_a), seen(b, 1, start + 9.0, yaw_b)];
                let view = box_centred(&track, &vehicles, &list, 0);
                let ds = track.signed_delta_s(view[0].s, view[1].s);
                let want_s = 9.0 + bb.center_x * 0.75_f64.sqrt();
                let want_t = 0.5 * bb.center_x - ba.center_x;
                assert!((ds - want_s).abs() < 1.0e-9, "{} {}", a.name, b.name);
                assert!((view[1].t - want_t).abs() < 1.0e-9, "{} {}", a.name, b.name);
            }
        }
    }

    #[test]
    fn all_class_contact_damage_preserves_impact_wrench_and_requires_a_severe_hit() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json");
        for json in [
            include_str!("../../../assets/vehicles/gt3_crest.spec.json"),
            include_str!("../../../assets/vehicles/formula_x.spec.json"),
            include_str!("../../../assets/vehicles/road_718.spec.json"),
        ] {
            let params = VehicleParams::from_json_str(json).unwrap();
            let length = params.dimensions.length;
            let name = &params.name;
            // Both slight and severe tests use the same overlap; closing speed alone changes.
            for (gap, closing, contact, damage) in [
                (length + 3.0, 23.0, false, false),
                (length - 0.18, 2.0, true, false),
                (length - 0.18, 23.0, true, true),
            ] {
                let make_world = |enable| {
                    let mut w = World::new(sim_track::load_track(&path).unwrap());
                    w.set_contact_consequence(enable);
                    w.spawn(params.clone(), 100.0, 0.0).unwrap();
                    w.spawn(params.clone(), 100.0 + gap, 0.0).unwrap();
                    let first = w.vehicles[0].vehicle.state();
                    let (origin, yaw, forward) = (first.position, first.yaw(), first.forward());
                    for (entry, (s, velocity)) in w
                        .vehicles
                        .iter_mut()
                        .zip([(0.0, 22.0 + closing), (gap, 22.0)])
                    {
                        entry.vehicle = Vehicle::new_with_velocity(
                            params.clone(),
                            origin + forward * s,
                            yaw,
                            forward * velocity,
                        )
                        .unwrap();
                    }
                    w
                };
                let (mut off, mut on) = (make_world(false), make_world(true));
                off.step(&[]);
                on.step(&[]);
                for i in 0..2 {
                    let id = VehicleId(i);
                    let wrench = off.last_vehicle_contact(id);
                    assert_eq!(
                        wrench.is_some(),
                        contact,
                        "{name}: gap {gap} / closing {closing}"
                    );
                    assert_eq!(
                        wrench,
                        on.last_vehicle_contact(id),
                        "{name}: toggle changed forces"
                    );
                    assert_eq!(
                        off.vehicles[i].vehicle.contact_power_loss(),
                        0.0,
                        "{name}: OFF"
                    );
                    let actual = on.vehicles[i].vehicle.contact_power_loss();
                    if damage {
                        assert!((0.06..=0.12).contains(&actual), "{name}: lost {actual}");
                    } else {
                        assert_eq!(actual, 0.0, "{name}: false damage");
                        assert_eq!(
                            off.vehicles[i].vehicle.state().position,
                            on.vehicles[i].vehicle.state().position
                        );
                        assert_eq!(
                            off.vehicles[i].vehicle.state().velocity,
                            on.vehicles[i].vehicle.state().velocity
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn physical_observer_pairs_input_geometry_with_applied_wake() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json");
        let mut world = World::new(sim_track::load_track(path).unwrap());
        let params = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        ))
        .unwrap();
        world.spawn(params.clone(), 52.0, 0.0).unwrap();
        world.spawn(params, 40.0, 0.0).unwrap();
        for entry in &mut world.vehicles {
            let state = entry.vehicle.state();
            entry.vehicle = Vehicle::new_with_velocity(
                entry.vehicle.params().clone(),
                state.position,
                state.yaw(),
                state.forward() * 20.0,
            )
            .unwrap();
        }
        let mut previous_output = world.vehicles().iter().map(|e| e.coord).collect::<Vec<_>>();
        for _ in 0..8 {
            let expected_tick = world.tick();
            let mut supplied = Vec::new();
            world.step_observed(&[], &mut |tick, track, cars, wakes| {
                assert_eq!(tick, expected_tick);
                assert_eq!(
                    cars.iter().map(|e| e.coord).collect::<Vec<_>>(),
                    previous_output
                );
                let computed = crate::wake::compute_aero_wakes(track, cars);
                for (actual, expected) in wakes.iter().zip(computed) {
                    assert_eq!(actual.cd_mult.to_bits(), expected.cd_mult.to_bits());
                    assert_eq!(
                        actual.cl_front_mult.to_bits(),
                        expected.cl_front_mult.to_bits()
                    );
                    assert_eq!(
                        actual.cl_rear_mult.to_bits(),
                        expected.cl_rear_mult.to_bits()
                    );
                }
                supplied = wakes.to_vec();
            });
            assert_eq!(supplied, world.last_aero_wakes);
            let next_output = world.vehicles().iter().map(|e| e.coord).collect::<Vec<_>>();
            assert_ne!(previous_output, next_output, "fixture must move");
            previous_output = next_output;
        }
        #[cfg(feature = "snapshot-tools")]
        {
            use sim_snapshot::{Decoder, Encoder, OwnerCodec};
            let mut checkpoint = Vec::new();
            WorldCheckpointCodec::write(&world, &mut Encoder::new(&mut checkpoint)).unwrap();
            let mut decoder = Decoder::new(&checkpoint);
            let mut restored = WorldCheckpointCodec::read(&mut decoder).unwrap();
            decoder.finish().unwrap();
            let mut bytes = Vec::new();
            WorldCheckpointCodec::write(&restored, &mut Encoder::new(&mut bytes)).unwrap();
            assert_eq!(bytes, checkpoint);
            let wake = restored
                .last_aero_wakes
                .iter_mut()
                .find(|wake| **wake != sim_vehicle::AeroWake::NEUTRAL)
                .expect("fixture must generate at least one non-neutral wake");
            *wake = sim_vehicle::AeroWake::NEUTRAL;
            bytes.clear();
            WorldCheckpointCodec::write(&restored, &mut Encoder::new(&mut bytes)).unwrap();
            assert!(bytes != checkpoint, "wake reset escaped the fingerprint");
        }
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;

#[cfg(feature = "snapshot-tools")]
#[doc(hidden)]
pub use checkpoint_schema::{WorldCheckpointCodec, WorldProofCodec};

#[cfg(test)]
mod strategy_fit_tests {
    use super::*;
    #[test]
    fn strategy_compound_id_only_after_completed_fit() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json");
        let params = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt3_crest.spec.json"
        ))
        .unwrap();
        let mut w = World::new(sim_track::load_track(&path).unwrap());
        let c = ConsumablesConfig::race_default();
        w.set_consumables(Some(c));
        let id = w.spawn(params, 100.0, 0.0).unwrap();
        let held = ControlInput {
            brake: 1.0,
            clutch: 1.0,
            ..ControlInput::default()
        };
        let old = *w.vehicles()[0].vehicle.compound().unwrap();
        let next = sim_vehicle::TyreCompoundParams {
            mu_scale: 0.98,
            ..old
        };
        let req = ServiceRequest {
            tyre_time_s: Some(0.2),
            refuel_kg: 0.0,
            fit_temp_c: 65.0,
            compound: Some(next),
        };
        assert!(!w.request_strategy_service(
            id,
            ServiceRequest {
                tyre_time_s: None,
                ..req
            },
            5,
            1.0,
            0.0
        ));
        assert!(w.request_strategy_service(id, req, 5, 1.0, 0.0));
        assert_eq!(w.car_compound_id(id), Some(1));
        assert!(!w.request_strategy_service(id, req, 4, 1.0, 0.0));
        for _ in 0..120 {
            w.step_sim_tick_with(&[held]);
            if w.vehicles()[0].vehicle.tyre_fits() == 0 {
                assert_eq!(w.car_compound_id(id), Some(1));
            } else {
                assert_eq!(w.car_compound_id(id), Some(5));
                break;
            }
        }
        assert_eq!(w.vehicles()[0].vehicle.compound(), Some(&next));
        assert_eq!(w.vehicles()[0].vehicle.tyre_fits(), 1);
        assert_eq!(w.car_compound_id(id), Some(5));
    }
}
