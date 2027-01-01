//! `sim-ffi` — UE5（または任意のネイティブエンジン）向けの C-ABI 境界。
//!
//! `crates/sim-wasm` がブラウザ/WASM 向けに行っているのと同じことを、C ABI 越しに行う
//! （DECISIONS.md ADR-0007）。この crate はロジックを持たない。
//!
//! - **読み取り専用スナップショットのみ**（[`WorldHandle::body_poses`] /
//!   [`WorldHandle::wheel_poses`] / [`WorldHandle::telemetry`]）。
//!   Transform / Position / Velocity を書き込む経路は存在しない
//!   （原則 1）。状態を進める唯一の経路は [`WorldHandle::step`]
//!   （内部で [`sim_core::World::step_sim_tick`] を呼ぶだけで、これは
//!   実シミュレーションの駆動経路そのものである）。
//! - この crate は Rendering / UI / Camera を一切知らない（原則 4）。
//!   座標はシミュレーション規約（SI メートル・右手系・`+Y` 上・`+t` 左）のまま出す。
//!   ハンドネス反転・cm 変換は呼び出し側（UE 側 C++ アダプタ）の責務
//!   （ADR-0007 が明示）。
//! - `VehicleState` を書き換える経路はここにはない（原則 8）。
//!
//! # 構成
//!
//! | 層 | 型 | 役割 |
//! |----|----|------|
//! | 純 Rust | [`WorldHandle`] | [`sim_core::World`] の保持・進行・読み出し。`unsafe` に依存しない |
//! | 境界 | `ffi` モジュール | [`WorldHandle`] への薄い `unsafe extern "C"` ラッパ。型変換とバッファ書き込みのみ |
//!
//! テストは純 Rust 層（[`WorldHandle`]）に対して直接書く。これにより
//! `cargo test -p sim-ffi`（`rlib` ターゲット）が DLL を経由せずに境界ロジックを検証できる
//! （ADR-0007 §3・Cargo.toml の `crate-type = ["cdylib", "rlib"]`）。
//!
//! # `panic` 戦略と `catch_unwind` について
//!
//! ワークスペースルートの `Cargo.toml` は `[profile.release]` で `panic` を
//! 指定しない（既定の unwind）。したがって `ffi` モジュール内の
//! `catch_unwind` は release cdylib でも実際にパニックを捕捉し、
//! エラーコードへ変換できる（ADR-0007 の設計どおり）。
//! 以前は `panic = "abort"` が設定されており、その下では unwind 自体が
//! 起きず `catch_unwind` が効かなかったため、ワークスペース設定を
//! unwind へ統一した。決定性のための `codegen-units = 1` と `lto` は維持する。
//! WASM MT ビルド（`tools/build-wasm-mt.sh`）は `-Z build-std=panic_abort,std`
//! を明示指定するため、この変更の影響を受けない。

#![warn(missing_docs)]
// crate 全体は `unsafe` を書かない。例外は `ffi` モジュールに閉じ込める
// （sim-wasm の `wasm_bindgen` マクロ展開と同じ考え方）。
#![deny(unsafe_code)]

use sim_core::rng::driver_rng;
use sim_core::{DriverModel, RacingLine, VehicleId, World, WorldError};
use sim_math::Rng;
use sim_race::{build_grid, GridError, GridSpec};
use sim_track::{Track, TrackIoError};
use sim_vehicle::{VehicleParams, VehicleParamsError, WheelIndex};

/// 1 台ぶんのワールド姿勢（重心 or 車輪）。[`SimPose`]（C ABI 側）と 1:1 対応する
/// 純 Rust 表現。`orientation` はクォータニオン `[x, y, z, w]`。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// ワールド座標 `[x, y, z]`（SI メートル・右手系・`+Y` 上）。
    pub position: [f64; 3],
    /// クォータニオン `[x, y, z, w]`。
    pub orientation: [f64; 4],
}

/// 1 台ぶんのテレメトリ。[`SimCarTelemetry`]（C ABI 側）と 1:1 対応する純 Rust 表現。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarTelemetry {
    /// [`VehicleId`] そのもの（スポーン順の添字）。
    pub car_index: u32,
    /// 完了ラップ数。
    pub laps: u32,
    /// トラック局所座標の弧長 [m]。
    pub s: f64,
    /// トラック局所座標の横方向オフセット [m]（`+t` は左）。
    pub t: f64,
    /// 前進速度 [m/s]。
    pub speed_mps: f64,
    /// エンジン回転数 [rpm]。
    pub rpm: f64,
    /// 現在のギア（後退 = 負・ニュートラル = 0）。
    pub gear: i32,
}

/// [`WorldHandle::create`] の失敗理由。
#[derive(Debug)]
pub enum FfiError {
    /// トラック定義 JSON の読み込みに失敗した。
    Track(TrackIoError),
    /// 車両スペック JSON の読み込みに失敗した。
    Vehicle(VehicleParamsError),
    /// `car_count` が 0、または要求台数ぶんのグリッドがトラックに収まらない。
    Grid(GridError),
    /// [`World::spawn_with_driver`] が失敗した（スポーン座標が非有限など）。
    World(WorldError),
    /// 引数の UTF-8 文字列としての妥当性検証に失敗した。
    InvalidUtf8,
    /// ポインタ引数が null だった。
    NullPointer,
}

impl core::fmt::Display for FfiError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            FfiError::Track(e) => write!(f, "track JSON: {e}"),
            FfiError::Vehicle(e) => write!(f, "vehicle spec JSON: {e}"),
            FfiError::Grid(e) => write!(f, "grid: {e}"),
            FfiError::World(e) => write!(f, "world: {e}"),
            FfiError::InvalidUtf8 => write!(f, "argument is not valid UTF-8"),
            FfiError::NullPointer => write!(f, "argument pointer is null"),
        }
    }
}

impl std::error::Error for FfiError {}

impl From<TrackIoError> for FfiError {
    fn from(e: TrackIoError) -> Self {
        FfiError::Track(e)
    }
}
impl From<VehicleParamsError> for FfiError {
    fn from(e: VehicleParamsError) -> Self {
        FfiError::Vehicle(e)
    }
}
impl From<GridError> for FfiError {
    fn from(e: GridError) -> Self {
        FfiError::Grid(e)
    }
}
impl From<WorldError> for FfiError {
    fn from(e: WorldError) -> Self {
        FfiError::World(e)
    }
}

/// TASK-4-5（K-1-G）で検証済みの横方向安全マージン [m]。
/// `crates/sim-core/tests/task4_5_grid_widen.rs::E0_MAX_M` と同一の値
/// （Aoyama Ring の実 S/F ストレート 24 スロット全域を走査し、対称
/// `d_lat` が全スロットの `white_bounds` に収まる上限 `≈2.767m` から
/// 安全マージンを引いた値。TASK-4-2 ゲート裁定 是正 1 の
/// `|e0|<=5.5m` はオフセット経路の**動的**安全性の上限であって、この
/// 静的な白線幅制約とは別物——後者の方が厳しい）。ここで独自の値を
/// 発明せず、検証済みの定数をそのまま転記する（グリッド生成ロジックの二重化を避ける
/// という ADR-0007 の意図を定数レベルでも守る）。**`crates/sim-core/tests/
/// grid_spawn.rs::D_LAT_M`（`2.117`）は Phase 3 の回帰基準としてそのまま
/// 残っており、もはやこの値と同一ではない**（TASK-3-4/3-9 当時の Phase 3
/// 恒久制約であって、本 crate の既定はそちらではなく本定数）。
const D_LAT_M: f64 = 2.6;

/// `car_count` から能力値をばらつかせた [`DriverModel`] を生成する。
///
/// `crates/sim-core/tests/perf_budget.rs::varied_models` と同一の生成規約
/// （範囲・分布）を転記する。この crate は FFI 配線が目的でありドライバー
/// チューニングの場ではないため、既存の「現実的な負荷」用モデルをそのまま使う。
fn varied_models(seed: u64, n: usize) -> Vec<DriverModel> {
    let mut rng = Rng::from_seed(seed).derive("sim_ffi::varied_models");
    (0..n)
        .map(|_| DriverModel {
            pace: rng.range_f64(0.4, 0.9),
            braking_skill: rng.range_f64(0.4, 0.9),
            cornering_skill: rng.range_f64(0.4, 0.9),
            racecraft: rng.range_f64(0.1, 0.9),
            aggression: rng.range_f64(0.1, 0.9),
            consistency: rng.range_f64(0.5, 1.0),
            overtaking_skill: rng.range_f64(0.3, 0.8),
            defending_skill: rng.range_f64(0.3, 0.8),
            wet_skill: rng.range_f64(0.3, 0.8),
            tyre_management: rng.range_f64(0.3, 0.8),
            risk_tolerance: rng.range_f64(0.1, 0.9),
            reaction_time: rng.range_f64(0.15, 0.35),
            spatial_awareness: rng.range_f64(0.6, 1.0),
            error_rate: rng.range_f64(0.0, 0.2),
        })
        .collect()
}

/// 車体重心のワールド姿勢（`World` から直接。[`WorldHandle`] と `sim_race_*` が共有する）。
fn body_poses_of(world: &World) -> Vec<Pose> {
    world
        .vehicles()
        .iter()
        .map(|entry| {
            let s = entry.vehicle.state();
            Pose {
                position: [s.position.x, s.position.y, s.position.z],
                orientation: [
                    s.orientation.x,
                    s.orientation.y,
                    s.orientation.z,
                    s.orientation.w,
                ],
            }
        })
        .collect()
}

/// 車輪のワールド姿勢（1 台 4 輪、[`WheelIndex::ALL`] 順）。
fn wheel_poses_of(world: &World) -> Vec<Pose> {
    let mut out = Vec::with_capacity(world.vehicles().len() * 4);
    for entry in world.vehicles() {
        for w in WheelIndex::ALL {
            let (pos, rot) = entry.vehicle.wheel_world_transform(w);
            out.push(Pose {
                position: [pos.x, pos.y, pos.z],
                orientation: [rot.x, rot.y, rot.z, rot.w],
            });
        }
    }
    out
}

/// [`sim_core::World`] を保持し、FFI 境界向けの構築・進行・読み出しを提供する純 Rust 層。
///
/// 状態を変える経路は [`WorldHandle::step`] だけである。これは実シミュレーションの
/// 駆動経路そのものであり、レンダラ側から Simulation を書き換える別経路ではない。
pub struct WorldHandle {
    world: World,
}

impl WorldHandle {
    /// トラック定義 JSON・車両スペック JSON から `car_count` 台のグリッドを構築する。
    ///
    /// 手順（`crates/sim-core/tests/grid_spawn.rs` と同型・`sim-race` に幾何を委譲）:
    /// 1. トラックを構築し `RacingLine` を生成・取り付ける。
    /// 2. `sim_race::build_grid` で `car_count` 台ぶんの静止グリッド枠を求める
    ///    （安全マージン [`D_LAT_M`] 固定）。
    /// 3. 能力値をばらつかせた [`DriverModel`]（[`varied_models`]）で
    ///    昇順スロットに `spawn_with_driver` する。
    ///
    /// `car_count == 0` は [`GridError`] 経由でエラーにする（空グリッドは無意味）。
    pub fn create(
        track_json: &str,
        vehicle_spec_json: &str,
        car_count: u32,
        seed: u64,
    ) -> Result<WorldHandle, FfiError> {
        let def = sim_track::track_from_json_str(track_json)?;
        let track = Track::build(&def).map_err(TrackIoError::Invalid)?;
        let params = VehicleParams::from_json_str(vehicle_spec_json)?;

        let mut world = World::new(track);
        let line = RacingLine::generate(world.track(), &params, RacingLine::DEFAULT_STEP_M);
        world.attach_racing_line(line);

        let n = car_count as usize;
        let coords = {
            let track = world.track();
            let line = world.racing_line().expect("just attached above");
            let corridor = line.corridor();
            let trajectory = line.trajectory();
            let spec = GridSpec {
                n,
                car_length: params.dimensions.length,
                car_width: params.dimensions.width,
                d_lat: D_LAT_M,
                start_finish_s: track.start_finish_s(),
            };
            build_grid(
                track,
                spec,
                |s| trajectory.t_at(s),
                |s| corridor.white_bounds(s),
            )?
        };

        let models = varied_models(seed, n);
        let race = Rng::from_seed(seed);
        for (i, coord) in coords.iter().enumerate() {
            let id = VehicleId(i);
            let rng = driver_rng(&race, id);
            let got = world.spawn_with_driver(params.clone(), coord.s, coord.t, models[i], rng)?;
            debug_assert_eq!(got, id, "spawn_with_driver assigns VehicleId in call order");
        }

        Ok(WorldHandle { world })
    }

    /// `sim_steps` Simulation Tick 進める（1 tick = [`sim_driver::PHYSICS_TICKS_PER_SIM_TICK`]
    /// 物理 tick、AI 車はここで `Driver::update` を呼ぶ）。手動入力は受け取らない
    /// （M8 スパイクのスコープは「本物の 24 台レース」の実証であり、UE5 側から
    /// 個別車を操作する経路は無い）。
    pub fn step(&mut self, sim_steps: u32) {
        for _ in 0..sim_steps {
            self.world.step_sim_tick();
        }
    }

    /// 配置済みの車両数。
    pub fn vehicle_count(&self) -> usize {
        self.world.vehicles().len()
    }

    /// 車体重心のワールド姿勢。[`WorldHandle::vehicle_count`] 個。
    pub fn body_poses(&self) -> Vec<Pose> {
        body_poses_of(&self.world)
    }

    /// 車輪のワールド姿勢。1 台あたり 4 輪（[`WheelIndex::ALL`] 順 = FL, FR, RL, RR）。
    /// 要素数は [`WorldHandle::vehicle_count`] `* 4`。
    pub fn wheel_poses(&self) -> Vec<Pose> {
        wheel_poses_of(&self.world)
    }

    /// 1 台あたりのテレメトリ。[`WorldHandle::vehicle_count`] 個。
    pub fn telemetry(&self) -> Vec<CarTelemetry> {
        self.world
            .vehicles()
            .iter()
            .enumerate()
            .map(|(i, entry)| {
                let s = entry.vehicle.state();
                CarTelemetry {
                    car_index: i as u32,
                    laps: entry.laps_completed,
                    s: entry.coord.s,
                    t: entry.coord.t,
                    speed_mps: s.forward_speed(),
                    rpm: s.engine_rpm,
                    gear: s.gear as i32,
                }
            })
            .collect()
    }
}

// ----------------------------------------------------------------------------------------
// C ABI 境界
// ----------------------------------------------------------------------------------------
//
// `unsafe` はこのモジュールに閉じ込める（crate 全体は `#![deny(unsafe_code)]`）。
// 全ての可失敗エントリポイントは `std::panic::catch_unwind` で包む
// （ワークスペースの release profile は unwind のため、release cdylib でも効く）。
/// C ABI 境界。[`SimWorld`] / [`SimPose`] / [`SimCarTelemetry`] と `sim_world_*` 関数群。
#[allow(unsafe_code)]
pub mod ffi {
    use super::{FfiError, Pose, WorldHandle};
    use std::cell::RefCell;
    use std::ffi::{c_char, CStr, CString};
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::ptr;

    /// ステータスコード: 成功。
    pub const SIM_OK: i32 = 0;
    /// ステータスコード: 引数の JSON / ポインタが不正。
    pub const SIM_ERR_INVALID_ARGUMENT: i32 = -1;
    /// ステータスコード: トラック定義 JSON の解析・構築に失敗。
    pub const SIM_ERR_TRACK: i32 = -2;
    /// ステータスコード: 車両スペック JSON の解析に失敗。
    pub const SIM_ERR_VEHICLE: i32 = -3;
    /// ステータスコード: グリッド生成に失敗（台数過多など）。
    pub const SIM_ERR_GRID: i32 = -4;
    /// ステータスコード: `World` へのスポーンに失敗。
    pub const SIM_ERR_WORLD: i32 = -5;
    /// ステータスコード: `world` ハンドルが null。
    pub const SIM_ERR_NULL_HANDLE: i32 = -6;
    /// ステータスコード: 出力ポインタが null。
    pub const SIM_ERR_NULL_OUTPUT: i32 = -7;
    /// ステータスコード: 境界内で Rust panic を捕捉した（release cdylib でも捕捉する。
    /// ワークスペースの release profile は unwind — クレートドキュメント参照）。
    /// 詳細は `sim_last_error()` に入る。
    pub const SIM_ERR_PANIC: i32 = -8;

    thread_local! {
        /// 直近のエラーメッセージ。次回のいずれかの呼び出しまで有効
        /// （`sim_last_error` の契約）。
        static LAST_ERROR: RefCell<Option<CString>> = const { RefCell::new(None) };
    }

    fn set_last_error(msg: impl core::fmt::Display) {
        let c = CString::new(msg.to_string())
            .unwrap_or_else(|_| CString::new("error message contained NUL").unwrap());
        LAST_ERROR.with(|slot| *slot.borrow_mut() = Some(c));
    }

    /// テスト専用: 古いメッセージを置いて、次の呼び出しが上書きするかを確かめる。
    #[cfg(test)]
    pub(crate) fn set_last_error_for_test(msg: &str) {
        set_last_error(msg);
    }

    fn code_for(e: &FfiError) -> i32 {
        match e {
            FfiError::Track(_) => SIM_ERR_TRACK,
            FfiError::Vehicle(_) => SIM_ERR_VEHICLE,
            FfiError::Grid(_) => SIM_ERR_GRID,
            FfiError::World(_) => SIM_ERR_WORLD,
            FfiError::InvalidUtf8 | FfiError::NullPointer => SIM_ERR_INVALID_ARGUMENT,
        }
    }

    /// panic メッセージをできるだけ人間可読な文字列にする。
    fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
        if let Some(s) = payload.downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = payload.downcast_ref::<String>() {
            s.clone()
        } else {
            "unknown panic payload".to_string()
        }
    }

    #[cfg(test)]
    thread_local! {
        /// テスト専用: 真なら次の [`guarded`] / [`guarded_or`] の本体の先頭で panic させる
        /// （各エントリポイントが包まれていることを確かめるため）。
        pub(crate) static TEST_INJECT_PANIC: std::cell::Cell<bool> =
            const { std::cell::Cell::new(false) };
    }

    /// ステータスを返すエントリポイントの本体を `catch_unwind` で包む。panic なら
    /// `sim_last_error` に内容を入れて [`SIM_ERR_PANIC`] を返す（`sim_race_step` などと同じ扱い）。
    fn guarded(body: impl FnOnce() -> i32) -> i32 {
        guarded_or(SIM_ERR_PANIC, body)
    }

    /// [`guarded`] の一般形: panic なら `sim_last_error` に内容を入れて `on_panic` を返す
    /// （`u32` を返す非可失敗 API は `0`。`sim_world_vehicle_count` と同じ扱い）。
    fn guarded_or<T>(on_panic: T, body: impl FnOnce() -> T) -> T {
        let result = catch_unwind(AssertUnwindSafe(|| {
            #[cfg(test)]
            if TEST_INJECT_PANIC.with(|flag| flag.get()) {
                panic!("injected test panic");
            }
            body()
        }));
        result.unwrap_or_else(|payload| {
            set_last_error(panic_message(payload));
            on_panic
        })
    }

    /// `*const c_char` を `&str` に変換する。null / 不正 UTF-8 は [`FfiError`]。
    ///
    /// # Safety
    /// `ptr` は呼び出し側が「NUL 終端の有効な C 文字列、またはこの呼び出しの間
    /// 生存する」ことを保証しなければならない。
    /// 戻り値の寿命 `'a` は呼び出し側が選ぶ（[`CStr::from_ptr`] と同じ形）。呼び出し元は
    /// 渡されたポインタの生存期間（= その `sim_*` 呼び出しの間）を超えて保持しないこと。
    unsafe fn str_from_c<'a>(ptr: *const c_char) -> Result<&'a str, FfiError> {
        if ptr.is_null() {
            return Err(FfiError::NullPointer);
        }
        let c = CStr::from_ptr(ptr);
        c.to_str().map_err(|_| FfiError::InvalidUtf8)
    }

    /// オペークハンドル。UE5 側は中身を見ず、ポインタとして受け渡すだけ。
    ///
    /// **`Sync` ではない**（1 本の専有スレッド専用。ADR-0007 とその APP1 追記）。生成から破棄まで
    /// 同じ 1 本のスレッドだけが触ること。複数スレッドから同じハンドルへアクセスしてはならない。
    pub struct SimWorld {
        inner: WorldHandle,
    }

    /// 1 台ぶんのワールド姿勢（重心 or 車輪）。`orientation` はクォータニオン `[x,y,z,w]`。
    #[repr(C)]
    #[derive(Debug, Clone, Copy)]
    pub struct SimPose {
        /// ワールド座標 `[x, y, z]`。
        pub position: [f64; 3],
        /// クォータニオン `[x, y, z, w]`。
        pub orientation: [f64; 4],
    }

    /// 1 台ぶんのテレメトリ。
    #[repr(C)]
    #[derive(Debug, Clone, Copy)]
    pub struct SimCarTelemetry {
        /// 車両添字（スポーン順）。
        pub car_index: u32,
        /// 完了ラップ数。
        pub laps: u32,
        /// トラック局所座標の弧長 [m]。
        pub s: f64,
        /// トラック局所座標の横方向オフセット [m]（`+t` は左）。
        pub t: f64,
        /// 前進速度 [m/s]。
        pub speed_mps: f64,
        /// エンジン回転数 [rpm]。
        pub rpm: f64,
        /// 現在のギア（後退 = 負・ニュートラル = 0）。
        pub gear: i32,
    }

    impl From<Pose> for SimPose {
        fn from(p: Pose) -> Self {
            SimPose {
                position: p.position,
                orientation: p.orientation,
            }
        }
    }

    impl From<super::CarTelemetry> for SimCarTelemetry {
        fn from(t: super::CarTelemetry) -> Self {
            SimCarTelemetry {
                car_index: t.car_index,
                laps: t.laps,
                s: t.s,
                t: t.t,
                speed_mps: t.speed_mps,
                rpm: t.rpm,
                gear: t.gear,
            }
        }
    }

    /// `world` を構築する。成功なら `*out` にハンドルを書き込み [`SIM_OK`] を返す。
    ///
    /// - `track_json` / `vehicle_spec_json`: NUL 終端 UTF-8 文字列（呼び出しの間だけ生存すればよい。
    ///   この関数は内容をコピーし、ポインタを保持しない）。
    /// - `car_count`: グリッドに配置する台数。0 はエラー。
    /// - `seed`: レース乱数種（Driver 系列 + 能力値ばらつきの両方を、この 1 値から
    ///   決定的に派生させる）。
    /// - `out`: 非 null を要求する。成功時のみ書き込む。
    ///
    /// # Safety
    /// `track_json` / `vehicle_spec_json` は有効な NUL 終端 C 文字列であること。
    /// `out` は書き込み可能な `*mut SimWorld` 1 個分を指すこと。
    #[no_mangle]
    pub unsafe extern "C" fn sim_world_create(
        track_json: *const c_char,
        vehicle_spec_json: *const c_char,
        car_count: u32,
        seed: u64,
        out: *mut *mut SimWorld,
    ) -> i32 {
        if out.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_OUTPUT;
        }
        let track_ptr = track_json;
        let spec_ptr = vehicle_spec_json;
        let result = catch_unwind(AssertUnwindSafe(|| -> Result<WorldHandle, FfiError> {
            // SAFETY: 呼び出し側契約（この関数の doc）により有効な NUL 終端文字列。
            let track_json = unsafe { str_from_c(track_ptr) }?;
            let spec_json = unsafe { str_from_c(spec_ptr) }?;
            WorldHandle::create(track_json, spec_json, car_count, seed)
        }));
        match result {
            Ok(Ok(handle)) => {
                let boxed = Box::new(SimWorld { inner: handle });
                // SAFETY: `out` の非 null は上で確認済み。呼び出し側は書き込み可能を保証する。
                unsafe { ptr::write(out, Box::into_raw(boxed)) };
                SIM_OK
            }
            Ok(Err(e)) => {
                let code = code_for(&e);
                set_last_error(e);
                code
            }
            Err(payload) => {
                set_last_error(panic_message(payload));
                SIM_ERR_PANIC
            }
        }
    }

    /// `sim_steps` Simulation Tick 進める。
    ///
    /// # Safety
    /// `world` は [`sim_world_create`] が返した、まだ [`sim_world_destroy`] していない
    /// 有効なポインタであること。
    #[no_mangle]
    pub unsafe extern "C" fn sim_world_step(world: *mut SimWorld, sim_steps: u32) -> i32 {
        if world.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        let result = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let handle = unsafe { &mut *world };
            handle.inner.step(sim_steps);
        }));
        match result {
            Ok(()) => SIM_OK,
            Err(payload) => {
                set_last_error(panic_message(payload));
                SIM_ERR_PANIC
            }
        }
    }

    /// 配置済みの車両数。無効なハンドルには `0` を返す（panic させない・
    /// 呼び出し側が毎フレーム呼ぶ想定の非可失敗 API のため `catch_unwind` で包む）。
    ///
    /// # Safety
    /// `world` は有効なポインタ、または null であること。
    #[no_mangle]
    pub unsafe extern "C" fn sim_world_vehicle_count(world: *const SimWorld) -> u32 {
        if world.is_null() {
            return 0;
        }
        let result = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let handle = unsafe { &*world };
            handle.inner.vehicle_count() as u32
        }));
        result.unwrap_or_else(|payload| {
            set_last_error(panic_message(payload));
            0
        })
    }

    /// 汎用: `Vec<T>` を呼び出し側バッファへコピーする。
    ///
    /// `written` には常に `min(cap, source.len())` を書く。`cap` が `source.len()`
    /// 未満でも panic やエラーにしない（バッファ全体を書けなかったことを `written` で
    /// 呼び出し側が判定できるようにする）。
    fn copy_to_buffer<T: Copy, U: From<T>>(
        source: Vec<T>,
        out: *mut U,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        let n = source.len().min(cap as usize);
        if n > 0 {
            if out.is_null() {
                return SIM_ERR_NULL_OUTPUT;
            }
            for (i, item) in source.into_iter().take(n).enumerate() {
                // SAFETY: 呼び出し側契約により `out` は `cap` 個分の書き込み可能領域。
                // `i < n <= cap` なのでこのオフセットは範囲内。
                unsafe { ptr::write(out.add(i), U::from(item)) };
            }
        }
        if !written.is_null() {
            // SAFETY: 呼び出し側契約により `written` は書き込み可能な `u32` 1 個分。
            unsafe { ptr::write(written, n as u32) };
        }
        SIM_OK
    }

    /// 車体重心のワールド姿勢を `out` へ書く。`written` に実際に書いた個数を返す。
    ///
    /// # Safety
    /// `world` は有効なハンドル。`out` は `cap` 個分の `SimPose` を書き込める領域
    /// （`cap > 0` の場合）。`written` は null でなければ `u32` 1 個分の書き込み可能領域。
    #[no_mangle]
    pub unsafe extern "C" fn sim_world_body_poses(
        world: *const SimWorld,
        out: *mut SimPose,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if world.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        let result = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let handle = unsafe { &*world };
            handle.inner.body_poses()
        }));
        match result {
            Ok(poses) => copy_to_buffer(poses, out, cap, written),
            Err(payload) => {
                set_last_error(panic_message(payload));
                SIM_ERR_PANIC
            }
        }
    }

    /// 車輪のワールド姿勢を `out` へ書く（1 台あたり 4 輪、FL/FR/RL/RR 順）。
    ///
    /// # Safety
    /// [`sim_world_body_poses`] と同じ契約（`cap` は姿勢の個数 = 台数 `* 4`）。
    #[no_mangle]
    pub unsafe extern "C" fn sim_world_wheel_poses(
        world: *const SimWorld,
        out: *mut SimPose,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if world.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        let result = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let handle = unsafe { &*world };
            handle.inner.wheel_poses()
        }));
        match result {
            Ok(poses) => copy_to_buffer(poses, out, cap, written),
            Err(payload) => {
                set_last_error(panic_message(payload));
                SIM_ERR_PANIC
            }
        }
    }

    /// テレメトリを `out` へ書く。
    ///
    /// # Safety
    /// [`sim_world_body_poses`] と同じ契約（`cap` はテレメトリの個数 = 台数）。
    #[no_mangle]
    pub unsafe extern "C" fn sim_world_telemetry(
        world: *const SimWorld,
        out: *mut SimCarTelemetry,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if world.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        let result = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let handle = unsafe { &*world };
            handle.inner.telemetry()
        }));
        match result {
            Ok(tele) => copy_to_buffer(tele, out, cap, written),
            Err(payload) => {
                set_last_error(panic_message(payload));
                SIM_ERR_PANIC
            }
        }
    }

    /// `world` を破棄する。`world` が null なら何もしない（二重解放は呼び出し側の責務。
    /// C の `free(NULL)` と同じ寛容さに揃える）。
    ///
    /// # Safety
    /// `world` は [`sim_world_create`] が返した、まだ破棄していないポインタ、または null
    /// であること。破棄後に同じポインタを再び渡してはならない。
    #[no_mangle]
    pub unsafe extern "C" fn sim_world_destroy(world: *mut SimWorld) {
        if world.is_null() {
            return;
        }
        // catch_unwind で包む: Drop 内で panic しても呼び出し元プロセスへ巻き戻しを波及させない
        // （release cdylib でも unwind なので捕捉できる。クレートドキュメント参照）。
        let _ = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            drop(unsafe { Box::from_raw(world) });
        }));
    }

    /// 直近のエラーメッセージ。次回のいずれかの `sim_*` 呼び出しまで有効
    /// （スレッドローカル）。エラーが一度も発生していなければ空文字列。
    ///
    /// # Safety
    /// 戻り値のポインタは、この呼び出しを行ったスレッドが次に何らかの `sim_*`
    /// 関数を呼ぶまでの間だけ有効。呼び出し側はその前に文字列をコピーすること。
    #[no_mangle]
    pub unsafe extern "C" fn sim_last_error() -> *const c_char {
        LAST_ERROR.with(|slot| {
            let mut slot = slot.borrow_mut();
            if slot.is_none() {
                *slot = Some(CString::new("").unwrap());
            }
            slot.as_ref().unwrap().as_ptr()
        })
    }

    // ------------------------------------------------------------------------------------
    // Phase 6D: レースセッション（`docs/phase-6d-viewer-wiring.md` §4）。`sim_world_*` は
    // そのまま。`sim_race_*` は 24 台の本物のレース（ピット・戦略・青旗・レースコントロール）
    // を `sim_session::RaceSession` 経由で進めて読み出す。読み出し専用。
    // ------------------------------------------------------------------------------------

    /// ABI 版。旧ヘッダ（`sim_world_*` のみ）は暗黙の 1。Phase 6D で `sim_race_*` を足して 2。
    /// APP1 M2 で `sim_race_create_with_setup` と `sim_race_passes` を足して 3。
    /// 試乗で `sim_race_set_player` と `sim_race_set_player_input` を足して 4。3 から 4 の間に
    /// 足した `sim_race_set_venue`・`sim_race_engine_rpm`・`sim_race_gears`・`sim_race_pedals`・
    /// `sim_race_surfaces`・`sim_race_create_with_weather`・`sim_race_wheel_brake_slip`・
    /// `sim_race_enable_contact_consequence`・`sim_race_contact_power_loss`・
    /// `sim_road_family_for_slot` も 4 に含まれる（いずれも既存の関数の形を変えない追加）。
    /// レースの構成（`sim_race_create_from_setup`・`sim_race_setup_check`・`sim_race_setup_reason`・
    /// `sim_race_setup_field`・`sim_race_setup_facts`）を足して 5。
    /// 混走（`SimRaceSetupV2::mix`・`sim_race_class_positions`）を足して 7。
    /// ドライバーの個性（`sim_persona_*`・`sim_race_create_with_personas`・
    /// `sim_race_create_from_setup_with_personas`）を足して 8。
    /// Combined persona and incident capture exports, version 9.
    /// Independent strategy opt-in and read-only strategy exports, version 10.
    /// Driver abilities (`SimRaceSetupV2::abilities`, `sim_ability_*`), version 12.
    /// A race and a qualifying attack on a selected circuit (`SimCourse`), version 13.
    /// The setup check and facts of a selected circuit (`sim_race_setup_*_on_course`), version 14.
    pub const SIM_FFI_ABI_VERSION: u32 = 14;
    /// ステータスコード: ピットレーン定義 JSON が不正。
    pub const SIM_ERR_PIT: i32 = -9;
    pub const SIM_ERR_INCIDENT: i32 = -10;

    /// `SimCarStatus::pit_phase`: コース走行中。
    pub const SIM_PIT_RACING: u32 = 0;
    /// `SimCarStatus::pit_phase`: ピットコール済み、まだコース上。
    pub const SIM_PIT_BOXING: u32 = 1;
    /// `SimCarStatus::pit_phase`: ピット路面を走行中。
    pub const SIM_PIT_IN_LANE: u32 = 2;
    /// `SimCarStatus::pit_phase`: ボックスで停止中（速度 < 0.5 m/s）。
    pub const SIM_PIT_STATIONARY: u32 = 3;
    /// `SimCarStatus::pit_phase`: リリース後、ピット路面上。
    pub const SIM_PIT_RELEASED: u32 = 4;

    /// `SimCarStatus::pace_mode`: Normal。
    pub const SIM_PACE_NORMAL: u32 = 0;
    /// `SimCarStatus::pace_mode`: Push。
    pub const SIM_PACE_PUSH: u32 = 1;
    /// `SimCarStatus::pace_mode`: Save。
    pub const SIM_PACE_SAVE: u32 = 2;
    /// `SimCarStatus::pace_mode`: 戦略なし。
    pub const SIM_PACE_NONE: u32 = 3;

    /// `SimCarStatus::run_state`: 走行中。
    pub const SIM_RUN_RUNNING: u32 = 0;
    /// `SimCarStatus::run_state`: リタイア（その場に停車、表示する）。
    pub const SIM_RUN_RETIRED: u32 = 1;
    /// `SimCarStatus::run_state`: 撤去済み（表示しない）。
    pub const SIM_RUN_WITHDRAWN: u32 = 2;

    /// `SimCarStatus::dnf_reason`: なし。
    pub const SIM_DNF_NONE: u32 = 0;
    /// `SimCarStatus::dnf_reason`: Beached。
    pub const SIM_DNF_BEACHED: u32 = 1;
    /// `SimCarStatus::dnf_reason`: ピット手続きで退場。
    pub const SIM_DNF_PIT: u32 = 2;
    /// `SimCarStatus::dnf_reason`: その他（stall など RaceControl）。
    pub const SIM_DNF_OTHER: u32 = 3;

    /// `sim_race_create` の `arm`: 誰も戦略を持たない。
    pub const SIM_ARM_NONE: u32 = 0;
    /// `sim_race_create` の `arm`: 全車。
    pub const SIM_ARM_ALL: u32 = 1;
    /// `sim_race_create` の `arm`: 奇数番の車。
    pub const SIM_ARM_ODD: u32 = 2;
    /// `sim_race_create` の `arm`: 偶数番の車。
    pub const SIM_ARM_EVEN: u32 = 3;

    /// `SimRaceSetup::preset`: 既定（[`sim_race_create`] と同じ。追い抜きの仕掛けなし）。
    pub const SIM_PRESET_DEFAULT: u32 = 0;
    /// `SimRaceSetup::preset`: `Pb2Config::pb2_current`（AO1・AA2・MM1・MJ1 ほか）。
    pub const SIM_PRESET_PB2_CURRENT: u32 = 1;
    /// `SimRaceSetup::preset`: `Pb2Config::app`（観戦アプリ: `pb2_current` に実グリッド・2 列の
    /// スタートレーン・事故フラグ。追従ギャップ補正と周回数は setup の値で上書き）。
    pub const SIM_PRESET_APP: u32 = 2;
    /// APP preset field selector for the production road grid.
    pub const SIM_APP_FIELD_ROAD: u32 = 4;

    /// Zero-based ROAD SPORT family (Supra, Z, Mustang, M2, 718) for a
    /// zero-based starting slot, or UINT32_MAX outside the 24-car grid.
    /// No live race or allocation required; this never mutates the simulation.
    #[no_mangle]
    pub extern "C" fn sim_road_family_for_slot(slot: u32) -> u32 {
        sim_session::road_family_for_slot(slot as usize).map_or(u32::MAX, |id| id as u32)
    }

    /// `SimRaceSetup::total_laps` の 0: 周回数の上限なし（[`sim_race_create`] と同じ）。
    pub const SIM_LAPS_UNLIMITED: u32 = 0;

    /// レース設定（APP1 PLAN §1-8）。真偽値は 0 / 1 の `u32`（それ以外は引数エラー）。
    /// パディングなしの 32 バイト。
    #[repr(C)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SimRaceSetup {
        /// `SIM_PRESET_*`。
        pub preset: u32,
        /// 4 車種の混走（`Pb2Config::mixed`）。0 なら全車が渡した spec。
        pub mixed: u32,
        /// 追従ギャップ補正 C-d1（認知遅れ）。
        pub follow_gap_dr: u32,
        /// 追従ギャップ補正 C-d2（曲率と自車ヨー）。
        pub follow_gap_geom: u32,
        /// レース乱数種。
        pub seed: u64,
        /// `SIM_ARM_*`。
        pub arm: u32,
        /// 周回数。首位がこの周回を終えるとレースは Finished（全車は走り続け、抜きの記録は止まる）。
        /// [`SIM_LAPS_UNLIMITED`] は上限なし。
        pub total_laps: u32,
    }

    /// 完了した追い抜き 1 件（`RaceSession::passes()` の 1 行）。
    #[repr(C)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SimPassEvent {
        /// 抜きが確定した sim tick（60 Hz）。
        pub tick: u64,
        /// 抜いた車（`VehicleId`）。
        pub car: u32,
        /// 抜かれた車。-1 は不明。
        pub opponent: i32,
    }

    impl From<sim_session::PassEvent> for SimPassEvent {
        fn from(p: sim_session::PassEvent) -> Self {
            SimPassEvent {
                tick: p.tick,
                car: p.car as u32,
                opponent: p.opponent.map_or(-1, |o| o as i32),
            }
        }
    }

    /// `SimRaceSetup` を `Pb2Config` と arm に読み替える（不正値は文字列のエラー）。
    pub(crate) fn config_from_setup(
        setup: &SimRaceSetup,
    ) -> Result<(sim_session::Pb2Config, sim_session::StrategyArm), String> {
        let flag = |name: &str, v: u32| -> Result<bool, String> {
            match v {
                0 => Ok(false),
                1 => Ok(true),
                _ => Err(format!("{name} must be 0 or 1, got {v}")),
            }
        };
        let gt3 = matches!(setup.mixed, 2 | 3) && setup.preset == SIM_PRESET_APP;
        let road = setup.mixed == SIM_APP_FIELD_ROAD && setup.preset == SIM_PRESET_APP;
        let mixed = if gt3 {
            true
        } else if road {
            false
        } else {
            flag("mixed", setup.mixed)?
        };
        let mut config = match setup.preset {
            SIM_PRESET_DEFAULT => sim_session::Pb2Config {
                mixed,
                ..Default::default()
            },
            SIM_PRESET_PB2_CURRENT => sim_session::Pb2Config::pb2_current(mixed),
            SIM_PRESET_APP => sim_session::Pb2Config::app(mixed, sim_session::UNLIMITED_LAPS),
            p => return Err(format!("unknown preset {p}")),
        };
        if road {
            if !matches!(setup.total_laps, 5 | 8) {
                return Err("production road class requires five or eight laps".into());
            }
            config = sim_session::Pb2Config::app_road_laps(setup.total_laps);
        } else if gt3 {
            // Single definition of the GT3 product preset lives in sim-session
            // (spectator flags + tow_look=3); keep this construction thin.
            config = sim_session::Pb2Config::app_gt3(setup.mixed == 3, config.total_laps);
        }
        config.follow_gap_dr = flag("follow_gap_dr", setup.follow_gap_dr)?;
        config.follow_gap_geom = flag("follow_gap_geom", setup.follow_gap_geom)?;
        config.total_laps = match setup.total_laps {
            SIM_LAPS_UNLIMITED => sim_session::UNLIMITED_LAPS,
            n => n,
        };
        if setup.preset == SIM_PRESET_APP {
            config = config.with_desktop_pits();
        }
        let arm = sim_session::StrategyArm::from_code(setup.arm)
            .ok_or_else(|| format!("unknown arm {}", setup.arm))?;
        Ok((config, arm))
    }

    /// ABI 版を返す（[`SIM_FFI_ABI_VERSION`]）。
    #[no_mangle]
    pub extern "C" fn sim_ffi_abi_version() -> u32 {
        SIM_FFI_ABI_VERSION
    }

    /// レースセッションのオペークハンドル。**`Sync` ではない**（1 本の専有スレッド専用。
    /// 生成から破棄まで同じスレッドだけが触る。ADR-0007 の APP1 追記）。
    pub struct SimRace {
        inner: sim_session::RaceSession,
    }

    #[cfg(test)]
    impl SimRace {
        pub(crate) fn inner_for_test(&self) -> &sim_session::RaceSession {
            &self.inner
        }
    }

    /// Solver-sampled surface contact and tyre use, visual telemetry only.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct SimWheelSurface {
        /// Contact point in simulation world metres. Valid only for a loaded wheel.
        pub point: [f32; 3],
        /// Surface normal in simulation coordinates. Valid only for a loaded wheel.
        pub normal: [f32; 3],
        /// Actual tyre load in Newtons.
        pub load: f32,
        /// Absolute combined tyre slip proxy: longitudinal ratio or lateral angle.
        pub slip: f32,
        /// 0 none, 1 asphalt, 2 kerb, 3 grass, 4 gravel, 5 pit tarmac.
        pub surface: u32,
    }

    /// Actual solver contact and wheel contact for one vehicle.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct SimRaceSurface {
        /// FL, FR, RL, RR order, same as the wheel pose API.
        pub wheel: [SimWheelSurface; 4],
        /// Strongest actual car/car contact normal force, Newtons (zero means none).
        pub contact_n: f32,
        /// Point where that force was applied, in the simulation world frame.
        pub contact_point: [f32; 3],
    }

    /// Read-only presentation inputs from the last solver step (no new probes).
    ///
    /// # Safety
    /// Valid race pointer during read; out must have room for cap records.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_surfaces(
        race: *const SimRace,
        out: *mut SimRaceSurface,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let world = unsafe { &*race }.inner.world();
            let n = world.vehicles().len().min(cap as usize);
            if out.is_null() || written.is_null() {
                set_last_error(FfiError::NullPointer);
                return SIM_ERR_NULL_OUTPUT;
            }
            let vec = |p: sim_math::Vec3| [p.x as f32, p.y as f32, p.z as f32];
            for (i, entry) in world.vehicles().iter().take(n).enumerate() {
                let v = &entry.vehicle;
                let mut result = SimRaceSurface::default();
                for w in sim_vehicle::WheelIndex::ALL {
                    let j = w as usize;
                    let st = &v.state().wheels[j];
                    if !st.grounded || st.load <= 0.0 {
                        continue;
                    }
                    let Some(hit) = v.last_wheel_ground(w) else {
                        continue;
                    };
                    // Match the actual surface coefficients supplied by sim-core's
                    // probe, including overrides, not the chassis' center station.
                    let variants = [
                        sim_track::SurfaceKind::Asphalt,
                        sim_track::SurfaceKind::Kerb,
                        sim_track::SurfaceKind::Grass,
                        sim_track::SurfaceKind::Gravel,
                        sim_track::SurfaceKind::PitLane,
                    ];
                    let surface = variants
                        .iter()
                        .position(|kind| {
                            (kind.properties().rolling_resistance - hit.rolling_resistance).abs()
                                < 1e-8
                        })
                        .map_or(0, |k| 1 + k as u32);
                    result.wheel[j] = SimWheelSurface {
                        point: vec(hit.point),
                        normal: vec(hit.normal),
                        load: st.load as f32,
                        slip: st.slip_ratio.abs().max(st.slip_angle.abs()) as f32,
                        surface,
                    };
                }
                if let Some(w) = world.last_vehicle_contact(sim_core::VehicleId(i)) {
                    result.contact_n = w.force.length() as f32;
                    result.contact_point = vec(w.point);
                }
                // SAFETY: 呼び出し側契約により `out` は `cap` 個分の書き込み可能領域で、`i < n <= cap`。
                unsafe { std::ptr::write(out.add(i), result) };
            }
            // SAFETY: `written` は上で非 null を確認済み（呼び出し側契約により書き込み可能）。
            unsafe { std::ptr::write(written, n as u32) };
            SIM_OK
        })
    }

    /// Signed longitudinal tyre slip; negative under braking, -1 at a true lock.
    /// Airborne or invalid wheels report zero, in FL/FR/RL/RR order.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct SimWheelBrakeSlip {
        /// Four signed longitudinal slip ratios per car.
        pub ratio: [f32; 4],
    }

    /// Read wheel slip directly from the solver, separately from combined visual grip usage.
    ///
    /// # Safety
    /// Valid race pointer; out has room for cap records; written is writable.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_wheel_brake_slip(
        race: *const SimRace,
        out: *mut SimWheelBrakeSlip,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        if out.is_null() || written.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_OUTPUT;
        }
        guarded(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let world = unsafe { &*race }.inner.world();
            let n = world.vehicles().len().min(cap as usize);
            for (i, entry) in world.vehicles().iter().take(n).enumerate() {
                let mut sample = SimWheelBrakeSlip::default();
                for (j, wheel) in entry.vehicle.state().wheels.iter().enumerate() {
                    if wheel.grounded && wheel.load > 300. && wheel.slip_ratio.is_finite() {
                        sample.ratio[j] = wheel.slip_ratio.clamp(-1., 1.) as f32;
                    }
                }
                // SAFETY: 呼び出し側契約により `out` は `cap` 個分の書き込み可能領域で、`i < n <= cap`。
                unsafe { std::ptr::write(out.add(i), sample) };
            }
            // SAFETY: `written` は上で非 null を確認済み（呼び出し側契約により書き込み可能）。
            unsafe { std::ptr::write(written, n as u32) };
            SIM_OK
        })
    }

    #[cfg(test)]
    impl SimRace {
        pub(super) fn test_step_pool(&mut self) {
            self.inner
                .set_step_pool(Some(std::sync::Arc::new(sim_core::pool::StepPool::new(4))));
        }
    }

    /// レースの時計。
    #[repr(C)]
    #[derive(Debug, Clone, Copy)]
    pub struct SimRaceClock {
        /// 進んだ Simulation tick 数（60 Hz）。
        pub sim_tick: u64,
        /// グリーンフラッグの sim tick。まだなら `u64::MAX`。
        pub green_tick: u64,
        /// ピットウィンドウが開く時刻（グリーンからの秒）。
        pub pit_window_open_s: f64,
        /// ピットウィンドウが閉じる時刻（グリーンからの秒）。
        pub pit_window_close_s: f64,
    }

    /// 1 台ぶんのレース状態（`sim_session::CarStatus` と 1:1、読み出し専用）。
    /// 不明な浮動小数は NaN。u32 を先に並べてパディングを無くしてある。
    #[repr(C)]
    #[derive(Debug, Clone, Copy)]
    pub struct SimCarStatus {
        /// `VehicleId`。
        pub car: u32,
        /// 表示順位（1 始まり）。
        pub position: u32,
        /// 完了ラップ数。
        pub laps: u32,
        /// `SIM_PIT_*`。
        pub pit_phase: u32,
        /// ピットストップ回数。
        pub stops: u32,
        /// コンパウンド ID。
        pub compound_id: u32,
        /// 現在のタイヤでの周回数。
        pub stint_laps: u32,
        /// `SIM_PACE_*`。
        pub pace_mode: u32,
        /// `SIM_RUN_*`。
        pub run_state: u32,
        /// `SIM_DNF_*`。
        pub dnf_reason: u32,
        /// 弧長 `s` [m]。
        pub s: f64,
        /// 横オフセット `t` [m]（`+t` は左）。
        pub t: f64,
        /// 前進速度 [m/s]。
        pub speed_mps: f64,
        /// 燃料 [kg]（不明は NaN）。
        pub fuel_kg: f64,
        /// タイヤ温度 [degC]（前軸平均, 後軸平均。不明は NaN）。
        pub tyre_temp_c: [f64; 2],
        /// 先頭との差 [s]（S/F 通過 tick から。不明は NaN）。
        pub gap_to_leader_s: f64,
        /// 前の車との差 [s]（不明は NaN）。
        pub interval_s: f64,
        /// 直近の 1 周のタイム [s]（不明は NaN）。
        pub last_lap_s: f64,
    }

    impl From<sim_session::CarStatus> for SimCarStatus {
        fn from(c: sim_session::CarStatus) -> Self {
            SimCarStatus {
                car: c.car,
                position: c.position,
                laps: c.laps,
                pit_phase: c.pit_phase,
                stops: c.stops,
                compound_id: c.compound_id,
                stint_laps: c.stint_laps,
                pace_mode: c.pace_mode,
                run_state: c.run_state,
                dnf_reason: c.dnf_reason,
                s: c.s,
                t: c.t,
                speed_mps: c.speed_mps,
                fuel_kg: c.fuel_kg,
                tyre_temp_c: [c.tyre_temp_front_c, c.tyre_temp_rear_c],
                gap_to_leader_s: c.gap_to_leader_s,
                interval_s: c.interval_s,
                last_lap_s: c.last_lap_s,
            }
        }
    }

    fn race_code_for(e: &sim_session::SessionError) -> i32 {
        use sim_session::SessionError as E;
        match e {
            E::Track(_) => SIM_ERR_TRACK,
            E::Vehicle(_) => SIM_ERR_VEHICLE,
            E::Pit(_) => SIM_ERR_PIT,
            E::IncidentCapture(_) => SIM_ERR_INCIDENT,
            E::Grid(_) => SIM_ERR_GRID,
            E::WeatherNotSupported | E::ClassMismatch | E::StrategyTyre(_) => {
                SIM_ERR_INVALID_ARGUMENT
            }
            E::World(_) | E::Wiring(_) | E::OvertakingLine(_) => SIM_ERR_WORLD,
        }
    }

    /// レースセッションを構築する（24 台、受け入れ済みのレースと同じ配線）。成功なら
    /// `*out` にハンドルを書き込み [`SIM_OK`] を返す。`arm` は `SIM_ARM_*`。
    ///
    /// # Safety
    /// `track_json` / `vehicle_spec_json` / `pit_json` は有効な NUL 終端 C 文字列。
    /// `out` は書き込み可能な `*mut SimRace` 1 個分を指すこと。
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_create(
        track_json: *const c_char,
        vehicle_spec_json: *const c_char,
        pit_json: *const c_char,
        seed: u64,
        arm: u32,
        out: *mut *mut SimRace,
    ) -> i32 {
        if out.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_OUTPUT;
        }
        let (track_ptr, spec_ptr, pit_ptr) = (track_json, vehicle_spec_json, pit_json);
        let result = catch_unwind(AssertUnwindSafe(
            || -> Result<sim_session::RaceSession, (i32, String)> {
                // SAFETY: 呼び出し側契約により有効な NUL 終端文字列。
                let t = unsafe { str_from_c(track_ptr) }
                    .map_err(|e| (SIM_ERR_INVALID_ARGUMENT, e.to_string()))?;
                let s = unsafe { str_from_c(spec_ptr) }
                    .map_err(|e| (SIM_ERR_INVALID_ARGUMENT, e.to_string()))?;
                let p = unsafe { str_from_c(pit_ptr) }
                    .map_err(|e| (SIM_ERR_INVALID_ARGUMENT, e.to_string()))?;
                let arm = sim_session::StrategyArm::from_code(arm)
                    .ok_or((SIM_ERR_INVALID_ARGUMENT, format!("unknown arm {arm}")))?;
                sim_session::RaceSession::new(t, s, p, seed, arm)
                    .map_err(|e| (race_code_for(&e), e.to_string()))
            },
        ));
        match result {
            Ok(Ok(session)) => {
                let boxed = Box::new(SimRace { inner: session });
                // SAFETY: `out` の非 null は上で確認済み。
                unsafe { ptr::write(out, Box::into_raw(boxed)) };
                SIM_OK
            }
            Ok(Err((code, msg))) => {
                set_last_error(msg);
                code
            }
            Err(payload) => {
                set_last_error(panic_message(payload));
                SIM_ERR_PANIC
            }
        }
    }

    /// `sim_steps` Simulation Tick 進める。
    ///
    /// # Safety
    /// `race` は [`sim_race_create`] が返した、まだ破棄していない有効なポインタ。
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_step(race: *mut SimRace, sim_steps: u32) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        let result = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let r = unsafe { &mut *race };
            match r.inner.contact_observation_status() {
                Err(sim_session::IncidentCaptureError::Disabled) => {
                    r.inner.step(sim_steps);
                    Ok(())
                }
                _ => r.inner.try_step_with_contact_observation(sim_steps),
            }
        }));
        match result {
            Ok(Ok(())) => SIM_OK,
            Ok(Err(e)) => {
                set_last_error(format!("incident capture: {e:?}"));
                SIM_ERR_INCIDENT
            }
            Err(payload) => {
                set_last_error(panic_message(payload));
                SIM_ERR_PANIC
            }
        }
    }

    /// 試乗の生入力（1 tick ぶん。UE が毎フレーム書き、セッションが次の tick から使う）。
    #[repr(C)]
    #[derive(Debug, Clone, Copy, Default)]
    pub struct SimPlayerInput {
        /// -1 = 左いっぱい .. +1 = 右いっぱい。
        pub steer: f64,
        /// 0..1。
        pub throttle: f64,
        /// 0..1。
        pub brake: f64,
        /// bit0 自動変速、bit1 キーボード舵、bit2 キーボードペダル。
        pub flags: u32,
        /// シフトアップの単調増加カウンタ（wrapping）。
        pub shift_up_count: u8,
        /// シフトダウンの単調増加カウンタ（wrapping）。
        pub shift_down_count: u8,
    }

    /// 試乗: `car` を人間が操作する車にする。`solo != 0` なら他の車は退かせる（接触・後流なし、
    /// 表示も隠れる）。`sim_race_create*` の直後、最初の step の前に呼ぶ。
    ///
    /// # Safety
    /// `race` は有効なハンドル。
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_set_player(race: *mut SimRace, car: u32, solo: u32) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        let result = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let r = unsafe { &mut *race };
            r.inner.set_player(car as usize, solo != 0)
        }));
        match result {
            Ok(true) => SIM_OK,
            Ok(false) => SIM_ERR_INVALID_ARGUMENT,
            Err(payload) => {
                set_last_error(panic_message(payload));
                SIM_ERR_PANIC
            }
        }
    }

    /// 試乗: 次の tick から使う生入力。プレイヤーがいなければ無視する。
    ///
    /// # Safety
    /// `race` は有効なハンドル。`input` は読める `SimPlayerInput` 1 個分。
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_set_player_input(
        race: *mut SimRace,
        input: *const SimPlayerInput,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        if input.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_OUTPUT;
        }
        let result = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let (r, i) = unsafe { (&mut *race, *input) };
            r.inner.set_player_input(sim_session::PlayerRaw {
                steer: i.steer,
                throttle: i.throttle,
                brake: i.brake,
                flags: i.flags,
                shift_up_count: i.shift_up_count,
                shift_down_count: i.shift_down_count,
            });
        }));
        match result {
            Ok(()) => SIM_OK,
            Err(payload) => {
                set_last_error(panic_message(payload));
                SIM_ERR_PANIC
            }
        }
    }

    /// 配置済みの車両数（無効なハンドルには 0）。
    ///
    /// # Safety
    /// `race` は有効なポインタ、または null。
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_vehicle_count(race: *const SimRace) -> u32 {
        if race.is_null() {
            return 0;
        }
        guarded_or(0, || {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            unsafe { &*race }.inner.world().vehicles().len() as u32
        })
    }

    /// レースの時計を `*out` へ書く。
    ///
    /// # Safety
    /// `race` は有効なハンドル。`out` は書き込み可能な `SimRaceClock` 1 個分。
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_clock(race: *const SimRace, out: *mut SimRaceClock) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        if out.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_OUTPUT;
        }
        guarded(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let r = unsafe { &*race };
            let (open, close) = r.inner.pit_window_s();
            let clock = SimRaceClock {
                sim_tick: r.inner.sim_tick(),
                green_tick: r.inner.green_tick().unwrap_or(u64::MAX),
                pit_window_open_s: open,
                pit_window_close_s: close,
            };
            // SAFETY: `out` は非 null で書き込み可能（呼び出し側契約）。
            unsafe { ptr::write(out, clock) };
            SIM_OK
        })
    }

    /// 車体重心のワールド姿勢（[`sim_world_body_poses`] と同じ形）。
    ///
    /// # Safety
    /// [`sim_world_body_poses`] と同じ契約（`race` は有効な [`SimRace`]）。
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_body_poses(
        race: *const SimRace,
        out: *mut SimPose,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let poses = super::body_poses_of(unsafe { &*race }.inner.world());
            copy_to_buffer(poses, out, cap, written)
        })
    }

    /// 車輪のワールド姿勢（[`sim_world_wheel_poses`] と同じ形、1 台 4 輪 FL/FR/RL/RR）。
    ///
    /// # Safety
    /// [`sim_world_body_poses`] と同じ契約（`cap` は台数 `* 4`）。
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_wheel_poses(
        race: *const SimRace,
        out: *mut SimPose,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let poses = super::wheel_poses_of(unsafe { &*race }.inner.world());
            copy_to_buffer(poses, out, cap, written)
        })
    }

    /// 全車のレース状態（`VehicleId` 順）。
    ///
    /// # Safety
    /// [`sim_world_body_poses`] と同じ契約（`cap` は `SimCarStatus` の個数 = 台数）。
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_car_status(
        race: *const SimRace,
        out: *mut SimCarStatus,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let status = unsafe { &*race }.inner.car_status();
            copy_to_buffer(status, out, cap, written)
        })
    }

    /// Configure opt-in severe contact consequence before the first race tick; default off.
    ///
    /// # Safety
    /// `race` must be an exclusive live race handle.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_enable_contact_consequence(
        race: *mut SimRace,
        enabled: u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        if enabled > 1 {
            set_last_error(format!("enabled must be 0 or 1, got {enabled}"));
            return SIM_ERR_INVALID_ARGUMENT;
        }
        guarded(|| {
            // SAFETY: 呼び出し側契約により有効で、この呼び出しの間は専有のポインタ。
            if unsafe { &mut *race }
                .inner
                .configure_contact_consequence(enabled != 0)
            {
                SIM_OK
            } else {
                set_last_error("contact consequence can only be configured before the first tick");
                SIM_ERR_INVALID_ARGUMENT
            }
        })
    }

    /// Read the maximum persistent power loss recorded per vehicle, in ID order.
    ///
    /// # Safety
    /// Follow the buffer and handle requirements of `sim_race_car_status`.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_contact_power_loss(
        race: *const SimRace,
        out: *mut f64,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let losses: Vec<f64> = unsafe { &*race }
                .inner
                .world()
                .vehicles()
                .iter()
                .map(|e| e.vehicle.contact_power_loss())
                .collect();
            copy_to_buffer(losses, out, cap, written)
        })
    }

    /// One tyre as the simulation holds it (display only). NaN when the car has no consumables model.
    #[repr(C)]
    #[derive(Debug, Clone, Copy)]
    pub struct SimTyreState {
        /// Tyre temperature, degrees Celsius.
        pub temp_c: f64,
        /// Wear: 0 = new, 1 = end of design life.
        pub wear: f64,
        /// Grip factor at the end of the last step.
        pub grip_factor: f64,
    }

    /// Temperature window of a car's compound. NaN when the car has no compound.
    #[repr(C)]
    #[derive(Debug, Clone, Copy)]
    pub struct SimTyreWindow {
        /// Temperature of most grip, degrees Celsius.
        pub t_opt_c: f64,
        /// Width of the window below the optimum.
        pub d_t_cold_c: f64,
        /// Width of the window above the optimum.
        pub d_t_hot_c: f64,
    }

    /// The four tyres of each car, in vehicle-ID order and within a car FL, FR, RL, RR.
    /// Read only. `cap` and `written` count tyres (four for each car).
    ///
    /// # Safety
    /// The same pointer and output capacity rules as `sim_race_wheel_poses`.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_tyres(
        race: *const SimRace,
        out: *mut SimTyreState,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let vehicles = unsafe { &*race }.inner.world().vehicles();
            let n = (vehicles.len() * 4).min(cap as usize);
            if n > 0 && out.is_null() {
                set_last_error(FfiError::NullPointer);
                return SIM_ERR_NULL_OUTPUT;
            }
            for i in 0..n {
                let tyre = match vehicles[i / 4].vehicle.state().consumables.as_ref() {
                    Some(c) => SimTyreState {
                        temp_c: c.tyres[i % 4].temp_c,
                        wear: c.tyres[i % 4].wear,
                        grip_factor: c.tyres[i % 4].grip_factor,
                    },
                    None => SimTyreState {
                        temp_c: f64::NAN,
                        wear: f64::NAN,
                        grip_factor: f64::NAN,
                    },
                };
                // SAFETY: 呼び出し側契約により `out` は `cap` 個分の書き込み可能領域で、`i < n <= cap`。
                unsafe { ptr::write(out.add(i), tyre) };
            }
            if !written.is_null() {
                // SAFETY: 呼び出し側契約により `written` は書き込み可能な `u32` 1 個分。
                unsafe { ptr::write(written, n as u32) };
            }
            SIM_OK
        })
    }

    /// The temperature window of each car's compound, in vehicle-ID order. Read only.
    ///
    /// # Safety
    /// The same pointer and output capacity rules as `sim_race_car_status`.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_tyre_windows(
        race: *const SimRace,
        out: *mut SimTyreWindow,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let vehicles = unsafe { &*race }.inner.world().vehicles();
            let n = vehicles.len().min(cap as usize);
            if n > 0 && out.is_null() {
                set_last_error(FfiError::NullPointer);
                return SIM_ERR_NULL_OUTPUT;
            }
            for (i, entry) in vehicles.iter().take(n).enumerate() {
                let window = match entry.vehicle.compound() {
                    Some(c) => SimTyreWindow {
                        t_opt_c: c.t_opt_c,
                        d_t_cold_c: c.d_t_cold_c,
                        d_t_hot_c: c.d_t_hot_c,
                    },
                    None => SimTyreWindow {
                        t_opt_c: f64::NAN,
                        d_t_cold_c: f64::NAN,
                        d_t_hot_c: f64::NAN,
                    },
                };
                // SAFETY: 呼び出し側契約により `out` は `cap` 個分の書き込み可能領域で、`i < n <= cap`。
                unsafe { ptr::write(out.add(i), window) };
            }
            if !written.is_null() {
                // SAFETY: 呼び出し側契約により `written` は書き込み可能な `u32` 1 個分。
                unsafe { ptr::write(written, n as u32) };
            }
            SIM_OK
        })
    }

    /// Analogue pedal values applied to the last simulation tick.
    #[repr(C)]
    #[derive(Debug, Clone, Copy)]
    pub struct SimPedals {
        /// The applied brake, from 0 to 1.
        pub brake: f64,
        /// The applied throttle, from 0 to 1.
        pub throttle: f64,
    }

    /// Engine speed in rpm for each car, in vehicle-ID order.
    ///
    /// # Safety
    /// The same pointer and output capacity rules as `sim_race_car_status`.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_engine_rpm(
        race: *const SimRace,
        out: *mut f64,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let vehicles = unsafe { &*race }.inner.world().vehicles();
            let n = vehicles.len().min(cap as usize);
            if n > 0 && out.is_null() {
                set_last_error(FfiError::NullPointer);
                return SIM_ERR_NULL_OUTPUT;
            }
            for (i, entry) in vehicles.iter().take(n).enumerate() {
                // SAFETY: 呼び出し側契約により `out` は `cap` 個分の書き込み可能領域で、`i < n <= cap`。
                unsafe { ptr::write(out.add(i), entry.vehicle.state().engine_rpm) };
            }
            if !written.is_null() {
                // SAFETY: 呼び出し側契約により `written` は書き込み可能な `u32` 1 個分。
                unsafe { ptr::write(written, n as u32) };
            }
            SIM_OK
        })
    }

    /// Test-only snapshot of pit-entry laps (the FFI export was removed as unused;
    /// the in-crate PIT8 diagnostic still reads the values).
    #[cfg(test)]
    pub(crate) fn pit_entry_laps_snapshot(race: *const SimRace) -> Vec<u32> {
        unsafe { &*race }.inner.pit_entry_laps()
    }

    /// Test-only: the tyre values as the simulation holds them (temperature, wear, grip).
    #[cfg(test)]
    pub(crate) fn tyre_snapshot(race: *const SimRace) -> Vec<[f64; 3]> {
        unsafe { &*race }
            .inner
            .world()
            .vehicles()
            .iter()
            .flat_map(|e| e.vehicle.state().consumables.unwrap().tyres)
            .map(|t| [t.temp_c, t.wear, t.grip_factor])
            .collect()
    }

    /// Current gear per car, in vehicle-ID order: negative is reverse, zero neutral.
    ///
    /// # Safety
    /// The same pointer and output capacity rules as `sim_race_car_status`.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_gears(
        race: *const SimRace,
        out: *mut i32,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let vehicles = unsafe { &*race }.inner.world().vehicles();
            let n = vehicles.len().min(cap as usize);
            if n > 0 && out.is_null() {
                set_last_error(FfiError::NullPointer);
                return SIM_ERR_NULL_OUTPUT;
            }
            for (i, entry) in vehicles.iter().take(n).enumerate() {
                // SAFETY: 呼び出し側契約により `out` は `cap` 個分の書き込み可能領域で、`i < n <= cap`。
                unsafe { ptr::write(out.add(i), entry.vehicle.state().gear as i32) };
            }
            if !written.is_null() {
                // SAFETY: 呼び出し側契約により `written` は書き込み可能な `u32` 1 個分。
                unsafe { ptr::write(written, n as u32) };
            }
            SIM_OK
        })
    }

    /// Last applied pedal values, in vehicle-ID order (zero at initial tick).
    /// This additive API does not change the ABI layout of previous queries.
    ///
    /// # Safety
    /// The same pointer and output capacity rules as `sim_race_car_status`.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_pedals(
        race: *const SimRace,
        out: *mut SimPedals,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let world = unsafe { &*race }.inner.world();
            let n = world.vehicles().len().min(cap as usize);
            if n > 0 && out.is_null() {
                set_last_error(FfiError::NullPointer);
                return SIM_ERR_NULL_OUTPUT;
            }
            let input = world.last_tick_inputs();
            for i in 0..n {
                let (brake, throttle) = input.get(i).map_or((0.0, 0.0), |u| (u.brake, u.throttle));
                // SAFETY: 呼び出し側契約により `out` は `cap` 個分の書き込み可能領域で、`i < n <= cap`。
                unsafe { ptr::write(out.add(i), SimPedals { brake, throttle }) };
            }
            if !written.is_null() {
                // SAFETY: 呼び出し側契約により `written` は書き込み可能な `u32` 1 個分。
                unsafe { ptr::write(written, n as u32) };
            }
            SIM_OK
        })
    }

    /// Last applied normalized steering input, in VehicleId order (zero at initial tick).
    /// Optional additive read-only ABI10 export: output is f32 for display recording only.
    ///
    /// # Safety
    /// The same pointer and output capacity rules as `sim_race_pedals`.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_steering(
        race: *const SimRace,
        out: *mut f32,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            // SAFETY: caller supplies a valid, live, read-only race handle.
            let world = unsafe { &*race }.inner.world();
            let n = world.vehicles().len().min(cap as usize);
            if n > 0 && out.is_null() {
                set_last_error(FfiError::NullPointer);
                return SIM_ERR_NULL_OUTPUT;
            }
            let input = world.last_tick_inputs();
            // Validate every requested element before any output writes. Zero at the
            // initial tick is valid; invalid input is distinguished from zero.
            if (0..n).any(|i| {
                let steer = input.get(i).map_or(0.0, |u| u.steer);
                !steer.is_finite() || !(-1.0..=1.0).contains(&steer)
            }) {
                set_last_error("invalid recorded steering input");
                return SIM_ERR_INVALID_ARGUMENT;
            }
            for i in 0..n {
                let steer = input.get(i).map_or(0.0, |u| u.steer) as f32;
                // SAFETY: out points to cap writable f32s, i < n <= cap.
                unsafe { ptr::write(out.add(i), steer) };
            }
            if !written.is_null() {
                // SAFETY: non-null written points to one writable u32.
                unsafe { ptr::write(written, n as u32) };
            }
            SIM_OK
        })
    }

    /// 表示順（`VehicleId` の列、先頭が首位）。
    ///
    /// # Safety
    /// [`sim_world_body_poses`] と同じ契約（`cap` は `u32` の個数 = 台数）。
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_classification(
        race: *const SimRace,
        out: *mut u32,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let order: Vec<u32> = unsafe { &*race }
                .inner
                .classification()
                .into_iter()
                .map(|i| i as u32)
                .collect();
            copy_to_buffer(order, out, cap, written)
        })
    }

    /// Place in its own class of every car, by `VehicleId`: the order of [`sim_race_classification`]
    /// with the other class left out. The overall place in a race of one class.
    ///
    /// # Safety
    /// As [`sim_race_classification`].
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_class_positions(
        race: *const SimRace,
        out: *mut u32,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            // SAFETY: a live handle by contract.
            let places = unsafe { &*race }.inner.class_positions();
            copy_to_buffer(places, out, cap, written)
        })
    }

    /// 設定付きでレースセッションを構築する（APP1 PLAN §1-8）。`setup` の既定値
    /// （preset 0・mixed 0・補正 0・total_laps 0）は [`sim_race_create`] とビット一致。
    ///
    /// # Safety
    /// `track_json` / `vehicle_spec_json` / `pit_json` は有効な NUL 終端 C 文字列。
    /// `setup` は読み取り可能な `SimRaceSetup` 1 個分。`out` は書き込み可能な `*mut SimRace` 1 個分。
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_create_with_setup(
        track_json: *const c_char,
        vehicle_spec_json: *const c_char,
        pit_json: *const c_char,
        setup: *const SimRaceSetup,
        out: *mut *mut SimRace,
    ) -> i32 {
        // SAFETY: contracts are identical; existing callers always request Dry.
        unsafe {
            sim_race_create_with_weather(track_json, vehicle_spec_json, pit_json, setup, 0, out)
        }
    }

    /// Opt-in, constant weather preset. Weather 0 is dry; 1 is light rain (treaded road tyres for Road Sport,
    /// pre-fitted rain compounds for GT3/Formula).
    /// This is an additive entry point; the setup structure and legacy exports do not change.
    ///
    /// # Safety
    /// Same readable setup and nul-terminated inputs as `sim_race_create_with_setup`.
    /// The caller must provide writable storage for the returned handle only on success.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_create_with_weather(
        track_json: *const c_char,
        vehicle_spec_json: *const c_char,
        pit_json: *const c_char,
        setup: *const SimRaceSetup,
        weather: u32,
        out: *mut *mut SimRace,
    ) -> i32 {
        // SAFETY: by the caller's contract.
        unsafe {
            create_with_weather(
                track_json,
                vehicle_spec_json,
                pit_json,
                setup,
                weather,
                None,
                false,
                out,
            )
        }
    }

    /// The body of [`sim_race_create_with_weather`] and [`sim_race_create_with_personas`].
    unsafe fn create_with_weather(
        track_json: *const c_char,
        vehicle_spec_json: *const c_char,
        pit_json: *const c_char,
        setup: *const SimRaceSetup,
        weather: u32,
        roster_seed: Option<u64>,
        abilities: bool,
        out: *mut *mut SimRace,
    ) -> i32 {
        if out.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_OUTPUT;
        }
        if setup.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_INVALID_ARGUMENT;
        }
        // SAFETY: 呼び出し側契約により読み取り可能な POD。
        let setup = unsafe { ptr::read(setup) };
        let (track_ptr, spec_ptr, pit_ptr) = (track_json, vehicle_spec_json, pit_json);
        let result = catch_unwind(AssertUnwindSafe(
            || -> Result<sim_session::RaceSession, (i32, String)> {
                let (mut config, arm) =
                    config_from_setup(&setup).map_err(|e| (SIM_ERR_INVALID_ARGUMENT, e))?;
                if roster_seed.is_some() && setup.preset != SIM_PRESET_APP {
                    return Err((
                        SIM_ERR_INVALID_ARGUMENT,
                        "personas require a desktop spectator field".into(),
                    ));
                }
                config.personas = roster_seed;
                config.abilities = abilities;
                config.surface_condition = match weather {
                    0 => sim_track::surface::SurfaceCondition::Dry,
                    1 if setup.preset == SIM_PRESET_APP => {
                        sim_track::surface::SurfaceCondition::LightRainWithWets
                    }
                    1 => {
                        return Err((
                            SIM_ERR_INVALID_ARGUMENT,
                            "rain requires a desktop spectator field".into(),
                        ))
                    }
                    _ => {
                        return Err((
                            SIM_ERR_INVALID_ARGUMENT,
                            format!("unknown weather {weather}"),
                        ))
                    }
                };
                // SAFETY: 呼び出し側契約により有効な NUL 終端文字列。
                let t = unsafe { str_from_c(track_ptr) }
                    .map_err(|e| (SIM_ERR_INVALID_ARGUMENT, e.to_string()))?;
                let s = unsafe { str_from_c(spec_ptr) }
                    .map_err(|e| (SIM_ERR_INVALID_ARGUMENT, e.to_string()))?;
                let p = unsafe { str_from_c(pit_ptr) }
                    .map_err(|e| (SIM_ERR_INVALID_ARGUMENT, e.to_string()))?;
                sim_session::RaceSession::new_with_config(t, s, p, setup.seed, arm, &config)
                    .map_err(|e| (race_code_for(&e), e.to_string()))
            },
        ));
        match result {
            Ok(Ok(session)) => {
                let boxed = Box::new(SimRace { inner: session });
                // SAFETY: `out` の非 null は上で確認済み。
                unsafe { ptr::write(out, Box::into_raw(boxed)) };
                SIM_OK
            }
            Ok(Err((code, msg))) => {
                set_last_error(msg);
                code
            }
            Err(payload) => {
                set_last_error(panic_message(payload));
                SIM_ERR_PANIC
            }
        }
    }

    /// Weather and time of day of a race ([`SimRaceSetupV2::conditions`]).
    #[repr(C)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SimRaceConditions {
        /// `sizeof(SimRaceConditions)`. A later version may append fields.
        pub size: u32,
        /// 0 dry, 1 light rain.
        pub weather: u32,
        /// Start time in minutes after midnight, `UINT32_MAX` for the usual light.
        pub start_minute: u32,
        /// 0.
        pub reserved: u32,
    }

    /// The shape of a race (`sim_session::race_setup::RaceSetup`). Zero counts and
    /// `conditions == NULL` are the usual ones.
    #[repr(C)]
    #[derive(Debug, Clone, Copy)]
    pub struct SimRaceSetupV2 {
        /// `sizeof(SimRaceSetupV2)`. A later version may append fields.
        pub size: u32,
        /// 0 GT3, 1 Formula, 2 Road Sport, 3 mixed classes.
        pub klass: u32,
        /// Cars on the grid, 1 to 24.
        pub field_size: u32,
        /// 0 the usual cars, 1 the older GT3 field of three models, 2 the counts below.
        pub lineup: u32,
        /// 0 the usual order, 1 shuffled.
        pub grid: u32,
        /// Racing laps.
        pub total_laps: u32,
        /// 0 by the race length, 1 none, 2 optional, 3 one mandatory stop.
        pub pit: u32,
        /// Severe contacts have consequences (`sim_race_enable_contact_consequence`).
        pub contact_damage: u32,
        /// The race belongs to a series.
        pub series: u32,
        /// `SIM_ARM_*`. Road Sport has no strategists whatever this says.
        pub arm: u32,
        /// As [`SimRaceSetup::follow_gap_dr`].
        pub follow_gap_dr: u32,
        /// As [`SimRaceSetup::follow_gap_geom`].
        pub follow_gap_geom: u32,
        /// The race seed.
        pub seed: u64,
        /// Cars of every GT3 model (five used).
        pub gt3_counts: [u8; 8],
        /// Cars of every road family (17 used).
        pub road_counts: [u8; 24],
        /// Weather and time of day, or null.
        pub conditions: *const SimRaceConditions,
        /// The classes of a mixed race: 0 GT3 and Road Sport, 1 Formula and GT3, 2 Formula and
        /// Road Sport, 3 all three. Not read for one class.
        pub mix: u32,
        /// 0.
        pub reserved: u32,
        /// 1: a qualifying session sets the grid. A `size` that ends before this field reads as 0.
        pub qualifying: u32,
        /// With qualifying and mixed classes: 0 the faster class in front, 1 the slower one.
        pub mixed_grid: u32,
        /// Entries of `grid`: 0, or the cars of the race. Creating a qualified race needs them.
        pub grid_count: u32,
        /// `grid[car]` is the grid position of the car, as [`sim_qualifying_grid`] gives it.
        pub grid_places: [u8; 24],
        /// Not read. Version 11 ended with 4 bytes of padding here, which its `size` counts, so
        /// nothing new may live in them.
        pub padding_v11: u32,
        /// 1: each person's strong and weak ability is on (read only with personalities). A
        /// `size` that ends before this field reads as 0.
        pub abilities: u32,
        /// 0. Keeps the end of the struct free of unnamed padding.
        pub reserved_v12: u32,
    }

    /// One car's qualifying attack.
    #[repr(C)]
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct SimQualifyingAttack {
        /// The timed lap in sim ticks, 0 without a time.
        pub lap_ticks: u64,
        /// Its three sectors, 0 without a time.
        pub sector_ticks: [u64; 3],
    }

    /// One place on the grid.
    #[repr(C)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SimFieldSlot {
        /// The class of the car: 0 GT3, 1 Formula, 2 Road Sport.
        pub klass: u32,
        /// GT3 body style, road family, or 0.
        pub model: u32,
    }

    /// Reads the caller's setup. A value outside its list is an argument error, not a reason:
    /// the screen never sends one.
    ///
    /// # Safety
    /// `setup` is null or a readable `SimRaceSetupV2`; its `conditions` null or readable.
    unsafe fn read_setup(
        setup: *const SimRaceSetupV2,
    ) -> Result<(SimRaceSetupV2, sim_session::race_setup::RaceSetup), String> {
        use sim_session::race_setup as rs;
        if setup.is_null() {
            return Err("setup is null".into());
        }
        // SAFETY: a readable POD by contract; the size is read first.
        let size = unsafe { ptr::read(setup as *const u32) } as usize;
        // The fields of qualifying are read where the caller has them.
        if size < std::mem::offset_of!(SimRaceSetupV2, qualifying) {
            return Err("SimRaceSetupV2.size is too small".into());
        }
        let mut read = std::mem::MaybeUninit::<SimRaceSetupV2>::zeroed();
        // SAFETY: the caller has `size` readable bytes; all zeros is a valid value of the struct.
        let v = unsafe {
            ptr::copy_nonoverlapping(
                setup.cast::<u8>(),
                read.as_mut_ptr().cast::<u8>(),
                size.min(std::mem::size_of::<SimRaceSetupV2>()),
            );
            read.assume_init()
        };
        let mut conditions = rs::RaceConditions::default();
        if !v.conditions.is_null() {
            if (unsafe { ptr::read(v.conditions as *const u32) } as usize)
                < std::mem::size_of::<SimRaceConditions>()
            {
                return Err("SimRaceConditions.size is too small".into());
            }
            let c = unsafe { ptr::read(v.conditions) };
            conditions.rain = match c.weather {
                0 => false,
                1 => true,
                w => return Err(format!("unknown weather {w}")),
            };
            conditions.start_minute = (c.start_minute != u32::MAX).then_some(c.start_minute);
        }
        let flag = |name: &str, x: u32| match x {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(format!("{name} must be 0 or 1, got {x}")),
        };
        for (name, x) in [
            ("contact_damage", v.contact_damage),
            ("follow_gap_dr", v.follow_gap_dr),
            ("follow_gap_geom", v.follow_gap_geom),
        ] {
            flag(name, x)?;
        }
        if sim_session::StrategyArm::from_code(v.arm).is_none() {
            return Err(format!("unknown arm {}", v.arm));
        }
        if v.gt3_counts[rs::GT3_MODEL_COUNT..].iter().any(|&c| c != 0)
            || v.road_counts[sim_session::ROAD_FAMILY_COUNT..]
                .iter()
                .any(|&c| c != 0)
        {
            return Err("cars of a model that does not exist".into());
        }
        let out = rs::RaceSetup {
            class: match v.klass {
                0 => rs::RaceClass::Gt3,
                1 => rs::RaceClass::Formula,
                2 => rs::RaceClass::Road,
                3 => rs::RaceClass::Mixed,
                x => return Err(format!("unknown class {x}")),
            },
            field_size: v.field_size,
            lineup: match v.lineup {
                0 => rs::Lineup::Auto,
                1 => rs::Lineup::AutoThree,
                2 => rs::Lineup::Counts,
                x => return Err(format!("unknown lineup {x}")),
            },
            gt3_counts: std::array::from_fn(|i| v.gt3_counts[i]),
            road_counts: std::array::from_fn(|i| v.road_counts[i]),
            grid: if flag("grid", v.grid)? {
                rs::GridOrder::Shuffled
            } else {
                rs::GridOrder::Usual
            },
            laps: v.total_laps,
            pit: match v.pit {
                0 => rs::PitChoice::Auto,
                1 => rs::PitChoice::None,
                2 => rs::PitChoice::Optional,
                3 => rs::PitChoice::Mandatory,
                x => return Err(format!("unknown pit rule {x}")),
            },
            conditions,
            strategy_v2: false,
            abilities: flag("abilities", v.abilities)?,
            qualifying: flag("qualifying", v.qualifying)?,
            mixed_grid: if flag("mixed_grid", v.mixed_grid)? {
                rs::MixedGrid::SlowFirst
            } else {
                rs::MixedGrid::Qualifying
            },
            series: flag("series", v.series)?,
            mix: match v.mix {
                _ if v.klass != 3 => sim_session::mixed::MixPair::default(),
                0 => sim_session::mixed::MixPair::Gt3Road,
                1 => sim_session::mixed::MixPair::FormulaGt3,
                2 => sim_session::mixed::MixPair::FormulaRoad,
                3 => sim_session::mixed::MixPair::FormulaGt3Road,
                x => return Err(format!("unknown mix of classes {x}")),
            },
        };
        Ok((v, out))
    }

    /// Runs the qualifying attack of `car` of the race `setup` describes: an out-lap and a timed
    /// lap alone. Blocks for some seconds; calls for different cars may run side by side.
    /// `venue_json` is null or the venue walls of the race. `persona` (0 or 1) and `roster_seed`
    /// are those the race is created with.
    ///
    /// # Safety
    /// The strings and `setup` as [`sim_race_create_from_setup`]; `out` is writable.
    #[no_mangle]
    pub unsafe extern "C" fn sim_qualifying_attack(
        track_json: *const c_char,
        vehicle_spec_json: *const c_char,
        pit_json: *const c_char,
        venue_json: *const c_char,
        setup: *const SimRaceSetupV2,
        persona: u32,
        roster_seed: u64,
        car: u32,
        out: *mut SimQualifyingAttack,
    ) -> i32 {
        // SAFETY: by the caller's contract.
        unsafe {
            qualify(
                None,
                track_json,
                vehicle_spec_json,
                pit_json,
                venue_json,
                setup,
                persona,
                roster_seed,
                car,
                out,
            )
        }
    }

    /// ABI 13: [`sim_qualifying_attack`] on a selected circuit, with the circuit's rules.
    ///
    /// # Safety
    /// `course` is readable; the rest as [`sim_qualifying_attack`].
    #[no_mangle]
    pub unsafe extern "C" fn sim_qualifying_attack_on_course(
        course: *const SimCourse,
        track_json: *const c_char,
        vehicle_spec_json: *const c_char,
        pit_json: *const c_char,
        venue_json: *const c_char,
        setup: *const SimRaceSetupV2,
        persona: u32,
        roster_seed: u64,
        car: u32,
        out: *mut SimQualifyingAttack,
    ) -> i32 {
        // SAFETY: by the caller's contract.
        let course = match unsafe { SelectedCourse::read(course) } {
            Ok(course) => course,
            Err(e) => {
                set_last_error(e);
                return SIM_ERR_INVALID_ARGUMENT;
            }
        };
        // SAFETY: by the caller's contract.
        unsafe {
            qualify(
                Some(&course),
                track_json,
                vehicle_spec_json,
                pit_json,
                venue_json,
                setup,
                persona,
                roster_seed,
                car,
                out,
            )
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn qualify(
        selected: Option<&SelectedCourse<'_>>,
        track_json: *const c_char,
        vehicle_spec_json: *const c_char,
        pit_json: *const c_char,
        venue_json: *const c_char,
        setup: *const SimRaceSetupV2,
        persona: u32,
        roster_seed: u64,
        car: u32,
        out: *mut SimQualifyingAttack,
    ) -> i32 {
        if out.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_OUTPUT;
        }
        guarded(|| {
            let attack = || -> Result<sim_session::qualifying::Attack, String> {
                // SAFETY: by the caller's contract.
                let (v, s) = unsafe { read_setup(setup) }?;
                let mut race = sim_session::race_setup::resolve(&s, v.seed)
                    .map_err(|r| r.text().to_string())?;
                if car as usize >= race.field.len() || persona > 1 {
                    return Err("no such car".into());
                }
                race.config.personas = (persona == 1).then_some(roster_seed);
                race.config.follow_gap_dr = v.follow_gap_dr == 1;
                race.config.follow_gap_geom = v.follow_gap_geom == 1;
                // SAFETY: by the caller's contract.
                let text = |p| unsafe { str_from_c(p) }.map_err(|e: FfiError| e.to_string());
                // The same circuit values as the race.
                let rules = match selected {
                    Some(c) => c.rules_of(text(track_json)?, text(pit_json)?)?,
                    None => None,
                };
                let course = sim_session::qualifying::Course {
                    track: text(track_json)?,
                    spec: text(vehicle_spec_json)?,
                    pit: text(pit_json)?,
                    venue: (!venue_json.is_null())
                        .then(|| text(venue_json))
                        .transpose()?,
                    contact_damage: v.contact_damage == 1,
                    rules: rules.as_ref(),
                };
                sim_session::qualifying::attack(&course, &race, v.seed, car as usize)
                    .map_err(|e| e.to_string())
            };
            match attack() {
                Ok(a) => {
                    let record = SimQualifyingAttack {
                        lap_ticks: a.lap_ticks.unwrap_or(0),
                        sector_ticks: a.sector_ticks,
                    };
                    // SAFETY: checked above.
                    unsafe { ptr::write(out, record) };
                    SIM_OK
                }
                Err(e) => {
                    set_last_error(e);
                    SIM_ERR_INVALID_ARGUMENT
                }
            }
        })
    }

    /// The grid of the lap times of all cars (`lap_ticks[car]`, 0 without a time): `grid[car]` is
    /// the position of the car. `count` is the number of cars of the race.
    ///
    /// # Safety
    /// `setup` as [`sim_race_setup_check`]; `lap_ticks` holds `count` values; `out` has room for
    /// `cap` values, `written` is null or writable.
    #[no_mangle]
    pub unsafe extern "C" fn sim_qualifying_grid(
        setup: *const SimRaceSetupV2,
        lap_ticks: *const u64,
        count: u32,
        out: *mut u8,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        guarded(|| {
            // SAFETY: by the caller's contract.
            let read = unsafe { read_setup(setup) }.and_then(|(v, s)| {
                let race = sim_session::race_setup::resolve(&s, v.seed)
                    .map_err(|r| r.text().to_string())?;
                if lap_ticks.is_null() || count as usize != race.field.len() {
                    return Err("one lap time per car".into());
                }
                Ok((race, s))
            });
            match read {
                Ok((race, s)) => {
                    // SAFETY: `count` values by the caller's contract.
                    let ticks = unsafe { std::slice::from_raw_parts(lap_ticks, count as usize) };
                    let times: Vec<Option<u64>> =
                        ticks.iter().map(|&t| (t != 0).then_some(t)).collect();
                    let places: Vec<u8> =
                        sim_session::qualifying::grid(&race, &times, s.mixed_grid)
                            .into_iter()
                            .map(|p| p as u8)
                            .collect();
                    copy_to_buffer(places, out, cap, written)
                }
                Err(e) => {
                    set_last_error(e);
                    SIM_ERR_INVALID_ARGUMENT
                }
            }
        })
    }

    /// Whether the race can be started: [`SIM_OK`] with `*reason == 0`, or with the number of the
    /// reason why not ([`sim_race_setup_reason`]). `frame_bytes` is the size of one recorded frame
    /// of the caller, 0 to leave the recording out. No race is built.
    ///
    /// # Safety
    /// `setup` is a readable `SimRaceSetupV2` (its `conditions` null or readable); `reason` is writable.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_setup_check(
        setup: *const SimRaceSetupV2,
        frame_bytes: u32,
        reason: *mut u32,
    ) -> i32 {
        if reason.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_OUTPUT;
        }
        guarded(|| {
            // SAFETY: by the caller's contract.
            match unsafe { read_setup(setup) } {
                Ok((v, s)) => {
                    let why = sim_session::race_setup::check(&s, v.seed, frame_bytes)
                        .map_or_else(|r| r as u32, |()| 0);
                    // SAFETY: checked above.
                    unsafe { ptr::write(reason, why) };
                    SIM_OK
                }
                Err(e) => {
                    set_last_error(e);
                    SIM_ERR_INVALID_ARGUMENT
                }
            }
        })
    }

    /// [`sim_race_setup_check`] for a race on `course`: a circuit other than the default one has its
    /// own fuel burn and tyre life. `track_json` is the selected circuit's.
    ///
    /// # Safety
    /// As [`sim_race_setup_check`]; `course` as [`sim_race_create_on_course`]'s, `track_json` NUL-terminated.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_setup_check_on_course(
        course: *const SimCourse,
        track_json: *const c_char,
        setup: *const SimRaceSetupV2,
        frame_bytes: u32,
        reason: *mut u32,
    ) -> i32 {
        if reason.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_OUTPUT;
        }
        guarded(|| {
            use sim_session::race_setup as rs;
            // SAFETY: by the caller's contract.
            let read = unsafe { read_setup(setup) }.and_then(|(v, s)| {
                // SAFETY: by the caller's contract.
                Ok((v, s, unsafe { course_rules(course, track_json) }?))
            });
            match read {
                Ok((v, s, rules)) => {
                    let why = match &rules {
                        Some(r) => rs::check_for_rules(&s, v.seed, r, frame_bytes),
                        None => rs::check(&s, v.seed, frame_bytes),
                    }
                    .map_or_else(|r| r as u32, |()| 0);
                    // SAFETY: checked above.
                    unsafe { ptr::write(reason, why) };
                    SIM_OK
                }
                Err(e) => {
                    set_last_error(e);
                    SIM_ERR_INVALID_ARGUMENT
                }
            }
        })
    }

    /// The words for a reason of [`sim_race_setup_check`] (static, NUL-terminated, English);
    /// empty for a number that is no reason.
    #[no_mangle]
    pub extern "C" fn sim_race_setup_reason(reason: u32) -> *const c_char {
        static WORDS: std::sync::OnceLock<Vec<(u32, std::ffi::CString)>> =
            std::sync::OnceLock::new();
        const NONE: &CStr = c"";
        WORDS
            .get_or_init(|| {
                (sim_session::race_setup::Reason::ALL.iter())
                    .map(|r| {
                        let text = std::ffi::CString::new(r.text()).expect("no NUL");
                        (*r as u32, text)
                    })
                    .collect()
            })
            .iter()
            .find(|(n, _)| *n == reason)
            .map_or(NONE.as_ptr(), |(_, t)| t.as_ptr())
    }

    /// The cars of the grid, pole first, without building the race: the same ones
    /// [`sim_race_create_from_setup`] builds. `cap` / `written` as [`sim_world_body_poses`].
    ///
    /// # Safety
    /// As [`sim_race_setup_check`]; `out` has room for `cap` records, `written` is null or writable.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_setup_field(
        setup: *const SimRaceSetupV2,
        out: *mut SimFieldSlot,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        guarded(|| {
            // SAFETY: by the caller's contract.
            let race = unsafe { read_setup(setup) }.and_then(|(v, s)| {
                sim_session::race_setup::resolve(&s, v.seed).map_err(|r| r.text().into())
            });
            match race {
                Ok(race) => {
                    let slots: Vec<SimFieldSlot> = (race.field.iter())
                        .map(|s| SimFieldSlot {
                            klass: s.class as u32,
                            model: s.model as u32,
                        })
                        .collect();
                    copy_to_buffer(slots, out, cap, written)
                }
                Err(e) => {
                    set_last_error(e);
                    SIM_ERR_INVALID_ARGUMENT
                }
            }
        })
    }

    /// What a race that can be started comes to ([`sim_race_setup_facts`]).
    #[repr(C)]
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct SimRaceSetupFacts {
        /// 1 no stops, 2 optional, 3 one mandatory stop: `SimRaceSetupV2::pit` with 0 worked out.
        pub pit: u32,
        /// First lap of the pit window, 0 without stops.
        pub window_first: u32,
        /// Last lap of the pit window, 0 without stops.
        pub window_last: u32,
        /// 1 when the tyres wear to suit the race.
        pub tyre_wear: u32,
        /// 1 when the race has a fuel plan.
        pub fuel_plan: u32,
        /// 0.
        pub reserved: u32,
        /// Seconds a recording of the whole race must have room for.
        pub recording_seconds: f64,
    }

    /// The pit rule, its window and the length of the recording of `setup`, for the screen and the
    /// recorder. An error where [`sim_race_setup_check`] has a reason.
    ///
    /// # Safety
    /// As [`sim_race_setup_check`]; `out` is writable.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_setup_facts(
        setup: *const SimRaceSetupV2,
        out: *mut SimRaceSetupFacts,
    ) -> i32 {
        if out.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_OUTPUT;
        }
        guarded(|| {
            use sim_session::race_setup as rs;
            // SAFETY: by the caller's contract.
            let facts = unsafe { read_setup(setup) }
                .and_then(|(v, s)| rs::facts(&s, v.seed).map_err(|r| r.text().into()));
            // SAFETY: `out` checked above.
            unsafe { write_facts(facts, out) }
        })
    }

    /// [`sim_race_setup_facts`] for a race on `course`.
    ///
    /// # Safety
    /// As [`sim_race_setup_check_on_course`]; `out` is writable.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_setup_facts_on_course(
        course: *const SimCourse,
        track_json: *const c_char,
        setup: *const SimRaceSetupV2,
        out: *mut SimRaceSetupFacts,
    ) -> i32 {
        if out.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_OUTPUT;
        }
        guarded(|| {
            use sim_session::race_setup as rs;
            // SAFETY: by the caller's contract.
            let facts = unsafe { read_setup(setup) }.and_then(|(v, s)| {
                // SAFETY: by the caller's contract.
                match unsafe { course_rules(course, track_json) }? {
                    Some(r) => rs::facts_for_rules(&s, v.seed, &r),
                    None => rs::facts(&s, v.seed),
                }
                .map_err(|r| r.text().into())
            });
            // SAFETY: `out` checked above.
            unsafe { write_facts(facts, out) }
        })
    }

    /// # Safety
    /// `out` is writable.
    unsafe fn write_facts(
        facts: Result<sim_session::race_setup::Facts, String>,
        out: *mut SimRaceSetupFacts,
    ) -> i32 {
        use sim_session::race_setup as rs;
        match facts {
            Ok(f) => {
                let of = SimRaceSetupFacts {
                    pit: match f.pit {
                        rs::PitChoice::Auto => 0,
                        rs::PitChoice::None => 1,
                        rs::PitChoice::Optional => 2,
                        rs::PitChoice::Mandatory => 3,
                    },
                    window_first: f.window.0,
                    window_last: f.window.1,
                    tyre_wear: f.tyre_wear.into(),
                    fuel_plan: f.fuel_plan.into(),
                    reserved: 0,
                    recording_seconds: f.recording_seconds,
                };
                // SAFETY: by the caller's contract.
                unsafe { ptr::write(out, of) };
                SIM_OK
            }
            Err(e) => {
                set_last_error(e);
                SIM_ERR_INVALID_ARGUMENT
            }
        }
    }

    /// Builds the race of a `SimRaceSetupV2`. The 5-lap races of today's menu are bit for bit those
    /// of [`sim_race_create_with_weather`]; from 8 laps the tyres wear to suit the race length, from
    /// 10 the fuel does too. `vehicle_spec_json` is the spec the app passes for the
    /// class today (Formula must be `formula_x`, the others must not); a mixed race brings its own.
    ///
    /// # Safety
    /// The strings are NUL-terminated; `setup` as [`sim_race_setup_check`]; `out` is writable.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_create_from_setup(
        track_json: *const c_char,
        vehicle_spec_json: *const c_char,
        pit_json: *const c_char,
        setup: *const SimRaceSetupV2,
        out: *mut *mut SimRace,
    ) -> i32 {
        // SAFETY: by the caller's contract.
        unsafe {
            create_from_setup(
                track_json,
                vehicle_spec_json,
                pit_json,
                setup,
                None,
                false,
                None,
                out,
            )
        }
    }

    /// The body of [`sim_race_create_from_setup`] and its opt-in forms.
    // The strategy flag is never inferred from the legacy setup structure.
    unsafe fn create_from_setup(
        track_json: *const c_char,
        vehicle_spec_json: *const c_char,
        pit_json: *const c_char,
        setup: *const SimRaceSetupV2,
        roster_seed: Option<u64>,
        strategy_enabled: bool,
        course: Option<&SelectedCourse<'_>>,
        out: *mut *mut SimRace,
    ) -> i32 {
        if out.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_OUTPUT;
        }
        guarded(|| {
            let build = || -> Result<sim_session::RaceSession, (i32, String)> {
                let bad = |e: String| (SIM_ERR_INVALID_ARGUMENT, e);
                // SAFETY: by the caller's contract.
                let (v, mut s) = unsafe { read_setup(setup) }.map_err(bad)?;
                s.strategy_v2 = strategy_enabled;
                let places: Vec<u32> = v
                    .grid_places
                    .iter()
                    .take(v.grid_count as usize)
                    .map(|&p| u32::from(p))
                    .collect();
                let arm = sim_session::StrategyArm::from_code(v.arm)
                    .ok_or_else(|| bad(format!("unknown arm {}", v.arm)))?;
                let road = s.class == sim_session::race_setup::RaceClass::Road;
                // The app's switches on the resolved race, the same on every course.
                let customize = |race: &mut sim_session::race_setup::Resolved| {
                    race.config.personas = roster_seed;
                    race.config.follow_gap_dr = v.follow_gap_dr == 1;
                    race.config.follow_gap_geom = v.follow_gap_geom == 1;
                    if !road {
                        race.arm = arm;
                    }
                };
                // SAFETY: by the caller's contract.
                let (t, spec, p) = unsafe {
                    (
                        str_from_c(track_json),
                        str_from_c(vehicle_spec_json),
                        str_from_c(pit_json),
                    )
                };
                let text = |e: FfiError| (SIM_ERR_INVALID_ARGUMENT, e.to_string());
                let (t, spec, p) = (t.map_err(text)?, spec.map_err(text)?, p.map_err(text)?);
                let grid = s.qualifying.then_some(places.as_slice());
                let mut session = if let Some(course) = course {
                    sim_session::RaceSession::new_on_course_with(
                        course.assets(t, p).map_err(bad)?,
                        spec,
                        v.seed,
                        &s,
                        grid,
                        customize,
                    )
                    .map_err(bad)?
                } else {
                    let mut race = match grid {
                        Some(g) => sim_session::race_setup::resolve_qualified(&s, v.seed, g),
                        None => sim_session::race_setup::resolve(&s, v.seed),
                    }
                    .map_err(|r| bad(r.text().into()))?;
                    customize(&mut race);
                    sim_session::RaceSession::new_from_resolved(t, spec, p, v.seed, &race)
                        .map_err(|e| (race_code_for(&e), e.to_string()))?
                };
                if v.contact_damage == 1 {
                    session.configure_contact_consequence(true);
                }
                Ok(session)
            };
            match build() {
                Ok(session) => {
                    // SAFETY: checked above.
                    unsafe { ptr::write(out, Box::into_raw(Box::new(SimRace { inner: session }))) };
                    SIM_OK
                }
                Err((code, msg)) => {
                    set_last_error(msg);
                    code
                }
            }
        })
    }

    /// Create a race using the unchanged setup structure, with optional incident logging.
    /// `stewards` (0 or 1) requires incident_log=1.
    /// # Safety
    /// As sim_race_create_from_setup, with an additional boolean flag (0 or 1).
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_create_from_setup_with_incidents(
        track_json: *const c_char,
        vehicle_spec_json: *const c_char,
        pit_json: *const c_char,
        setup: *const SimRaceSetupV2,
        incident_log: u32,
        stewards: u32,
        out: *mut *mut SimRace,
    ) -> i32 {
        unsafe {
            sim_race_create_from_setup_with_options(
                track_json,
                vehicle_spec_json,
                pit_json,
                setup,
                0,
                0,
                incident_log,
                stewards,
                out,
            )
        }
    }

    /// ABI 9: exact same resolved setup and roster seed as the persona lineup API,
    /// with independent opt-in incident logging and stewards.
    /// # Safety
    /// Same pointers as sim_race_create_from_setup; boolean flags must be 0 or 1.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_create_from_setup_with_options(
        track_json: *const c_char,
        vehicle_spec_json: *const c_char,
        pit_json: *const c_char,
        setup: *const SimRaceSetupV2,
        persona: u32,
        roster_seed: u64,
        incident_log: u32,
        stewards: u32,
        out: *mut *mut SimRace,
    ) -> i32 {
        // Legacy callers always use the OFF path.
        unsafe {
            sim_race_create_from_setup_with_strategy(
                track_json,
                vehicle_spec_json,
                pit_json,
                setup,
                persona,
                roster_seed,
                incident_log,
                stewards,
                0,
                out,
            )
        }
    }

    /// ABI 10: independent strategy opt-in in addition to persona/incident/steward flags.
    /// The V2 setup layout is unchanged. All booleans must be 0 or 1.
    /// # Safety
    /// Same handle, string, and setup requirements as [`sim_race_create_from_setup`].
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_create_from_setup_with_strategy(
        track_json: *const c_char,
        vehicle_spec_json: *const c_char,
        pit_json: *const c_char,
        setup: *const SimRaceSetupV2,
        persona: u32,
        roster_seed: u64,
        incident_log: u32,
        stewards: u32,
        strategy_enabled: u32,
        out: *mut *mut SimRace,
    ) -> i32 {
        // SAFETY: by the caller's contract.
        unsafe {
            create_with_options(
                track_json,
                vehicle_spec_json,
                pit_json,
                setup,
                persona,
                roster_seed,
                incident_log,
                stewards,
                strategy_enabled,
                None,
                out,
            )
        }
    }

    /// A circuit other than the default one: its entry in the catalog and its measured values.
    #[repr(C)]
    #[derive(Clone, Copy, Debug)]
    pub struct SimCourse {
        /// The circuit catalog (`assets/tracks/tracks.json`).
        pub catalog_json: *const c_char,
        /// The selected entry's id.
        pub track_id: *const c_char,
        /// The circuit's rules; null only on the default circuit.
        pub rules_json: *const c_char,
    }

    /// The checked rules of `course`, `None` on the default circuit. Checking them builds the
    /// track (about 10 ms) and the setup screen asks dozens of times per click, so the last ones
    /// are kept, under the whole of the texts they were read from.
    ///
    /// # Safety
    /// As [`SelectedCourse::read`]; `track_json` is NUL-terminated.
    unsafe fn course_rules(
        course: *const SimCourse,
        track_json: *const c_char,
    ) -> Result<KeptCourse, String> {
        // SAFETY: by the caller's contract.
        let course = unsafe { SelectedCourse::read(course) }?;
        // SAFETY: by the caller's contract.
        let track = unsafe { str_from_c(track_json) }.map_err(|e| e.to_string())?;
        static KEPT: std::sync::Mutex<Vec<KeptRules>> = std::sync::Mutex::new(Vec::new());
        let entry = course
            .catalog
            .select(course.id)
            .map_err(|e| format!("{e:?}"))?;
        let key = [
            format!("{entry:?}"),
            course.rules.unwrap_or_default().to_owned(),
            track.to_owned(),
        ];
        let mut kept = KEPT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((_, rules)) = kept.iter().find(|(k, _)| *k == key) {
            return Ok(rules.clone());
        }
        let rules = course.rules_of(track, "")?.map(std::sync::Arc::new);
        // One for each circuit the app lists, and room for edited files.
        if kept.len() >= 8 {
            kept.remove(0);
        }
        kept.push((key, rules.clone()));
        Ok(rules)
    }

    type KeptCourse = Option<std::sync::Arc<sim_track::course_rules::CourseRules>>;
    type KeptRules = ([String; 3], KeptCourse);

    struct SelectedCourse<'a> {
        catalog: sim_track::catalog::TrackCatalog,
        id: &'a str,
        rules: Option<&'a str>,
    }

    impl SelectedCourse<'_> {
        /// # Safety
        /// `course` is readable and its strings are as [`sim_race_create_from_setup`]'s.
        unsafe fn read<'a>(course: *const SimCourse) -> Result<SelectedCourse<'a>, String> {
            // SAFETY: by the caller's contract.
            let c = unsafe { course.as_ref() }.ok_or("no course")?;
            // SAFETY: by the caller's contract.
            let text = |p| unsafe { str_from_c(p) }.map_err(|e: FfiError| e.to_string());
            let catalog = sim_track::catalog::TrackCatalog::from_json(text(c.catalog_json)?)
                .map_err(|e| format!("{e:?}"))?;
            Ok(SelectedCourse {
                catalog,
                id: text(c.track_id)?,
                rules: (!c.rules_json.is_null())
                    .then(|| text(c.rules_json))
                    .transpose()?,
            })
        }

        fn assets<'a>(
            &'a self,
            geometry_json: &'a str,
            pit_json: &'a str,
        ) -> Result<sim_session::CourseAssets<'a>, String> {
            Ok(sim_session::CourseAssets {
                entry: self.catalog.select(self.id).map_err(|e| format!("{e:?}"))?,
                geometry_json,
                rules_json: self.rules,
                pit_json,
            })
        }

        /// The rules of a circuit other than the default one, checked against its shape.
        fn rules_of(
            &self,
            geometry_json: &str,
            pit_json: &str,
        ) -> Result<Option<sim_track::course_rules::CourseRules>, String> {
            let assets = self.assets(geometry_json, pit_json)?;
            if assets.entry.id() == sim_track::catalog::DEFAULT_TRACK_ID {
                return Ok(None);
            }
            sim_track::course_rules::CourseRules::from_json(
                assets.entry,
                assets.geometry_json,
                assets.rules_json,
            )
            .map(Some)
        }
    }

    /// ABI 13: [`sim_race_create_from_setup_with_strategy`] on a selected circuit.
    ///
    /// # Safety
    /// `course` is readable; the rest as [`sim_race_create_from_setup`].
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_create_on_course(
        course: *const SimCourse,
        track_json: *const c_char,
        vehicle_spec_json: *const c_char,
        pit_json: *const c_char,
        setup: *const SimRaceSetupV2,
        persona: u32,
        roster_seed: u64,
        incident_log: u32,
        stewards: u32,
        strategy_enabled: u32,
        out: *mut *mut SimRace,
    ) -> i32 {
        if out.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_OUTPUT;
        }
        // SAFETY: checked above.
        unsafe { ptr::write(out, ptr::null_mut()) };
        // SAFETY: by the caller's contract.
        let course = match unsafe { SelectedCourse::read(course) } {
            Ok(course) => course,
            Err(e) => {
                set_last_error(e);
                return SIM_ERR_INVALID_ARGUMENT;
            }
        };
        // SAFETY: by the caller's contract.
        unsafe {
            create_with_options(
                track_json,
                vehicle_spec_json,
                pit_json,
                setup,
                persona,
                roster_seed,
                incident_log,
                stewards,
                strategy_enabled,
                Some(&course),
                out,
            )
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn create_with_options(
        track_json: *const c_char,
        vehicle_spec_json: *const c_char,
        pit_json: *const c_char,
        setup: *const SimRaceSetupV2,
        persona: u32,
        roster_seed: u64,
        incident_log: u32,
        stewards: u32,
        strategy_enabled: u32,
        course: Option<&SelectedCourse<'_>>,
        out: *mut *mut SimRace,
    ) -> i32 {
        if out.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_OUTPUT;
        }
        unsafe { ptr::write(out, ptr::null_mut()) };
        if strategy_enabled > 1 {
            set_last_error("strategy_enabled must be 0 or 1");
            return SIM_ERR_INVALID_ARGUMENT;
        }
        if persona > 1 || incident_log > 1 || stewards > 1 || (stewards == 1 && incident_log == 0) {
            set_last_error("invalid incident/stewards setup");
            return SIM_ERR_INVALID_ARGUMENT;
        }
        guarded(|| {
            // SAFETY: same contract as the existing setup constructor.
            let rc = unsafe {
                create_from_setup(
                    track_json,
                    vehicle_spec_json,
                    pit_json,
                    setup,
                    (persona == 1).then_some(roster_seed),
                    strategy_enabled == 1,
                    course,
                    out,
                )
            };
            if rc != SIM_OK || incident_log == 0 {
                return rc;
            }
            let session = unsafe { &mut **out };
            if let Err(e) = session.inner.enable_incident_logging(stewards == 1) {
                unsafe {
                    sim_race_destroy(*out);
                    ptr::write(out, ptr::null_mut())
                };
                set_last_error(format!("incident capture: {e:?}"));
                return SIM_ERR_INCIDENT;
            }
            SIM_OK
        })
    }

    /// Version 1 read-only strategy record in VehicleId order. `size` is the record size in bytes.
    /// `first` and `last` are the car's actual mandatory-window bounds; zero when absent.
    #[repr(C)]
    #[derive(Clone, Copy, Debug)]
    pub struct SimStrategyCarStatus {
        pub size: u32,
        pub version: u32,
        pub car: u32,
        pub compound_id: u32,
        pub stint_laps: u32,
        pub stops: u32,
        pub used_mask: u32,
        pub pace_mode: u32,
        pub first: u32,
        pub last: u32,
        pub window_state: u32,
        /// 0 or 1.
        pub extra_stop_possible: u32,
        pub tick: u64,
    }

    /// Version 1 append-only strategy event. `other` is event-specific, `reserved` is zero.
    #[repr(C)]
    #[derive(Clone, Copy, Debug)]
    pub struct SimStrategyEvent {
        pub size: u32,
        pub version: u32,
        pub tick: u64,
        pub car: u32,
        pub kind: u32,
        pub compound_id: u32,
        pub stop_count: u32,
        pub other: u32,
        pub reserved: u32,
    }

    /// A current snapshot of strategy-only state in VehicleId order.
    /// An OFF session returns SIM_ERR_INVALID_ARGUMENT with written=0 (if non-null).
    /// The output count is min(cap, number of cars); cap=0 may use a null output.
    /// # Safety
    /// Same pointer and capacity requirements as [`sim_race_car_status`]; `written` may be null.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_strategy_status(
        race: *const SimRace,
        out: *mut SimStrategyCarStatus,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if !written.is_null() {
            unsafe { ptr::write(written, 0) };
        }
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            let Some(status) = (unsafe { &*race }).inner.strategy_status() else {
                set_last_error("strategy is disabled");
                return SIM_ERR_INVALID_ARGUMENT;
            };
            let n = status.len().min(cap as usize);
            if n > 0 && out.is_null() {
                set_last_error(FfiError::NullPointer);
                return SIM_ERR_NULL_OUTPUT;
            }
            for (i, car) in status.iter().take(n).enumerate() {
                unsafe {
                    ptr::write(
                        out.add(i),
                        SimStrategyCarStatus {
                            size: std::mem::size_of::<SimStrategyCarStatus>() as u32,
                            version: 1,
                            car: car.car,
                            compound_id: car.compound_id,
                            stint_laps: car.stint_laps,
                            stops: car.stops,
                            used_mask: car.used_mask,
                            pace_mode: car.pace_mode,
                            first: car.first,
                            last: car.last,
                            window_state: car.window_state,
                            extra_stop_possible: u32::from(car.extra_stop_possible),
                            tick: car.tick,
                        },
                    )
                };
            }
            if !written.is_null() {
                unsafe { ptr::write(written, n as u32) };
            }
            SIM_OK
        })
    }

    /// Copy strategy events from the caller's committed prefix length; this is a cursor,
    /// not a simulation tick. Offset equal to length produces an empty successful result.
    /// OFF sessions and invalid offsets return SIM_ERR_INVALID_ARGUMENT with written=0.
    /// Only the suffix portion returned to the caller is copied.
    /// # Safety
    /// Same pointer and capacity requirements as [`sim_race_passes`]; `written` may be null.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_strategy_events(
        race: *const SimRace,
        offset: u64,
        out: *mut SimStrategyEvent,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if !written.is_null() {
            unsafe { ptr::write(written, 0) };
        }
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            let Some(events) = (unsafe { &*race }).inner.strategy_events() else {
                set_last_error("strategy is disabled");
                return SIM_ERR_INVALID_ARGUMENT;
            };
            let Some(events) = usize::try_from(offset).ok().and_then(|i| events.get(i..)) else {
                set_last_error("strategy event offset out of range");
                return SIM_ERR_INVALID_ARGUMENT;
            };
            let n = events.len().min(cap as usize);
            if n > 0 && out.is_null() {
                set_last_error(FfiError::NullPointer);
                return SIM_ERR_NULL_OUTPUT;
            }
            for (i, event) in events.iter().take(n).enumerate() {
                unsafe {
                    ptr::write(
                        out.add(i),
                        SimStrategyEvent {
                            size: std::mem::size_of::<SimStrategyEvent>() as u32,
                            version: 1,
                            tick: event.tick,
                            car: event.car,
                            kind: event.kind,
                            compound_id: event.compound_id,
                            stop_count: event.stop_count,
                            other: event.other,
                            reserved: 0,
                        },
                    )
                };
            }
            if !written.is_null() {
                unsafe { ptr::write(written, n as u32) };
            }
            SIM_OK
        })
    }

    /// Unknown u64 fields are UINT64_MAX, unknown car/opponent/substep is -1, unknown floats NaN.
    #[repr(C)]
    #[derive(Clone, Copy, Debug)]
    pub struct SimIncidentEvent {
        pub incident_id: u64,
        pub start_tick: u64,
        pub earliest_start_tick: u64,
        pub end_tick: u64,
        pub latest_end_tick: u64,
        pub threshold_tick: u64,
        pub peak_tick: u64,
        pub fastest_tick: u64,
        pub kind: u32,
        pub uncertain: u32,
        pub car: i32,
        pub opponent: i32,
        pub initial_substep: i32,
        pub peak_substep: i32,
        pub fastest_substep: i32,
        pub peak_force_n: f64,
        pub max_closing_mps: f64,
    }
    impl From<sim_session::IncidentEvent> for SimIncidentEvent {
        fn from(e: sim_session::IncidentEvent) -> Self {
            Self {
                incident_id: e.id,
                start_tick: e.start_tick,
                earliest_start_tick: e.earliest_start_tick.unwrap_or(u64::MAX),
                end_tick: e.end_tick.unwrap_or(u64::MAX),
                latest_end_tick: e.latest_end_tick.unwrap_or(u64::MAX),
                threshold_tick: e.threshold_tick.unwrap_or(u64::MAX),
                peak_tick: e.peak_tick.unwrap_or(u64::MAX),
                fastest_tick: e.fastest_tick.unwrap_or(u64::MAX),
                kind: e.kind as u32,
                uncertain: e.uncertain as u32,
                car: e.car as i32,
                opponent: e.opponent.map_or(-1, |x| x as i32),
                initial_substep: e.initial_substep.map_or(-1, i32::from),
                peak_substep: e.peak_substep.map_or(-1, i32::from),
                fastest_substep: e.fastest_substep.map_or(-1, i32::from),
                peak_force_n: e.peak_force_n.unwrap_or(f64::NAN),
                max_closing_mps: e.max_closing_mps.unwrap_or(f64::NAN),
            }
        }
    }
    #[repr(C)]
    #[derive(Clone, Copy, Debug)]
    pub struct SimIncidentView {
        pub observed_tick: u64,
        pub phase: u32,
        pub event: SimIncidentEvent,
    }
    impl From<sim_session::IncidentView> for SimIncidentView {
        fn from(v: sim_session::IncidentView) -> Self {
            Self {
                observed_tick: v.observed_tick,
                phase: v.phase as u32,
                event: v.event.into(),
            }
        }
    }
    fn copy_suffix<T: Copy, U: From<T>>(
        source: &[T],
        offset: u64,
        out: *mut U,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if !written.is_null() {
            unsafe { ptr::write(written, 0) };
        }
        let Some(source) = usize::try_from(offset).ok().and_then(|i| source.get(i..)) else {
            return SIM_ERR_INVALID_ARGUMENT;
        };
        let n = source.len().min(cap as usize);
        if n != 0 && out.is_null() {
            return SIM_ERR_NULL_OUTPUT;
        }
        for (i, item) in source.iter().copied().take(n).enumerate() {
            unsafe { ptr::write(out.add(i), U::from(item)) };
        }
        if !written.is_null() {
            unsafe { ptr::write(written, n as u32) };
        }
        SIM_OK
    }

    /// Copy incident views starting at the caller's committed prefix length.
    /// # Safety
    /// Same handle/buffers as sim_race_incident_views.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_incident_views_from(
        race: *const SimRace,
        offset: u64,
        out: *mut SimIncidentView,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            copy_suffix(
                unsafe { &*race }.inner.incident_views(),
                offset,
                out,
                cap,
                written,
            )
        })
    }

    /// Copy sanctions starting at the caller's committed prefix length.
    /// # Safety
    /// Same handle/buffers as sim_race_penalties.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_penalties_from(
        race: *const SimRace,
        offset: u64,
        out: *mut SimPenaltyEvent,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            copy_suffix(
                unsafe { &*race }.inner.penalties(),
                offset,
                out,
                cap,
                written,
            )
        })
    }

    /// Current published records. Follows the existing copied-count buffer contract.
    /// # Safety
    /// Same buffer and handle requirements as sim_race_passes.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_incidents(
        race: *const SimRace,
        out: *mut SimIncidentEvent,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| copy_suffix(unsafe { &*race }.inner.incidents(), 0, out, cap, written))
    }
    /// Append-only updates in observed-time order. Follow the same buffer contract.
    /// # Safety
    /// Same buffer and handle requirements as sim_race_passes.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_incident_views(
        race: *const SimRace,
        out: *mut SimIncidentView,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            copy_suffix(
                unsafe { &*race }.inner.incident_views(),
                0,
                out,
                cap,
                written,
            )
        })
    }
    #[repr(C)]
    #[derive(Clone, Copy, Debug)]
    pub struct SimIncidentStatus {
        pub capture: u32,
        pub records: u64,
        pub views: u64,
        pub pending_contacts: u64,
        pub pending_vehicle_incidents: u64,
        pub pending_ordered_incidents: u64,
    }
    /// Capture values: 0 disabled, 1 healthy, 2 failed; no official adjudication yet.
    /// # Safety
    /// A valid live race handle and writable status pointer.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_incident_status(
        race: *const SimRace,
        out: *mut SimIncidentStatus,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        if out.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_OUTPUT;
        }
        guarded(|| {
            let r = &unsafe { &*race }.inner;
            let capture = match r.contact_observation_status() {
                Ok(()) => 1,
                Err(sim_session::IncidentCaptureError::Disabled) => 0,
                Err(_) => 2,
            };
            unsafe {
                ptr::write(
                    out,
                    SimIncidentStatus {
                        capture,
                        records: r.incidents().len() as u64,
                        views: r.incident_views().len() as u64,
                        pending_contacts: r.pending_contact_count() as u64,
                        pending_vehicle_incidents: r.pending_vehicle_incident_count() as u64,
                        pending_ordered_incidents: r.pending_ordered_incident_count() as u64,
                    },
                )
            };
            SIM_OK
        })
    }

    /// Warning/time sanctions (not the underlying race order).
    #[repr(C)]
    #[derive(Clone, Copy, Debug)]
    pub struct SimPenaltyEvent {
        pub decision_tick: u64,
        pub incident_id: u64,
        pub car: u32,
        pub opponent: u32,
        pub kind: u32,
        pub seconds: u32,
        pub rule: u32,
        pub reason: u32,
    }
    impl From<sim_session::PenaltyEvent> for SimPenaltyEvent {
        fn from(e: sim_session::PenaltyEvent) -> Self {
            Self {
                decision_tick: e.decision_tick,
                incident_id: e.incident_id,
                car: e.car as u32,
                opponent: e.opponent as u32,
                kind: e.kind as u32,
                seconds: e.seconds,
                rule: e.rule as u32,
                reason: e.reason as u32,
            }
        }
    }
    /// Final row only when status=2. Unknown checker tick is UINT64_MAX and fraction NaN.
    #[repr(C)]
    #[derive(Clone, Copy, Debug)]
    pub struct SimOfficialRow {
        pub checker_tick: u64,
        pub within_tick: f64,
        pub car: u32,
        pub original_position: u32,
        pub position: u32,
        pub laps: u32,
        pub penalty_seconds: u32,
        pub remaining_warnings: u32,
    }
    impl From<sim_session::OfficialRow> for SimOfficialRow {
        fn from(r: sim_session::OfficialRow) -> Self {
            Self {
                checker_tick: r.checker_tick.unwrap_or(u64::MAX),
                within_tick: r.within_tick.unwrap_or(f64::NAN),
                car: r.car as u32,
                original_position: r.original_position,
                position: r.position,
                laps: r.laps,
                penalty_seconds: r.penalty_seconds,
                remaining_warnings: r.remaining_warnings as u32,
            }
        }
    }
    #[repr(C)]
    #[derive(Clone, Copy, Debug)]
    pub struct SimPenaltyStatus {
        pub status: u32,
        pub penalties: u64,
        pub rulings: u64,
        pub investigations: u64,
        pub pending_contacts: u64,
    }
    /// All recorded penalty events, copied with the existing buffer contract.
    /// # Safety
    /// Same handle and buffers as sim_race_passes.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_penalties(
        race: *const SimRace,
        out: *mut SimPenaltyEvent,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| copy_suffix(unsafe { &*race }.inner.penalties(), 0, out, cap, written))
    }
    /// Separate official classification; status=0 disabled,1 pending,2 final.
    /// # Safety
    /// Same handle/buffer requirements as sim_race_passes. status if non-null is writable.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_official_classification(
        race: *const SimRace,
        out: *mut SimOfficialRow,
        cap: u32,
        written: *mut u32,
        status: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            let r = &unsafe { &*race }.inner;
            let mut ids = [sim_core::VehicleId(0); 24];
            let empty = sim_session::OfficialRow {
                car: 0,
                original_position: 0,
                position: 0,
                laps: 0,
                checker_tick: None,
                within_tick: None,
                penalty_seconds: 0,
                remaining_warnings: 0,
            };
            let mut rows = [empty; 24];
            let Some(s) = r.official_classification_into(&mut ids, &mut rows) else {
                return SIM_ERR_INVALID_ARGUMENT;
            };
            let rc = copy_suffix(&rows[..r.cars()], 0, out, cap, written);
            if rc == SIM_OK && !status.is_null() {
                unsafe { ptr::write(status, s as u32) }
            }
            rc
        })
    }
    /// Pending investigations and result status (separate from the capture status).
    /// # Safety
    /// Valid live handle and writable status pointer.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_penalty_status(
        race: *const SimRace,
        out: *mut SimPenaltyStatus,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        if out.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_OUTPUT;
        }
        guarded(|| {
            let r = &unsafe { &*race }.inner;
            let status = r.official_status() as u32;
            unsafe {
                ptr::write(
                    out,
                    SimPenaltyStatus {
                        status,
                        penalties: r.penalties().len() as u64,
                        rulings: r.rulings().len() as u64,
                        investigations: r.pending_investigation_count() as u64,
                        pending_contacts: r.pending_contact_count() as u64,
                    },
                )
            };
            SIM_OK
        })
    }

    /// The number of persona types (`sim_session::personas::TYPES`). The app's table of their
    /// names must have as many.
    #[no_mangle]
    pub extern "C" fn sim_persona_count() -> u32 {
        sim_session::personas::TYPES.len() as u32
    }

    /// Writes the person (name pool index) and persona type of each car of `seats`.
    unsafe fn write_lineup(
        seats: &[sim_session::Seat],
        pool: *mut i32,
        persona: *mut i32,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if seats.len() > cap as usize {
            set_last_error("the lineup needs more room");
            return SIM_ERR_INVALID_ARGUMENT;
        }
        for (i, seat) in seats.iter().enumerate() {
            // SAFETY: both arrays have `cap` writable elements and `i < cap`.
            unsafe {
                ptr::write(pool.add(i), seat.pool as i32);
                ptr::write(persona.add(i), seat.persona as i32);
            }
        }
        // SAFETY: by the caller's contract.
        unsafe { ptr::write(written, seats.len() as u32) };
        SIM_OK
    }

    /// Who drives each car (index = car id) of the race [`sim_race_create_with_personas`] makes
    /// from the same `setup` and `roster_seed`, without creating it. The weather does not change
    /// it.
    ///
    /// # Safety
    /// `setup` is readable; `pool` and `persona` hold `cap` elements; `written` is writable.
    #[no_mangle]
    pub unsafe extern "C" fn sim_persona_lineup(
        setup: *const SimRaceSetup,
        roster_seed: u64,
        pool: *mut i32,
        persona: *mut i32,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        // SAFETY: by the caller's contract.
        unsafe { lineup_v1(setup, roster_seed, false, pool, persona, cap, written) }
    }

    /// [`sim_persona_lineup`] for a race of [`sim_race_create_with_abilities`].
    ///
    /// # Safety
    /// As [`sim_persona_lineup`].
    #[no_mangle]
    pub unsafe extern "C" fn sim_ability_lineup(
        setup: *const SimRaceSetup,
        roster_seed: u64,
        pool: *mut i32,
        persona: *mut i32,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        // SAFETY: by the caller's contract.
        unsafe { lineup_v1(setup, roster_seed, true, pool, persona, cap, written) }
    }

    unsafe fn lineup_v1(
        setup: *const SimRaceSetup,
        roster_seed: u64,
        abilities: bool,
        pool: *mut i32,
        persona: *mut i32,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if setup.is_null() || pool.is_null() || persona.is_null() || written.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_INVALID_ARGUMENT;
        }
        guarded(|| {
            // SAFETY: by the caller's contract.
            let setup = unsafe { ptr::read(setup) };
            let seats = config_from_setup(&setup).and_then(|(mut config, _)| {
                if setup.preset != SIM_PRESET_APP {
                    return Err("personas require a desktop spectator field".into());
                }
                config.personas = Some(roster_seed);
                config.abilities = abilities;
                sim_session::persona_lineup(&config, None, setup.seed)
                    .ok_or_else(|| "personas are off".to_string())
            });
            match seats {
                // SAFETY: by the caller's contract.
                Ok(seats) => unsafe { write_lineup(&seats, pool, persona, cap, written) },
                Err(e) => {
                    set_last_error(e);
                    SIM_ERR_INVALID_ARGUMENT
                }
            }
        })
    }

    /// [`sim_persona_lineup`] for a race of [`sim_race_create_from_setup_with_personas`].
    ///
    /// # Safety
    /// `setup` is a readable `SimRaceSetupV2`; `pool` and `persona` hold `cap` elements;
    /// `written` is writable.
    #[no_mangle]
    pub unsafe extern "C" fn sim_persona_lineup_from_setup(
        setup: *const SimRaceSetupV2,
        roster_seed: u64,
        pool: *mut i32,
        persona: *mut i32,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if pool.is_null() || persona.is_null() || written.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_INVALID_ARGUMENT;
        }
        guarded(|| {
            // SAFETY: by the caller's contract.
            let seats = unsafe { read_setup(setup) }.and_then(|(v, s)| {
                let mut race = sim_session::race_setup::resolve(&s, v.seed)
                    .map_err(|r| r.text().to_string())?;
                race.config.personas = Some(roster_seed);
                sim_session::persona_lineup(&race.config, Some(&race), v.seed)
                    .ok_or_else(|| "personas are off".to_string())
            });
            match seats {
                // SAFETY: by the caller's contract.
                Ok(seats) => unsafe { write_lineup(&seats, pool, persona, cap, written) },
                Err(e) => {
                    set_last_error(e);
                    SIM_ERR_INVALID_ARGUMENT
                }
            }
        })
    }

    /// [`sim_race_create_with_weather`] with driver personalities: `roster_seed` draws who
    /// starts and where they sit ([`sim_persona_lineup`]).
    ///
    /// # Safety
    /// As [`sim_race_create_with_weather`].
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_create_with_personas(
        track_json: *const c_char,
        vehicle_spec_json: *const c_char,
        pit_json: *const c_char,
        setup: *const SimRaceSetup,
        weather: u32,
        roster_seed: u64,
        out: *mut *mut SimRace,
    ) -> i32 {
        // SAFETY: by the caller's contract.
        unsafe {
            create_with_weather(
                track_json,
                vehicle_spec_json,
                pit_json,
                setup,
                weather,
                Some(roster_seed),
                false,
                out,
            )
        }
    }

    /// [`sim_race_create_with_personas`] with each person's strong and weak ability.
    ///
    /// # Safety
    /// As [`sim_race_create_with_weather`].
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_create_with_abilities(
        track_json: *const c_char,
        vehicle_spec_json: *const c_char,
        pit_json: *const c_char,
        setup: *const SimRaceSetup,
        weather: u32,
        roster_seed: u64,
        out: *mut *mut SimRace,
    ) -> i32 {
        // SAFETY: by the caller's contract.
        unsafe {
            create_with_weather(
                track_json,
                vehicle_spec_json,
                pit_json,
                setup,
                weather,
                Some(roster_seed),
                true,
                out,
            )
        }
    }

    /// The number of abilities (`sim_session::ABILITY_COUNT`). The app's table of their names
    /// must have as many.
    #[no_mangle]
    pub extern "C" fn sim_ability_count() -> u32 {
        sim_session::ABILITY_COUNT as u32
    }

    /// The strong and weak ability of a person (name pool index, as the lineups give it).
    ///
    /// # Safety
    /// `strong` and `weak` are writable.
    #[no_mangle]
    pub unsafe extern "C" fn sim_ability_of(pool: u32, strong: *mut i32, weak: *mut i32) -> i32 {
        if strong.is_null() || weak.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_INVALID_ARGUMENT;
        }
        match sim_session::ability_of(pool as usize) {
            Some((s, w)) => {
                // SAFETY: by the caller's contract.
                unsafe {
                    ptr::write(strong, i32::from(s));
                    ptr::write(weak, i32::from(w));
                }
                SIM_OK
            }
            None => {
                set_last_error("no such person");
                SIM_ERR_INVALID_ARGUMENT
            }
        }
    }

    /// [`sim_race_create_from_setup`] with driver personalities.
    ///
    /// # Safety
    /// As [`sim_race_create_from_setup`].
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_create_from_setup_with_personas(
        track_json: *const c_char,
        vehicle_spec_json: *const c_char,
        pit_json: *const c_char,
        setup: *const SimRaceSetupV2,
        roster_seed: u64,
        out: *mut *mut SimRace,
    ) -> i32 {
        // SAFETY: by the caller's contract.
        unsafe {
            create_from_setup(
                track_json,
                vehicle_spec_json,
                pit_json,
                setup,
                Some(roster_seed),
                false,
                None,
                out,
            )
        }
    }

    /// Install the optional static venue before the first race tick.
    ///
    /// # Safety
    /// race must be a valid uniquely borrowed handle; venue_json must be a live NUL-terminated string.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_set_venue(
        race: *mut SimRace,
        venue_json: *const c_char,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        let result = catch_unwind(AssertUnwindSafe(|| -> Result<(), String> {
            let json = unsafe { str_from_c(venue_json) }.map_err(|e| e.to_string())?;
            unsafe { &mut *race }.inner.configure_venue_walls(json)
        }));
        match result {
            Ok(Ok(())) => SIM_OK,
            Ok(Err(err)) => {
                set_last_error(err);
                SIM_ERR_INVALID_ARGUMENT
            }
            Err(payload) => {
                set_last_error(panic_message(payload));
                SIM_ERR_PANIC
            }
        }
    }

    /// 完了した追い抜きを古い順に `out` へ書く（[`sim_world_body_poses`] と同じ `cap` / `written` の
    /// 契約）。`written == cap` なら続きがある可能性があるので、より大きな `cap` で呼び直す。
    ///
    /// # Safety
    /// `race` は有効なハンドル。`out` は `cap` 個分の `SimPassEvent` を書き込める領域
    /// （`cap > 0` の場合）。`written` は null でなければ `u32` 1 個分の書き込み可能領域。
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_passes(
        race: *const SimRace,
        out: *mut SimPassEvent,
        cap: u32,
        written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        guarded(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            let passes: Vec<sim_session::PassEvent> = unsafe { &*race }.inner.passes().to_vec();
            copy_to_buffer(passes, out, cap, written)
        })
    }

    /// レースセッションを破棄する（null なら何もしない）。
    ///
    /// # Safety
    /// `race` は [`sim_race_create`] が返した未破棄のポインタ、または null。
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_destroy(race: *mut SimRace) {
        if race.is_null() {
            return;
        }
        let _ = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: 呼び出し側契約により有効なポインタ。
            drop(unsafe { Box::from_raw(race) });
        }));
    }
}

pub use ffi::{
    SimCarStatus, SimCarTelemetry, SimPassEvent, SimPose, SimRace, SimRaceClock, SimRaceSetup,
    SimWorld,
};

// テストは `ffi` の unsafe extern "C" 関数を直接呼ぶ（DLL を経由しない rlib 境界テスト）。
// 呼び出し側の契約（ポインタの有効性等）を満たしていることは各テストが保証する。
#[cfg(test)]
#[allow(unsafe_code)]
mod tests {
    use super::*;

    const AOYAMA: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
    const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");

    #[test]
    fn creates_grid_and_steps() {
        let mut wh = WorldHandle::create(AOYAMA, SPEC, 24, 1).expect("24-car grid must build");
        assert_eq!(wh.vehicle_count(), 24);

        let before = wh.body_poses();
        assert_eq!(before.len(), 24);
        for p in &before {
            assert!(p.position.iter().all(|x| x.is_finite()));
            assert!(p.orientation.iter().all(|x| x.is_finite()));
        }

        for _ in 0..120 {
            wh.step(1);
        }

        let after = wh.body_poses();
        assert_eq!(after.len(), 24);
        let moved = (0..24).any(|i| {
            let a = before[i].position;
            let b = after[i].position;
            let dx = a[0] - b[0];
            let dz = a[2] - b[2];
            (dx * dx + dz * dz).sqrt() > 1.0
        });
        assert!(
            moved,
            "at least one car should have moved after 120 sim ticks"
        );

        let wheels = wh.wheel_poses();
        assert_eq!(wheels.len(), 24 * 4);
        for p in &wheels {
            assert!(p.position.iter().all(|x| x.is_finite()));
        }

        let tele = wh.telemetry();
        assert_eq!(tele.len(), 24);
        for (i, t) in tele.iter().enumerate() {
            assert_eq!(t.car_index, i as u32);
            assert!(t.s.is_finite() && t.t.is_finite());
            assert!(t.speed_mps.is_finite());
            assert!(t.rpm.is_finite());
        }
    }

    #[test]
    fn rejects_zero_cars() {
        assert!(WorldHandle::create(AOYAMA, SPEC, 0, 1).is_err());
    }

    #[test]
    fn rejects_invalid_json() {
        assert!(WorldHandle::create("{ not json", SPEC, 4, 1).is_err());
        assert!(WorldHandle::create(AOYAMA, "{ not json", 4, 1).is_err());
    }

    #[test]
    fn determinism_same_seed() {
        let run = || {
            let mut wh = WorldHandle::create(AOYAMA, SPEC, 8, 42).unwrap();
            for _ in 0..200 {
                wh.step(1);
            }
            (wh.body_poses(), wh.telemetry())
        };
        let (pa, ta) = run();
        let (pb, tb) = run();
        assert_eq!(pa, pb, "body_poses must be bit-identical for the same seed");
        assert_eq!(ta, tb, "telemetry must be bit-identical for the same seed");
    }

    // ------------------------------------------------------------------------------------
    // C ABI 境界（`ffi` モジュール）— `rlib` を直接呼び、DLL をロードせずに検証する。
    // ------------------------------------------------------------------------------------

    use ffi::*;
    use std::ffi::CString;
    use std::ptr;

    #[test]
    fn ffi_roundtrip_create_step_read_destroy() {
        let track_c = CString::new(AOYAMA).unwrap();
        let spec_c = CString::new(SPEC).unwrap();
        let mut world: *mut SimWorld = ptr::null_mut();

        let rc = unsafe {
            sim_world_create(
                track_c.as_ptr(),
                spec_c.as_ptr(),
                6,
                7,
                &mut world as *mut _,
            )
        };
        assert_eq!(rc, SIM_OK, "create must succeed");
        assert!(!world.is_null());

        assert_eq!(unsafe { sim_world_vehicle_count(world) }, 6);

        let rc = unsafe { sim_world_step(world, 60) };
        assert_eq!(rc, SIM_OK);

        let mut poses = vec![
            SimPose {
                position: [0.0; 3],
                orientation: [0.0; 4]
            };
            6
        ];
        let mut written: u32 = 0;
        let rc = unsafe {
            sim_world_body_poses(world, poses.as_mut_ptr(), poses.len() as u32, &mut written)
        };
        assert_eq!(rc, SIM_OK);
        assert_eq!(written, 6);
        for p in &poses {
            assert!(p.position.iter().all(|x| x.is_finite()));
            assert!(p.orientation.iter().all(|x| x.is_finite()));
        }

        let mut wheels = vec![
            SimPose {
                position: [0.0; 3],
                orientation: [0.0; 4]
            };
            6 * 4
        ];
        let mut written_w: u32 = 0;
        let rc = unsafe {
            sim_world_wheel_poses(
                world,
                wheels.as_mut_ptr(),
                wheels.len() as u32,
                &mut written_w,
            )
        };
        assert_eq!(rc, SIM_OK);
        assert_eq!(written_w, 24);

        let mut tele = vec![
            SimCarTelemetry {
                car_index: 0,
                laps: 0,
                s: 0.0,
                t: 0.0,
                speed_mps: 0.0,
                rpm: 0.0,
                gear: 0,
            };
            6
        ];
        let mut written_t: u32 = 0;
        let rc = unsafe {
            sim_world_telemetry(world, tele.as_mut_ptr(), tele.len() as u32, &mut written_t)
        };
        assert_eq!(rc, SIM_OK);
        assert_eq!(written_t, 6);

        unsafe { sim_world_destroy(world) };
    }

    #[test]
    fn ffi_reports_error_via_last_error() {
        let bad_track = CString::new("{ not json").unwrap();
        let spec_c = CString::new(SPEC).unwrap();
        let mut world: *mut SimWorld = ptr::null_mut();

        let rc = unsafe {
            sim_world_create(
                bad_track.as_ptr(),
                spec_c.as_ptr(),
                4,
                1,
                &mut world as *mut _,
            )
        };
        assert_ne!(rc, SIM_OK);
        assert!(world.is_null());

        let msg = unsafe { std::ffi::CStr::from_ptr(sim_last_error()) };
        assert!(
            !msg.to_str().unwrap().is_empty(),
            "sim_last_error must be populated"
        );
    }

    #[test]
    fn ffi_null_pointer_handling_does_not_crash() {
        assert_eq!(unsafe { sim_world_vehicle_count(ptr::null()) }, 0);
        unsafe { sim_world_destroy(ptr::null_mut()) }; // no-op, must not crash

        let mut world: *mut SimWorld = ptr::null_mut();
        let rc = unsafe { sim_world_create(ptr::null(), ptr::null(), 4, 1, &mut world as *mut _) };
        assert_eq!(
            rc, SIM_ERR_INVALID_ARGUMENT,
            "null JSON pointers are an argument error"
        );
        assert!(world.is_null());

        let rc = unsafe {
            sim_world_create(
                CString::new(AOYAMA).unwrap().as_ptr(),
                CString::new(SPEC).unwrap().as_ptr(),
                4,
                1,
                ptr::null_mut(),
            )
        };
        assert_eq!(rc, SIM_ERR_NULL_OUTPUT);
    }
}

#[cfg(test)]
#[allow(unsafe_code)]
mod race_tests {
    use super::ffi::*;
    use std::ffi::CString;
    use std::ptr;

    const AOYAMA: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
    const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
    const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

    #[test]
    #[ignore = "end-to-end 24-car race, minutes of simulation"]
    fn desktop_app_8_lap_pit_entries_use_the_native_setup() {
        let t = CString::new(AOYAMA).unwrap();
        let s = CString::new(SPEC).unwrap();
        let p = CString::new(PIT).unwrap();
        let v = CString::new(include_str!(
            "../../../assets/tracks/aoyama_ring.venue.json"
        ))
        .unwrap();
        let seed = std::env::var("PIT_TEST_SEED")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(1812594824);
        let distance: u32 = std::env::var("PIT_TEST_LAPS")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(8);
        let cfg = SimRaceSetup {
            preset: SIM_PRESET_APP,
            mixed: 3,
            follow_gap_dr: 1,
            follow_gap_geom: 1,
            seed,
            arm: SIM_ARM_ALL,
            total_laps: distance,
        };
        unsafe {
            let mut race = ptr::null_mut();
            assert_eq!(
                sim_race_create_with_setup(t.as_ptr(), s.as_ptr(), p.as_ptr(), &cfg, &mut race),
                SIM_OK
            );
            assert_eq!(sim_race_set_venue(race, v.as_ptr()), SIM_OK);
            (*race).test_step_pool();
            let mut status = [std::mem::MaybeUninit::<SimCarStatus>::uninit(); 24];
            let mut laps = [0; 24];
            let mut n = 0;
            for second in 1..=1400 {
                assert_eq!(sim_race_step(race, 60), SIM_OK);
                assert_eq!(
                    sim_race_car_status(race, status.as_mut_ptr().cast(), 24, &mut n),
                    SIM_OK
                );
                assert_eq!(n, 24);
                // pit-entry laps are read from the session directly (the FFI export was removed as unused).
                for (slot, entry) in laps.iter_mut().zip(pit_entry_laps_snapshot(race)) {
                    *slot = entry;
                }
                let cars = status.map(|c| c.assume_init());
                let served = cars.iter().map(|c| c.stops).sum::<u32>();
                let active = cars
                    .iter()
                    .filter(|c| c.laps <= distance && c.run_state == 0)
                    .count();
                if second % 60 == 0 || active == 0 || second == 1400 {
                    println!("PIT8 seed={seed} laps={distance} elapsed={second} active={active} served={served} entries={laps:?}");
                }
                if active == 0 || second == 1400 {
                    for (c, lap) in cars.iter().zip(laps) {
                        println!("car={} rawl={} entry={} stops={} state={} dnf={} s={:.1} t={:.1} phase={}",c.car+1,c.laps,lap,c.stops,c.run_state,c.dnf_reason,c.s,c.t,c.pit_phase);
                        if distance == 8 {
                            assert!(lap == 0 || (3..=5).contains(&lap));
                            assert!(c.stops <= 1);
                            if c.run_state == 0 {
                                assert_eq!(c.stops, 1, "car {} still unserved", c.car + 1);
                            }
                        } else {
                            assert_eq!((lap, c.stops), (0, 0));
                        }
                    }
                    assert_eq!(active, 0, "race simulation failed to resolve");
                    break;
                }
            }
            sim_race_destroy(race);
        }
    }

    #[test]
    fn road_family_ffi_handles_grid_boundaries() {
        for slot in 0..sim_session::CARS {
            assert_eq!(
                sim_road_family_for_slot(slot as u32) as usize,
                sim_session::road_family_for_slot(slot).unwrap()
            );
        }
        assert_eq!(sim_road_family_for_slot(sim_session::CARS as u32), u32::MAX);
        assert_eq!(sim_road_family_for_slot(u32::MAX), u32::MAX);
    }

    #[test]
    fn road_selector_accepts_only_five_or_eight_laps_with_their_pit_rules() {
        let mut request = SimRaceSetup {
            preset: SIM_PRESET_APP,
            mixed: SIM_APP_FIELD_ROAD,
            follow_gap_dr: 1,
            follow_gap_geom: 1,
            seed: 3,
            arm: 0,
            total_laps: 5,
        };
        let (config, _) = config_from_setup(&request).unwrap();
        assert_eq!(config, sim_session::Pb2Config::app_road());
        assert!(!config.spectator_gt3 && !config.mixed);
        request.total_laps = 8;
        let (extended, _) = config_from_setup(&request).unwrap();
        assert_eq!(extended, sim_session::Pb2Config::app_road_laps(8));
        assert_eq!(
            extended.pit_call_policy,
            sim_session::PitCallPolicy::Laps { first: 3, last: 5 }
        );
        for unsupported in [0, 7, 9] {
            request.total_laps = unsupported;
            assert!(config_from_setup(&request).is_err());
        }
        request.total_laps = 8;
        request.preset = SIM_PRESET_PB2_CURRENT;
        assert!(config_from_setup(&request).is_err());
    }

    #[test]
    fn desktop_drive_audit_tracks_the_actual_menu_formats() {
        use sim_session::{Pb2Config, PitCallPolicy};
        for (laps, policy) in [
            (5, PitCallPolicy::Disabled),
            (8, PitCallPolicy::Laps { first: 3, last: 5 }),
            (12, PitCallPolicy::Legacy),
        ] {
            let request = SimRaceSetup {
                preset: SIM_PRESET_APP,
                mixed: 3,
                follow_gap_dr: 1,
                follow_gap_geom: 1,
                seed: 8,
                arm: SIM_ARM_ALL,
                total_laps: laps,
            };
            let (cfg, arm) = config_from_setup(&request).unwrap();
            assert_eq!(arm, sim_session::StrategyArm::All);
            assert_eq!(cfg.pit_call_policy, policy);
            assert_eq!(cfg, Pb2Config::app_gt3(true, laps).with_desktop_pits());
        }
    }

    fn last_error() -> String {
        unsafe { std::ffi::CStr::from_ptr(sim_last_error()) }
            .to_string_lossy()
            .into_owned()
    }

    /// A panic inside any `sim_race_*` reader is caught at the boundary: the status is
    /// `SIM_ERR_PANIC` (0 for `sim_race_vehicle_count`) and `sim_last_error` carries the message,
    /// instead of the panic unwinding out of `extern "C"` (which aborts the process).
    #[test]
    fn race_readers_catch_panics() {
        let (t, s, p) = cstrings();
        let mut race: *mut SimRace = ptr::null_mut();
        let st = setup(SIM_PRESET_APP, 3, 1, 1, 5, 5);
        assert_eq!(
            unsafe {
                sim_race_create_with_setup(t.as_ptr(), s.as_ptr(), p.as_ptr(), &st, &mut race)
            },
            SIM_OK
        );
        let pose = SimPose {
            position: [0.0; 3],
            orientation: [0.0; 4],
        };
        let mut poses = vec![pose; 96];
        let mut status = [std::mem::MaybeUninit::<SimCarStatus>::uninit(); 24];
        let mut clock = SimRaceClock {
            sim_tick: 0,
            green_tick: 0,
            pit_window_open_s: 0.0,
            pit_window_close_s: 0.0,
        };
        let mut surfaces = vec![SimRaceSurface::default(); 24];
        let mut slip = vec![SimWheelBrakeSlip::default(); 24];
        let mut floats = vec![0.0f64; 24];
        let mut ints = vec![0i32; 24];
        let mut order = vec![0u32; 24];
        let mut pedals = vec![
            SimPedals {
                brake: 0.0,
                throttle: 0.0
            };
            24
        ];
        let mut passes = vec![
            SimPassEvent {
                tick: 0,
                car: 0,
                opponent: 0
            };
            4
        ];
        let mut n = 0u32;
        // Raw pointers, so that each boxed call can be made twice (with and without the panic).
        let (n, poses, clock) = (
            &mut n as *mut u32,
            poses.as_mut_ptr(),
            &mut clock as *mut SimRaceClock,
        );
        let (surfaces, slip, floats) = (
            surfaces.as_mut_ptr(),
            slip.as_mut_ptr(),
            floats.as_mut_ptr(),
        );
        let (ints, order, pedals) = (ints.as_mut_ptr(), order.as_mut_ptr(), pedals.as_mut_ptr());
        let mut tyres = vec![
            SimTyreState {
                temp_c: 0.0,
                wear: 0.0,
                grip_factor: 0.0
            };
            96
        ];
        let mut windows = vec![
            SimTyreWindow {
                t_opt_c: 0.0,
                d_t_cold_c: 0.0,
                d_t_hot_c: 0.0
            };
            24
        ];
        let (tyres, windows) = (tyres.as_mut_ptr(), windows.as_mut_ptr());
        let (status, passes) = (
            status.as_mut_ptr().cast::<SimCarStatus>(),
            passes.as_mut_ptr(),
        );
        let calls: [(&str, Box<dyn Fn() -> i32>); 15] = unsafe {
            [
                (
                    "surfaces",
                    Box::new(move || sim_race_surfaces(race, surfaces, 24, n)),
                ),
                (
                    "wheel_brake_slip",
                    Box::new(move || sim_race_wheel_brake_slip(race, slip, 24, n)),
                ),
                ("clock", Box::new(move || sim_race_clock(race, clock))),
                (
                    "body_poses",
                    Box::new(move || sim_race_body_poses(race, poses, 24, n)),
                ),
                (
                    "wheel_poses",
                    Box::new(move || sim_race_wheel_poses(race, poses, 96, n)),
                ),
                (
                    "car_status",
                    Box::new(move || sim_race_car_status(race, status, 24, n)),
                ),
                (
                    "enable_contact_consequence",
                    Box::new(move || sim_race_enable_contact_consequence(race, 1)),
                ),
                (
                    "contact_power_loss",
                    Box::new(move || sim_race_contact_power_loss(race, floats, 24, n)),
                ),
                (
                    "engine_rpm",
                    Box::new(move || sim_race_engine_rpm(race, floats, 24, n)),
                ),
                ("gears", Box::new(move || sim_race_gears(race, ints, 24, n))),
                (
                    "pedals",
                    Box::new(move || sim_race_pedals(race, pedals, 24, n)),
                ),
                (
                    "classification",
                    Box::new(move || sim_race_classification(race, order, 24, n)),
                ),
                (
                    "passes",
                    Box::new(move || sim_race_passes(race, passes, 4, n)),
                ),
                (
                    "tyres",
                    Box::new(move || sim_race_tyres(race, tyres, 96, n)),
                ),
                (
                    "tyre_windows",
                    Box::new(move || sim_race_tyre_windows(race, windows, 24, n)),
                ),
            ]
        };
        for (name, call) in &calls {
            assert_eq!(call(), SIM_OK, "{name} without a panic");
            TEST_INJECT_PANIC.with(|flag| flag.set(true));
            let rc = call();
            TEST_INJECT_PANIC.with(|flag| flag.set(false));
            assert_eq!(rc, SIM_ERR_PANIC, "{name} must catch the panic");
            assert_eq!(last_error(), "injected test panic", "{name}");
        }
        assert_eq!(unsafe { sim_race_vehicle_count(race) }, 24);
        TEST_INJECT_PANIC.with(|flag| flag.set(true));
        let count = unsafe { sim_race_vehicle_count(race) };
        TEST_INJECT_PANIC.with(|flag| flag.set(false));
        assert_eq!(count, 0, "vehicle_count returns 0 on a panic");
        assert_eq!(last_error(), "injected test panic");
        // The handle is still usable after a caught panic.
        assert_eq!(unsafe { sim_race_step(race, 2) }, SIM_OK);
        unsafe { sim_race_destroy(race) };
    }

    /// The tyre queries copy the values the simulation holds, four tyres a car in FL, FR, RL, RR order.
    #[test]
    fn tyre_queries_copy_the_simulation_values() {
        let (t, s, p) = cstrings();
        let mut race: *mut SimRace = ptr::null_mut();
        let st = setup(SIM_PRESET_APP, 3, 1, 1, 5, 5);
        assert_eq!(
            unsafe {
                sim_race_create_with_setup(t.as_ptr(), s.as_ptr(), p.as_ptr(), &st, &mut race)
            },
            SIM_OK
        );
        assert_eq!(unsafe { sim_race_step(race, 600) }, SIM_OK);
        let empty = SimTyreState {
            temp_c: 0.0,
            wear: 0.0,
            grip_factor: 0.0,
        };
        let mut tyres = vec![empty; 96];
        let mut windows = vec![
            SimTyreWindow {
                t_opt_c: 0.0,
                d_t_cold_c: 0.0,
                d_t_hot_c: 0.0
            };
            24
        ];
        let mut n = 0u32;
        assert_eq!(
            unsafe { sim_race_tyres(race, tyres.as_mut_ptr(), 96, &mut n) },
            SIM_OK
        );
        assert_eq!(n, 96);
        let want = tyre_snapshot(race);
        assert_eq!(want.len(), 96);
        for (i, (got, want)) in tyres.iter().zip(&want).enumerate() {
            let got = [got.temp_c, got.wear, got.grip_factor];
            assert_eq!(got.map(f64::to_bits), want.map(f64::to_bits), "tyre {i}");
        }
        assert_eq!(
            unsafe { sim_race_tyre_windows(race, windows.as_mut_ptr(), 24, &mut n) },
            SIM_OK
        );
        assert_eq!(n, 24);
        assert_eq!(windows[0].t_opt_c, 90.0);
        assert_eq!(
            unsafe { sim_race_tyres(race, ptr::null_mut(), 96, &mut n) },
            SIM_ERR_NULL_OUTPUT
        );
        assert_eq!(
            unsafe { sim_race_tyre_windows(ptr::null(), windows.as_mut_ptr(), 24, &mut n) },
            SIM_ERR_NULL_HANDLE
        );
        unsafe { sim_race_destroy(race) };
    }

    /// Every error status of these entry points also sets `sim_last_error` (no stale message).
    #[test]
    fn contact_and_pedal_errors_set_last_error() {
        let (t, s, p) = cstrings();
        let mut race: *mut SimRace = ptr::null_mut();
        let st = setup(SIM_PRESET_APP, 3, 1, 1, 5, 5);
        assert_eq!(
            unsafe {
                sim_race_create_with_setup(t.as_ptr(), s.as_ptr(), p.as_ptr(), &st, &mut race)
            },
            SIM_OK
        );
        let mut n = 0u32;
        let checks: [(&str, i32, i32); 6] = unsafe {
            [
                (
                    "consequence null",
                    sim_race_enable_contact_consequence(ptr::null_mut(), 1),
                    SIM_ERR_NULL_HANDLE,
                ),
                (
                    "consequence 2",
                    sim_race_enable_contact_consequence(race, 2),
                    SIM_ERR_INVALID_ARGUMENT,
                ),
                (
                    "power loss null",
                    sim_race_contact_power_loss(ptr::null(), ptr::null_mut(), 0, &mut n),
                    SIM_ERR_NULL_HANDLE,
                ),
                (
                    "pedals out null",
                    sim_race_pedals(race, ptr::null_mut(), 24, &mut n),
                    SIM_ERR_NULL_OUTPUT,
                ),
                ("step", sim_race_step(race, 1), SIM_OK),
                (
                    "consequence after tick",
                    sim_race_enable_contact_consequence(race, 1),
                    SIM_ERR_INVALID_ARGUMENT,
                ),
            ]
        };
        for (name, rc, want) in checks {
            assert_eq!(rc, want, "{name}");
        }
        // Each failing call above overwrote the message; check them one by one.
        let message_after = |call: &dyn Fn() -> i32| {
            crate::ffi::set_last_error_for_test("stale");
            call();
            last_error()
        };
        assert_eq!(
            message_after(&|| unsafe { sim_race_enable_contact_consequence(ptr::null_mut(), 1) }),
            "argument pointer is null"
        );
        assert!(
            message_after(&|| unsafe { sim_race_enable_contact_consequence(race, 2) })
                .contains("0 or 1")
        );
        assert_eq!(
            message_after(&|| unsafe {
                sim_race_contact_power_loss(ptr::null(), ptr::null_mut(), 0, ptr::null_mut())
            }),
            "argument pointer is null"
        );
        assert_eq!(
            message_after(&|| unsafe {
                sim_race_pedals(race, ptr::null_mut(), 24, ptr::null_mut())
            }),
            "argument pointer is null"
        );
        assert!(
            message_after(&|| unsafe { sim_race_enable_contact_consequence(race, 1) })
                .contains("before the first tick")
        );
        unsafe { sim_race_destroy(race) };
    }

    #[test]
    fn abi_version_matches_constant() {
        assert_eq!(sim_ffi_abi_version(), SIM_FFI_ABI_VERSION);
        assert_eq!(SIM_FFI_ABI_VERSION, 14);
    }

    /// Test drive through the C ABI: the human's throttle reaches the pedals, the field is withdrawn
    /// as run state, a null input is an error, and a bad car index is rejected.
    #[test]
    fn player_input_roundtrip() {
        let (t, s, p) = (
            CString::new(AOYAMA).unwrap(),
            CString::new(SPEC).unwrap(),
            CString::new(PIT).unwrap(),
        );
        let mut race: *mut SimRace = ptr::null_mut();
        assert_eq!(
            unsafe {
                sim_race_create(
                    t.as_ptr(),
                    s.as_ptr(),
                    p.as_ptr(),
                    77,
                    SIM_ARM_ALL,
                    &mut race,
                )
            },
            SIM_OK
        );
        assert_eq!(
            unsafe { sim_race_set_player(race, 99, 1) },
            SIM_ERR_INVALID_ARGUMENT
        );
        assert_eq!(unsafe { sim_race_set_player(race, 5, 1) }, SIM_OK);
        assert_eq!(
            unsafe { sim_race_set_player_input(race, ptr::null()) },
            SIM_ERR_NULL_OUTPUT
        );
        let input = SimPlayerInput {
            throttle: 1.0,
            flags: 0,
            ..SimPlayerInput::default()
        };
        assert_eq!(unsafe { sim_race_set_player_input(race, &input) }, SIM_OK);
        // Past the start sequence the human's pedal reaches the recorded pedals.
        assert_eq!(unsafe { sim_race_step(race, 1200) }, SIM_OK);
        let blank = SimPedals {
            throttle: 0.0,
            brake: 0.0,
        };
        let mut pedals = vec![blank; 24];
        let mut written = 0u32;
        assert_eq!(
            unsafe { sim_race_pedals(race, pedals.as_mut_ptr(), 24, &mut written) },
            SIM_OK
        );
        assert!(
            pedals[5].throttle > 0.9,
            "the human's throttle is on the pedals (got {})",
            pedals[5].throttle
        );
        unsafe { sim_race_destroy(race) };
    }

    #[test]
    fn steering_read_only_initial_capacity_and_player_input() {
        let (t, s, p) = cstrings();
        let st = setup(SIM_PRESET_APP, 3, 1, 1, 5, 5);
        let mut race: *mut SimRace = ptr::null_mut();
        let mut written = u32::MAX;
        let mut out = [9.0f32; 25];
        assert_eq!(
            unsafe { sim_race_steering(ptr::null(), out.as_mut_ptr(), 24, &mut written) },
            SIM_ERR_NULL_HANDLE
        );
        assert_eq!(
            unsafe {
                sim_race_create_with_setup(t.as_ptr(), s.as_ptr(), p.as_ptr(), &st, &mut race)
            },
            SIM_OK
        );
        assert_eq!(
            unsafe { sim_race_steering(race, ptr::null_mut(), 1, &mut written) },
            SIM_ERR_NULL_OUTPUT
        );
        assert_eq!(
            unsafe { sim_race_steering(race, ptr::null_mut(), 0, &mut written) },
            SIM_OK
        );
        assert_eq!(written, 0);
        assert_eq!(
            unsafe { sim_race_steering(race, out.as_mut_ptr(), 1, &mut written) },
            SIM_OK
        );
        assert_eq!(written, 1);
        assert_eq!(out[0], 0.0);
        assert_eq!(out[1], 9.0); // never writes beyond cap
        assert_eq!(unsafe { sim_race_set_player(race, 0, 1) }, SIM_OK);
        let input = SimPlayerInput {
            steer: 0.05,
            throttle: 1.0,
            ..SimPlayerInput::default()
        };
        assert_eq!(unsafe { sim_race_set_player_input(race, &input) }, SIM_OK);
        assert_eq!(unsafe { sim_race_step(race, 1200) }, SIM_OK);
        assert_eq!(
            unsafe { sim_race_steering(race, out.as_mut_ptr(), 24, &mut written) },
            SIM_OK
        );
        assert!(written > 0 && written <= 24);
        // PlayerController applies speed-dependent steering lock before the
        // world sees the input, so compare the applied input not raw 0.05.
        let applied = unsafe { &*race }
            .inner_for_test()
            .world()
            .last_tick_inputs();
        assert!(out[0] > 0.0 && out[0] <= 0.05);
        for i in 0..written as usize {
            assert_eq!(out[i], applied.get(i).map_or(0.0, |u| u.steer) as f32);
        }
        let first = out;
        assert_eq!(
            unsafe { sim_race_steering(race, out.as_mut_ptr(), 24, &mut written) },
            SIM_OK
        );
        assert_eq!(out, first); // repeated read is non-mutating
        assert_eq!(out[24], 9.0);
        unsafe { sim_race_destroy(race) };
    }

    #[test]
    fn race_roundtrip_create_step_read_destroy() {
        let (t, s, p) = (
            CString::new(AOYAMA).unwrap(),
            CString::new(SPEC).unwrap(),
            CString::new(PIT).unwrap(),
        );
        let mut race: *mut SimRace = ptr::null_mut();
        let rc = unsafe {
            sim_race_create(
                t.as_ptr(),
                s.as_ptr(),
                p.as_ptr(),
                0x6C0A_0051,
                SIM_ARM_ALL,
                &mut race,
            )
        };
        assert_eq!(rc, SIM_OK);
        assert!(!race.is_null());
        assert_eq!(unsafe { sim_race_vehicle_count(race) }, 24);
        assert_eq!(unsafe { sim_race_step(race, 300) }, SIM_OK);

        let mut clock = SimRaceClock {
            sim_tick: 0,
            green_tick: 0,
            pit_window_open_s: 0.0,
            pit_window_close_s: 0.0,
        };
        assert_eq!(unsafe { sim_race_clock(race, &mut clock) }, SIM_OK);
        assert_eq!(clock.sim_tick, 300);
        assert_ne!(clock.green_tick, u64::MAX, "green shown within 300 ticks");
        assert!(clock.pit_window_open_s < clock.pit_window_close_s);

        let blank = SimCarStatus {
            car: 0,
            position: 0,
            laps: 0,
            pit_phase: 0,
            stops: 0,
            compound_id: 0,
            stint_laps: 0,
            pace_mode: 0,
            run_state: 0,
            dnf_reason: 0,
            s: 0.0,
            t: 0.0,
            speed_mps: 0.0,
            fuel_kg: 0.0,
            tyre_temp_c: [0.0; 2],
            gap_to_leader_s: 0.0,
            interval_s: 0.0,
            last_lap_s: 0.0,
        };
        let mut status = vec![blank; 24];
        let mut written = 0u32;
        assert_eq!(
            unsafe { sim_race_car_status(race, status.as_mut_ptr(), 24, &mut written) },
            SIM_OK
        );
        assert_eq!(written, 24);
        for (i, c) in status.iter().enumerate() {
            assert_eq!(c.car, i as u32);
            assert!(c.s.is_finite() && c.speed_mps.is_finite() && c.fuel_kg.is_finite());
            assert_eq!(c.pace_mode, SIM_PACE_NORMAL);
            assert_eq!(c.run_state, SIM_RUN_RUNNING);
        }

        let mut order = vec![0u32; 24];
        assert_eq!(
            unsafe { sim_race_classification(race, order.as_mut_ptr(), 24, &mut written) },
            SIM_OK
        );
        assert_eq!(written, 24);
        let mut sorted = order.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..24).collect::<Vec<u32>>());
        for (rank, &car) in order.iter().enumerate() {
            assert_eq!(status[car as usize].position, rank as u32 + 1);
        }

        let pose = SimPose {
            position: [0.0; 3],
            orientation: [0.0; 4],
        };
        let mut bodies = vec![pose; 24];
        assert_eq!(
            unsafe { sim_race_body_poses(race, bodies.as_mut_ptr(), 24, &mut written) },
            SIM_OK
        );
        assert_eq!(written, 24);
        let mut wheels = vec![pose; 96];
        assert_eq!(
            unsafe { sim_race_wheel_poses(race, wheels.as_mut_ptr(), 96, &mut written) },
            SIM_OK
        );
        assert_eq!(written, 96);
        assert!(bodies
            .iter()
            .chain(wheels.iter())
            .all(|p| p.position.iter().all(|x| x.is_finite())));

        unsafe { sim_race_destroy(race) };
        unsafe { sim_race_destroy(ptr::null_mut()) };
    }

    fn cstrings() -> (CString, CString, CString) {
        (
            CString::new(AOYAMA).unwrap(),
            CString::new(SPEC).unwrap(),
            CString::new(PIT).unwrap(),
        )
    }

    fn setup(
        preset: u32,
        mixed: u32,
        dr: u32,
        geom: u32,
        seed: u64,
        total_laps: u32,
    ) -> SimRaceSetup {
        SimRaceSetup {
            preset,
            mixed,
            follow_gap_dr: dr,
            follow_gap_geom: geom,
            seed,
            arm: SIM_ARM_ALL,
            total_laps,
        }
    }

    fn body_bytes(race: *mut SimRace) -> Vec<u8> {
        let pose = SimPose {
            position: [0.0; 3],
            orientation: [0.0; 4],
        };
        let mut bodies = vec![pose; 24];
        let mut written = 0u32;
        assert_eq!(
            unsafe { sim_race_body_poses(race, bodies.as_mut_ptr(), 24, &mut written) },
            SIM_OK
        );
        assert_eq!(written, 24);
        bodies
            .iter()
            .flat_map(|p| {
                p.position
                    .iter()
                    .chain(p.orientation.iter())
                    .flat_map(|x| x.to_le_bytes())
            })
            .collect()
    }

    fn read_passes(race: *mut SimRace) -> Vec<SimPassEvent> {
        let mut cap = 1u32;
        loop {
            let mut buf = vec![
                SimPassEvent {
                    tick: 0,
                    car: 0,
                    opponent: 0
                };
                cap as usize
            ];
            let mut written = 0u32;
            assert_eq!(
                unsafe { sim_race_passes(race, buf.as_mut_ptr(), cap, &mut written) },
                SIM_OK
            );
            if written < cap {
                buf.truncate(written as usize);
                return buf;
            }
            cap *= 2;
        }
    }

    #[test]
    fn setup_struct_is_32_bytes_without_padding() {
        assert_eq!(std::mem::size_of::<SimRaceSetup>(), 32);
        assert_eq!(std::mem::size_of::<SimPassEvent>(), 16);
    }

    #[test]
    fn weather_api_defaults_to_legacy_and_rejects_invalid_fields() {
        let (t, v, p) = cstrings();
        let st = setup(SIM_PRESET_APP, 3, 1, 1, 1, 5);
        let mut old = ptr::null_mut();
        let mut dry = ptr::null_mut();
        let mut wet = ptr::null_mut();
        let mut invalid = ptr::null_mut();
        let non_gt3 = setup(SIM_PRESET_APP, 1, 1, 1, 1, 5);
        let create = |setup, weather, out| unsafe {
            sim_race_create_with_weather(t.as_ptr(), v.as_ptr(), p.as_ptr(), setup, weather, out)
        };
        assert_eq!(create(&non_gt3, 1, &mut invalid), SIM_ERR_INVALID_ARGUMENT);
        assert_eq!(create(&st, 2, &mut invalid), SIM_ERR_INVALID_ARGUMENT);
        assert!(invalid.is_null());
        assert_eq!(
            unsafe {
                sim_race_create_with_setup(t.as_ptr(), v.as_ptr(), p.as_ptr(), &st, &mut old)
            },
            SIM_OK
        );
        assert_eq!(create(&st, 0, &mut dry), SIM_OK);
        assert_eq!(create(&st, 1, &mut wet), SIM_OK);
        assert_eq!(body_bytes(dry), body_bytes(wet), "identical grid");
        for (race, expected) in [(dry, 1), (wet, 2)] {
            let mut written = 0;
            let mut rows: [std::mem::MaybeUninit<SimCarStatus>; 24] =
                [std::mem::MaybeUninit::uninit(); 24];
            assert_eq!(
                unsafe { sim_race_car_status(race, rows.as_mut_ptr().cast(), 24, &mut written) },
                SIM_OK
            );
            assert_eq!(written, 24);
            assert!(rows
                .iter()
                .all(|row| unsafe { row.assume_init_ref().compound_id } == expected));
        }
        for r in [old, dry, wet] {
            assert_eq!(unsafe { sim_race_step(r, 720) }, SIM_OK);
        }
        assert_eq!(body_bytes(old), body_bytes(dry), "dry FFI identical");
        assert_ne!(
            body_bytes(dry),
            body_bytes(wet),
            "rain affects solver, not just render"
        );
        for r in [old, dry, wet] {
            unsafe { sim_race_destroy(r) };
        }
    }

    #[test]
    fn weather_api_uses_wet_physics_in_formula_and_road() {
        let (track, _, pit) = cstrings();
        let formula =
            CString::new(include_str!("../../../assets/vehicles/formula_x.spec.json")).unwrap();
        for (field, laps, spec, expected_tyres) in [
            (0, 5, &formula, [1, 2]),
            (0, 8, &formula, [1, 2]),
            (SIM_APP_FIELD_ROAD, 5, &formula, [3, 3]),
        ] {
            let mut settings = setup(SIM_PRESET_APP, field, 1, 1, 42, laps);
            if field == SIM_APP_FIELD_ROAD {
                settings.arm = SIM_ARM_NONE;
            }
            let mut handles = [ptr::null_mut(); 2];
            for (weather, handle) in handles.iter_mut().enumerate() {
                assert_eq!(
                    unsafe {
                        sim_race_create_with_weather(
                            track.as_ptr(),
                            spec.as_ptr(),
                            pit.as_ptr(),
                            &settings,
                            weather as u32,
                            handle,
                        )
                    },
                    SIM_OK
                );
                let mut written = 0;
                let mut rows = [std::mem::MaybeUninit::<SimCarStatus>::uninit(); 24];
                assert_eq!(
                    unsafe {
                        sim_race_car_status(*handle, rows.as_mut_ptr().cast(), 24, &mut written)
                    },
                    SIM_OK
                );
                assert_eq!(written, 24);
                assert!(rows
                    .iter()
                    .all(|row| unsafe { row.assume_init_ref().compound_id }
                        == expected_tyres[weather]));
                assert_eq!(unsafe { sim_race_step(*handle, 720) }, SIM_OK);
            }
            assert_ne!(
                body_bytes(handles[0]),
                body_bytes(handles[1]),
                "weather must change vehicle motion"
            );
            for handle in handles {
                unsafe { sim_race_destroy(handle) };
            }
        }
    }

    #[test]
    fn all_class_contact_damage_ffi_accepts_dry_and_wet_before_first_tick() {
        let (track, gt3, pit) = cstrings();
        let formula =
            CString::new(include_str!("../../../assets/vehicles/formula_x.spec.json")).unwrap();
        for (field, laps, spec) in [
            (3, 5, &gt3),
            (0, 5, &formula),
            (0, 8, &formula),
            (SIM_APP_FIELD_ROAD, 5, &formula),
        ] {
            let mut settings = setup(SIM_PRESET_APP, field, 1, 1, 42, laps);
            if field == SIM_APP_FIELD_ROAD {
                settings.arm = SIM_ARM_NONE;
            }
            for weather in [0, 1] {
                let mut handles = [ptr::null_mut(); 2];
                for handle in &mut handles {
                    assert_eq!(
                        unsafe {
                            sim_race_create_with_weather(
                                track.as_ptr(),
                                spec.as_ptr(),
                                pit.as_ptr(),
                                &settings,
                                weather,
                                handle,
                            )
                        },
                        SIM_OK,
                        "field={field}, laps={laps}, weather={weather}"
                    );
                }
                let [stock, toggle] = handles;
                assert_eq!(
                    unsafe { sim_race_enable_contact_consequence(toggle, 2) },
                    SIM_ERR_INVALID_ARGUMENT
                );
                assert_eq!(
                    unsafe { sim_race_enable_contact_consequence(toggle, 1) },
                    SIM_OK
                );
                assert_eq!(
                    unsafe { sim_race_enable_contact_consequence(toggle, 0) },
                    SIM_OK
                );
                assert_eq!(unsafe { sim_race_step(stock, 2) }, SIM_OK);
                assert_eq!(unsafe { sim_race_step(toggle, 2) }, SIM_OK);
                assert_eq!(
                    body_bytes(stock),
                    body_bytes(toggle),
                    "explicit OFF is the default"
                );
                assert_eq!(
                    unsafe { sim_race_enable_contact_consequence(toggle, 1) },
                    SIM_ERR_INVALID_ARGUMENT
                );
                unsafe {
                    sim_race_destroy(stock);
                    sim_race_destroy(toggle);
                }
            }
        }
    }

    /// The default setup is the old `sim_race_create`, bit for bit.
    #[test]
    fn default_setup_matches_sim_race_create() {
        let (t, s, p) = cstrings();
        let seed = 0x6C0A_0051;
        let mut old: *mut SimRace = ptr::null_mut();
        let mut new: *mut SimRace = ptr::null_mut();
        assert_eq!(
            unsafe {
                sim_race_create(
                    t.as_ptr(),
                    s.as_ptr(),
                    p.as_ptr(),
                    seed,
                    SIM_ARM_ALL,
                    &mut old,
                )
            },
            SIM_OK
        );
        let st = setup(SIM_PRESET_DEFAULT, 0, 0, 0, seed, SIM_LAPS_UNLIMITED);
        assert_eq!(
            unsafe {
                sim_race_create_with_setup(t.as_ptr(), s.as_ptr(), p.as_ptr(), &st, &mut new)
            },
            SIM_OK
        );
        for _ in 0..4 {
            assert_eq!(unsafe { sim_race_step(old, 300) }, SIM_OK);
            assert_eq!(unsafe { sim_race_step(new, 300) }, SIM_OK);
            assert_eq!(body_bytes(old), body_bytes(new));
        }
        unsafe { sim_race_destroy(old) };
        unsafe { sim_race_destroy(new) };
    }

    #[test]
    fn optional_venue_is_validated_and_only_configured_at_start() {
        let (t, s, p) = cstrings();
        let setup = setup(SIM_PRESET_APP, 1, 1, 1, 1812594824, 1);
        let venue = CString::new(include_str!(
            "../../../assets/tracks/aoyama_ring.venue.json"
        ))
        .unwrap();
        let invalid = CString::new(r#"{"schema_version":99,"barriers":[]}"#).unwrap();
        let mut on: *mut SimRace = ptr::null_mut();
        let mut off: *mut SimRace = ptr::null_mut();
        unsafe {
            for r in [&mut on, &mut off] {
                assert_eq!(
                    sim_race_create_with_setup(t.as_ptr(), s.as_ptr(), p.as_ptr(), &setup, r),
                    SIM_OK
                );
            }
            assert_eq!(
                sim_race_set_venue(on, invalid.as_ptr()),
                SIM_ERR_INVALID_ARGUMENT
            );
            assert_eq!(sim_race_set_venue(on, venue.as_ptr()), SIM_OK);
            assert_eq!(sim_race_step(on, 120), SIM_OK);
            assert_eq!(sim_race_step(off, 120), SIM_OK);
            assert_eq!(body_bytes(on), body_bytes(off));
            assert_eq!(
                sim_race_set_venue(on, venue.as_ptr()),
                SIM_ERR_INVALID_ARGUMENT
            );
            sim_race_destroy(on);
            sim_race_destroy(off);
        }
    }

    #[test]
    fn setup_rejects_bad_values() {
        let (t, s, p) = cstrings();
        let mut race: *mut SimRace = ptr::null_mut();
        for bad in [
            setup(9, 0, 0, 0, 1, 0),
            setup(0, 2, 0, 0, 1, 0),
            setup(1, 0, 3, 0, 1, 0),
            setup(1, 0, 0, 7, 1, 0),
            SimRaceSetup {
                arm: 9,
                ..setup(0, 0, 0, 0, 1, 0)
            },
        ] {
            let rc = unsafe {
                sim_race_create_with_setup(t.as_ptr(), s.as_ptr(), p.as_ptr(), &bad, &mut race)
            };
            assert_eq!(rc, SIM_ERR_INVALID_ARGUMENT, "{bad:?}");
            assert!(race.is_null());
        }
        let rc = unsafe {
            sim_race_create_with_setup(t.as_ptr(), s.as_ptr(), p.as_ptr(), ptr::null(), &mut race)
        };
        assert_eq!(rc, SIM_ERR_INVALID_ARGUMENT);
        let ok = setup(0, 0, 0, 0, 1, 0);
        let rc = unsafe {
            sim_race_create_with_setup(t.as_ptr(), s.as_ptr(), p.as_ptr(), &ok, ptr::null_mut())
        };
        assert_eq!(rc, SIM_ERR_NULL_OUTPUT);
        assert_eq!(
            unsafe { sim_race_passes(ptr::null(), ptr::null_mut(), 0, ptr::null_mut()) },
            SIM_ERR_NULL_HANDLE
        );
    }

    /// The setup through the FFI builds the same race as `RaceSession::new_with_config` with
    /// `config`, and `sim_race_passes` returns the session's `passes()` rows.
    fn ffi_passes_match_session(
        st: SimRaceSetup,
        config: sim_session::Pb2Config,
        ticks: u32,
    ) -> Vec<SimPassEvent> {
        ffi_race_matches_session(st, config, None, ticks)
    }

    /// [`ffi_passes_match_session`] with an optional venue installed on both sides (as the UE
    /// app does through `sim_race_set_venue`). Also checks that the body poses after `ticks`
    /// are bit-identical between the FFI handle and the directly driven session.
    fn ffi_race_matches_session(
        st: SimRaceSetup,
        config: sim_session::Pb2Config,
        venue: Option<&str>,
        ticks: u32,
    ) -> Vec<SimPassEvent> {
        let (t, s, p) = cstrings();
        let mut race: *mut SimRace = ptr::null_mut();
        assert_eq!(
            unsafe {
                sim_race_create_with_setup(t.as_ptr(), s.as_ptr(), p.as_ptr(), &st, &mut race)
            },
            SIM_OK
        );
        let mut session = sim_session::RaceSession::new_with_config(
            AOYAMA,
            SPEC,
            PIT,
            st.seed,
            sim_session::StrategyArm::All,
            &config,
        )
        .unwrap();
        if let Some(json) = venue {
            let c = CString::new(json).unwrap();
            assert_eq!(unsafe { sim_race_set_venue(race, c.as_ptr()) }, SIM_OK);
            session.configure_venue_walls(json).unwrap();
        }
        assert_eq!(unsafe { sim_race_step(race, ticks) }, SIM_OK);
        session.step(ticks);
        let session_bodies: Vec<u8> = super::body_poses_of(session.world())
            .iter()
            .flat_map(|p| {
                p.position
                    .iter()
                    .chain(p.orientation.iter())
                    .flat_map(|x| x.to_le_bytes())
            })
            .collect();
        assert_eq!(
            body_bytes(race),
            session_bodies,
            "FFI and session body poses must be bit-identical"
        );
        let want: Vec<SimPassEvent> = session.passes().iter().map(|&e| e.into()).collect();
        assert_eq!(read_passes(race), want);
        if !want.is_empty() {
            // A smaller cap writes the oldest rows only.
            let mut written = 0u32;
            let mut one = [SimPassEvent {
                tick: 0,
                car: 0,
                opponent: 0,
            }];
            assert_eq!(
                unsafe { sim_race_passes(race, one.as_mut_ptr(), 1, &mut written) },
                SIM_OK
            );
            assert_eq!((written, one[0]), (1, want[0]));
        }
        unsafe { sim_race_destroy(race) };
        want
    }

    #[test]
    fn app_setup_passes_match_session_short() {
        let seed = sim_session::Pb2Config::race_6c(12).0;
        ffi_passes_match_session(
            setup(SIM_PRESET_APP, 1, 1, 1, seed, 5),
            sim_session::Pb2Config::app(true, 5),
            6000,
        );
    }

    /// The shipped UE app's own setup: `SIM_PRESET_APP`, the GT3 field (`mixed` 2, or 3 on the
    /// expanded grid), 5 laps, desktop pit rules and the Aoyama venue. The FFI and the session
    /// built from the same `Pb2Config` must give the same race (bits compared between the two
    /// paths on this machine, not against a recorded digest). 2400 ticks per field (the start and
    /// the first 40 s of racing) keep both fields within about a minute in the default run.
    #[test]
    fn app_gt3_product_setup_matches_session_short() {
        let seed = sim_session::Pb2Config::race_6c(12).0;
        let venue = include_str!("../../../assets/tracks/aoyama_ring.venue.json");
        for mixed in [2, 3] {
            let st = setup(SIM_PRESET_APP, mixed, 1, 1, seed, 5);
            let config = sim_session::Pb2Config::app_gt3(mixed == 3, 5).with_desktop_pits();
            assert_eq!(config_from_setup(&st).unwrap().0, config, "mixed={mixed}");
            ffi_race_matches_session(st, config, Some(venue), 2400);
        }
    }

    fn setup_v2(klass: u32, laps: u32, seed: u64) -> SimRaceSetupV2 {
        SimRaceSetupV2 {
            size: std::mem::size_of::<SimRaceSetupV2>() as u32,
            qualifying: 0,
            mixed_grid: 0,
            grid_count: 0,
            grid_places: [0; 24],
            padding_v11: 0,
            abilities: 0,
            reserved_v12: 0,
            klass,
            field_size: 24,
            lineup: 0,
            grid: 0,
            total_laps: laps,
            pit: 0,
            contact_damage: 0,
            series: 0,
            arm: SIM_ARM_ALL,
            follow_gap_dr: 1,
            follow_gap_geom: 1,
            seed,
            gt3_counts: [0; 8],
            road_counts: [0; 24],
            conditions: ptr::null(),
            mix: 0,
            reserved: 0,
        }
    }

    #[test]
    fn qualifying_times_make_the_grid_and_an_older_setup_still_reads() {
        let (t, s, p) = cstrings();
        let mut setup = setup_v2(0, 5, 42);
        setup.field_size = 2;
        setup.qualifying = 1;
        let mut ticks = [0u64; 2];
        for car in 0..2 {
            let mut attack = SimQualifyingAttack::default();
            let rc = unsafe {
                sim_qualifying_attack(
                    t.as_ptr(),
                    s.as_ptr(),
                    p.as_ptr(),
                    ptr::null(),
                    &setup,
                    0,
                    0,
                    car,
                    &mut attack,
                )
            };
            assert_eq!(rc, SIM_OK, "{}", last_error());
            assert!(attack.lap_ticks > 0);
            ticks[car as usize] = attack.lap_ticks;
        }
        let mut written = 0;
        let rc = unsafe {
            sim_qualifying_grid(
                &setup,
                ticks.as_ptr(),
                2,
                setup.grid_places.as_mut_ptr(),
                24,
                &mut written,
            )
        };
        assert_eq!((rc, written), (SIM_OK, 2), "{}", last_error());
        let mut race = ptr::null_mut();
        let create = |setup: &SimRaceSetupV2, race: &mut *mut SimRace| unsafe {
            sim_race_create_from_setup(t.as_ptr(), s.as_ptr(), p.as_ptr(), setup, race)
        };
        // A qualified race needs its grid.
        assert_eq!(create(&setup, &mut race), SIM_ERR_INVALID_ARGUMENT);
        setup.grid_count = 2;
        assert_eq!(create(&setup, &mut race), SIM_OK, "{}", last_error());
        unsafe { sim_race_destroy(race) };
        // The struct as it was before qualifying: off.
        setup.size = std::mem::offset_of!(SimRaceSetupV2, qualifying) as u32;
        setup.grid_count = 0;
        assert_eq!(create(&setup, &mut race), SIM_OK, "{}", last_error());
        unsafe { sim_race_destroy(race) };
    }

    #[test]
    fn the_setup_check_of_a_course_uses_its_own_fuel_burn() {
        let read = |name: &str| {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets")
                .join(name);
            CString::new(std::fs::read_to_string(path).unwrap()).unwrap()
        };
        let catalog = read("tracks/tracks.json");
        let track = read("tracks/hayakaze_speedway.track.json");
        let rules = read("tracks/hayakaze_speedway.rules.json");
        let course = SimCourse {
            catalog_json: catalog.as_ptr(),
            track_id: c"hayakaze_speedway".as_ptr(),
            rules_json: rules.as_ptr(),
        };
        let on_course = |setup: &SimRaceSetupV2| {
            let (mut why, mut facts) =
                (u32::MAX, unsafe { std::mem::zeroed::<SimRaceSetupFacts>() });
            let rc = unsafe {
                sim_race_setup_check_on_course(&course, track.as_ptr(), setup, 0, &mut why)
            };
            assert_eq!(rc, SIM_OK, "{}", last_error());
            let rc = unsafe {
                sim_race_setup_facts_on_course(&course, track.as_ptr(), setup, &mut facts)
            };
            assert_eq!(rc == SIM_OK, why == 0, "facts follow the check");
            why
        };
        // Formula for 30 laps fits the default circuit's tank, not Hayakaze's.
        let formula = setup_v2(1, 30, 42);
        let mut why = u32::MAX;
        assert_eq!(
            unsafe { sim_race_setup_check(&formula, 0, &mut why) },
            SIM_OK
        );
        assert_eq!(why, 0);
        assert_eq!(
            on_course(&formula),
            sim_session::race_setup::Reason::NotEnoughFuel as u32
        );
        assert_eq!(on_course(&setup_v2(1, 5, 42)), 0);
        assert_eq!(on_course(&setup_v2(0, 30, 42)), 0);
        // Rules that do not belong to the track are refused, whatever was checked before.
        let other = read("tracks/tsuzura_park.track.json");
        let rc = unsafe {
            sim_race_setup_check_on_course(&course, other.as_ptr(), &formula, 0, &mut why)
        };
        assert_eq!(rc, SIM_ERR_INVALID_ARGUMENT);
    }

    #[test]
    fn a_selected_course_qualifies_and_races_and_the_default_is_unchanged() {
        let read = |name: &str| {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets")
                .join(name);
            CString::new(std::fs::read_to_string(path).unwrap()).unwrap()
        };
        let entry = |id: &str, name: &str| {
            format!(r#"{{"id":"{id}","name":"{name}","kind":"road_course","available":true}}"#)
        };
        let catalog = CString::new(format!(
            r#"{{"schema_version":1,"tracks":[{},{}]}}"#,
            entry("aoyama_ring", "Aoyama Ring"),
            entry("hayakaze_speedway", "Hayakaze Speedway")
        ))
        .unwrap();
        let (aoyama, hayakaze) = (c"aoyama_ring", c"hayakaze_speedway");
        let (t, s, p) = cstrings();
        let mut setup = setup_v2(0, 5, 42);
        setup.field_size = 2;

        let poses = |race: *mut SimRace| unsafe {
            sim_race_step(race, 600);
            let mut out = vec![0u8; 2 * std::mem::size_of::<SimPose>()];
            let mut written = 0;
            let rc = sim_race_body_poses(race, out.as_mut_ptr().cast(), 2, &mut written);
            assert_eq!((rc, written), (SIM_OK, 2), "{}", last_error());
            sim_race_destroy(race);
            out
        };
        let mut old = ptr::null_mut();
        let rc = unsafe {
            sim_race_create_from_setup(t.as_ptr(), s.as_ptr(), p.as_ptr(), &setup, &mut old)
        };
        assert_eq!(rc, SIM_OK, "{}", last_error());
        let default = SimCourse {
            catalog_json: catalog.as_ptr(),
            track_id: aoyama.as_ptr(),
            rules_json: ptr::null(),
        };
        let mut new = ptr::null_mut();
        let create = |course: &SimCourse,
                      track: &CString,
                      pit: &CString,
                      setup: &SimRaceSetupV2,
                      out: &mut *mut SimRace| unsafe {
            sim_race_create_on_course(
                course,
                track.as_ptr(),
                s.as_ptr(),
                pit.as_ptr(),
                setup,
                0,
                0,
                0,
                0,
                0,
                out,
            )
        };
        assert_eq!(
            create(&default, &t, &p, &setup, &mut new),
            SIM_OK,
            "{}",
            last_error()
        );
        assert_eq!(poses(old), poses(new));

        let track = read("tracks/hayakaze_speedway.track.json");
        let pit = read("tracks/hayakaze_speedway.pit.json");
        let rules = read("tracks/hayakaze_speedway.rules.json");
        let course = SimCourse {
            catalog_json: catalog.as_ptr(),
            track_id: hayakaze.as_ptr(),
            rules_json: rules.as_ptr(),
        };
        setup.qualifying = 1;
        let mut ticks = [0u64; 2];
        for car in 0..2 {
            let mut attack = SimQualifyingAttack::default();
            let rc = unsafe {
                sim_qualifying_attack_on_course(
                    &course,
                    track.as_ptr(),
                    s.as_ptr(),
                    pit.as_ptr(),
                    ptr::null(),
                    &setup,
                    0,
                    0,
                    car,
                    &mut attack,
                )
            };
            assert_eq!(rc, SIM_OK, "{}", last_error());
            assert!(attack.lap_ticks > 0);
            ticks[car as usize] = attack.lap_ticks;
        }
        let mut written = 0;
        let rc = unsafe {
            sim_qualifying_grid(
                &setup,
                ticks.as_ptr(),
                2,
                setup.grid_places.as_mut_ptr(),
                24,
                &mut written,
            )
        };
        assert_eq!((rc, written), (SIM_OK, 2), "{}", last_error());
        setup.grid_count = 2;
        let mut race = ptr::null_mut();
        assert_eq!(
            create(&course, &track, &pit, &setup, &mut race),
            SIM_OK,
            "{}",
            last_error()
        );
        poses(race);
        // Another circuit's rules are refused.
        let wrong = SimCourse {
            rules_json: ptr::null(),
            ..course
        };
        assert_ne!(create(&wrong, &track, &pit, &setup, &mut race), SIM_OK);
    }

    #[test]
    fn incident_ffi_opt_in_and_buffer_contract() {
        let (t, s, p) = cstrings();
        let mut setup = setup_v2(0, 5, 42);
        setup.field_size = 2;
        let mut race = ptr::null_mut();
        unsafe {
            assert_eq!(
                sim_race_create_from_setup_with_incidents(
                    t.as_ptr(),
                    s.as_ptr(),
                    p.as_ptr(),
                    &setup,
                    0,
                    1,
                    &mut race
                ),
                SIM_ERR_INVALID_ARGUMENT
            );
            assert!(race.is_null());
            assert_eq!(
                sim_race_create_from_setup_with_incidents(
                    t.as_ptr(),
                    s.as_ptr(),
                    p.as_ptr(),
                    &setup,
                    1,
                    0,
                    &mut race
                ),
                SIM_OK,
                "{}",
                last_error()
            );
            let mut status = SimIncidentStatus {
                capture: 0,
                records: 0,
                views: 0,
                pending_contacts: 0,
                pending_vehicle_incidents: 0,
                pending_ordered_incidents: 0,
            };
            assert_eq!(sim_race_incident_status(race, &mut status), SIM_OK);
            assert_eq!((status.capture, status.records, status.views), (1, 0, 0));
            assert_eq!(
                sim_race_incident_status(ptr::null(), &mut status),
                SIM_ERR_NULL_HANDLE
            );
            assert_eq!(
                sim_race_incident_status(race, ptr::null_mut()),
                SIM_ERR_NULL_OUTPUT
            );
            assert_eq!(sim_race_step(race, 180), SIM_OK, "{}", last_error());
            assert_eq!(sim_race_incident_status(race, &mut status), SIM_OK);
            let mut written = 9;
            assert_eq!(
                sim_race_incidents(race, ptr::null_mut(), 0, &mut written),
                SIM_OK
            );
            assert_eq!(written, 0);
            assert_eq!(
                sim_race_incident_views(race, ptr::null_mut(), 0, &mut written),
                SIM_OK
            );
            assert_eq!(written, 0);
            assert_eq!(
                sim_race_incident_views(ptr::null(), ptr::null_mut(), 0, &mut written),
                SIM_ERR_NULL_HANDLE
            );
            let mut result = std::mem::MaybeUninit::<SimIncidentView>::uninit();
            assert!(
                status.views >= 2,
                "standing grid emits observed stop events"
            );
            assert_eq!(
                sim_race_incident_views(race, ptr::null_mut(), 1, &mut written),
                SIM_ERR_NULL_OUTPUT
            );
            assert_eq!(
                sim_race_incident_views(race, result.as_mut_ptr(), 1, &mut written),
                SIM_OK
            );
            assert_eq!(written, 1);
            let first = result.assume_init();
            assert_eq!(first.event.incident_id, 1);
            assert_eq!(first.phase, 1);
            assert_eq!(first.event.end_tick, u64::MAX);
            sim_race_destroy(race);
        }
    }

    #[test]
    fn steward_ffi_creation_and_provisional_result_contract() {
        let (t, s, p) = cstrings();
        let mut setup = setup_v2(0, 5, 42);
        setup.field_size = 2;
        let mut race = ptr::null_mut();
        unsafe {
            assert_eq!(
                sim_race_create_from_setup_with_incidents(
                    t.as_ptr(),
                    s.as_ptr(),
                    p.as_ptr(),
                    &setup,
                    1,
                    1,
                    &mut race
                ),
                SIM_OK,
                "{}",
                last_error()
            );
            let mut status = 0;
            let mut written = 99;
            assert_eq!(
                sim_race_official_classification(
                    race,
                    ptr::null_mut(),
                    0,
                    &mut written,
                    &mut status
                ),
                SIM_OK
            );
            assert_eq!((status, written), (1, 0));
            assert_eq!(
                sim_race_official_classification(
                    race,
                    ptr::null_mut(),
                    1,
                    &mut written,
                    &mut status
                ),
                SIM_ERR_NULL_OUTPUT
            );
            let mut row = std::mem::MaybeUninit::<SimOfficialRow>::uninit();
            assert_eq!(
                sim_race_official_classification(
                    race,
                    row.as_mut_ptr(),
                    1,
                    &mut written,
                    &mut status
                ),
                SIM_OK
            );
            assert_eq!(written, 1);
            let r = row.assume_init();
            assert_eq!(r.position, r.original_position);
            assert_eq!(r.checker_tick, u64::MAX);
            assert_eq!(
                sim_race_penalties(race, ptr::null_mut(), 0, &mut written),
                SIM_OK
            );
            assert_eq!(written, 0);
            assert_eq!(
                sim_race_penalties(ptr::null(), ptr::null_mut(), 0, &mut written),
                SIM_ERR_NULL_HANDLE
            );
            sim_race_destroy(race);
        }
    }

    const FORMULA: &str = include_str!("../../../assets/vehicles/formula_x.spec.json");

    /// Positions, speeds, fuel and tyres of every car, as bits.
    fn everything(race: *mut SimRace) -> Vec<String> {
        // SAFETY: a live race of this test.
        let r = unsafe { &*race }.inner_for_test();
        let mut out: Vec<String> = r.car_status().iter().map(|c| format!("{c:?}")).collect();
        out.extend((r.world().vehicles().iter()).map(|e| format!("{:?}", e.vehicle.state())));
        out
    }

    /// The race setup of a 5-lap race of today's menu is that race, bit for bit (contract, chapter
    /// 12); one race of every class runs. The settings of all twelve, and the 8-lap races without
    /// the wear that suits their length, are compared in `sim-session`.
    #[test]
    fn setup_v2_gives_the_races_of_the_menu() {
        let venue = CString::new(include_str!(
            "../../../assets/tracks/aoyama_ring.venue.json"
        ));
        let venue = venue.unwrap();
        let (t, gt, p) = cstrings();
        let formula = CString::new(FORMULA).unwrap();
        for (klass, mixed, laps, weather) in [(0, 3, 5, 0u32), (1, 0, 5, 0), (2, 4, 5, 1)] {
            let spec = if klass == 1 { &formula } else { &gt };
            let mut st = setup(SIM_PRESET_APP, mixed, 1, 1, 57_631, laps);
            if klass == 2 {
                st.arm = SIM_ARM_NONE;
            }
            let conditions = SimRaceConditions {
                size: std::mem::size_of::<SimRaceConditions>() as u32,
                weather,
                start_minute: u32::MAX,
                reserved: 0,
            };
            let mut v2 = setup_v2(klass, laps, 57_631);
            v2.conditions = &conditions;
            let (mut old, mut new) = (ptr::null_mut(), ptr::null_mut());
            // SAFETY: live strings and setups, writable handles, destroyed once.
            unsafe {
                let (tp, sp, pp) = (t.as_ptr(), spec.as_ptr(), p.as_ptr());
                assert_eq!(
                    sim_race_create_with_weather(tp, sp, pp, &st, weather, &mut old),
                    SIM_OK,
                    "{}",
                    last_error()
                );
                let rc = sim_race_create_from_setup(tp, sp, pp, &v2, &mut new);
                assert_eq!(rc, SIM_OK, "{}", last_error());
                for r in [old, new] {
                    assert_eq!(sim_race_set_venue(r, venue.as_ptr()), SIM_OK);
                }
                assert_eq!(everything(old), everything(new));
                for _ in 0..4 {
                    for r in [old, new] {
                        assert_eq!(sim_race_step(r, 600), SIM_OK);
                    }
                    assert_eq!(everything(old), everything(new), "class {klass}");
                }
                sim_race_destroy(old);
                sim_race_destroy(new);
            }
        }
    }

    /// Fields of 1, 2, 12 and 23 cars: built, read through every reader, and one lap long.
    #[test]
    fn setup_v2_small_fields_run_a_lap() {
        let (t, gt, p) = cstrings();
        let formula = CString::new(FORMULA).unwrap();
        // Five laps have no stops and the older strategist.
        for (n, klass, laps) in [
            (1u32, 0u32, 8),
            (2, 1, 8),
            (12, 2, 8),
            (23, 0, 8),
            (3, 0, 5),
        ] {
            let spec = if klass == 1 { &formula } else { &gt };
            let mut v2 = setup_v2(klass, laps, 9);
            v2.field_size = n;
            let mut race = ptr::null_mut();
            // SAFETY: live strings and buffers of 24 records, one race destroyed once.
            unsafe {
                let rc = sim_race_create_from_setup(
                    t.as_ptr(),
                    spec.as_ptr(),
                    p.as_ptr(),
                    &v2,
                    &mut race,
                );
                assert_eq!(rc, SIM_OK, "{}", last_error());
                assert_eq!(sim_race_vehicle_count(race), n);
                let mut slots = [SimFieldSlot { klass: 9, model: 9 }; 24];
                let mut got = 0;
                assert_eq!(
                    sim_race_setup_field(&v2, slots.as_mut_ptr(), 24, &mut got),
                    SIM_OK
                );
                assert_eq!(got, n);
                let r = (*race).inner_for_test();
                assert!(slots[..n as usize].iter().all(|s| s.klass == klass));
                assert_eq!(r.cars(), n as usize);
                let mut ticks = 0;
                while !(*race)
                    .inner_for_test()
                    .car_status()
                    .iter()
                    .all(|c| c.laps >= 2)
                {
                    assert_eq!(sim_race_step(race, 600), SIM_OK, "{}", last_error());
                    ticks += 600;
                    let mut rows = [std::mem::MaybeUninit::<SimCarStatus>::uninit(); 24];
                    let mut order = [0u32; 24];
                    let mut surfaces = [SimRaceSurface::default(); 24];
                    let mut slip = [SimWheelBrakeSlip::default(); 24];
                    let mut rpm = [0.0f64; 24];
                    let mut gears = [0i32; 24];
                    let mut wheels = vec![
                        SimPose {
                            position: [0.0; 3],
                            orientation: [0.0; 4]
                        };
                        96
                    ];
                    let mut counts = [0u32; 7];
                    let c = counts.as_mut_ptr();
                    for rc in [
                        sim_race_car_status(race, rows.as_mut_ptr().cast(), 24, c),
                        sim_race_classification(race, order.as_mut_ptr(), 24, c.add(1)),
                        sim_race_surfaces(race, surfaces.as_mut_ptr(), 24, c.add(2)),
                        sim_race_wheel_brake_slip(race, slip.as_mut_ptr(), 24, c.add(3)),
                        sim_race_engine_rpm(race, rpm.as_mut_ptr(), 24, c.add(4)),
                        sim_race_gears(race, gears.as_mut_ptr(), 24, c.add(5)),
                        sim_race_wheel_poses(race, wheels.as_mut_ptr(), 96, c.add(6)),
                    ] {
                        assert_eq!(rc, SIM_OK, "{}", last_error());
                    }
                    assert_eq!(counts, [n, n, n, n, n, n, 4 * n]);
                    assert!(ticks < 60 * 330, "{n} cars finish a lap");
                }
                sim_race_destroy(race);
            }
        }
    }

    /// The lineup the app asks for is what the cars of the created race are given, through both
    /// ways of creating a race.
    #[test]
    fn persona_lineup_is_what_the_created_race_drives() {
        let (t, gt, p) = cstrings();
        let (tp, sp, pp) = (t.as_ptr(), gt.as_ptr(), p.as_ptr());
        let people = sim_session::personas::people();
        assert_eq!(
            sim_persona_count() as usize,
            sim_session::personas::TYPES.len()
        );
        let v1 = setup(SIM_PRESET_APP, 3, 1, 1, 5, 5);
        let v2 = setup_v2(0, 5, 5);
        for from_setup in [false, true] {
            let (mut pool, mut persona, mut n) = ([0i32; 24], [0i32; 24], 0u32);
            let (pl, pe) = (pool.as_mut_ptr(), persona.as_mut_ptr());
            let mut race = std::ptr::null_mut();
            unsafe {
                let (a, b) = if from_setup {
                    (
                        sim_persona_lineup_from_setup(&v2, 31, pl, pe, 24, &mut n),
                        sim_race_create_from_setup_with_personas(tp, sp, pp, &v2, 31, &mut race),
                    )
                } else {
                    (
                        sim_persona_lineup(&v1, 31, pl, pe, 24, &mut n),
                        sim_race_create_with_personas(tp, sp, pp, &v1, 0, 31, &mut race),
                    )
                };
                assert_eq!((a, b), (SIM_OK, SIM_OK), "{}", last_error());
                assert_eq!(n, 24);
                let world = (*race).inner_for_test().world();
                for car in 0..24 {
                    let got = world.driver(sim_core::VehicleId(car)).unwrap().model();
                    let who = &people[pool[car] as usize];
                    // The form of the day does not touch these.
                    assert_eq!(got.racecraft, who.racecraft, "car {car}");
                    assert_eq!(got.braking_skill, who.braking_skill, "car {car}");
                    assert_eq!(
                        persona[car],
                        i32::from(sim_session::personas::ASSIGNMENT[pool[car] as usize])
                    );
                }
                sim_race_destroy(race);
            }
        }
        // Too little room, and a preset without a seeded field.
        let (mut pool, mut persona, mut n) = ([0i32; 24], [0i32; 24], 0u32);
        let (pl, pe) = (pool.as_mut_ptr(), persona.as_mut_ptr());
        let legacy = setup(SIM_PRESET_DEFAULT, 0, 1, 1, 5, 5);
        unsafe {
            assert_eq!(
                sim_persona_lineup(&v1, 31, pl, pe, 23, &mut n),
                SIM_ERR_INVALID_ARGUMENT
            );
            assert_eq!(
                sim_persona_lineup(&legacy, 31, pl, pe, 24, &mut n),
                SIM_ERR_INVALID_ARGUMENT
            );
        }
    }

    #[test]
    fn ability_exports_match_the_created_race() {
        let (t, gt, p) = cstrings();
        let (tp, sp, pp) = (t.as_ptr(), gt.as_ptr(), p.as_ptr());
        assert_eq!(sim_ability_count(), 4);
        let (mut strong, mut weak) = (-1, -1);
        unsafe {
            assert_eq!(sim_ability_of(0, &mut strong, &mut weak), SIM_OK);
            assert_eq!((strong, weak), (3, 2));
            assert_eq!(
                sim_ability_of(64, &mut strong, &mut weak),
                SIM_ERR_INVALID_ARGUMENT
            );
        }
        let v1 = setup(SIM_PRESET_APP, 3, 1, 1, 5, 5);
        let mut v2 = setup_v2(0, 5, 5);
        v2.abilities = 1;
        for from_setup in [false, true] {
            let (mut pool, mut persona, mut n) = ([0i32; 24], [0i32; 24], 0u32);
            let (pl, pe) = (pool.as_mut_ptr(), persona.as_mut_ptr());
            let mut race = std::ptr::null_mut();
            unsafe {
                let (a, b) = if from_setup {
                    (
                        sim_persona_lineup_from_setup(&v2, 31, pl, pe, 24, &mut n),
                        sim_race_create_from_setup_with_personas(tp, sp, pp, &v2, 31, &mut race),
                    )
                } else {
                    (
                        sim_ability_lineup(&v1, 31, pl, pe, 24, &mut n),
                        sim_race_create_with_abilities(tp, sp, pp, &v1, 0, 31, &mut race),
                    )
                };
                assert_eq!((a, b), (SIM_OK, SIM_OK), "{}", last_error());
                let world = (*race).inner_for_test().world();
                let people = sim_session::personas::people();
                let mut tyres = 0;
                for car in 0..24 {
                    let got = world.driver(sim_core::VehicleId(car)).unwrap().model();
                    let who = &people[pool[car] as usize];
                    assert_eq!(got.racecraft, who.racecraft, "car {car}");
                    tyres += u32::from(sim_session::ability_of(pool[car] as usize).unwrap().0 == 3);
                }
                assert!(tyres > 0);
                sim_race_destroy(race);
            }
        }
        // A version 11 caller: its size ends at the old padding, whatever that holds.
        use std::mem::{offset_of, size_of};
        assert_eq!(offset_of!(SimRaceSetupV2, padding_v11), 140);
        assert_eq!(offset_of!(SimRaceSetupV2, abilities), 144);
        assert_eq!(size_of::<SimRaceSetupV2>(), 152);
        v2.size = 144;
        v2.padding_v11 = 0xDEAD_BEEF;
        let mut race = std::ptr::null_mut();
        unsafe {
            let code = sim_race_create_from_setup_with_personas(tp, sp, pp, &v2, 31, &mut race);
            assert_eq!(code, SIM_OK, "{}", last_error());
            sim_race_destroy(race);
        }
    }

    #[test]
    fn strategy_ffi_additive_layout_and_buffers() {
        use std::mem::{offset_of, size_of, MaybeUninit};
        assert_eq!(size_of::<SimStrategyCarStatus>(), 56);
        assert_eq!(offset_of!(SimStrategyCarStatus, tick), 48);
        assert_eq!(size_of::<SimStrategyEvent>(), 40);
        assert_eq!(offset_of!(SimStrategyEvent, tick), 8);
        assert_eq!(offset_of!(SimStrategyEvent, reserved), 36);
        let (t, s, p) = cstrings();
        let mut v = setup_v2(0, 8, 42);
        v.field_size = 1;
        let mut race = ptr::null_mut();
        let mut row = MaybeUninit::<SimStrategyCarStatus>::uninit();
        let mut event = MaybeUninit::<SimStrategyEvent>::uninit();
        let mut written = 99;
        unsafe {
            assert_eq!(
                sim_race_strategy_status(ptr::null(), ptr::null_mut(), 0, &mut written),
                SIM_ERR_NULL_HANDLE
            );
            assert_eq!(written, 0);
            // Invalid flags fail before reading any of the setup/string pointers.
            assert_eq!(
                sim_race_create_from_setup_with_strategy(
                    ptr::null(),
                    ptr::null(),
                    ptr::null(),
                    ptr::null(),
                    0,
                    0,
                    0,
                    0,
                    2,
                    &mut race
                ),
                SIM_ERR_INVALID_ARGUMENT
            );
            assert!(race.is_null());
            assert_eq!(
                sim_race_create_from_setup_with_strategy(
                    ptr::null(),
                    ptr::null(),
                    ptr::null(),
                    ptr::null(),
                    0,
                    0,
                    0,
                    1,
                    1,
                    &mut race
                ),
                SIM_ERR_INVALID_ARGUMENT
            );
            assert!(race.is_null());
            assert_eq!(
                sim_race_create_from_setup_with_strategy(
                    ptr::null(),
                    ptr::null(),
                    ptr::null(),
                    ptr::null(),
                    2,
                    0,
                    0,
                    0,
                    1,
                    &mut race
                ),
                SIM_ERR_INVALID_ARGUMENT
            );
            assert!(race.is_null());
            // ABI 9 constructor remains OFF, including with incident logging enabled.
            assert_eq!(
                sim_race_create_from_setup_with_options(
                    t.as_ptr(),
                    s.as_ptr(),
                    p.as_ptr(),
                    &v,
                    0,
                    0,
                    1,
                    0,
                    &mut race
                ),
                SIM_OK,
                "{}",
                last_error()
            );
            assert_eq!(
                sim_race_strategy_status(race, row.as_mut_ptr(), 1, &mut written),
                SIM_ERR_INVALID_ARGUMENT
            );
            assert_eq!(written, 0);
            written = 99;
            assert_eq!(
                sim_race_strategy_events(race, 0, event.as_mut_ptr(), 1, &mut written),
                SIM_ERR_INVALID_ARGUMENT
            );
            assert_eq!(written, 0);
            sim_race_destroy(race);
            // ABI 10 strategy opt-in is independent of incident capture.
            assert_eq!(
                sim_race_create_from_setup_with_strategy(
                    t.as_ptr(),
                    s.as_ptr(),
                    p.as_ptr(),
                    &v,
                    0,
                    0,
                    0,
                    0,
                    1,
                    &mut race
                ),
                SIM_OK,
                "{}",
                last_error()
            );
            assert_eq!(
                sim_race_strategy_status(race, ptr::null_mut(), 0, &mut written),
                SIM_OK
            );
            assert_eq!(written, 0);
            assert_eq!(
                sim_race_strategy_status(race, ptr::null_mut(), 1, &mut written),
                SIM_ERR_NULL_OUTPUT
            );
            assert_eq!(written, 0);
            assert_eq!(
                sim_race_strategy_status(race, row.as_mut_ptr(), 1, &mut written),
                SIM_OK
            );
            assert_eq!(written, 1);
            let status = row.assume_init();
            assert_eq!(status.size, 56);
            assert_eq!(status.version, 1);
            assert_eq!(status.car, 0);
            assert!(status.extra_stop_possible <= 1);
            let len = (*race).inner_for_test().strategy_events().unwrap().len() as u64;
            assert_eq!(
                sim_race_strategy_events(race, len, ptr::null_mut(), 1, &mut written),
                SIM_OK
            );
            assert_eq!(written, 0);
            assert_eq!(
                sim_race_strategy_events(race, len + 1, event.as_mut_ptr(), 1, &mut written),
                SIM_ERR_INVALID_ARGUMENT
            );
            assert_eq!(written, 0);
            if len > 0 {
                assert_eq!(
                    sim_race_strategy_events(race, len - 1, ptr::null_mut(), 1, &mut written),
                    SIM_ERR_NULL_OUTPUT
                );
                assert_eq!(written, 0);
                assert_eq!(
                    sim_race_strategy_events(race, len - 1, event.as_mut_ptr(), 1, &mut written),
                    SIM_OK
                );
                assert_eq!(written, 1);
                let record = event.assume_init();
                assert_eq!(record.size, 40);
                assert_eq!(record.version, 1);
                assert_eq!(record.reserved, 0);
            }
            sim_race_destroy(race);
        }
    }

    #[test]
    fn combined_options_persona_incident_suffix_and_official() {
        let (t, s, p) = cstrings();
        let v = setup_v2(0, 5, 42);
        let mut race = ptr::null_mut();
        let (mut pool, mut types, mut count) = ([0i32; 24], [0i32; 24], 0);
        unsafe {
            assert_eq!(
                sim_race_create_from_setup_with_options(
                    t.as_ptr(),
                    s.as_ptr(),
                    p.as_ptr(),
                    &v,
                    2,
                    31,
                    1,
                    1,
                    &mut race
                ),
                SIM_ERR_INVALID_ARGUMENT
            );
            assert!(race.is_null());
            assert_eq!(
                sim_persona_lineup_from_setup(
                    &v,
                    31,
                    pool.as_mut_ptr(),
                    types.as_mut_ptr(),
                    24,
                    &mut count
                ),
                SIM_OK
            );
            assert_eq!(
                sim_race_create_from_setup_with_options(
                    t.as_ptr(),
                    s.as_ptr(),
                    p.as_ptr(),
                    &v,
                    1,
                    31,
                    1,
                    1,
                    &mut race
                ),
                SIM_OK,
                "{}",
                last_error()
            );
            let people = sim_session::personas::people();
            for (car, &who) in pool.iter().enumerate() {
                let model = (*race)
                    .inner_for_test()
                    .world()
                    .driver(sim_core::VehicleId(car))
                    .unwrap()
                    .model();
                assert_eq!(model.racecraft, people[who as usize].racecraft);
            }
            assert_eq!(sim_race_step(race, 180), SIM_OK, "{}", last_error());
            let mut status = std::mem::MaybeUninit::<SimIncidentStatus>::uninit();
            assert_eq!(sim_race_incident_status(race, status.as_mut_ptr()), SIM_OK);
            let status = status.assume_init();
            assert!(status.views >= 2);
            let mut row = std::mem::MaybeUninit::<SimIncidentView>::uninit();
            let mut written = 99;
            assert_eq!(
                sim_race_incident_views_from(race, 1, row.as_mut_ptr(), 1, &mut written),
                SIM_OK
            );
            assert_eq!(written, 1);
            let second = row.assume_init();
            assert_eq!(
                second.event.incident_id,
                (*race).inner_for_test().incident_views()[1].event.id
            );
            assert_eq!(
                sim_race_incident_views_from(race, status.views, ptr::null_mut(), 1, &mut written),
                SIM_OK
            );
            assert_eq!(written, 0);
            assert_eq!(
                sim_race_incident_views_from(
                    race,
                    status.views + 1,
                    ptr::null_mut(),
                    0,
                    &mut written
                ),
                SIM_ERR_INVALID_ARGUMENT
            );
            let expected = (*race).inner_for_test().official_classification();
            let mut rows = [std::mem::MaybeUninit::<SimOfficialRow>::uninit(); 24];
            let mut state = 99;
            assert_eq!(
                sim_race_official_classification(
                    race,
                    rows.as_mut_ptr().cast(),
                    24,
                    &mut written,
                    &mut state
                ),
                SIM_OK
            );
            assert_eq!(written, 24);
            assert_eq!(state, expected.status as u32);
            for (row, want) in rows.iter().zip(expected.rows) {
                let row = row.assume_init();
                assert_eq!(row.car, want.car as u32);
                assert_eq!(row.original_position, want.original_position);
                assert_eq!(row.position, want.position);
            }
            assert_eq!(
                sim_race_penalties_from(race, 0, ptr::null_mut(), 0, &mut written),
                SIM_OK
            );
            assert_eq!(written, 0);
            sim_race_destroy(race);
        }
    }

    #[test]
    fn setup_v2_check_and_errors() {
        let words = |r| unsafe { std::ffi::CStr::from_ptr(sim_race_setup_reason(r)) }.to_str();
        let check = |s: &SimRaceSetupV2, bytes| {
            let mut why = 99;
            let rc = unsafe { sim_race_setup_check(s, bytes, &mut why) };
            (rc, why)
        };
        let base = setup_v2(0, 5, 1);
        assert_eq!(check(&base, 0), (SIM_OK, 0));
        assert_eq!(words(0), Ok(""));
        let mut s = base;
        s.total_laps = 31;
        assert_eq!(check(&s, 0), (SIM_OK, 7));
        assert_eq!(words(7), Ok("Out of range"));
        s = base;
        s.klass = 3;
        for mix in 0..4 {
            s.mix = mix;
            assert_eq!(check(&s, 0), (SIM_OK, 0));
        }
        // All three: the cars come F1, GT3, Road Sport (class numbers 1, 0, 2).
        s.mix = 3;
        let mut slots = [SimFieldSlot { klass: 0, model: 0 }; 24];
        let mut written = 0;
        let rc = unsafe { sim_race_setup_field(&s, slots.as_mut_ptr(), 24, &mut written) };
        assert_eq!((rc, written), (SIM_OK, 24));
        assert_eq!([0, 8, 16].map(|car| slots[car].klass), [1, 0, 2]);
        s.mix = 4;
        assert_eq!(check(&s, 0).0, SIM_ERR_INVALID_ARGUMENT);
        s.mix = 0;
        s.series = 1;
        assert_eq!(check(&s, 0), (SIM_OK, 2));
        s = base;
        s.total_laps = 30;
        assert_eq!(check(&s, 0).1, 0);
        assert_eq!(check(&s, 20_000).1, 9);
        // What the screen says about it.
        let mut facts = std::mem::MaybeUninit::<SimRaceSetupFacts>::uninit();
        let mut told = |s: &SimRaceSetupV2| {
            assert_eq!(
                unsafe { sim_race_setup_facts(s, facts.as_mut_ptr()) },
                SIM_OK
            );
            // SAFETY: written on SIM_OK.
            let f = unsafe { facts.assume_init() };
            let window = (f.window_first, f.window_last);
            (f.pit, window, f.tyre_wear, f.fuel_plan, f.recording_seconds)
        };
        assert_eq!(told(&base), (1, (0, 0), 0, 0, 1080.0));
        assert_eq!(told(&setup_v2(0, 8, 1)), (3, (3, 5), 1, 0, 1470.0));
        assert_eq!(told(&setup_v2(2, 12, 1)), (3, (4, 8), 1, 1, 2380.0));
        assert_eq!(
            unsafe { sim_race_setup_facts(&setup_v2(0, 31, 1), facts.as_mut_ptr()) },
            SIM_ERR_INVALID_ARGUMENT
        );
        // Not a choice of the screen: an error.
        s = base;
        s.pit = 9;
        assert_eq!(check(&s, 0).0, SIM_ERR_INVALID_ARGUMENT);
        s = base;
        s.size = 8;
        assert_eq!(check(&s, 0).0, SIM_ERR_INVALID_ARGUMENT);
        // The spec has to fit the class, and a refused race leaves no handle.
        let (t, gt, p) = cstrings();
        let mut race = ptr::null_mut();
        for v2 in [setup_v2(1, 5, 1), setup_v2(0, 2, 1)] {
            let rc = unsafe {
                sim_race_create_from_setup(t.as_ptr(), gt.as_ptr(), p.as_ptr(), &v2, &mut race)
            };
            assert_eq!(rc, SIM_ERR_INVALID_ARGUMENT);
            assert!(race.is_null() && !last_error().is_empty());
        }
    }

    /// A mixed race comes over with the class of every car and its place in that class.
    #[test]
    fn setup_v2_builds_two_classes() {
        let (t, gt, p) = cstrings();
        for (mix, fast, slow) in [(0, 0, 2), (1, 1, 0), (2, 1, 2)] {
            let mut v2 = setup_v2(3, 8, 5);
            v2.mix = mix;
            v2.field_size = 6;
            let mut slots = [SimFieldSlot { klass: 9, model: 9 }; 24];
            let mut race = ptr::null_mut();
            let (mut n, mut m) = (0, 0);
            let mut places = [0u32; 24];
            // SAFETY: live buffers of 24 and a race of this test.
            unsafe {
                assert_eq!(
                    sim_race_setup_field(&v2, slots.as_mut_ptr(), 24, &mut n),
                    SIM_OK
                );
                assert_eq!(
                    sim_race_create_from_setup(t.as_ptr(), gt.as_ptr(), p.as_ptr(), &v2, &mut race),
                    SIM_OK,
                    "{}",
                    last_error()
                );
                assert_eq!(sim_race_step(race, 60), SIM_OK);
                assert_eq!(
                    sim_race_class_positions(race, places.as_mut_ptr(), 24, &mut m),
                    SIM_OK
                );
                sim_race_destroy(race);
            }
            assert_eq!((n, m), (6, 6));
            let classes: Vec<u32> = slots[..6].iter().map(|s| s.klass).collect();
            assert_eq!(classes, [fast, fast, fast, slow, slow, slow]);
            assert_eq!(places[..6], [1, 2, 3, 1, 2, 3]);
        }
    }

    /// Race 12 with `pb2_current` to the runner's 93600 ticks: the rows of the demo evidence
    /// (023a816c: 17 `pass_completed` rows). Long; run with `--ignored --nocapture`.
    #[test]
    #[ignore]
    fn pb2_current_passes_match_session_race12() {
        let seed = sim_session::Pb2Config::race_6c(12).0;
        let rows = ffi_passes_match_session(
            setup(SIM_PRESET_PB2_CURRENT, 1, 0, 0, seed, SIM_LAPS_UNLIMITED),
            sim_session::Pb2Config::pb2_current(true),
            93_600,
        );
        for r in &rows {
            eprintln!("PASS {} car {} opp {}", r.tick, r.car, r.opponent);
        }
        eprintln!("race 12 pb2_current: {} passes", rows.len());
    }

    #[test]
    fn race_create_rejects_bad_arguments() {
        let (t, s, p) = (
            CString::new(AOYAMA).unwrap(),
            CString::new(SPEC).unwrap(),
            CString::new(PIT).unwrap(),
        );
        let mut race: *mut SimRace = ptr::null_mut();
        let rc = unsafe { sim_race_create(t.as_ptr(), s.as_ptr(), p.as_ptr(), 1, 9, &mut race) };
        assert_eq!(rc, SIM_ERR_INVALID_ARGUMENT);
        let bad = CString::new("{ not json").unwrap();
        let rc = unsafe { sim_race_create(t.as_ptr(), s.as_ptr(), bad.as_ptr(), 1, 0, &mut race) };
        assert_eq!(rc, SIM_ERR_PIT);
        assert!(race.is_null());
        assert_eq!(unsafe { sim_race_vehicle_count(ptr::null()) }, 0);
        assert_eq!(
            unsafe { sim_race_step(ptr::null_mut(), 1) },
            SIM_ERR_NULL_HANDLE
        );
    }
}
