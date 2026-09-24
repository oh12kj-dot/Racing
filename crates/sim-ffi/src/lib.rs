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
//! # `panic = "abort"` と `catch_unwind` について（重要・偽りなく明記する）
//!
//! ワークスペースルートの `Cargo.toml` は `[profile.release] panic = "abort"` を
//! 設定している（決定性のための既存 ADR 済み設定。変更対象外）。**Cargo は
//! `panic` をパッケージ単位の profile override では受け付けない**
//! （`cargo build --release -p sim-ffi` に対して
//! `[profile.release.package.sim-ffi] panic = "unwind"` を試したところ、
//! `error: panic may not be specified in a package profile` で即座に拒否されることを
//! 実機で確認した）。これは Cargo/rustc がリンクする 1 個の成果物に対して
//! パニック戦略をクレートグラフ全体で単一にしか選べない、という一般的な制約の帰結である。
//!
//! したがって **`ffi` モジュール内の `catch_unwind` は、`cargo build --release`
//! （このワークスペースの一部としてビルドされる `sim_ffi.dll`）では実際には
//! パニックを捕捉できない**——`panic = "abort"` 下では unwind自体が起きず、
//! プロセスは即座に abort する。`catch_unwind` はここでは:
//!
//! 1. **`cargo test -p sim-ffi` / dev ビルドでは実際に機能する**（Cargo のテスト
//!    ハーネスは profile の `panic` 設定に関わらずテストバイナリを unwind ありで
//!    ビルドするため、境界の catch_unwind ロジック自体の正しさはここで検証できる）。
//! 2. **将来 sim-ffi の cdylib を本ワークスペース外の別 Cargo プロジェクト
//!    （独自の `[profile.release] panic = "unwind"` を持つ）として切り出す場合に、
//!    そのまま効くようにしておくための正しい構造**（ADR-0007 が示唆する
//!    「sim-ffi 独自の profile」の実現に必要な事前条件）。
//! 3. **現状の release cdylib では防御にならない**。UE5 側は「sim-ffi 内の Rust
//!    パニックはプロセスの abort を意味する」という契約を前提にする必要がある
//!    （多くのネイティブゲームエンジン向けプラグインで実際に採用されている契約と同じ）。
//!
//! この結論を偽って「release でも panic-safe」と主張しない。将来 (2) の分離を
//! 行わない限り、release cdylib の真の panic-safety は達成されていない。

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
        self.world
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

    /// 車輪のワールド姿勢。1 台あたり 4 輪（[`WheelIndex::ALL`] 順 = FL, FR, RL, RR）。
    /// 要素数は [`WorldHandle::vehicle_count`] `* 4`。
    pub fn wheel_poses(&self) -> Vec<Pose> {
        let mut out = Vec::with_capacity(self.world.vehicles().len() * 4);
        for entry in self.world.vehicles() {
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
// 全ての可失敗エントリポイントは `std::panic::catch_unwind` で包む——
// ただし crate ドキュメント冒頭に明記したとおり、これは release cdylib
// （ワークスペースの `panic = "abort"` を継承する）では実際にはパニックを
// 捕捉できない。dev ビルド / `cargo test` でのみ有効に機能する。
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
    /// ステータスコード: 境界内で Rust panic を捕捉した
    /// （**release cdylib では到達しない** — クレートドキュメント参照）。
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

    /// `*const c_char` を `&str` に変換する。null / 不正 UTF-8 は [`FfiError`]。
    ///
    /// # Safety
    /// `ptr` は呼び出し側が「NUL 終端の有効な C 文字列、またはこの呼び出しの間
    /// 生存する」ことを保証しなければならない。
    unsafe fn str_from_c(ptr: *const c_char) -> Result<&'static str, FfiError> {
        if ptr.is_null() {
            return Err(FfiError::NullPointer);
        }
        // `'static` は嘘だが、この関数の戻り値は同一呼び出しの中でしか使わない
        // （呼び出し元が渡したポインタの生存期間を超えて保持しない）。
        let c = CStr::from_ptr(ptr);
        c.to_str().map_err(|_| FfiError::InvalidUtf8)
    }

    /// オペークハンドル。UE5 側は中身を見ず、ポインタとして受け渡すだけ。
    ///
    /// **`Sync` ではない**（ゲームスレッド専用。ADR-0007 が明記）。複数スレッドから
    /// 同時に同じハンドルへアクセスしてはならない。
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
        // catch_unwind で包む: Drop 内で panic しても呼び出し元プロセスへ UB を波及させない
        // (release cdylib では上記ドキュメント同様の限界がある)。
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
}

pub use ffi::{SimCarTelemetry, SimPose, SimWorld};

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
