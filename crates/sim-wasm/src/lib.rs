//! `sim-wasm` — Engineering View 向けの WASM 境界。
//!
//! この crate はロジックを持たず、型変換だけを行う。
//!
//! - **トラック幾何は読み出し専用**（[`TrackView`] / [`WasmTrack`]）。書き込み経路はない
//! - [`WorldView`] / [`WasmWorld`] は [`sim_core::World`] を保持して進めるが、
//!   外部から渡せるのは [`sim_vehicle::ControlInput`] 相当の数値列だけである。
//!   Transform / Position / Velocity を書く公開メソッドは存在しない。
//!   これは実シミュレーションの駆動経路そのものであって、Presentation が
//!   Simulation を書き換える別経路ではない（DECISIONS.md ADR-0003、
//!   `HANDOFF.md` §3-1、および ARCHITECTURE.md の依存方向 `sim-wasm -> sim-core`）
//!
//! # 構成
//!
//! | 層 | 型 | 役割 |
//! |----|----|------|
//! | 純 Rust | [`TrackView`] | トラック幾何のサンプリング。`wasm_bindgen` に依存しない |
//! | 境界 | [`WasmTrack`] | [`TrackView`] への薄いラッパ。型変換のみ |
//! | 純 Rust | [`WorldView`] | [`sim_core::World`] の保持と読み出し。`wasm_bindgen` に依存しない |
//! | 境界 | [`WasmWorld`] | [`WorldView`] への薄いラッパ。型変換のみ |
//!
//! テストは純 Rust 層（[`TrackView`] / [`WorldView`]）に対して書く。これにより
//! ネイティブの `cargo test -p sim-wasm` でロジックを検証できる。
//!
//! # サンプリングの規約
//!
//! `step_m` を受け取る関数はすべて同一の **ステーション列** を共有する。
//! 全長 `L`、`n = ceil(L / step_m)` として
//!
//! ```text
//! s_i = i * L / n     (i = 0 ..= n)
//! ```
//!
//! すなわちステーション数は `n + 1` で、実際の間隔 `L / n` は `step_m` 以下になる。
//! 最後のステーション `s_n = L` は [`sim_track::Track::frame_at`] の `wrap_s` により
//! `s_0 = 0` と厳密に一致するため、閉じたトラックの継ぎ目が正確に閉じる。
//!
//! `sample_curvature` / `sample_banking` の `i` 番目の値は、
//! `sample_line` の `i` 番目の点、`sample_surface` の `2i` / `2i+1` 番目の頂点に対応する。

#![deny(unsafe_code)]
#![warn(missing_docs)]

use sim_core::rng::driver_rng;
use sim_core::{RacingLine, VehicleId, World, WorldError};
use sim_driver::DriverModel;
use sim_math::{Rng, Vec3};
use sim_track::{Track, TrackCoord, TrackIoError};
use sim_vehicle::{ControlInput, VehicleParams, VehicleParamsError, WheelIndex};

/// ステーション数の上限。これを超える `step_m` の指定は不正として空を返す。
///
/// Engineering View はブラウザ上で動く。極端に小さい `step_m` を渡されたときに
/// 数 GB の配列を確保してタブを落とすのではなく、空配列で失敗させる。
/// 4 km のトラックに対して 200 000 ステーションは 2 cm 間隔に相当する。
const MAX_STATIONS: usize = 200_000;

/// ステーション列生成の唯一の実装。[`TrackView::stations`] と
/// [`WorldView::sample_racing_line`] / [`WorldView::sample_target_speed`] が共有する
/// （TASK-2-3 契約 Part D「ステーション列の生成は 1 箇所に集約」）。
///
/// `n = ceil(L / step_m)` として `s_i = i * L / n`（`i = 0..=n`）。ステーション数は
/// `n + 1`。`step_m` が非有限・非正、または `n` が [`MAX_STATIONS`] 以上なら空。
fn stations_for(length: f64, step_m: f64) -> Vec<f64> {
    if !step_m.is_finite() || step_m <= 0.0 {
        return Vec::new();
    }
    let segments = (length / step_m).ceil();
    if !segments.is_finite() || segments < 1.0 || segments >= MAX_STATIONS as f64 {
        return Vec::new();
    }
    let n = segments as usize;
    (0..=n).map(|i| (i as f64) * length / (n as f64)).collect()
}

/// トラック幾何のサンプリング。`wasm_bindgen` に依存しない純 Rust 層。
pub struct TrackView {
    track: Track,
}

impl TrackView {
    /// トラック定義 JSON 文字列から構築する。
    ///
    /// [`sim_track::track_from_json_str`] がスキーマバージョンと構築可能性を
    /// 検証するため、不正なデータはここで弾かれる。
    pub fn from_json(track_json: &str) -> Result<TrackView, TrackIoError> {
        let def = sim_track::track_from_json_str(track_json)?;
        let track = Track::build(&def).map_err(TrackIoError::Invalid)?;
        Ok(TrackView { track })
    }

    /// 内部の [`Track`] への参照。テストと検証用。
    pub fn track(&self) -> &Track {
        &self.track
    }

    /// `step_m` に対応するステーションの `s` 列。
    ///
    /// `step_m` が非有限・非正、またはステーション数が [`MAX_STATIONS`] を
    /// 超える場合は空を返す。
    pub fn stations(&self, step_m: f64) -> Vec<f64> {
        stations_for(self.track.length(), step_m)
    }

    /// 幅に対する比 `ratio` の横位置に沿った線。平坦な `[x, y, z, ...]` を返す。
    ///
    /// `ratio` は `-1.0` で右端、`0.0` でセンターライン、`+1.0` で左端。
    /// コース幅が `s` によって変わるため、絶対値ではなく比で指定する。
    pub fn sample_line(&self, lateral_offset_ratio: f64, step_m: f64) -> Vec<f64> {
        let stations = self.stations(step_m);
        let mut out = Vec::with_capacity(stations.len() * 3);
        for s in stations {
            let f = self.track.frame_at(s);
            let t = lateral_offset(lateral_offset_ratio, f.width_left, f.width_right);
            push_vec3(&mut out, f.position + f.lateral * t);
        }
        out
    }

    /// 路面ポリゴン用。左端と右端を交互に並べた三角形ストリップ用頂点列。
    ///
    /// 頂点数は `2 * (ceil(length / step_m) + 1)`、要素数はその 3 倍。
    pub fn sample_surface(&self, step_m: f64) -> Vec<f64> {
        let stations = self.stations(step_m);
        let mut out = Vec::with_capacity(stations.len() * 6);
        for s in stations {
            let f = self.track.frame_at(s);
            push_vec3(&mut out, f.position + f.lateral * f.width_left);
            push_vec3(&mut out, f.position - f.lateral * f.width_right);
        }
        out
    }

    /// 各ステーションの曲率 [1/m]。左カーブが正。
    pub fn sample_curvature(&self, step_m: f64) -> Vec<f64> {
        self.stations(step_m)
            .into_iter()
            .map(|s| self.track.frame_at(s).curvature)
            .collect()
    }

    /// 各ステーションのバンク角 [rad]。左端が持ち上がる向きが正。
    pub fn sample_banking(&self, step_m: f64) -> Vec<f64> {
        self.stations(step_m)
            .into_iter()
            .map(|s| self.track.frame_at(s).banking)
            .collect()
    }

    /// ワールド座標 -> トラック座標。
    ///
    /// ビューアはマウスホバーごとに単発で呼ぶだけで、前 tick の `s` を持たない。
    /// したがって `hint` は渡さない（[`sim_track::Track::world_to_track`] は
    /// hint 無しでも厳密に解を返す）。
    pub fn world_to_track(&self, p: Vec3) -> TrackCoord {
        self.track.world_to_track(p, None)
    }
}

/// 1 回の [`WorldView::step`] で進めてよい物理 tick 数の上限。
///
/// `32 * PHYSICS_DT ≈ 133 ms`。ブラウザのタブが背面から復帰したときに
/// 数秒ぶんの `dt` がまとめて来ても、1 表示フレームで消化する量をここで頭打ちにして
/// タブをフリーズさせない。超過ぶんは捨てる（見た目のスローモーションを許容する）。
pub const MAX_STEPS_PER_CALL: u32 = 32;

/// [`WorldView::step`] が 1 台ぶんの入力として読む要素数。
///
/// 並びは `[steer, throttle, brake, clutch, gear, drs]`。
pub const INPUT_STRIDE: usize = 6;

/// 1 回の [`WorldView::step_sim`] で進めてよい Simulation Tick 数の上限。
///
/// `MAX_STEPS_PER_CALL / PHYSICS_TICKS_PER_SIM_TICK = 32 / 4`。物理の総 tick 予算を
/// [`WorldView::step`] と揃える。
pub const MAX_SIM_STEPS_PER_CALL: u32 = 8;

/// [`WorldView::driver_telemetry`] の 1 台あたり要素数。
///
/// 並び（順序固定）: `has_driver(0/1), t_target, v_target, lookahead_m, aim_s, mode,
/// confidence, p_s, p_t, p_heading_error, p_sideslip, p_grip_usage_max`。
pub const DRIVER_TELEMETRY_STRIDE: usize = 12;

/// [`WorldView::spawn_driver`] が受け取る能力値配列の要素数（[`DriverModel`] のフィールド数）。
///
/// 並び（[`DriverModel`] の宣言順そのまま）: `pace, braking_skill, cornering_skill,
/// racecraft, aggression, consistency, overtaking_skill, defending_skill, wet_skill,
/// tyre_management, risk_tolerance, reaction_time, spatial_awareness, error_rate`。
pub const DRIVER_MODEL_FIELDS: usize = 14;

/// [`WorldView`] の構築 / スポーンのエラー。
#[derive(Debug)]
pub enum WorldViewError {
    /// トラック定義 JSON の読み込みに失敗した。
    Track(TrackIoError),
    /// 車両スペック JSON の読み込みに失敗した。
    Vehicle(VehicleParamsError),
    /// [`sim_core::World`] の操作に失敗した（スポーン座標が非有限など）。
    World(WorldError),
}

impl core::fmt::Display for WorldViewError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            WorldViewError::Track(e) => write!(f, "track JSON: {e}"),
            WorldViewError::Vehicle(e) => write!(f, "vehicle spec JSON: {e}"),
            WorldViewError::World(e) => write!(f, "world: {e}"),
        }
    }
}

impl std::error::Error for WorldViewError {}

impl From<TrackIoError> for WorldViewError {
    fn from(e: TrackIoError) -> Self {
        WorldViewError::Track(e)
    }
}
impl From<VehicleParamsError> for WorldViewError {
    fn from(e: VehicleParamsError) -> Self {
        WorldViewError::Vehicle(e)
    }
}
impl From<WorldError> for WorldViewError {
    fn from(e: WorldError) -> Self {
        WorldViewError::World(e)
    }
}

/// [`sim_core::World`] を保持し、Engineering View 用の読み出しを提供する純 Rust 層。
///
/// 状態を変える経路は [`WorldView::step`]（[`ControlInput`] を渡す）だけである。
/// これは実シミュレーションの駆動経路そのものであり、Presentation から
/// Simulation を書き換える別経路ではない（`HANDOFF.md` §3-1）。
pub struct WorldView {
    world: World,
    /// スポーンのたびに複製する車両パラメータ（[`World::spawn`] が値で受け取るため）。
    params: VehicleParams,
    /// Driver の乱数系列を派生させるレース種（[`WorldView::set_race_seed`]・既定 0）。
    race_seed: u64,
}

impl WorldView {
    /// トラック定義 JSON と車両スペック JSON から構築する。車両は 0 台。
    pub fn from_json(
        track_json: &str,
        vehicle_spec_json: &str,
    ) -> Result<WorldView, WorldViewError> {
        let def = sim_track::track_from_json_str(track_json)?;
        let track = Track::build(&def).map_err(TrackIoError::Invalid)?;
        let params = VehicleParams::from_json_str(vehicle_spec_json)?;
        Ok(WorldView {
            world: World::new(track),
            params,
            race_seed: 0,
        })
    }

    /// レースの乱数種を設定する。**AI 車をスポーンする前に呼ぶこと**（既定 0）。
    pub fn set_race_seed(&mut self, seed: u64) {
        self.race_seed = seed;
    }

    /// 走行計画を生成して取り付ける。`step_m <= 0` / 非有限なら
    /// [`RacingLine::DEFAULT_STEP_M`]。AI 車をスポーンする前に 1 回呼ぶ。
    pub fn attach_racing_line(&mut self, step_m: f64) {
        let line = RacingLine::generate(self.world.track(), &self.params, step_m);
        self.world.attach_racing_line(line);
    }

    /// AI 付きでスポーンする。戻り値は添字（= `VehicleId.0`）。
    ///
    /// `abilities` は [`DriverModel`] の能力値を宣言順で並べた [`DRIVER_MODEL_FIELDS`]
    /// 要素。長さが違う場合は [`DriverModel::balanced`] を使う。
    /// [`WorldView::attach_racing_line`] 未実施なら `Err`。
    pub fn spawn_driver(
        &mut self,
        start_s: f64,
        start_t: f64,
        abilities: &[f64],
    ) -> Result<usize, WorldViewError> {
        let model = driver_model_from_slice(abilities);
        let next = VehicleId(self.world.vehicles().len());
        let rng = driver_rng(&Rng::from_seed(self.race_seed), next);
        let id = self
            .world
            .spawn_with_driver(self.params.clone(), start_s, start_t, model, rng)?;
        Ok(id.0)
    }

    /// トラック局所座標 `(s, t)` に 1 台配置する。戻り値は添字（= `VehicleId.0`）。
    pub fn spawn(&mut self, start_s: f64, start_t: f64) -> Result<usize, WorldViewError> {
        let id = self.world.spawn(self.params.clone(), start_s, start_t)?;
        Ok(id.0)
    }

    /// `steps` 物理 tick 進める。
    ///
    /// `inputs` は 1 台あたり [`INPUT_STRIDE`] 要素
    /// （`[steer, throttle, brake, clutch, gear, drs]`）を平坦に並べたもの。
    /// 車両数ぶんに満たない分は [`ControlInput::default`]。
    /// `steps` は [`MAX_STEPS_PER_CALL`] でクランプし、超過分は捨てる。
    /// `dt` は [`sim_vehicle::PHYSICS_DT`] 固定で、引数に取らない。
    pub fn step(&mut self, steps: u32, inputs: &[f64]) {
        let controls = parse_inputs(inputs);
        let steps = steps.min(MAX_STEPS_PER_CALL);
        for _ in 0..steps {
            self.world.step(&controls);
        }
    }

    /// `sim_steps` Simulation Tick 進める（1 tick = [`sim_core`] の
    /// `PHYSICS_TICKS_PER_SIM_TICK` 物理 tick）。
    ///
    /// `sim_steps` は [`MAX_SIM_STEPS_PER_CALL`] でクランプする。`manual` は
    /// [`WorldView::step`] と同じ [`INPUT_STRIDE`] の平坦配列で、**AI 付きの車では無視される**。
    pub fn step_sim(&mut self, sim_steps: u32, manual: &[f64]) {
        let controls = parse_inputs(manual);
        let sim_steps = sim_steps.min(MAX_SIM_STEPS_PER_CALL);
        for _ in 0..sim_steps {
            self.world.step_sim_tick_with(&controls);
        }
    }

    /// 進んだ**物理** tick 数。
    pub fn tick(&self) -> u64 {
        self.world.tick()
    }

    /// 進んだ **Simulation** tick 数（60 Hz）。
    pub fn sim_tick(&self) -> u64 {
        self.world.sim_tick()
    }

    /// レーシングラインのワールド座標。`[x, y, z, ...]`。
    ///
    /// ステーションは [`TrackView::stations`] と**同じ規約**。走行計画が未取り付け、
    /// または `step_m` が不正なら空配列。
    pub fn sample_racing_line(&self, step_m: f64) -> Vec<f64> {
        sample_racing_line_of(&self.world, step_m)
    }

    /// 同じステーション列に対する `SpeedProfile::v_at` [m/s]。
    ///
    /// 走行計画が未取り付け、または `step_m` が不正なら空配列。
    pub fn sample_target_speed(&self, step_m: f64) -> Vec<f64> {
        sample_target_speed_of(&self.world, step_m)
    }

    /// Driver テレメトリ。1 台あたり [`DRIVER_TELEMETRY_STRIDE`] 要素（順序固定）:
    ///
    /// `has_driver(0/1), t_target, v_target, lookahead_m, aim_s, mode, confidence,
    /// p_s, p_t, p_heading_error, p_sideslip, p_grip_usage_max`。
    /// AI を持たない車は `has_driver = 0` と残り 0。`mode` は `DriverMode as u8`。
    pub fn driver_telemetry(&self) -> Vec<f64> {
        driver_telemetry_of(&self.world)
    }

    /// 配置済みの車両数。
    pub fn vehicle_count(&self) -> usize {
        self.world.vehicles().len()
    }

    /// トラック全長 [m]。
    pub fn track_length(&self) -> f64 {
        self.world.track().length()
    }

    /// 車体重心のワールド姿勢。`[px,py,pz, qx,qy,qz,qw]`（7 要素 × 台数）。
    ///
    /// 値は [`sim_vehicle::VehicleState`] の `position` / `orientation` そのまま。
    pub fn body_poses(&self) -> Vec<f64> {
        body_poses_of(&self.world)
    }

    /// 車輪のワールド姿勢。1 台あたり 4 輪 ×`[px,py,pz, qx,qy,qz,qw]` = 28 要素。
    ///
    /// 車輪順は [`WheelIndex::ALL`]（FL, FR, RL, RR）。値は
    /// [`sim_vehicle::Vehicle::wheel_world_transform`] そのまま。
    pub fn wheel_poses(&self) -> Vec<f64> {
        wheel_poses_of(&self.world)
    }

    /// テレメトリ。1 台あたり以下を平坦に並べる（順序固定・計 25 要素 × 台数）:
    ///
    /// `s, t, laps, forward_speed, engine_rpm, gear, in_steer, in_throttle, in_brake`
    /// のあと、[`WheelIndex::ALL`] 順に `[load, slip_ratio, slip_angle, grip_usage]`。
    pub fn telemetry(&self) -> Vec<f64> {
        telemetry_of(&self.world)
    }

    /// 順位。[`World::standings`] の添字列をそのまま返す（`(laps, s)` の辞書順）。
    pub fn standings(&self) -> Vec<usize> {
        standings_of(&self.world)
    }

    /// 内部の [`World`] への参照。テストと検証用（読み出しのみ。
    /// `&World` の公開メソッドで状態は変えられない）。
    pub fn world(&self) -> &World {
        &self.world
    }
}

/// [`WorldView::sample_racing_line`] の実体（`&World` を読むだけ。[`WorldView`] と [`RaceView`] が共有する）。
pub(crate) fn sample_racing_line_of(world: &World, step_m: f64) -> Vec<f64> {
    let Some(line) = world.racing_line() else {
        return Vec::new();
    };
    let track = world.track();
    let stations = stations_for(track.length(), step_m);
    let mut out = Vec::with_capacity(stations.len() * 3);
    for s in stations {
        push_vec3(&mut out, line.trajectory().world_at(s, track));
    }
    out
}

/// [`WorldView::sample_target_speed`] の実体（`&World` を読むだけ。[`WorldView`] と [`RaceView`] が共有する）。
pub(crate) fn sample_target_speed_of(world: &World, step_m: f64) -> Vec<f64> {
    let Some(line) = world.racing_line() else {
        return Vec::new();
    };
    stations_for(world.track().length(), step_m)
        .into_iter()
        .map(|s| line.speed_profile().v_at(s))
        .collect()
}

/// [`WorldView::driver_telemetry`] の実体（`&World` を読むだけ。[`WorldView`] と [`RaceView`] が共有する）。
pub(crate) fn driver_telemetry_of(world: &World) -> Vec<f64> {
    let n = world.vehicles().len();
    let mut out = Vec::with_capacity(n * DRIVER_TELEMETRY_STRIDE);
    for i in 0..n {
        match world.driver(VehicleId(i)) {
            Some(d) => {
                let p = d.plan();
                let per = d.perceived();
                out.push(1.0);
                out.push(p.t_target);
                out.push(p.v_target);
                out.push(p.lookahead_m);
                out.push(p.aim_s);
                out.push(d.intent().mode as u8 as f64);
                out.push(d.driver_state().confidence);
                out.push(per.s);
                out.push(per.t);
                out.push(per.heading_error);
                out.push(per.sideslip);
                out.push(per.grip_usage_max);
            }
            None => out.resize(out.len() + DRIVER_TELEMETRY_STRIDE, 0.0),
        }
    }
    out
}

/// [`WorldView::body_poses`] の実体（`&World` を読むだけ。[`WorldView`] と [`RaceView`] が共有する）。
pub(crate) fn body_poses_of(world: &World) -> Vec<f64> {
    let mut out = Vec::with_capacity(world.vehicles().len() * 7);
    for entry in world.vehicles() {
        let s = entry.vehicle.state();
        push_vec3(&mut out, s.position);
        push_quat(&mut out, s.orientation);
    }
    out
}

/// [`WorldView::wheel_poses`] の実体（`&World` を読むだけ。[`WorldView`] と [`RaceView`] が共有する）。
pub(crate) fn wheel_poses_of(world: &World) -> Vec<f64> {
    let mut out = Vec::with_capacity(world.vehicles().len() * 28);
    for entry in world.vehicles() {
        for w in WheelIndex::ALL {
            let (pos, rot) = entry.vehicle.wheel_world_transform(w);
            push_vec3(&mut out, pos);
            push_quat(&mut out, rot);
        }
    }
    out
}

/// [`WorldView::telemetry`] の実体（`&World` を読むだけ。[`WorldView`] と [`RaceView`] が共有する）。
pub(crate) fn telemetry_of(world: &World) -> Vec<f64> {
    let mut out = Vec::with_capacity(world.vehicles().len() * 25);
    for entry in world.vehicles() {
        let s = entry.vehicle.state();
        out.push(entry.coord.s);
        out.push(entry.coord.t);
        out.push(entry.laps_completed as f64);
        out.push(s.forward_speed());
        out.push(s.engine_rpm);
        out.push(s.gear as f64);
        out.push(s.last_input.steer);
        out.push(s.last_input.throttle);
        out.push(s.last_input.brake);
        for w in WheelIndex::ALL {
            let ws = &s.wheels[w as usize];
            out.push(ws.load);
            out.push(ws.slip_ratio);
            out.push(ws.slip_angle);
            out.push(ws.grip_usage);
        }
    }
    out
}

/// [`WorldView::standings`] の実体（`&World` を読むだけ。[`WorldView`] と [`RaceView`] が共有する）。
pub(crate) fn standings_of(world: &World) -> Vec<usize> {
    world.standings().into_iter().map(|id| id.0).collect()
}

/// 平坦な入力配列を 1 台ぶんずつ [`ControlInput`] へ切り出す。
///
/// [`INPUT_STRIDE`] に満たない端数は無視する（不完全な最終要素を捨てる）。
fn parse_inputs(inputs: &[f64]) -> Vec<ControlInput> {
    inputs
        .chunks_exact(INPUT_STRIDE)
        .map(|c| ControlInput {
            steer: c[0],
            throttle: c[1],
            brake: c[2],
            clutch: c[3],
            gear: c[4] as i8,
            drs: c[5] != 0.0,
        })
        .collect()
}

/// 能力値の平坦配列から [`DriverModel`] を組む。
///
/// 長さが [`DRIVER_MODEL_FIELDS`] でなければ [`DriverModel::balanced`]。
/// 範囲外の値は `World::spawn_with_driver` 内の `DriverModel::validate` が弾く
/// （ここではクランプで黙って通さない）。
fn driver_model_from_slice(a: &[f64]) -> DriverModel {
    if a.len() != DRIVER_MODEL_FIELDS {
        return DriverModel::balanced();
    }
    DriverModel {
        pace: a[0],
        braking_skill: a[1],
        cornering_skill: a[2],
        racecraft: a[3],
        aggression: a[4],
        consistency: a[5],
        overtaking_skill: a[6],
        defending_skill: a[7],
        wet_skill: a[8],
        tyre_management: a[9],
        risk_tolerance: a[10],
        reaction_time: a[11],
        spatial_awareness: a[12],
        error_rate: a[13],
    }
}

/// `Quat` を平坦な `[x, y, z, w]` として追加する。
fn push_quat(out: &mut Vec<f64>, q: sim_math::Quat) {
    out.push(q.x);
    out.push(q.y);
    out.push(q.z);
    out.push(q.w);
}

/// 幅の比 `ratio` を横オフセット `t` [m] へ変換する。`+t` は左。
fn lateral_offset(ratio: f64, width_left: f64, width_right: f64) -> f64 {
    if ratio >= 0.0 {
        ratio * width_left
    } else {
        ratio * width_right
    }
}

/// `Vec3` を平坦な `f64` 配列へ追加する。
fn push_vec3(out: &mut Vec<f64>, v: Vec3) {
    out.push(v.x);
    out.push(v.y);
    out.push(v.z);
}

/// [`RaceView::car_status`] の 1 台あたり要素数。
pub const CAR_STATUS_STRIDE: usize = 19;

/// 1 回の [`RaceView::step_sim`] で進めてよい Simulation Tick 数の上限。
///
/// [`MAX_SIM_STEPS_PER_CALL`]（自由走行用、8）の 128 倍。再生速度 ×64 でも 1 フレーム
/// （60 Hz）に必要な tick 数（64 / 60 に 1 フレーム遅れの余裕）を超えるが、背面タブ復帰時の
/// 暴走（数秒ぶんが一度に来る）はここで頭打ちにする。
pub const MAX_RACE_SIM_STEPS_PER_CALL: u32 = 1024;

/// [`sim_session::RaceSession`]（ピット・戦略・青旗・レースコントロール付きの 24 台のレース）を
/// 保持し、Engineering View 用の読み出しを提供する純 Rust 層。`wasm_bindgen` に依存しない。
///
/// 車ごとの読み出し（`telemetry` / `driver_telemetry` / `body_poses` / `wheel_poses` /
/// `sample_racing_line` / `sample_target_speed` / `standings`）は [`WorldView`] と**同じ関数**
/// （`*_of(&World)`）なので、レイアウトは同一。状態を変える経路は [`RaceView::step_sim`] だけ。
pub struct RaceView {
    session: sim_session::RaceSession,
}

impl RaceView {
    /// トラック・車両スペック・ピットレーン JSON から構築する。`arm`: 0 戦略なし、1 全車、
    /// 2 奇数番、3 偶数番。
    pub fn from_json(
        track_json: &str,
        vehicle_spec_json: &str,
        pit_json: &str,
        seed: u64,
        arm: u32,
    ) -> Result<RaceView, String> {
        let arm = sim_session::StrategyArm::from_code(arm)
            .ok_or_else(|| format!("unknown strategy arm {arm} (0 none, 1 all, 2 odd, 3 even)"))?;
        let session =
            sim_session::RaceSession::new(track_json, vehicle_spec_json, pit_json, seed, arm)
                .map_err(|e| e.to_string())?;
        Ok(RaceView { session })
    }

    /// [`RaceView::from_json`] with a PB2 race setup ([`sim_session::Pb2Config`]). `preset`:
    /// 0 the default (every switch off, the same race as `from_json`), 1 the present PB2 setup
    /// (`Pb2Config::pb2_current`: foundation, attack with ownership, AO1 + AA2 + MM1 + MJ1, ...),
    /// 2 the spectator app preset (`Pb2Config::app`, unlimited laps; mirrors FFI `SIM_PRESET_APP`
    /// without the GT3 variant, which the web view does not select).
    /// `mixed`: the four-variant field of the 6C races `n >= 7`.
    pub fn from_json_with_preset(
        track_json: &str,
        vehicle_spec_json: &str,
        pit_json: &str,
        seed: u64,
        arm: u32,
        preset: u32,
        mixed: bool,
    ) -> Result<RaceView, String> {
        let arm = sim_session::StrategyArm::from_code(arm)
            .ok_or_else(|| format!("unknown strategy arm {arm} (0 none, 1 all, 2 odd, 3 even)"))?;
        let config = match preset {
            0 => sim_session::Pb2Config {
                mixed,
                ..sim_session::Pb2Config::default()
            },
            1 => sim_session::Pb2Config::pb2_current(mixed),
            2 => sim_session::Pb2Config::app(mixed, sim_session::UNLIMITED_LAPS),
            _ => {
                return Err(format!(
                    "unknown preset {preset} (0 default, 1 pb2 current, 2 app)"
                ))
            }
        };
        let session = sim_session::RaceSession::new_with_config(
            track_json,
            vehicle_spec_json,
            pit_json,
            seed,
            arm,
            &config,
        )
        .map_err(|e| e.to_string())?;
        Ok(RaceView { session })
    }

    /// The completed passes so far from the `from`-th on, 3 elements each:
    /// `sim tick, car, passed car (-1 if none)` (read-only, `RaceSession::passes`).
    pub fn passes_from(&self, from: usize) -> Vec<f64> {
        let passes = self.session.passes();
        let mut out = Vec::with_capacity(passes.len().saturating_sub(from) * 3);
        for p in passes.iter().skip(from) {
            out.push(p.tick as f64);
            out.push(p.car as f64);
            out.push(p.opponent.map_or(-1.0, |o| o as f64));
        }
        out
    }

    /// The number of completed passes so far.
    pub fn pass_count(&self) -> usize {
        self.session.passes().len()
    }

    /// 車ごとの処理のプール（速度だけ。結果のビットは同じ）。
    pub fn set_step_pool(&mut self, pool: Option<std::sync::Arc<sim_core::pool::StepPool>>) {
        self.session.set_step_pool(pool);
    }

    /// 確認用（Engineering View `?retire=`）: `car` を `at_sim_tick` 以降の最初の tick で
    /// レースコントロールがリタイアさせる（[`sim_session::RaceSession::schedule_retire`]）。
    pub fn schedule_retire(&mut self, car: usize, at_sim_tick: u64) {
        self.session.schedule_retire(car, at_sim_tick);
    }

    /// `sim_steps` Simulation Tick 進める（[`MAX_RACE_SIM_STEPS_PER_CALL`] でクランプ）。
    pub fn step_sim(&mut self, sim_steps: u32) {
        self.session
            .step(sim_steps.min(MAX_RACE_SIM_STEPS_PER_CALL));
    }

    /// 進んだ**物理** tick 数。
    pub fn tick(&self) -> u64 {
        self.session.world().tick()
    }

    /// 進んだ **Simulation** tick 数（60 Hz）。
    pub fn sim_tick(&self) -> u64 {
        self.session.sim_tick()
    }

    /// 配置済みの車両数（24）。
    pub fn vehicle_count(&self) -> usize {
        self.session.world().vehicles().len()
    }

    /// トラック全長 [m]。
    pub fn track_length(&self) -> f64 {
        self.session.world().track().length()
    }

    /// レーシングラインのワールド座標（[`WorldView::sample_racing_line`] と同じ）。
    pub fn sample_racing_line(&self, step_m: f64) -> Vec<f64> {
        sample_racing_line_of(self.session.world(), step_m)
    }

    /// 目標速度（[`WorldView::sample_target_speed`] と同じ）。
    pub fn sample_target_speed(&self, step_m: f64) -> Vec<f64> {
        sample_target_speed_of(self.session.world(), step_m)
    }

    /// Driver テレメトリ（[`WorldView::driver_telemetry`] と同じレイアウト）。
    pub fn driver_telemetry(&self) -> Vec<f64> {
        driver_telemetry_of(self.session.world())
    }

    /// 車体重心の姿勢（[`WorldView::body_poses`] と同じレイアウト）。
    pub fn body_poses(&self) -> Vec<f64> {
        body_poses_of(self.session.world())
    }

    /// 車輪の姿勢（[`WorldView::wheel_poses`] と同じレイアウト）。
    pub fn wheel_poses(&self) -> Vec<f64> {
        wheel_poses_of(self.session.world())
    }

    /// テレメトリ（[`WorldView::telemetry`] と同じ 25 要素 × 台数）。
    pub fn telemetry(&self) -> Vec<f64> {
        telemetry_of(self.session.world())
    }

    /// `World::standings` の添字列（[`WorldView::standings`] と同じ。退場車の扱いは含まない。
    /// 表示順は [`RaceView::classification`]）。
    pub fn standings(&self) -> Vec<usize> {
        standings_of(self.session.world())
    }

    /// 表示順（退場していない車を `(laps, s)` 降順、その後ろに退場車）。
    pub fn classification(&self) -> Vec<usize> {
        self.session.classification()
    }

    /// 1 台あたり [`CAR_STATUS_STRIDE`] 要素の `f64`（`VehicleId` 順、順序固定）:
    ///
    /// `car, position, laps, s, t, speed_mps, pit_phase, stops, compound_id, stint_laps,
    /// fuel_kg, tyre_temp_front, tyre_temp_rear, pace_mode, run_state, dnf_reason,
    /// gap_to_leader_s, interval_s, last_lap_s`
    ///
    /// 列挙は `sim_session` の定数（`pit_phase`: 0 Racing, 1 Boxing, 2 InLane, 3 Stationary,
    /// 4 Released。`pace_mode`: 0 Normal, 1 Push, 2 Save, 3 戦略なし。`run_state`: 0 Running,
    /// 1 Retired, 2 Withdrawn。`dnf_reason`: 0 なし, 1 Beached, 2 ピット手続き, 3 その他）。
    /// 不明な値は NaN。
    pub fn car_status(&self) -> Vec<f64> {
        let status = self.session.car_status();
        let mut out = Vec::with_capacity(status.len() * CAR_STATUS_STRIDE);
        for c in status {
            out.extend_from_slice(&[
                c.car as f64,
                c.position as f64,
                c.laps as f64,
                c.s,
                c.t,
                c.speed_mps,
                c.pit_phase as f64,
                c.stops as f64,
                c.compound_id as f64,
                c.stint_laps as f64,
                c.fuel_kg,
                c.tyre_temp_front_c,
                c.tyre_temp_rear_c,
                c.pace_mode as f64,
                c.run_state as f64,
                c.dnf_reason as f64,
                c.gap_to_leader_s,
                c.interval_s,
                c.last_lap_s,
            ]);
        }
        out
    }

    /// グリーンフラッグの sim tick。まだなら `-1`。
    pub fn green_tick(&self) -> f64 {
        self.session.green_tick().map_or(-1.0, |t| t as f64)
    }

    /// ピットウィンドウ `[open, close]`（グリーンからの秒）。
    pub fn pit_window_s(&self) -> Vec<f64> {
        let (open, close) = self.session.pit_window_s();
        vec![open, close]
    }

    /// ピット路面の帯（[`sim_session::RaceSession::pit_lane_strip`]）。
    pub fn pit_lane_strip(&self, step_m: f64) -> Vec<f64> {
        self.session.pit_lane_strip(step_m)
    }

    /// ピットボックス（[`sim_session::RaceSession::pit_boxes`]）。
    pub fn pit_boxes(&self) -> Vec<f64> {
        self.session.pit_boxes()
    }

    /// 状態の digest（Phase 6D-2: 早送り・移動と通常再生のビット一致の確認用、読み出しのみ）。
    /// sim tick と、車体・車輪の姿勢、テレメトリ、`car_status` の全 `f64` のビットを FNV-1a 64 で
    /// 畳む。16 桁の 16 進文字列で返す。
    pub fn state_digest(&self) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut fold = |x: u64| {
            for b in x.to_le_bytes() {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        fold(self.sim_tick());
        for v in self
            .body_poses()
            .into_iter()
            .chain(self.wheel_poses())
            .chain(self.telemetry())
            .chain(self.car_status())
        {
            fold(v.to_bits());
        }
        format!("{h:016x}")
    }

    /// 内部の [`sim_session::RaceSession`]（読み出しのみ）。
    pub fn session(&self) -> &sim_session::RaceSession {
        &self.session
    }
}

// `wasm_bindgen` のマクロ展開は `unsafe extern "C"` を生成するため、
// crate 全体の `#![deny(unsafe_code)]` を満たせない。
// 例外をこのモジュールだけに閉じ込めることで、
// 「手書きの unsafe はどこにも無い」ことを構造的に保証する。
#[allow(unsafe_code)]
mod bindings {
    use super::TrackView;
    use sim_math::Vec3;
    use wasm_bindgen::prelude::*;

    /// トラックを WASM 側で保持し、JS から幾何を読み出すためのハンドル。
    ///
    /// 書き込み用のメソッドは意図的に存在しない。
    #[wasm_bindgen]
    pub struct WasmTrack {
        view: TrackView,
    }

    #[wasm_bindgen]
    impl WasmTrack {
        /// トラック定義 JSON から構築する。失敗時は `JsError`。
        #[wasm_bindgen(constructor)]
        pub fn new(track_json: &str) -> Result<WasmTrack, JsError> {
            let view =
                TrackView::from_json(track_json).map_err(|e| JsError::new(&e.to_string()))?;
            Ok(WasmTrack { view })
        }

        /// トラック名。
        pub fn name(&self) -> String {
            self.view.track().name().to_string()
        }

        /// 全長 [m]。
        pub fn length(&self) -> f64 {
            self.view.track().length()
        }

        /// セクター境界の `s` [m]。
        pub fn sector_boundaries(&self) -> Vec<f64> {
            self.view.track().sector_boundaries().to_vec()
        }

        /// スタート/フィニッシュ線の `s` [m]。
        pub fn start_finish_s(&self) -> f64 {
            self.view.track().start_finish_s()
        }

        /// 幅に対する比 `lateral_offset_ratio` の線。平坦な `[x, y, z, ...]`。
        ///
        /// `-1.0` で右端、`0.0` でセンターライン、`+1.0` で左端。
        pub fn sample_line(&self, lateral_offset_ratio: f64, step_m: f64) -> Vec<f64> {
            self.view.sample_line(lateral_offset_ratio, step_m)
        }

        /// 路面ポリゴン用。左端と右端を交互に並べた三角形ストリップ用頂点列。
        pub fn sample_surface(&self, step_m: f64) -> Vec<f64> {
            self.view.sample_surface(step_m)
        }

        /// 各サンプル点の曲率 [1/m]。`sample_surface` と同じ `step_m` で対応する。
        pub fn sample_curvature(&self, step_m: f64) -> Vec<f64> {
            self.view.sample_curvature(step_m)
        }

        /// 各サンプル点のバンク角 [rad]。
        pub fn sample_banking(&self, step_m: f64) -> Vec<f64> {
            self.view.sample_banking(step_m)
        }

        /// ワールド座標からトラック座標を求める。`[s, t]` を返す。
        pub fn world_to_track(&self, x: f64, y: f64, z: f64) -> Vec<f64> {
            let c = self.view.world_to_track(Vec3::new(x, y, z));
            vec![c.s, c.t]
        }
    }

    /// [`sim_core::World`] を WASM 側で保持し、JS から進めて読み出すためのハンドル。
    ///
    /// 状態を変える公開メソッドは [`WasmWorld::step`]（`ControlInput` 相当の数値列を
    /// 渡す）だけである。位置・速度・姿勢を直接書くメソッドは意図的に存在しない。
    #[wasm_bindgen]
    pub struct WasmWorld {
        view: super::WorldView,
    }

    #[wasm_bindgen]
    impl WasmWorld {
        /// トラック定義 JSON と車両スペック JSON から構築する。失敗時は `JsError`。
        #[wasm_bindgen(constructor)]
        pub fn new(track_json: &str, vehicle_spec_json: &str) -> Result<WasmWorld, JsError> {
            let view = super::WorldView::from_json(track_json, vehicle_spec_json)
                .map_err(|e| JsError::new(&e.to_string()))?;
            Ok(WasmWorld { view })
        }

        /// トラック局所座標 `(start_s, start_t)` に 1 台配置する。戻り値は添字。
        pub fn spawn(&mut self, start_s: f64, start_t: f64) -> Result<usize, JsError> {
            self.view
                .spawn(start_s, start_t)
                .map_err(|e| JsError::new(&e.to_string()))
        }

        /// `steps` 物理 tick 進める。`inputs` は 1 台あたり 6 要素
        /// `[steer, throttle, brake, clutch, gear, drs]` を平坦に並べた `Float64Array`。
        pub fn step(&mut self, steps: u32, inputs: &[f64]) {
            self.view.step(steps, inputs);
        }

        /// レースの乱数種を設定する（AI 車をスポーンする前に呼ぶ。既定 0）。
        pub fn set_race_seed(&mut self, seed: u64) {
            self.view.set_race_seed(seed);
        }

        /// 走行計画を生成して取り付ける（AI 車をスポーンする前に 1 回）。
        pub fn attach_racing_line(&mut self, step_m: f64) {
            self.view.attach_racing_line(step_m);
        }

        /// AI 付きでスポーンする。`abilities` は 14 要素の `Float64Array`
        /// （`DriverModel` の宣言順）。長さ違いは balanced ドライバー。
        pub fn spawn_driver(
            &mut self,
            start_s: f64,
            start_t: f64,
            abilities: &[f64],
        ) -> Result<usize, JsError> {
            self.view
                .spawn_driver(start_s, start_t, abilities)
                .map_err(|e| JsError::new(&e.to_string()))
        }

        /// `sim_steps` Simulation Tick 進める（1 tick = 4 物理 tick）。
        /// `manual` は 1 台あたり 6 要素の平坦配列で、AI 付きの車では無視される。
        pub fn step_sim(&mut self, sim_steps: u32, manual: &[f64]) {
            self.view.step_sim(sim_steps, manual);
        }

        /// 進んだ Simulation tick 数（`f64` で返す。デバッグ用途では 2^53 まで十分）。
        pub fn sim_tick(&self) -> f64 {
            self.view.sim_tick() as f64
        }

        /// レーシングラインのワールド座標 `[x,y,z,...]`。未取り付け / 不正 `step_m` で空。
        pub fn sample_racing_line(&self, step_m: f64) -> Vec<f64> {
            self.view.sample_racing_line(step_m)
        }

        /// レーシングライン各ステーションの目標速度 [m/s]。未取り付け / 不正 `step_m` で空。
        pub fn sample_target_speed(&self, step_m: f64) -> Vec<f64> {
            self.view.sample_target_speed(step_m)
        }

        /// Driver テレメトリ。1 台あたり 12 要素（並びは [`WorldView::driver_telemetry`]）。
        pub fn driver_telemetry(&self) -> Vec<f64> {
            self.view.driver_telemetry()
        }

        /// 進んだ tick 数。JS 側の扱いを単純にするため `f64` で返す
        /// （デバッグ用途では 2^53 tick まで正確で十分）。
        pub fn tick(&self) -> f64 {
            self.view.tick() as f64
        }

        /// 配置済みの車両数。
        pub fn vehicle_count(&self) -> usize {
            self.view.vehicle_count()
        }

        /// トラック全長 [m]。
        pub fn track_length(&self) -> f64 {
            self.view.track_length()
        }

        /// 車体重心のワールド姿勢。`[px,py,pz, qx,qy,qz,qw]` × 台数。
        pub fn body_poses(&self) -> Vec<f64> {
            self.view.body_poses()
        }

        /// 車輪のワールド姿勢。1 台あたり 4 輪 × 7 要素（FL, FR, RL, RR 順）。
        pub fn wheel_poses(&self) -> Vec<f64> {
            self.view.wheel_poses()
        }

        /// テレメトリ。1 台あたり 25 要素（並びは [`WorldView::telemetry`] を参照）。
        pub fn telemetry(&self) -> Vec<f64> {
            self.view.telemetry()
        }

        /// 順位（`(laps, s)` の辞書順の添字列）。
        pub fn standings(&self) -> Vec<usize> {
            self.view.standings()
        }
    }

    /// ピット・戦略・青旗・レースコントロール付きの 24 台のレース（Phase 6D）を WASM 側で
    /// 保持するハンドル。`WasmWorld` と同じ読み出しレイアウトに、レース状態を足したもの。
    /// 状態を変える公開メソッドは [`WasmRace::step_sim`] だけ。
    #[wasm_bindgen]
    pub struct WasmRace {
        view: super::RaceView,
    }

    /// このビルドがスレッド付き（`+atomics`、共有メモリ）か。
    #[wasm_bindgen]
    pub fn threads_supported() -> bool {
        cfg!(target_feature = "atomics")
    }

    #[cfg(target_feature = "atomics")]
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = globalThis, js_name = __simSpawnPoolWorker)]
        fn spawn_pool_worker(ptr: u32);
    }

    /// プールのワーカー本体（Phase 6D-3）。`ptr` は [`WasmRace::enable_threads`] が渡した、
    /// `Box<Box<dyn FnOnce() + Send>>` の生ポインタ。プールが閉じるまで戻らない。
    #[cfg(target_feature = "atomics")]
    #[wasm_bindgen]
    pub fn pool_worker_entry(ptr: u32) {
        // SAFETY: `ptr` は enable_threads が Box::into_raw で作り、ちょうど 1 回だけここへ渡す。
        let f = unsafe { Box::from_raw(ptr as usize as *mut Box<dyn FnOnce() + Send>) };
        (*f)();
    }

    #[wasm_bindgen]
    impl WasmRace {
        /// トラック・車両スペック・ピットレーン JSON から構築する。`seed` は `BigInt`（u64）、
        /// `arm` は 0 戦略なし / 1 全車 / 2 奇数番 / 3 偶数番。失敗時は `JsError`。
        #[wasm_bindgen(constructor)]
        pub fn new(
            track_json: &str,
            vehicle_spec_json: &str,
            pit_json: &str,
            seed: u64,
            arm: u32,
        ) -> Result<WasmRace, JsError> {
            let view =
                super::RaceView::from_json(track_json, vehicle_spec_json, pit_json, seed, arm)
                    .map_err(|e| JsError::new(&e))?;
            Ok(WasmRace { view })
        }

        /// [`WasmRace::new`] with a PB2 race setup: `preset` 0 default (same race as `new`),
        /// 1 the present PB2 setup (AO1 + AA2 + MM1 + MJ1 on); `mixed` the four-variant field.
        pub fn with_preset(
            track_json: &str,
            vehicle_spec_json: &str,
            pit_json: &str,
            seed: u64,
            arm: u32,
            preset: u32,
            mixed: bool,
        ) -> Result<WasmRace, JsError> {
            let view = super::RaceView::from_json_with_preset(
                track_json,
                vehicle_spec_json,
                pit_json,
                seed,
                arm,
                preset,
                mixed,
            )
            .map_err(|e| JsError::new(&e))?;
            Ok(WasmRace { view })
        }

        /// Completed passes from the `from`-th on: `[tick, car, passed car (-1 none)] x k`.
        pub fn passes_from(&self, from: usize) -> Vec<f64> {
            self.view.passes_from(from)
        }

        /// The number of completed passes so far.
        pub fn pass_count(&self) -> usize {
            self.view.pass_count()
        }

        /// `sim_steps` Simulation Tick 進める（1 回 1024 でクランプ）。
        pub fn step_sim(&mut self, sim_steps: u32) {
            self.view.step_sim(sim_steps);
        }

        /// 確認用（`?retire=`）: `car` を `at_sim_tick` 以降の最初の tick でリタイアさせる。
        /// 最初の `step_sim` の前に呼ぶ。`at_sim_tick` は Number（整数）。
        pub fn schedule_retire(&mut self, car: usize, at_sim_tick: f64) {
            self.view.schedule_retire(car, at_sim_tick.max(0.0) as u64);
        }

        /// Phase 6D-3: 車ごとの処理を `threads` スレッドで並列にする（`sim_core::pool::StepPool`。
        /// 結果のビットは同じ）。スレッド付きビルド（`+atomics`）でだけ効き、各ワーカーは
        /// JS の `globalThis.__simSpawnPoolWorker(ptr)` が同じメモリを共有する Web Worker で起動し、
        /// そこで [`pool_worker_entry`] を呼ぶ。最初の `step_sim` の前に、全ワーカーが走り始めて
        /// いること（JS 側で待つ）。戻り値は使うスレッド数（スレッドなしのビルドは常に 1）。
        pub fn enable_threads(&mut self, threads: u32) -> u32 {
            #[cfg(target_feature = "atomics")]
            {
                if threads > 1 {
                    let pool = sim_core::pool::StepPool::with_spawner(threads as usize, &|f| {
                        let ptr = Box::into_raw(Box::new(f)) as usize as u32;
                        spawn_pool_worker(ptr);
                    });
                    let n = pool.threads() as u32;
                    self.view.set_step_pool(Some(std::sync::Arc::new(pool)));
                    return n;
                }
                1
            }
            #[cfg(not(target_feature = "atomics"))]
            {
                let _ = threads;
                1
            }
        }

        /// 進んだ Simulation tick 数（`f64`）。
        pub fn sim_tick(&self) -> f64 {
            self.view.sim_tick() as f64
        }

        /// 進んだ物理 tick 数（`f64`）。
        pub fn tick(&self) -> f64 {
            self.view.tick() as f64
        }

        /// 配置済みの車両数（24）。
        pub fn vehicle_count(&self) -> usize {
            self.view.vehicle_count()
        }

        /// トラック全長 [m]。
        pub fn track_length(&self) -> f64 {
            self.view.track_length()
        }

        /// レーシングラインのワールド座標 `[x,y,z,...]`（`WasmWorld` と同じ）。
        pub fn sample_racing_line(&self, step_m: f64) -> Vec<f64> {
            self.view.sample_racing_line(step_m)
        }

        /// 目標速度 [m/s]（`WasmWorld` と同じ）。
        pub fn sample_target_speed(&self, step_m: f64) -> Vec<f64> {
            self.view.sample_target_speed(step_m)
        }

        /// Driver テレメトリ。1 台あたり 12 要素（`WasmWorld` と同じ）。
        pub fn driver_telemetry(&self) -> Vec<f64> {
            self.view.driver_telemetry()
        }

        /// 車体重心の姿勢。`[px,py,pz, qx,qy,qz,qw]` × 台数（`WasmWorld` と同じ）。
        pub fn body_poses(&self) -> Vec<f64> {
            self.view.body_poses()
        }

        /// 車輪の姿勢。1 台 4 輪 × 7 要素（`WasmWorld` と同じ）。
        pub fn wheel_poses(&self) -> Vec<f64> {
            self.view.wheel_poses()
        }

        /// テレメトリ。1 台あたり 25 要素（`WasmWorld` と同じ）。
        pub fn telemetry(&self) -> Vec<f64> {
            self.view.telemetry()
        }

        /// `World::standings`（`(laps, s)` 降順の添字列。`WasmWorld` と同じ）。
        pub fn standings(&self) -> Vec<usize> {
            self.view.standings()
        }

        /// 表示順の添字列（退場していない車、続いて退場車）。
        pub fn classification(&self) -> Vec<usize> {
            self.view.classification()
        }

        /// `car_status()` の 1 台あたり要素数（19）。
        pub fn car_status_stride(&self) -> usize {
            super::CAR_STATUS_STRIDE
        }

        /// 全車のレース状態。1 台あたり [`car_status_stride`] 要素（`VehicleId` 順）:
        /// `car, position, laps, s, t, speed_mps, pit_phase, stops, compound_id, stint_laps,
        /// fuel_kg, tyre_temp_front, tyre_temp_rear, pace_mode, run_state, dnf_reason,
        /// gap_to_leader_s, interval_s, last_lap_s`。不明は NaN。
        pub fn car_status(&self) -> Vec<f64> {
            self.view.car_status()
        }

        /// グリーンフラッグの sim tick。まだなら `-1`。
        pub fn green_tick(&self) -> f64 {
            self.view.green_tick()
        }

        /// ピットウィンドウ `[open, close]`（グリーンからの秒）。
        pub fn pit_window_s(&self) -> Vec<f64> {
            self.view.pit_window_s()
        }

        /// ピット路面の帯。`[x,y,z,...]` で、内側の縁・外側の縁（`t` が小さい方・大きい方）の
        /// 組を `entry_start_s` から `exit_end_s` まで並べる（三角形ストリップ用）。
        pub fn pit_lane_strip(&self, step_m: f64) -> Vec<f64> {
            self.view.pit_lane_strip(step_m)
        }

        /// ピットボックス。1 箱あたり `[x, y, z, heading_rad]`
        /// （`heading_rad = atan2(-tangent.z, tangent.x)`、three.js の `rotation.y`）。
        pub fn pit_boxes(&self) -> Vec<f64> {
            self.view.pit_boxes()
        }

        /// 状態の digest（16 桁の 16 進、[`super::RaceView::state_digest`]）。
        pub fn state_digest(&self) -> String {
            self.view.state_digest()
        }
    }
}

pub use bindings::{threads_supported, WasmRace, WasmTrack, WasmWorld};

#[cfg(test)]
mod tests {
    use super::*;

    /// Aoyama Ring。アセットが唯一の正であり、テストは同梱した実体を使う。
    const AOYAMA: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");

    const STEP: f64 = 1.0;

    fn view() -> TrackView {
        TrackView::from_json(AOYAMA).expect("aoyama ring must load")
    }

    fn vertex(flat: &[f64], i: usize) -> Vec3 {
        Vec3::new(flat[i * 3], flat[i * 3 + 1], flat[i * 3 + 2])
    }

    #[test]
    fn wasm_track_builds_from_asset() {
        let v = view();
        let def = sim_track::track_from_json_str(AOYAMA).expect("definition must parse");
        let track = Track::build(&def).expect("track must build");

        assert_eq!(v.track().name(), track.name());
        assert_eq!(v.track().length(), track.length());
        assert!(v.track().length() > 0.0);
    }

    #[test]
    fn sample_surface_is_consistent() {
        let v = view();
        let length = v.track().length();
        let expected_stations = (length / STEP).ceil() as usize + 1;

        let flat = v.sample_surface(STEP);
        assert_eq!(flat.len() % 3, 0);
        let vertices = flat.len() / 3;
        assert_eq!(vertices, 2 * expected_stations);
        // 仕様どおり 2 * ceil(length/step) + 2 であることを別式でも確認する。
        assert_eq!(vertices, 2 * (length / STEP).ceil() as usize + 2);

        assert!(flat.iter().all(|x| x.is_finite()), "all vertices finite");

        let stations = v.stations(STEP);
        assert_eq!(stations.len(), expected_stations);
        for (i, &s) in stations.iter().enumerate() {
            let f = v.track().frame_at(s);
            let left = vertex(&flat, 2 * i);
            let right = vertex(&flat, 2 * i + 1);
            let width = left.distance(right);
            assert!(
                (width - (f.width_left + f.width_right)).abs() < 1.0e-6,
                "station {i}: width {width} != {}",
                f.width_left + f.width_right
            );
        }

        // 閉じたトラックなので継ぎ目は厳密に一致する。
        let first_left = vertex(&flat, 0);
        let last_left = vertex(&flat, 2 * (expected_stations - 1));
        assert_eq!(first_left, last_left, "seam must close exactly");
    }

    #[test]
    fn sample_line_offsets() {
        let v = view();
        let stations = v.stations(STEP);
        let center = v.sample_line(0.0, STEP);
        let left = v.sample_line(1.0, STEP);
        let right = v.sample_line(-1.0, STEP);

        assert_eq!(center.len(), stations.len() * 3);
        assert_eq!(left.len(), center.len());
        assert_eq!(right.len(), center.len());

        for (i, &s) in stations.iter().enumerate() {
            let f = v.track().frame_at(s);
            assert!(vertex(&center, i).distance(f.position) < 1.0e-12);
            let expect_left = f.position + f.lateral * f.width_left;
            let expect_right = f.position - f.lateral * f.width_right;
            assert!(vertex(&left, i).distance(expect_left) < 1.0e-12);
            assert!(vertex(&right, i).distance(expect_right) < 1.0e-12);
        }

        // 左右の端は sample_surface と一致しなければならない。
        let surface = v.sample_surface(STEP);
        for i in 0..stations.len() {
            assert_eq!(vertex(&left, i), vertex(&surface, 2 * i));
            assert_eq!(vertex(&right, i), vertex(&surface, 2 * i + 1));
        }
    }

    #[test]
    fn sample_curvature_matches_track() {
        let v = view();
        let stations = v.stations(STEP);
        let curvature = v.sample_curvature(STEP);
        let banking = v.sample_banking(STEP);

        assert_eq!(curvature.len(), stations.len());
        assert_eq!(banking.len(), stations.len());

        for (i, &s) in stations.iter().enumerate() {
            let f = v.track().frame_at(s);
            assert_eq!(curvature[i], f.curvature);
            assert_eq!(banking[i], f.banking);
        }

        // 曲率が全区間ゼロなら着色は意味を持たない。実データであることを確認する。
        assert!(curvature.iter().any(|k| k.abs() > 1.0e-3));
        assert!(banking.iter().any(|b| b.abs() > 1.0e-3));
    }

    #[test]
    fn world_to_track_roundtrip() {
        let v = view();
        let stations = v.stations(STEP);
        let center = v.sample_line(0.0, STEP);
        let length = v.track().length();

        for (i, &s) in stations.iter().enumerate() {
            let c = v.world_to_track(vertex(&center, i));
            assert!(c.t.abs() < 1.0e-6, "station {i}: t = {}", c.t);
            let ds = v.track().signed_delta_s(v.track().wrap_s(s), c.s).abs();
            assert!(ds < 1.0e-3, "station {i}: ds = {ds} (length {length})");
        }

        // センターライン以外でも t が復元できること。
        let left = v.sample_line(1.0, STEP);
        for (i, &s) in stations.iter().enumerate() {
            let f = v.track().frame_at(s);
            let c = v.world_to_track(vertex(&left, i));
            assert!(
                (c.t - f.width_left).abs() < 1.0e-3,
                "station {i}: t = {} expected {}",
                c.t,
                f.width_left
            );
        }
    }

    #[test]
    fn invalid_json_returns_error() {
        assert!(TrackView::from_json("").is_err(), "empty");
        assert!(TrackView::from_json("{ not json").is_err(), "malformed");
        assert!(
            TrackView::from_json(r#"{"schema_version":999,"track":{}}"#).is_err(),
            "unsupported version"
        );
        assert!(
            TrackView::from_json(r#"{"schema_version":1,"track":{}}"#).is_err(),
            "missing fields"
        );
    }

    #[test]
    fn invalid_step_returns_empty() {
        let v = view();
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, 1.0e-9] {
            assert!(v.stations(bad).is_empty(), "stations({bad})");
            assert!(v.sample_line(0.0, bad).is_empty(), "sample_line({bad})");
            assert!(v.sample_surface(bad).is_empty(), "sample_surface({bad})");
            assert!(
                v.sample_curvature(bad).is_empty(),
                "sample_curvature({bad})"
            );
            assert!(v.sample_banking(bad).is_empty(), "sample_banking({bad})");
        }
    }

    // ------------------------------------------------------------------------------------
    // WorldView（TASK-1B-3）
    // ------------------------------------------------------------------------------------

    /// GT Proto A。物理と見た目の共通の正であるアセットをそのまま使う。
    const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");

    /// スポーン地点。S/F ストレート上（バンクほぼ 0）に置く。
    const SPAWN_S: f64 = 40.0;

    fn world_view() -> WorldView {
        WorldView::from_json(AOYAMA, SPEC).expect("aoyama ring + gt proto a must load")
    }

    /// 1 台ぶんの入力（`throttle`, `gear`）を平坦配列にする。
    fn drive(throttle: f64, brake: f64, steer: f64, gear: i8) -> Vec<f64> {
        vec![steer, throttle, brake, 0.0, gear as f64, 0.0]
    }

    #[test]
    fn t_ev_a1_worldview_builds_and_spawns() {
        let mut wv = world_view();
        assert_eq!(wv.vehicle_count(), 0);
        let id = wv.spawn(SPAWN_S, 0.0).expect("spawn on S/F straight");
        assert_eq!(id, 0);
        assert_eq!(wv.vehicle_count(), 1);
        assert!((wv.track_length() - 4139.0).abs() < 2.0);

        // 不正なスペック / トラックは弾かれる。
        assert!(WorldView::from_json("{ not json", SPEC).is_err());
        assert!(WorldView::from_json(AOYAMA, r#"{"schema_version":1}"#).is_err());
        // 非有限のスポーン座標。
        assert!(world_view().spawn(f64::NAN, 0.0).is_err());
    }

    #[test]
    fn t_ev_a2_body_poses_match_world_truth() {
        let mut wv = world_view();
        wv.spawn(SPAWN_S, 0.0).unwrap();
        let inputs = drive(0.4, 0.0, 0.0, 1);
        for _ in 0..300 {
            wv.step(1, &inputs);
        }
        let poses = wv.body_poses();
        let truth = wv.world().vehicles()[0].vehicle.state();
        assert!((poses[0] - truth.position.x).abs() < 1.0e-6);
        assert!((poses[1] - truth.position.y).abs() < 1.0e-6);
        assert!((poses[2] - truth.position.z).abs() < 1.0e-6);
        assert!((poses[3] - truth.orientation.x).abs() < 1.0e-6);
        assert!((poses[4] - truth.orientation.y).abs() < 1.0e-6);
        assert!((poses[5] - truth.orientation.z).abs() < 1.0e-6);
        assert!((poses[6] - truth.orientation.w).abs() < 1.0e-6);
        // 実際に前進していること（テストが自明でないことの確認）。
        assert!(truth.forward_speed() > 1.0, "car should be moving");
    }

    #[test]
    fn t_ev_a3_wheel_poses_match_transform() {
        let mut wv = world_view();
        wv.spawn(SPAWN_S, 0.0).unwrap();
        let inputs = drive(0.3, 0.0, 0.1, 1);
        for _ in 0..200 {
            wv.step(1, &inputs);
        }
        let poses = wv.wheel_poses();
        let vehicle = &wv.world().vehicles()[0].vehicle;
        for (k, w) in WheelIndex::ALL.into_iter().enumerate() {
            let (pos, rot) = vehicle.wheel_world_transform(w);
            let b = k * 7;
            assert!((poses[b] - pos.x).abs() < 1.0e-9, "wheel {w:?} x");
            assert!((poses[b + 1] - pos.y).abs() < 1.0e-9, "wheel {w:?} y");
            assert!((poses[b + 2] - pos.z).abs() < 1.0e-9, "wheel {w:?} z");
            assert!((poses[b + 3] - rot.x).abs() < 1.0e-9, "wheel {w:?} qx");
            assert!((poses[b + 4] - rot.y).abs() < 1.0e-9, "wheel {w:?} qy");
            assert!((poses[b + 5] - rot.z).abs() < 1.0e-9, "wheel {w:?} qz");
            assert!((poses[b + 6] - rot.w).abs() < 1.0e-9, "wheel {w:?} qw");
        }
    }

    #[test]
    fn t_ev_a4_determinism() {
        let run = || {
            let mut wv = world_view();
            wv.spawn(SPAWN_S, 0.0).unwrap();
            for i in 0..500u32 {
                // 時間変化する入力で駆動する。
                let steer = if i > 200 { 0.05 } else { 0.0 };
                wv.step(1, &drive(0.5, 0.0, steer, 2));
            }
            (wv.body_poses(), wv.telemetry())
        };
        let (a_poses, a_tele) = run();
        let (b_poses, b_tele) = run();
        assert_eq!(a_poses, b_poses, "body_poses must be bit-identical");
        assert_eq!(a_tele, b_tele, "telemetry must be bit-identical");
    }

    #[test]
    fn t_ev_a5_step_count_is_capped() {
        let mut wv = world_view();
        wv.spawn(SPAWN_S, 0.0).unwrap();
        wv.step(1000, &drive(0.2, 0.0, 0.0, 1));
        assert_eq!(wv.tick(), MAX_STEPS_PER_CALL as u64);
        wv.step(5, &drive(0.2, 0.0, 0.0, 1));
        assert_eq!(wv.tick(), MAX_STEPS_PER_CALL as u64 + 5);
    }

    #[test]
    fn t_ev_a6_flat_input_layout() {
        let mut wv = world_view();
        wv.spawn(SPAWN_S, 0.0).unwrap();
        // [steer, throttle, brake, clutch, gear, drs]
        let inputs = [0.0, 1.0, 0.0, 0.0, 1.0, 0.0];
        for _ in 0..120 {
            wv.step(1, &inputs);
        }
        let tele = wv.telemetry();
        // telemetry[3] = forward_speed, telemetry[5] = gear
        assert!(tele[3] > 0.0, "throttle=1 should produce forward motion");
        assert_eq!(tele[5], 1.0, "gear should be engaged");
        // 端数の入力要素は無視される（パニックしない）。
        wv.step(1, &[0.0, 0.5, 0.0]);
    }

    #[test]
    fn t_ev_a7_telemetry_layout() {
        let mut wv = world_view();
        wv.spawn(SPAWN_S, 0.0).unwrap();
        for _ in 0..60 {
            wv.step(1, &drive(0.3, 0.0, 0.0, 1));
        }
        let tele = wv.telemetry();
        assert_eq!(tele.len(), 25, "one vehicle => 25 elements");

        let entry = &wv.world().vehicles()[0];
        let s = entry.vehicle.state();
        assert_eq!(tele[0], entry.coord.s);
        assert_eq!(tele[1], entry.coord.t);
        assert_eq!(tele[2], entry.laps_completed as f64);
        assert_eq!(tele[3], s.forward_speed());
        assert_eq!(tele[4], s.engine_rpm);
        assert_eq!(tele[5], s.gear as f64);
        assert_eq!(tele[6], s.last_input.steer);
        assert_eq!(tele[7], s.last_input.throttle);
        assert_eq!(tele[8], s.last_input.brake);
        // 4 輪 × [load, slip_ratio, slip_angle, grip_usage]
        for (k, w) in WheelIndex::ALL.into_iter().enumerate() {
            let ws = &s.wheels[w as usize];
            let b = 9 + k * 4;
            assert_eq!(tele[b], ws.load);
            assert_eq!(tele[b + 1], ws.slip_ratio);
            assert_eq!(tele[b + 2], ws.slip_angle);
            assert_eq!(tele[b + 3], ws.grip_usage);
        }
    }

    #[test]
    fn t_ev_a_standings_delegates_to_world() {
        let mut wv = world_view();
        wv.spawn(SPAWN_S, 0.0).unwrap();
        wv.spawn(SPAWN_S - 20.0, 0.0).unwrap();
        for _ in 0..120 {
            wv.step(
                2,
                &[0.0, 0.6, 0.0, 0.0, 1.0, 0.0, 0.0, 0.2, 0.0, 0.0, 1.0, 0.0],
            );
        }
        // 前方（s が大きい）の車が首位。ワールド距離では並べない。
        let standings = wv.standings();
        assert_eq!(standings.len(), 2);
        assert_eq!(standings[0], 0);
    }

    // ------------------------------------------------------------------------------------
    // T-WASM-AI-01（TASK-2-3）— Driver / RacingLine 境界の型変換
    // ------------------------------------------------------------------------------------

    /// バランス型ドライバーの能力値 14 個（`DriverModel` 宣言順）。
    fn balanced_abilities() -> [f64; DRIVER_MODEL_FIELDS] {
        [
            0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.25, 0.5, 0.5,
        ]
    }

    #[test]
    fn t_wasm_ai_01_boundary_shapes() {
        let mut wv = world_view();

        // RacingLine 未取り付けなら sample_* は空。
        assert!(wv.sample_racing_line(2.0).is_empty());
        assert!(wv.sample_target_speed(2.0).is_empty());
        // 未取り付けで spawn_driver は Err。
        assert!(wv
            .spawn_driver(SPAWN_S, 0.0, &balanced_abilities())
            .is_err());

        wv.set_race_seed(42);
        wv.attach_racing_line(2.0);
        let i0 = wv
            .spawn_driver(SPAWN_S, 0.0, &balanced_abilities())
            .unwrap();
        let i1 = wv
            .spawn_driver(SPAWN_S - 15.0, 0.0, &balanced_abilities())
            .unwrap();
        assert_eq!((i0, i1), (0, 1));
        // 長さ違いの能力値配列は balanced にフォールバック（Err にしない）。
        let i2 = wv.spawn_driver(SPAWN_S - 30.0, 0.0, &[0.9, 0.9]).unwrap();
        assert_eq!(i2, 2);

        // driver_telemetry の長さ。
        let dt = wv.driver_telemetry();
        assert_eq!(dt.len(), wv.vehicle_count() * DRIVER_TELEMETRY_STRIDE);
        for k in 0..3 {
            assert_eq!(dt[k * DRIVER_TELEMETRY_STRIDE], 1.0, "has_driver flag");
        }

        // sample_racing_line: ステーション数が TrackView::stations と一致し、
        // 各点が trajectory.world_at(s_i) と一致する。
        let step = 3.0;
        let stations = stations_for(wv.track_length(), step);
        let line = wv.sample_racing_line(step);
        let vtar = wv.sample_target_speed(step);
        assert_eq!(line.len(), stations.len() * 3);
        assert_eq!(vtar.len(), stations.len());
        let rl = wv.world().racing_line().expect("racing line attached");
        let track = wv.world().track();
        for (i, &s) in stations.iter().enumerate() {
            let w = rl.trajectory().world_at(s, track);
            assert!((line[i * 3] - w.x).abs() < 1e-9, "x @ station {i}");
            assert!((line[i * 3 + 1] - w.y).abs() < 1e-9, "y @ station {i}");
            assert!((line[i * 3 + 2] - w.z).abs() < 1e-9, "z @ station {i}");
            assert!(
                (vtar[i] - rl.speed_profile().v_at(s)).abs() < 1e-9,
                "v @ station {i}"
            );
        }

        // 異常な step_m は空（TrackView::sample_* と同じ挙動）。
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, 1.0e-9] {
            assert!(wv.sample_racing_line(bad).is_empty(), "racing_line({bad})");
            assert!(
                wv.sample_target_speed(bad).is_empty(),
                "target_speed({bad})"
            );
        }

        // step_sim は MAX_SIM_STEPS_PER_CALL でクランプ。1 sim tick = 4 物理 tick。
        let before = wv.tick();
        wv.step_sim(1000, &[]);
        assert_eq!(wv.tick() - before, MAX_SIM_STEPS_PER_CALL as u64 * 4);
        assert_eq!(wv.sim_tick(), MAX_SIM_STEPS_PER_CALL as u64);
    }

    #[test]
    fn t_wasm_ai_seed_determinism() {
        // 同一 seed・同一スポーン・同一入力で bit 一致（境界越しの決定性）。
        let run = || {
            let mut wv = world_view();
            wv.set_race_seed(7);
            wv.attach_racing_line(2.0);
            wv.spawn_driver(SPAWN_S, 0.0, &balanced_abilities())
                .unwrap();
            wv.spawn_driver(SPAWN_S - 15.0, 0.0, &balanced_abilities())
                .unwrap();
            let start = wv.body_poses();
            for _ in 0..300 {
                wv.step_sim(1, &[]);
            }
            (start, wv.body_poses(), wv.driver_telemetry())
        };
        let (s0, pa, ta) = run();
        let (_, pb, tb) = run();
        assert_eq!(pa, pb, "body_poses must be bit-identical");
        assert_eq!(ta, tb, "driver_telemetry must be bit-identical");
        // AI が実際に車を動かしていること（テストが自明でない証拠）。x-z 平面の変位。
        let moved = ((pa[0] - s0[0]).powi(2) + (pa[2] - s0[2]).powi(2)).sqrt();
        assert!(moved > 10.0, "car should have moved (got {moved:.2} m)");
    }
}

#[cfg(test)]
mod race_tests {
    use super::*;

    const AOYAMA: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
    const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
    const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

    #[test]
    fn race_view_layouts_match_world_view() {
        let mut r = RaceView::from_json(AOYAMA, SPEC, PIT, 0x6C0A_0051, 1).expect("race builds");
        r.step_sim(300);
        assert_eq!(r.sim_tick(), 300);
        let n = r.vehicle_count();
        assert_eq!(n, 24);
        assert_eq!(r.body_poses().len(), n * 7);
        assert_eq!(r.wheel_poses().len(), n * 28);
        assert_eq!(r.telemetry().len(), n * 25);
        assert_eq!(r.driver_telemetry().len(), n * DRIVER_TELEMETRY_STRIDE);
        assert!(!r.sample_racing_line(5.0).is_empty());
        assert_eq!(
            r.sample_racing_line(5.0).len(),
            r.sample_target_speed(5.0).len() * 3
        );
        let st = r.car_status();
        assert_eq!(st.len(), n * CAR_STATUS_STRIDE);
        assert!(st
            .chunks(CAR_STATUS_STRIDE)
            .enumerate()
            .all(|(i, c)| c[0] == i as f64));
        let mut order = r.classification();
        order.sort_unstable();
        assert_eq!(order, (0..n).collect::<Vec<_>>());
        assert!(r.green_tick() >= 0.0);
        assert_eq!(r.pit_window_s().len(), 2);
        assert!(!r.pit_lane_strip(5.0).is_empty());
        assert_eq!(r.pit_boxes().len(), 24 * 4);
        assert!(RaceView::from_json(AOYAMA, SPEC, PIT, 1, 9).is_err());
    }

    /// Phase 6D-2: 早送り（大きな塊）と通常再生（1 フレーム数 tick）で、同じ tick の状態が
    /// ビット一致する。移動は tick を積むだけなので、塊の大きさに依らない。
    #[test]
    fn chunked_stepping_matches_frame_stepping() {
        const T: u64 = 1500;
        let mut fast = RaceView::from_json(AOYAMA, SPEC, PIT, 0x6C0A_0051, 1).unwrap();
        let mut normal = RaceView::from_json(AOYAMA, SPEC, PIT, 0x6C0A_0051, 1).unwrap();
        fast.step_sim(1024);
        fast.step_sim((T - 1024) as u32);
        let mut frame = [1u32, 3, 8, 2, 8, 5].iter().cycle();
        while normal.sim_tick() < T {
            let n = (*frame.next().unwrap() as u64).min(T - normal.sim_tick());
            normal.step_sim(n as u32);
        }
        assert_eq!(fast.sim_tick(), T);
        assert_eq!(fast.state_digest(), normal.state_digest());
        // 1 tick 違えば digest も違う（確認の感度）。
        normal.step_sim(1);
        assert_ne!(fast.state_digest(), normal.state_digest());
    }
}
