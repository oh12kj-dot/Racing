//! TASK-4-7b Q2 — S-08（二次事故率 < 10%）。108 エピソード（3 種類 × 3 地点 ×
//! 3 横位置 × 2 接近側 × 2 seed）+ 回避無効での非空虚性確認。
//!
//! 地点の `s` は実行前に、結果を見ずに track の静的幾何（`SpeedProfile`/`Trajectory`/
//! `Corridor`）だけから宣言する（`crates/sim-core/tests/task4_7_s08_geometry_scan.rs`
//! の走査結果に基づく・TASK-4-4 P4 と同じ規律）。ハザード車の生成は `spawn` の初期条件と
//! `step_sim_tick_with_overrides` の `ControlInput` 上書きだけで作る（原則 1）。

use sim_core::{DriverMode, DriverModel, RacingLine, Track, VehicleId, World};
use sim_line::PerformanceEnvelope;
use sim_math::Rng;
use sim_track::{load_track, TrackCoord};
use sim_vehicle::{ControlInput, VehicleParams};
use std::path::PathBuf;

const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");

fn track() -> Track {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets")
        .join("tracks")
        .join("aoyama_ring.track.json");
    load_track(path).expect("bundled circuit loads and validates")
}

fn params() -> VehicleParams {
    VehicleParams::from_json_str(SPEC_JSON).expect("gt_proto_a.spec.json loads and validates")
}

fn world_with_line() -> World {
    let track = track();
    let mut world = World::new(track);
    let line = RacingLine::generate(world.track(), &params(), RacingLine::DEFAULT_STEP_M);
    world.attach_racing_line(line);
    world
}

fn varied_models(seed: u64, n: usize) -> Vec<DriverModel> {
    let mut rng = Rng::from_seed(seed).derive("varied_models");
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

// ================================================================ §12 宣言（幾何のみ）
//
// `task4_7_s08_geometry_scan.rs` の静的幾何走査（結果に依存しない）から宣言する。
// | 地点 | s [m] | t_ref | v_p [m/s] | limit_bounds |
// |---|---|---|---|---|
// | 直線 (Straight)     | 610.0  | -6.525 | 66.69 | (-9.00, 9.00) |
// | 制動区間 (Braking)   | 1420.0 | -5.931 | 61.02 | (-8.50, 8.50) |
// | 中速コーナー (Corner) | 1900.0 | +5.526 | 31.36 | (-8.50, 8.50)（K-7 s∈[3200,3450] は除外） |
//
// 横位置は `t_ref` からの一定オフセット（`World::set_lateral_offset_target` で与える。
// 「基準線からの目標横オフセット」なので、地点ごとに符号は「t_ref から見て、その地点の
// limit_bounds の遠い方の端へ向かう向き」に固定する——データ／結果を見てから決めた値では
// なく、各地点の t_ref と limit_bounds という静的幾何だけで決まる）。
// - 直線・制動区間: t_ref が右（負）寄りなので、遠い端は左（+）。オフセット符号は +。
// - コーナー: t_ref が左（正）寄りなので、遠い端は右（-）。オフセット符号は -。
// - 部分（±1.5 m）は「路肩」と同じ向きに 1.5 m。路肩は遠い端から `half_width + 0.3 m` 内側。
struct Location {
    name: &'static str,
    s: f64,
    /// 遠い方の端へ向かう符号（+1.0 または -1.0）。
    sign: f64,
}
const LOCATIONS: [Location; 3] = [
    Location {
        name: "straight",
        s: 610.0,
        sign: 1.0,
    },
    Location {
        name: "braking",
        s: 1420.0,
        sign: 1.0,
    },
    Location {
        name: "corner",
        s: 1900.0,
        sign: -1.0,
    },
];

/// 発進からハザード地点までのリード距離 [m]（固定・宣言値）。オフセット経路が
/// 十分収束するための余裕（`TASK-4-4` の `l_trans` は静止発進でも高々 100 m 弱）。
const D_LEAD_M: f64 = 150.0;

/// Q2 裁定（是正 A）: onset はハザード車がこの周回数（`laps_completed`）に達した
/// 後で初めて地点を越えた tick とする。静止発進の加速遅れを避け、契約が前提にする
/// レース速度（`v_profile`）を地点で実現するためのフライング周回。
const FLYING_LAPS: u32 = 1;

/// Q2 裁定（是正 A）: 横オフセットの目標は、地点までの残りがこの距離 [m] 以下に
/// なった tick に設定する（それまでは 0）。`l_trans` の実測上限（約 122 m）の
/// 約 2.5 倍。結果からは決めていない。
const OFFSET_ARM_M: f64 = 300.0;

/// Q2 裁定（是正 A）: onset 実現の確認しきい値（地点ごとの `v_approach/v_profile`
/// 中央値）。これ未満なら是正 A が効いていないハーネスの欠陥として停止する。
const ONSET_REALIZATION_MIN_RATIO: f64 = 0.85;

/// Q2 裁定（是正 C）・裁定 3（是正 F）: 衝突配置の占有幅（両車の半幅の和）[m]。
/// `ψ = 0`（ハザードがトラック接線方向を向く）ときの `reach` と一致する
/// （幾何だけで決まる。結果を見て変えない）。
const COLLISION_LATERAL_MAX_M: f64 = 2.05;

/// Q2 裁定 3（是正 E）: 停止・低速ハザードの制動上限に使うタイヤ限界の利用率。
/// `sim-driver/src/controller.rs` の `A_BRAKE_UTIL`（非公開）と同値・同根拠
/// （実機のブレーキバイアス反転と同じ安全マージン）。
const HZ_BRAKE_UTIL: f64 = 0.95;

/// Q2 裁定 3（是正 F）: 実現した衝突配置の評価 tick を決める、接近車とハザード車の
/// 車間しきい値 [m]。車長（4.72 m）より大きいので、評価は接触より前に行われる。
const ARRIVAL_GAP_M: f64 = 5.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum HazardType {
    Stopped,
    Spin,
    Slow,
}
const HAZARD_TYPES: [HazardType; 3] = [HazardType::Stopped, HazardType::Spin, HazardType::Slow];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum LateralLevel {
    OnLine,
    Partial,
    Shoulder,
}
const LATERAL_LEVELS: [LateralLevel; 3] = [
    LateralLevel::OnLine,
    LateralLevel::Partial,
    LateralLevel::Shoulder,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ApproachKind {
    Balanced,
    Varied,
}
const APPROACH_KINDS: [ApproachKind; 2] = [ApproachKind::Balanced, ApproachKind::Varied];

/// §12 宣言: 接近側 seed 2 個。
const SEEDS: [u64; 2] = [1, 2];
/// §12 宣言: 接近側の「varied_models の 1 個体」。
const VARIED_SEED: u64 = 0xA0;

const T_ONSET_MAIN_S: f64 = 4.0;
const T_ONSET_REPORT_S: f64 = 2.0;
const T_ONSET_TOLERANCE_S: f64 = 0.5;

const OVERLAP_MARGIN_TEST: f64 = 0.0; // sat_depth 自体が正の貫入だけを返す。

/// `grid_spawn.rs::ContactObb`/`sat_depth` と同一定義（貫入深度のみ）。
struct ContactObb {
    c: sim_math::Vec2,
    f: sim_math::Vec2,
    r: sim_math::Vec2,
    hl: f64,
    hw: f64,
}
impl ContactObb {
    fn from_state(st: &sim_vehicle::VehicleState, dims: &sim_vehicle::Dimensions) -> Self {
        use sim_math::Vec3;
        let f = (st.orientation * Vec3::X)
            .xz()
            .try_normalize()
            .unwrap_or(sim_math::Vec2::X);
        ContactObb {
            c: st.position.xz(),
            f,
            r: f.perp(),
            hl: dims.length * 0.5,
            hw: dims.width * 0.5,
        }
    }
    fn radius(&self, axis: sim_math::Vec2) -> f64 {
        self.f.dot(axis).abs() * self.hl + self.r.dot(axis).abs() * self.hw
    }
}
fn sat_depth(a: &ContactObb, b: &ContactObb) -> Option<f64> {
    let delta = b.c - a.c;
    let mut min_overlap = f64::INFINITY;
    for axis in [a.f, a.r, b.f, b.r] {
        let overlap = a.radius(axis) + b.radius(axis) - delta.dot(axis).abs();
        if overlap <= OVERLAP_MARGIN_TEST {
            return None;
        }
        if overlap < min_overlap {
            min_overlap = overlap;
        }
    }
    Some(min_overlap)
}

/// Q2 裁定 3（是正 D）: 停止・低速ハザードの「ライン保持」操舵（Pure Pursuit）。
/// `frozen_steer` は使わない。値はすべて真値から取る。
fn line_hold_steer(world: &World, hazard_id: VehicleId, lateral_offset: f64) -> f64 {
    let track = world.track();
    let line = world.racing_line().unwrap();
    let trajectory = line.trajectory();
    let veh = &world.vehicles()[hazard_id.0];
    let st = veh.vehicle.state();
    let v = st.forward_speed().abs();
    let l_d = (0.8 * v).max(8.0);
    let s_hz = veh.coord.s;
    let s_t = track.wrap_s(s_hz + l_d);
    let t_t = trajectory.t_at(s_t) + lateral_offset;
    let target = track.track_to_world(TrackCoord::new(s_t, t_t));

    let f = st
        .forward()
        .xz()
        .try_normalize()
        .unwrap_or(sim_math::Vec2::X);
    let r = st.right().xz().try_normalize().unwrap_or(f.perp());
    let d = target.xz() - st.position.xz();
    let alpha = (-d.dot(r)).atan2(d.dot(f));

    let wheelbase = params().dimensions.wheelbase;
    let max_steer_angle = params().steering.max_steer_angle;
    let delta = (2.0 * wheelbase * alpha.sin() / l_d).atan();
    (-delta / max_steer_angle).clamp(-1.0, 1.0)
}

/// Q2 裁定 3（是正 E）: 停止・低速ハザードの制動上限（タイヤ限界の反転）。
/// `HZ_BRAKE_UTIL` は `sim-driver::controller::A_BRAKE_UTIL`（非公開）の複製。
fn hazard_brake_cap(world: &World, hazard_id: VehicleId, env: &PerformanceEnvelope) -> f64 {
    let track = world.track();
    let line = world.racing_line().unwrap();
    let trajectory = line.trajectory();
    let veh = &world.vehicles()[hazard_id.0];
    let v = veh.vehicle.state().forward_speed().abs();
    let s_hz = track.wrap_s(veh.coord.s);
    let kappa = trajectory.curvature_at(s_hz);
    let a_tyre = env.tyre_brake_decel(v, 0.0, 1.0, v * v * kappa.abs());
    let a_full = env.max_brake_decel;
    if a_tyre < a_full {
        (HZ_BRAKE_UTIL * a_tyre / a_full).clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// Q2 裁定 3（是正 F）: 実現した衝突配置の判定に使う `d_h`（基準線からのハザードの
/// 実横位置）と `reach`（ハザードの向きを考慮した占有幅の半分）。
fn realized_d_h_reach(
    track: &Track,
    trajectory: &sim_line::Trajectory,
    hz_s: f64,
    hz_t: f64,
    hz_forward: sim_math::Vec3,
) -> (f64, f64) {
    let s_wrapped = track.wrap_s(hz_s);
    let d_h = hz_t - trajectory.t_at(s_wrapped);
    let tangent = track.frame_at(s_wrapped).tangent;
    let c = hz_forward.dot(tangent).abs().clamp(0.0, 1.0);
    let length = params().dimensions.length;
    let width = COLLISION_LATERAL_MAX_M;
    let reach = (1.0 - c * c).sqrt() * length * 0.5 + c * width * 0.5 + width * 0.5;
    (d_h, reach)
}

/// 地点 `loc_s` の跨ぎを、`sim_track::lap::detect_lap_crossing`（スタート/フィニッシュ
/// 専用）と同じ式で、任意の `s` を基準に判定する（原則 6: `signed_delta_s` による
/// 巻き戻し安全な比較。1 tick の移動量 `delta` の範囲では巻き直しを考えない）。
fn crossed_forward(track: &Track, loc_s: f64, prev_s: f64, new_s: f64) -> bool {
    let delta = track.signed_delta_s(prev_s, new_s);
    let rel_prev = track.signed_delta_s(loc_s, prev_s);
    let raw = rel_prev + delta;
    rel_prev < 0.0 && raw >= 0.0
}

fn beta_of(st: &sim_vehicle::VehicleState) -> f64 {
    let speed = st.forward_speed();
    if speed.abs() < 0.5 {
        0.0
    } else {
        let v_fwd = st.velocity.dot(st.forward());
        let v_right = st.velocity.dot(st.right());
        v_right.atan2(v_fwd.max(1e-3))
    }
}

struct EpisodeSpec {
    hazard_type: HazardType,
    location: usize,
    lateral: LateralLevel,
    approach: ApproachKind,
    seed: u64,
}

struct EpisodeResult {
    valid_onset: bool,
    onset_gap_s: f64,
    hazard_confirmed: bool, // スピン類型: 実際に |beta|>0.5 が起きたか（他は常に true）。
    secondary_incident: bool,
    secondary_contact: bool,
    secondary_spin: bool,
    secondary_off_limits: bool,
    blocked: bool,
    // Q3 裁定 4 報告項目。
    first_avoiding_v_minus_vcap: Option<f64>,
    max_brake_30: Option<f64>,
    avg_decel_30: Option<f64>,
    // Q2 裁定（是正 A・診断列）。
    v_approach_onset: f64,
    /// `v_profile` に対する比。物理上限との比較であり、N-0 のゲートではない
    /// （Q2 裁定 2・報告列のみ）。
    v_profile_ratio_onset: f64,
    hazard_speed_onset: f64,
    /// Q2 裁定 2（是正 1）: N-0 の参照速度（同じ接近車の単独フライング周回・同じ `s`）。
    v_ref_onset: f64,
    /// `v_approach_onset / v_ref_onset`。N-0 のゲートに使う（地点ごとの中央値 ≥ 0.85）。
    v_ref_ratio_onset: f64,
    /// Q2 裁定 2: onset 時、接近車自身が `laps_completed ≥ FLYING_LAPS` か（構造の確認）。
    approach_flying: bool,
    // Q2 裁定（診断列）: 接近車が窓内で初めて Following に入った tick（onset 基準）
    // とその時の車間 [m]。窓内の最小車間 [m]。
    first_following_tick_rel: Option<u64>,
    first_following_gap_m: Option<f64>,
    min_gap_m: f64,
    /// Q2 裁定（是正 C）: ハザード車の横オフセット目標 [m]（宣言値。報告の対照表にだけ使う）。
    lateral_offset_m: f64,
    /// Q2 裁定 3（是正 F・診断列）: 評価 tick でのハザードの基準線からの実横位置 [m]。
    d_h: f64,
    /// 評価 tick でのヨーを考慮した占有幅の半分 [m]。
    reach: f64,
    /// `|d_h| < reach`。非空虚性の分母はこれで決める（宣言値ではない）。
    realized_collision: bool,
    /// 評価 tick（onset 基準）。
    eval_tick_rel: u64,
    /// 評価 tick の種別: "arrival" / "incident" / "min_gap"。
    eval_kind: &'static str,
    /// 評価 tick でのハザードの速度 [m/s]。
    eval_hazard_speed: f64,
    /// Q2 裁定 4（是正 P）: `(tick_rel, d_h, p)` の毎 tick 記録（`onset+1..=window_end`）。
    /// `p(t) = |d_h(t)| < reach(t)`。`late_incursion` の判定に使う。
    p_trace: Vec<(u64, f64, bool)>,
    /// TASK-4-7c Step 0 (d): 接近車の毎 tick 履歴（tick_rel,brake,steer,throttle,yaw_rate,speed）。
    approach_hist: Vec<(u64, f64, f64, f64, f64, f64)>,
    /// TASK-4-7c Step 0 (d): 接近車が最初にスピンした tick_rel。
    first_spin_onset_rel: Option<u64>,
}

/// 1 エピソードを構成して走らせる。`avoidance` で有効/無効を切り替える。
/// 発進からハザード地点到達（フライング周回・是正 A）までの上限 [tick]（300 s）。
/// 較正・本走行の両方で使う。1 周 + `D_LEAD_M` を確実に走り切れる安全上限。
const MAX_LEAD_TICKS: u64 = 18_000;

/// 接近車の spawn 距離（ハザード車の spawn 点からの後方距離 [m]）を、
/// 実際にシミュレータで走らせて `T_ONSET` に収束させる（決定論的・シミュレーション
/// 結果を使うのはこの幾何較正だけで、ハザード発生後の評価には一切影響しない）。
/// 単純に「地点の `v_profile` 1 点」を使う素朴な式は、静止発進の加速遅れと
/// 経路上の速度分布の違いにより系統的に外れることが実測でわかった
/// （直線では遅れて長め・コーナーでは経路上の手前区間が速いぶん短めになる）。
///
/// Q2 裁定 2（是正 2）: RNG は本走行と同一（`Rng::from_seed(spec.seed)`）にする
/// （較正専用の固定 seed `0xCA11_B000` は廃止）。ハザード車が地点に到達できない
/// 較正走行は、gap を詰めて再試行せず `None` を返す（gap は到達に無関係であり、
/// 詰めて再試行すると同じ確率事象の再生を「毎回失敗」と誤認する）。
fn calibrate_gap_m(
    loc: &Location,
    approach_model: DriverModel,
    seed: u64,
    t_onset_target: f64,
) -> Option<f64> {
    let (hazard_spawn_s, v_p_loc) = {
        let world = world_with_line();
        let line = world.racing_line().unwrap();
        let track = world.track();
        let hazard_spawn_s = track.wrap_s(loc.s - D_LEAD_M);
        let v_p_loc = line.speed_profile().v_at(loc.s);
        (hazard_spawn_s, v_p_loc)
    };

    let mut gap_m = (v_p_loc * t_onset_target).max(20.0);
    for _ in 0..6 {
        let mut world = world_with_line();
        let (hazard_t0, approach_spawn_s, approach_t0) = {
            let line = world.racing_line().unwrap();
            let trajectory = line.trajectory();
            let track = world.track();
            let hazard_t0 = trajectory.t_at(hazard_spawn_s);
            let approach_spawn_s = track.wrap_s(hazard_spawn_s - gap_m);
            let approach_t0 = trajectory.t_at(approach_spawn_s);
            (hazard_t0, approach_spawn_s, approach_t0)
        };
        let race = Rng::from_seed(seed);
        let hazard_id = world
            .spawn_with_driver(
                params(),
                hazard_spawn_s,
                hazard_t0,
                DriverModel::balanced(),
                sim_core::rng::driver_rng(&race, VehicleId(0)),
            )
            .unwrap();
        let approach_id = world
            .spawn_with_driver(
                params(),
                approach_spawn_s,
                approach_t0,
                approach_model,
                sim_core::rng::driver_rng(&race, VehicleId(1)),
            )
            .unwrap();

        let mut reached = None;
        let mut t = 0u64;
        let mut prev_hazard_s = world.vehicles()[hazard_id.0].coord.s;
        while t < MAX_LEAD_TICKS {
            world.step_sim_tick();
            t += 1;
            let track = world.track();
            let hazard_s = world.vehicles()[hazard_id.0].coord.s;
            let laps = world.vehicles()[hazard_id.0].laps_completed;
            if laps >= FLYING_LAPS && crossed_forward(track, loc.s, prev_hazard_s, hazard_s) {
                reached = Some(t);
                break;
            }
            prev_hazard_s = hazard_s;
        }
        let Some(_) = reached else {
            // 較正走行でハザード車が地点に到達できなかった（低確率のオフトラック等）。
            // gap は到達に無関係なので詰めて再試行しない。このセルは無効とする。
            return None;
        };
        let track = world.track();
        let hazard_s = world.vehicles()[hazard_id.0].coord.s;
        let approach_s = world.vehicles()[approach_id.0].coord.s;
        let approach_speed = world.vehicles()[approach_id.0]
            .vehicle
            .state()
            .forward_speed();
        let measured_gap_s = if approach_speed > 0.5 {
            track.signed_delta_s(approach_s, hazard_s) / approach_speed
        } else {
            t_onset_target * 4.0 // 極端に遅ければ大きな誤差として扱い、詰める。
        };
        let error_s = t_onset_target - measured_gap_s;
        if error_s.abs() <= 0.05 {
            return Some(gap_m);
        }
        // 誤差 [s] を現在の接近速度で距離に換算して gap_m を補正する。
        gap_m = (gap_m + error_s * approach_speed.max(10.0)).max(20.0);
    }
    Some(gap_m)
}

/// Q2 裁定 2（是正 1）: N-0 の参照速度 `v_ref` を作るための単独接近車トレース。
/// ハザード車なし・本走行と同じ `approach_spawn_s`/RNG で単独走行させ、その車が
/// `laps_completed == FLYING_LAPS` の周（フライング周・地点の速度が定常する周）を
/// 走る間の `(s, forward_speed)` を記録する。この周は `s` がほぼ単調に増える
/// （ラップ境界の巻き直しは周の最後にしか起きない）ので、`s` でソート済みの
/// 列として扱い、`v_ref_at` は単純な区間線形補間でよい。
fn build_solo_trace(
    loc: &Location,
    approach_model: DriverModel,
    seed: u64,
    gap_m: f64,
) -> Vec<(f64, f64)> {
    let mut world = world_with_line();
    let (approach_spawn_s, approach_t0) = {
        let line = world.racing_line().unwrap();
        let trajectory = line.trajectory();
        let track = world.track();
        let hazard_spawn_s = track.wrap_s(loc.s - D_LEAD_M);
        let approach_spawn_s = track.wrap_s(hazard_spawn_s - gap_m);
        let approach_t0 = trajectory.t_at(approach_spawn_s);
        (approach_spawn_s, approach_t0)
    };
    let race = Rng::from_seed(seed);
    let approach_id = world
        .spawn_with_driver(
            params(),
            approach_spawn_s,
            approach_t0,
            approach_model,
            sim_core::rng::driver_rng(&race, VehicleId(1)),
        )
        .unwrap();

    let mut trace: Vec<(f64, f64)> = Vec::new();
    let mut t: u64 = 0;
    // 発進からフライング周を走り切るまでの十分な余裕（較正の 2 倍）。
    while t < MAX_LEAD_TICKS * 2 {
        world.step_sim_tick();
        t += 1;
        let laps = world.vehicles()[approach_id.0].laps_completed;
        if laps > FLYING_LAPS {
            break;
        }
        if laps == FLYING_LAPS {
            let s = world.vehicles()[approach_id.0].coord.s;
            let v = world.vehicles()[approach_id.0]
                .vehicle
                .state()
                .forward_speed();
            trace.push((s, v));
        }
    }
    trace
}

/// `build_solo_trace` の結果から、`s_on` における速度を区間線形補間で引く。
/// トレースが空、または範囲外なら最近傍の値を返す。
fn v_ref_at(trace: &[(f64, f64)], s_on: f64) -> f64 {
    if trace.is_empty() {
        return f64::NAN;
    }
    if s_on <= trace[0].0 {
        return trace[0].1;
    }
    if s_on >= trace[trace.len() - 1].0 {
        return trace[trace.len() - 1].1;
    }
    for i in 0..trace.len() - 1 {
        let (s0, v0) = trace[i];
        let (s1, v1) = trace[i + 1];
        if s_on >= s0 && s_on <= s1 {
            if (s1 - s0).abs() < 1e-9 {
                return v0;
            }
            let f = (s_on - s0) / (s1 - s0);
            return v0 + f * (v1 - v0);
        }
    }
    trace[trace.len() - 1].1
}

#[allow(clippy::too_many_arguments)]
fn run_episode(
    spec: &EpisodeSpec,
    t_onset_target: f64,
    avoidance: bool,
    gap_m: f64,
    solo_trace: &[(f64, f64)],
) -> EpisodeResult {
    let mut world = world_with_line();
    world.set_traffic_avoidance_enabled(avoidance);
    let loc = &LOCATIONS[spec.location];

    let (lateral_offset, hazard_spawn_s, approach_spawn_s, hazard_t0) = {
        let line = world.racing_line().unwrap();
        let trajectory = line.trajectory();
        let corridor = line.corridor();
        let track = world.track();

        let t_ref_at_loc = trajectory.t_at(loc.s);
        let (r_b, l_b) = corridor.limit_bounds(loc.s);
        let half_width = params().dimensions.width * 0.5;
        let far_edge = if loc.sign > 0.0 { l_b } else { r_b };
        let shoulder_t = far_edge - loc.sign * (half_width + 0.3);
        let lateral_offset = match spec.lateral {
            LateralLevel::OnLine => 0.0,
            LateralLevel::Partial => loc.sign * 1.5,
            LateralLevel::Shoulder => shoulder_t - t_ref_at_loc,
        };

        let hazard_spawn_s = track.wrap_s(loc.s - D_LEAD_M);
        let approach_spawn_s = track.wrap_s(hazard_spawn_s - gap_m);
        let hazard_t0 = trajectory.t_at(hazard_spawn_s);
        (lateral_offset, hazard_spawn_s, approach_spawn_s, hazard_t0)
    };

    let race = Rng::from_seed(spec.seed);
    let hazard_rng = sim_core::rng::driver_rng(&race, VehicleId(0));
    let hazard_id = world
        .spawn_with_driver(
            params(),
            hazard_spawn_s,
            hazard_t0,
            DriverModel::balanced(),
            hazard_rng,
        )
        .unwrap();
    world.set_lateral_offset_target(hazard_id, 0.0);

    let approach_model = match spec.approach {
        ApproachKind::Balanced => DriverModel::balanced(),
        ApproachKind::Varied => varied_models(VARIED_SEED, 1)[0],
    };
    let approach_t0 = world
        .racing_line()
        .unwrap()
        .trajectory()
        .t_at(approach_spawn_s);
    let approach_rng = sim_core::rng::driver_rng(&race, VehicleId(1));
    let approach_id = world
        .spawn_with_driver(
            params(),
            approach_spawn_s,
            approach_t0,
            approach_model,
            approach_rng,
        )
        .unwrap();
    assert_eq!(hazard_id, VehicleId(0));
    assert_eq!(approach_id, VehicleId(1));

    const WINDOW_TICKS: u64 = 1_200; // 20 s。
    const SPIN_CONFIRM_TICKS: u64 = 180; // 3 s: スピン起爆後、確認までの猶予。
    const SPIN_BURST_TICKS: u64 = 30; // 0.5 s: スピン誘発バーストの長さ。

    let mut onset_tick: Option<u64> = None;
    let mut hazard_confirmed = true; // スピン以外は常に true。
    let mut spin_started_at: Option<u64> = None;
    let mut frozen_steer = 0.0_f64;

    let dims = params().dimensions;

    // --- フェーズ 1: フライング周回で地点に到達するまで、通常の AI 走行
    //     （横オフセットの目標だけを是正 A のアーム条件で切り替える。他は上書きなし）。 ---
    let mut tick: u64 = 0;
    let mut prev_hazard_s = world.vehicles()[hazard_id.0].coord.s;
    let mut offset_armed = false;
    while tick < MAX_LEAD_TICKS {
        world.step_sim_tick();
        tick += 1;
        let hazard_s = world.vehicles()[hazard_id.0].coord.s;
        let laps = world.vehicles()[hazard_id.0].laps_completed;

        if !offset_armed && laps >= FLYING_LAPS {
            let remaining = world.track().signed_delta_s(hazard_s, loc.s);
            if remaining <= OFFSET_ARM_M {
                world.set_lateral_offset_target(hazard_id, lateral_offset);
                offset_armed = true;
            }
        }

        let track = world.track();
        if laps >= FLYING_LAPS && crossed_forward(track, loc.s, prev_hazard_s, hazard_s) {
            onset_tick = Some(tick);
            frozen_steer = world
                .driver(hazard_id)
                .map(|d| d.last_input().steer)
                .unwrap_or(0.0);
            break;
        }
        prev_hazard_s = hazard_s;
    }

    let Some(onset) = onset_tick else {
        return EpisodeResult {
            valid_onset: false,
            onset_gap_s: f64::NAN,
            hazard_confirmed: false,
            secondary_incident: false,
            secondary_contact: false,
            secondary_spin: false,
            secondary_off_limits: false,
            blocked: false,
            first_avoiding_v_minus_vcap: None,
            max_brake_30: None,
            avg_decel_30: None,
            v_approach_onset: f64::NAN,
            v_profile_ratio_onset: f64::NAN,
            hazard_speed_onset: f64::NAN,
            v_ref_onset: f64::NAN,
            v_ref_ratio_onset: f64::NAN,
            approach_flying: false,
            first_following_tick_rel: None,
            first_following_gap_m: None,
            min_gap_m: f64::NAN,
            lateral_offset_m: lateral_offset,
            d_h: f64::NAN,
            reach: f64::NAN,
            realized_collision: false,
            eval_tick_rel: 0,
            eval_kind: "none",
            eval_hazard_speed: f64::NAN,
            p_trace: Vec::new(),
            approach_hist: Vec::new(),
            first_spin_onset_rel: None,
        };
    };

    // オンセット時の車間時間。
    let track = world.track();
    let hazard_s0 = world.vehicles()[hazard_id.0].coord.s;
    let approach_s0 = world.vehicles()[approach_id.0].coord.s;
    let approach_laps_at_onset = world.vehicles()[approach_id.0].laps_completed;
    let approach_speed0 = world.vehicles()[approach_id.0]
        .vehicle
        .state()
        .forward_speed();
    let gap_now = track.signed_delta_s(approach_s0, hazard_s0);
    let onset_gap_s = if approach_speed0 > 0.5 {
        gap_now / approach_speed0
    } else {
        f64::NAN
    };
    let valid_onset =
        onset_gap_s.is_finite() && (onset_gap_s - t_onset_target).abs() <= T_ONSET_TOLERANCE_S;

    // Q2 裁定（是正 A・診断列）: onset 時の速度実現度。
    let hazard_speed_onset = world.vehicles()[hazard_id.0]
        .vehicle
        .state()
        .forward_speed();
    let v_profile_at_approach_s = world
        .racing_line()
        .unwrap()
        .speed_profile()
        .v_at(track.wrap_s(approach_s0));
    let v_profile_ratio_onset = if v_profile_at_approach_s > 0.5 {
        approach_speed0 / v_profile_at_approach_s
    } else {
        f64::NAN
    };
    // Q2 裁定 2（是正 1）: N-0 の参照速度。同じ接近車の単独フライング周回における
    // 同じ `s` の速度と比較する（物理上限 `v_profile` ではない）。
    let v_ref_onset = v_ref_at(solo_trace, track.wrap_s(approach_s0));
    let v_ref_ratio_onset = if v_ref_onset > 0.5 {
        approach_speed0 / v_ref_onset
    } else {
        f64::NAN
    };
    let approach_flying = approach_laps_at_onset >= FLYING_LAPS;

    if spec.hazard_type == HazardType::Spin {
        hazard_confirmed = false;
    }

    // --- フェーズ 2: onset 以降、ハザード車を上書きしつつ観測窓を回す。 ---
    let mut secondary_incident = false;
    let mut secondary_contact = false;
    let mut secondary_spin = false;
    let mut secondary_off_limits = false;
    let mut blocked = false;
    let mut low_speed_run_ticks: u64 = 0;
    // TASK-4-7c Step 0 (d): 接近車の毎tick履歴（tick_rel,brake,steer,throttle,yaw_rate,speed）
    // と、最初にスピンした tick_rel。(b) と同じ T-12/T-other 分類に使う。
    let mut approach_hist: Vec<(u64, f64, f64, f64, f64, f64)> = Vec::new();
    let mut first_spin_onset_rel: Option<u64> = None;

    let mut first_avoiding_tick: Option<u64> = None;
    let mut first_avoiding_v_minus_vcap: Option<f64> = None;
    let mut first_following_tick_rel: Option<u64> = None;
    let mut first_following_gap_m: Option<f64> = None;
    let mut min_gap_m: f64 = f64::INFINITY;
    let mut brake_samples: Vec<f64> = Vec::new();
    let mut decel_samples: Vec<f64> = Vec::new();
    let mut prev_approach_speed = approach_speed0;
    // Q2 裁定 3（是正 E）: 停止・低速の制動上限に使う。
    let env = PerformanceEnvelope::from_params(&params());

    // Q2 裁定 3（是正 F・診断列）: 実現した衝突配置の評価 tick を追跡する。
    let mut arrival_snap: Option<(u64, f64, f64, f64)> = None; // (tick_rel, d_h, reach, hz_speed)
    let mut incident_snap: Option<(u64, f64, f64, f64)> = None;
    let mut min_gap_snap: (u64, f64, f64, f64) = (0, f64::NAN, f64::NAN, f64::NAN);
    let mut min_gap_abs_seen = f64::INFINITY;
    let mut had_incident_before = false;
    // Q2 裁定 4（是正 P）: 毎 tick の `(tick_rel, d_h, p)`。
    let mut p_trace: Vec<(u64, f64, bool)> = Vec::new();

    let window_end = onset + WINDOW_TICKS;
    let mut w_tick = onset;
    while w_tick < window_end + SPIN_BURST_TICKS.max(SPIN_CONFIRM_TICKS) {
        if w_tick >= window_end {
            // 追い越し判定で早期終了していなければ、窓の上限で打ち切る
            // （スピン確認猶予のぶんだけ余裕を見ているだけで、二次事故判定は
            // window_end までで確定させる）。
            if w_tick >= window_end {
                break;
            }
        }

        let ticks_since_onset = w_tick - onset;
        let hazard_override = match spec.hazard_type {
            HazardType::Stopped => Some(ControlInput {
                steer: line_hold_steer(&world, hazard_id, lateral_offset),
                throttle: 0.0,
                brake: hazard_brake_cap(&world, hazard_id, &env),
                clutch: 1.0,
                gear: 1,
                drs: false,
            }),
            HazardType::Spin => {
                if ticks_since_onset < SPIN_BURST_TICKS {
                    Some(ControlInput {
                        steer: 1.0,
                        throttle: 1.0,
                        brake: 0.0,
                        clutch: 0.0,
                        gear: world
                            .driver(hazard_id)
                            .map(|d| d.last_input().gear)
                            .unwrap_or(3),
                        drs: false,
                    })
                } else {
                    // Q2 裁定（是正 B）: バースト後、AI へは戻さず「両足」（フル
                    // ブレーキ・クラッチ）を窓の終わりまで保持する。スピンした
                    // 運転者の標準手順で、ハザードが窓の間持続する。
                    Some(ControlInput {
                        steer: frozen_steer,
                        throttle: 0.0,
                        brake: 1.0,
                        clutch: 1.0,
                        gear: 1,
                        drs: false,
                    })
                }
            }
            HazardType::Slow => {
                let hs = world.vehicles()[hazard_id.0].coord.s;
                let hs_wrapped = world.track().wrap_s(hs);
                let v_p_here = world
                    .racing_line()
                    .unwrap()
                    .speed_profile()
                    .v_at(hs_wrapped);
                let target_v = 0.3 * v_p_here;
                let cur_v = world.vehicles()[hazard_id.0]
                    .vehicle
                    .state()
                    .forward_speed();
                let err = target_v - cur_v;
                const K_P: f64 = 0.3;
                let (throttle, brake_raw) = if err > 0.0 {
                    ((K_P * err).clamp(0.0, 1.0), 0.0)
                } else {
                    (0.0, (-K_P * err).clamp(0.0, 1.0))
                };
                // Q2 裁定 3（是正 E）: P 制動がタイヤ限界を超えて飽和しないようにする。
                let brake = brake_raw.min(hazard_brake_cap(&world, hazard_id, &env));
                Some(ControlInput {
                    steer: line_hold_steer(&world, hazard_id, lateral_offset),
                    throttle,
                    brake,
                    clutch: 0.0,
                    gear: world
                        .driver(hazard_id)
                        .map(|d| d.last_input().gear)
                        .unwrap_or(3),
                    drs: false,
                })
            }
        };
        let overrides = vec![hazard_override, None];
        world.step_sim_tick_with_overrides(&overrides);
        w_tick += 1;

        let track = world.track();
        let hz = &world.vehicles()[hazard_id.0];
        let ap = &world.vehicles()[approach_id.0];

        if spec.hazard_type == HazardType::Spin && !hazard_confirmed {
            let beta = beta_of(hz.vehicle.state());
            if beta.abs() > 0.5 {
                hazard_confirmed = true;
                spin_started_at = Some(w_tick);
            }
        }
        let _ = spin_started_at;

        if w_tick > window_end {
            // スピン確認猶予のみを使っている領域: 二次事故判定はしない。
            continue;
        }

        // Q3 裁定 4 報告項目: 接近車が最初に Avoiding へ入った tick。
        if first_avoiding_tick.is_none() {
            if let Some(d) = world.driver(approach_id) {
                if d.intent().mode == DriverMode::Avoiding {
                    first_avoiding_tick = Some(w_tick);
                    let v_self = ap.vehicle.state().forward_speed();
                    first_avoiding_v_minus_vcap = d
                        .intent()
                        .avoidance
                        .and_then(|a| a.v_cap)
                        .map(|vc| v_self - vc);
                }
            }
        }
        // Q2 裁定（診断列）: 接近車が窓内で初めて Following に入った tick と車間。
        if first_following_tick_rel.is_none() {
            if let Some(d) = world.driver(approach_id) {
                if d.intent().mode == DriverMode::Following {
                    first_following_tick_rel = Some(w_tick - onset);
                    first_following_gap_m = Some(track.signed_delta_s(ap.coord.s, hz.coord.s));
                }
            }
        }
        if let Some(fa) = first_avoiding_tick {
            if w_tick < fa + 30 {
                if let Some(d) = world.driver(approach_id) {
                    brake_samples.push(d.last_input().brake);
                }
                let cur_speed = ap.vehicle.state().forward_speed();
                decel_samples.push((prev_approach_speed - cur_speed) / sim_core::SIM_DT);
            }
        }
        prev_approach_speed = ap.vehicle.state().forward_speed();

        // 窓内の最小車間 [m]（診断列）。
        let gap_now_m = track.signed_delta_s(ap.coord.s, hz.coord.s);
        if gap_now_m < min_gap_m {
            min_gap_m = gap_now_m;
        }

        // Q2 裁定 3（是正 F）: この tick の実現配置。評価 tick の選定に使う。
        {
            let tick_rel = w_tick - onset;
            let hz_forward = hz.vehicle.state().forward();
            let trajectory = world.racing_line().unwrap().trajectory();
            let (d_h_now, reach_now) =
                realized_d_h_reach(track, trajectory, hz.coord.s, hz.coord.t, hz_forward);
            let hz_speed_now = hz.vehicle.state().forward_speed();
            if gap_now_m.abs() < min_gap_abs_seen {
                min_gap_abs_seen = gap_now_m.abs();
                min_gap_snap = (tick_rel, d_h_now, reach_now, hz_speed_now);
            }
            if arrival_snap.is_none() && gap_now_m <= ARRIVAL_GAP_M {
                arrival_snap = Some((tick_rel, d_h_now, reach_now, hz_speed_now));
            }
            p_trace.push((tick_rel, d_h_now, d_h_now.abs() < reach_now));
        }

        // 二次事故: 接触・スピン・リミット逸脱のいずれか。
        let ap_obb = ContactObb::from_state(ap.vehicle.state(), &dims);
        let hz_obb = ContactObb::from_state(hz.vehicle.state(), &dims);
        if sat_depth(&ap_obb, &hz_obb).is_some() {
            secondary_incident = true;
            secondary_contact = true;
        }
        if beta_of(ap.vehicle.state()).abs() > 0.5 {
            secondary_incident = true;
            if !secondary_spin {
                first_spin_onset_rel = Some(w_tick - onset);
            }
            secondary_spin = true;
        }
        {
            let tick_rel = w_tick - onset;
            if let Some(d) = world.driver(approach_id) {
                let input = d.last_input();
                let st = ap.vehicle.state();
                approach_hist.push((
                    tick_rel,
                    input.brake,
                    input.steer,
                    input.throttle,
                    st.angular_velocity.y,
                    st.forward_speed(),
                ));
            }
        }
        if !track.is_within_limits(ap.coord) {
            secondary_incident = true;
            secondary_off_limits = true;
        }
        if secondary_incident && !had_incident_before {
            had_incident_before = true;
            let tick_rel = w_tick - onset;
            let hz_forward = hz.vehicle.state().forward();
            let trajectory = world.racing_line().unwrap().trajectory();
            let (d_h_now, reach_now) =
                realized_d_h_reach(track, trajectory, hz.coord.s, hz.coord.t, hz_forward);
            incident_snap = Some((
                tick_rel,
                d_h_now,
                reach_now,
                hz.vehicle.state().forward_speed(),
            ));
        }

        // blocked: v<1m/s が 5s 以上・ハザード車の 30m 以内後方。
        let ap_speed = ap.vehicle.state().forward_speed();
        let gap_to_hazard = track.signed_delta_s(ap.coord.s, hz.coord.s);
        if ap_speed < 1.0 && (0.0..=30.0).contains(&gap_to_hazard) {
            low_speed_run_ticks += 1;
        } else {
            low_speed_run_ticks = 0;
        }
        if low_speed_run_ticks >= 300 {
            blocked = true;
        }

        // 追い越し判定（+50m）で早期終了。
        if gap_to_hazard <= -50.0 {
            break;
        }
    }

    if spec.hazard_type != HazardType::Spin {
        hazard_confirmed = true;
    }

    let max_brake_30 = if brake_samples.is_empty() {
        None
    } else {
        Some(brake_samples.iter().cloned().fold(0.0, f64::max))
    };
    let avg_decel_30 = if decel_samples.is_empty() {
        None
    } else {
        Some(decel_samples.iter().sum::<f64>() / decel_samples.len() as f64)
    };

    // Q2 裁定 3（是正 F）: 評価 tick を決める。到達 or 事故のうち早い方。無ければ最小車間 tick。
    let (eval_tick_rel, d_h, reach, eval_hazard_speed, eval_kind) =
        match (arrival_snap, incident_snap) {
            (Some(a), Some(i)) if i.0 <= a.0 => (i.0, i.1, i.2, i.3, "incident"),
            (Some(a), _) => (a.0, a.1, a.2, a.3, "arrival"),
            (None, Some(i)) => (i.0, i.1, i.2, i.3, "incident"),
            (None, None) => (
                min_gap_snap.0,
                min_gap_snap.1,
                min_gap_snap.2,
                min_gap_snap.3,
                "min_gap",
            ),
        };
    let realized_collision = d_h.abs() < reach;

    EpisodeResult {
        valid_onset,
        onset_gap_s,
        hazard_confirmed,
        secondary_incident,
        secondary_contact,
        secondary_spin,
        secondary_off_limits,
        blocked,
        first_avoiding_v_minus_vcap,
        max_brake_30,
        avg_decel_30,
        v_approach_onset: approach_speed0,
        v_profile_ratio_onset,
        hazard_speed_onset,
        v_ref_onset,
        v_ref_ratio_onset,
        approach_flying,
        first_following_tick_rel,
        first_following_gap_m,
        min_gap_m,
        lateral_offset_m: lateral_offset,
        d_h,
        reach,
        realized_collision,
        eval_tick_rel,
        eval_kind,
        eval_hazard_speed,
        p_trace,
        approach_hist,
        first_spin_onset_rel,
    }
}

/// Q2 裁定 4（是正 P）: 判定区間 `I = [onset+30, eval_off]` の中で、`p(t) = |d_h(t)| <
/// reach(t)` が `false` から `true` へ変わる組があれば「遅延侵入」とする
/// （`res` は回避無効の行）。`I` の中で最初に `p` が `true` に戻った tick（onset 基準）と、
/// その前の `max|d_h|` を添える。
struct LateIncursionInfo {
    late: bool,
    return_tick_rel: Option<u64>,
    max_abs_d_h_before: f64,
}
fn detect_late_incursion(off_res: &EpisodeResult) -> LateIncursionInfo {
    const I_START_TICKS: u64 = 30; // T_ONSET_TOLERANCE_S = 0.5s @ 60Hz.
    let hi = off_res.eval_tick_rel;
    let mut seen_false = false;
    let mut late = false;
    let mut return_tick_rel = None;
    let mut max_abs_d_h_before = 0.0_f64;
    for &(tick_rel, d_h, p) in &off_res.p_trace {
        if tick_rel < I_START_TICKS || tick_rel > hi {
            continue;
        }
        if late {
            break;
        }
        if !p {
            seen_false = true;
            if d_h.abs() > max_abs_d_h_before {
                max_abs_d_h_before = d_h.abs();
            }
        } else if seen_false {
            late = true;
            return_tick_rel = Some(tick_rel);
        }
    }
    LateIncursionInfo {
        late,
        return_tick_rel,
        max_abs_d_h_before,
    }
}

fn all_specs() -> Vec<EpisodeSpec> {
    let mut v = Vec::with_capacity(108);
    for &hazard_type in &HAZARD_TYPES {
        for loc in 0..LOCATIONS.len() {
            for &lateral in &LATERAL_LEVELS {
                for &approach in &APPROACH_KINDS {
                    for &seed in &SEEDS {
                        v.push(EpisodeSpec {
                            hazard_type,
                            location: loc,
                            lateral,
                            approach,
                            seed,
                        });
                    }
                }
            }
        }
    }
    v
}

/// Q2 裁定 2（是正 2）: 較正結果と、その較正で使った接近車の単独フライング周トレース
/// （N-0 の `v_ref` に使う）を 1 セルにまとめる。ハザード車が地点に到達できなければ
/// `gap_m = None`（`trace` は空）。
struct CalibCell {
    gap_m: Option<f64>,
    solo_trace: Vec<(f64, f64)>,
}

/// 地点 x 接近側モデル x seed の組ごとに較正する（`T_ONSET` 値ごと・計 12 セル）。
/// ハザード類型には依存しない（ハザード車の onset 前挙動は常に `balanced()` で、
/// 接近車の onset 前挙動だけが `approach`/`seed` に依存するため）。
fn build_gap_cache(
    t_onset_target: f64,
) -> std::collections::HashMap<(usize, bool, u64), CalibCell> {
    let mut cache = std::collections::HashMap::new();
    for (loc_idx, loc) in LOCATIONS.iter().enumerate() {
        for &approach in &APPROACH_KINDS {
            let model = match approach {
                ApproachKind::Balanced => DriverModel::balanced(),
                ApproachKind::Varied => varied_models(VARIED_SEED, 1)[0],
            };
            let is_varied = approach == ApproachKind::Varied;
            for &seed in &SEEDS {
                let gap_m = calibrate_gap_m(loc, model, seed, t_onset_target);
                eprintln!(
                    "S08 calibration: loc={} approach={:?} seed={seed} t_onset={t_onset_target:.1} -> gap_m={:?}",
                    loc.name, approach, gap_m
                );
                let solo_trace = match gap_m {
                    Some(g) => build_solo_trace(loc, model, seed, g),
                    None => Vec::new(),
                };
                cache.insert((loc_idx, is_varied, seed), CalibCell { gap_m, solo_trace });
            }
        }
    }
    cache
}

fn calib_for<'a>(
    cache: &'a std::collections::HashMap<(usize, bool, u64), CalibCell>,
    spec: &EpisodeSpec,
) -> &'a CalibCell {
    let is_varied = spec.approach == ApproachKind::Varied;
    cache
        .get(&(spec.location, is_varied, spec.seed))
        .expect("gap cache must be fully populated")
}

/// 較正セルが無効（ハザード車が地点に到達できなかった）なら `INVALID
/// reason=hazard_not_reached` を出して `None` を返す。有効ならエピソードを走らせ、
/// 診断行を出して `Some` を返す。
fn run_or_invalid(
    spec: &EpisodeSpec,
    t_onset_target: f64,
    avoidance: bool,
    cache: &std::collections::HashMap<(usize, bool, u64), CalibCell>,
    label: &str,
) -> Option<EpisodeResult> {
    let cell = calib_for(cache, spec);
    let Some(gap_m) = cell.gap_m else {
        print_invalid_hazard_not_reached(label, spec);
        return None;
    };
    let res = run_episode(spec, t_onset_target, avoidance, gap_m, &cell.solo_trace);
    print_episode_row(label, spec, &res);
    Some(res)
}

fn type_name_of(hazard_type: HazardType) -> &'static str {
    match hazard_type {
        HazardType::Stopped => "stopped",
        HazardType::Spin => "spin",
        HazardType::Slow => "slow",
    }
}

#[allow(clippy::too_many_arguments)]
fn print_episode_row(avoidance_label: &str, spec: &EpisodeSpec, res: &EpisodeResult) {
    if !res.valid_onset || !res.hazard_confirmed {
        eprintln!(
            "S08 INVALID avoidance={avoidance_label} type={} loc={} lateral={:?} approach={:?} \
             seed={} onset_gap_s={:.2} confirmed={} valid_onset={}",
            type_name_of(spec.hazard_type),
            LOCATIONS[spec.location].name,
            spec.lateral,
            spec.approach,
            spec.seed,
            res.onset_gap_s,
            res.hazard_confirmed,
            res.valid_onset,
        );
        return;
    }
    eprintln!(
        "S08 avoidance={avoidance_label} type={} loc={} lateral={:?} approach={:?} seed={} \
         onset_gap_s={:.2} v_approach={:.1} v_profile_ratio={:.2} v_ref={:.1} v_ref_ratio={:.2} \
         approach_flying={} v_hazard={:.1} secondary={} (contact={} spin={} off_limits={}) \
         blocked={} v-vcap={:?} max_brake30={:?} avg_decel30={:?} first_following=({:?},{:?}) \
         min_gap_m={:.1} d_h={:.2} reach={:.2} realized_collision={} eval=({},{}) \
         eval_hazard_speed={:.1} declared_lateral_offset_m={:.2}",
        type_name_of(spec.hazard_type),
        LOCATIONS[spec.location].name,
        spec.lateral,
        spec.approach,
        spec.seed,
        res.onset_gap_s,
        res.v_approach_onset,
        res.v_profile_ratio_onset,
        res.v_ref_onset,
        res.v_ref_ratio_onset,
        res.approach_flying,
        res.hazard_speed_onset,
        res.secondary_incident,
        res.secondary_contact,
        res.secondary_spin,
        res.secondary_off_limits,
        res.blocked,
        res.first_avoiding_v_minus_vcap,
        res.max_brake_30,
        res.avg_decel_30,
        res.first_following_tick_rel,
        res.first_following_gap_m,
        res.min_gap_m,
        res.d_h,
        res.reach,
        res.realized_collision,
        res.eval_tick_rel,
        res.eval_kind,
        res.eval_hazard_speed,
        res.lateral_offset_m,
    );
}

fn print_invalid_hazard_not_reached(avoidance_label: &str, spec: &EpisodeSpec) {
    eprintln!(
        "S08 INVALID avoidance={avoidance_label} type={} loc={} lateral={:?} approach={:?} \
         seed={} reason=hazard_not_reached",
        type_name_of(spec.hazard_type),
        LOCATIONS[spec.location].name,
        spec.lateral,
        spec.approach,
        spec.seed,
    );
}

fn median(mut xs: Vec<f64>) -> f64 {
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    if xs.is_empty() {
        return f64::NAN;
    }
    let n = xs.len();
    if n % 2 == 1 {
        xs[n / 2]
    } else {
        (xs[n / 2 - 1] + xs[n / 2]) / 2.0
    }
}

/// TASK-4-7b Q2 — S-08 108 エピソード（回避有効・`T_ONSET=4.0s`）+ 報告用
/// `T_ONSET=2.0s` 行列 + 回避無効での非空虚性確認（Q2 裁定: 回避無効を先に実行し、
/// 非空虚性の `assert` を回避有効の計測より前に置く）。
#[test]
#[ignore = "long-running: TASK-4-7b Q2 S-08 matrix (108 episodes x several variants). Run explicitly and record results."]
fn t_core_task4_7_s08_matrix() {
    let specs = all_specs();
    assert_eq!(
        specs.len(),
        108,
        "S-08 matrix must have 3x3x3x2x2=108 episodes"
    );

    let gap_cache_4s = build_gap_cache(T_ONSET_MAIN_S);
    let gap_cache_2s = build_gap_cache(T_ONSET_REPORT_S);

    // --- 非空虚性: 回避無効・T_ONSET=4.0s（Q2 裁定: 先に実行する）。
    //     Q2 裁定 3（是正 F）: 分母は「実現した衝突配置」（宣言の横位置は問わない）。 ---
    let mut valid_off = 0usize;
    let mut secondary_off = 0usize;
    let mut realized_total = 0usize;
    // TASK-4-7c Step 2 監査（Opus 裁定 3）: N-2 非空虚性の分子は「二次事故 または
    // blocked」に改めた。F-1 の後、回避無効の stopped 型はほとんど追突ではなく
    // 停止（blocked）になる——回避有効のゲートが測る不利益（二次事故 ≤10%・
    // blocked ≤10%）の和で、回避無効側の非空虚性を判定する。分母・閾値
    // （全体50%/類型ごと30%）・N-0・N-3・回避有効の主ゲートは変えていない。
    let mut realized_secondary = 0usize; // 新定義（N-2 のゲートに使う）: 二次事故 || blocked
    let mut realized_secondary_only = 0usize; // 旧定義（報告専用）: 二次事故のみ
    let mut realized_blocked_only = 0usize; // 報告専用: blocked のみ（二次事故ではない）
    let mut realized_both = 0usize; // 報告専用: 二次事故かつ blocked
    let mut by_type_realized_total: std::collections::HashMap<&'static str, usize> =
        std::collections::HashMap::new();
    let mut by_type_realized_secondary: std::collections::HashMap<&'static str, usize> =
        std::collections::HashMap::new();
    let mut by_type_d_h: std::collections::HashMap<&'static str, Vec<f64>> =
        std::collections::HashMap::new();
    // 宣言の横位置 × 実現した衝突配置の対照表（報告のみ）。
    let mut cross_table: std::collections::HashMap<(LateralLevel, bool), usize> =
        std::collections::HashMap::new();
    let mut ratio_by_loc: Vec<Vec<f64>> = vec![Vec::new(); LOCATIONS.len()];
    let mut approach_not_flying = 0usize;
    // 自己点検（是正 3・点検 6）: 回避無効・straight・OnLine の 4 件の |d_h|。
    let mut self_check_d_h: Vec<(HazardType, f64)> = Vec::new();
    // Q2 裁定 4（是正 P）: spec ごとの遅延侵入判定（回避無効の行で決める）。
    // 回避有効側（同じ spec）にもそのまま引き継ぐ。無効/未到達の spec は `None`。
    let mut late_map: Vec<Option<LateIncursionInfo>> = (0..specs.len()).map(|_| None).collect();
    // 旧定義（遅延侵入を無効にしない）の対照集計 — 是正 P 自己点検用。
    let mut late_incursion_low_speed_corner_braking = 0usize; // 期待 16。
    let mut late_incursion_straight = 0usize; // 期待 0。
                                              // Q2 裁定 4（是正 P・新 N-3）: 直線の宣言衝突配置 16 件（非スピン x OnLine/Partial x
                                              // 接近 2 x seed 2）が全件とも有効かつ実現した衝突配置か。`(spec説明, ok)`。
    let mut straight_declared_collision_check: Vec<(String, bool)> = Vec::new();

    for (spec_idx, spec) in specs.iter().enumerate() {
        let Some(res) = run_or_invalid(spec, T_ONSET_MAIN_S, false, &gap_cache_4s, "off") else {
            if spec.location == 0
                && spec.hazard_type != HazardType::Spin
                && (spec.lateral == LateralLevel::OnLine || spec.lateral == LateralLevel::Partial)
            {
                straight_declared_collision_check.push((
                    format!(
                        "type={} lateral={:?} approach={:?} seed={} (INVALID: hazard_not_reached)",
                        type_name_of(spec.hazard_type),
                        spec.lateral,
                        spec.approach,
                        spec.seed
                    ),
                    false,
                ));
            }
            continue;
        };
        if spec.location == 0
            && spec.hazard_type != HazardType::Spin
            && (spec.lateral == LateralLevel::OnLine || spec.lateral == LateralLevel::Partial)
        {
            let ok = res.valid_onset && res.hazard_confirmed && res.realized_collision;
            straight_declared_collision_check.push((
                format!(
                    "type={} lateral={:?} approach={:?} seed={} valid_onset={} \
                     hazard_confirmed={} realized_collision={}",
                    type_name_of(spec.hazard_type),
                    spec.lateral,
                    spec.approach,
                    spec.seed,
                    res.valid_onset,
                    res.hazard_confirmed,
                    res.realized_collision,
                ),
                ok,
            ));
        }
        if !res.valid_onset || !res.hazard_confirmed {
            continue;
        }
        if res.v_ref_ratio_onset.is_finite() {
            ratio_by_loc[spec.location].push(res.v_ref_ratio_onset);
        }
        if !res.approach_flying {
            approach_not_flying += 1;
        }

        let li = detect_late_incursion(&res);
        eprintln!(
            "S08 late-incursion-check avoidance=off type={} loc={} lateral={:?} approach={:?} \
             seed={} late={} return_tick_rel={:?} max_abs_d_h_before={:.2} eval_tick_rel={} \
             eval_kind={}",
            type_name_of(spec.hazard_type),
            LOCATIONS[spec.location].name,
            spec.lateral,
            spec.approach,
            spec.seed,
            li.late,
            li.return_tick_rel,
            li.max_abs_d_h_before,
            res.eval_tick_rel,
            res.eval_kind,
        );
        if li.late {
            // 是正 P 自己点検の母集団（Q2 裁定 4 所見 3・「低速の braking/corner の
            // 16 件」= HazardType::Slow のみ・OnLine/Partial（Shoulder 除く）・
            // 地点 braking(1)/corner(2) = 1 型 x 2 地点 x 2 横位置 x 接近 2 x seed 2
            // = 16 spec）。実測で確認済み（初版は誤って Stopped を含め OnLine のみに
            // 絞っていたため 8 と出た。プール定義そのものの訂正であり、late_map/
            // ゲート判定には影響しない）。
            if spec.hazard_type == HazardType::Slow
                && (spec.location == 1 || spec.location == 2)
                && (spec.lateral == LateralLevel::OnLine || spec.lateral == LateralLevel::Partial)
            {
                late_incursion_low_speed_corner_braking += 1;
            }
            if spec.location == 0 {
                late_incursion_straight += 1;
            }
        }
        let is_late = li.late;
        late_map[spec_idx] = Some(li);
        if is_late {
            // 遅延侵入は Q2 ゲート・非空虚性の両方で無効（是正 P）。旧定義の集計には
            // 使わない（別途 `by_type_secondary`/`secondary` の「旧定義」欄で計算する）。
            continue;
        }

        valid_off += 1;
        if res.secondary_incident {
            secondary_off += 1;
        }
        *cross_table
            .entry((spec.lateral, res.realized_collision))
            .or_insert(0) += 1;
        by_type_d_h
            .entry(type_name_of(spec.hazard_type))
            .or_default()
            .push(res.d_h);
        if spec.location == 0
            && spec.lateral == LateralLevel::OnLine
            && spec.hazard_type != HazardType::Spin
        {
            self_check_d_h.push((spec.hazard_type, res.d_h));
        }
        if res.realized_collision {
            realized_total += 1;
            *by_type_realized_total
                .entry(type_name_of(spec.hazard_type))
                .or_insert(0) += 1;
            if res.secondary_incident {
                realized_secondary_only += 1;
            }
            if res.blocked {
                if res.secondary_incident {
                    realized_both += 1;
                } else {
                    realized_blocked_only += 1;
                }
            }
            if res.secondary_incident || res.blocked {
                realized_secondary += 1;
                *by_type_realized_secondary
                    .entry(type_name_of(spec.hazard_type))
                    .or_insert(0) += 1;
            }
        }
    }

    // --- 自己点検（Q2 裁定 4・是正 P）: 低速 braking/corner の 16 spec が全件遅延侵入、
    //     straight の spec は 0 件のはず。停止しない（差があれば数値を報告する）。 ---
    eprintln!(
        "S08 self-check late-incursion: low-speed braking/corner={} (expect 16) \
         straight={} (expect 0)",
        late_incursion_low_speed_corner_braking, late_incursion_straight
    );

    // --- 自己点検（裁定 3・点検 6）: straight/OnLine で |d_h| ≤ 0.5 m を確かめる。
    //     停止しない（実装の欠陥が見つかれば直して再実行する）。 ---
    for (ty, d_h) in &self_check_d_h {
        eprintln!(
            "S08 self-check straight/OnLine type={:?} |d_h|={:.3} (expect <= 0.5)",
            ty,
            d_h.abs()
        );
    }

    // --- 対照表（報告のみ）: 宣言の横位置 × 実現した衝突配置。 ---
    for lateral in &LATERAL_LEVELS {
        let hit = cross_table.get(&(*lateral, true)).copied().unwrap_or(0);
        let miss = cross_table.get(&(*lateral, false)).copied().unwrap_or(0);
        eprintln!(
            "S08 declared-vs-realized lateral={:?} realized_collision={} not_realized={}",
            lateral, hit, miss
        );
    }
    for &hazard_type in &HAZARD_TYPES {
        let ty = type_name_of(hazard_type);
        let n = by_type_realized_total.get(ty).copied().unwrap_or(0);
        if n == 0 {
            if let Some(d_hs) = by_type_d_h.get(ty) {
                let mut sorted = d_hs.clone();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                eprintln!(
                    "S08 by-type {ty} has 0 realized-collision episodes (not applicable). \
                     d_h distribution: min={:?} median={:.2} max={:?}",
                    sorted.first(),
                    median(sorted.clone()),
                    sorted.last(),
                );
            }
        }
    }

    // --- N-0: 是正 A（フライング周回）が地点の速度を実現しているかの確認。
    //     Q2 裁定 2（是正 1）: 基準は `v_profile`（物理上限）ではなく、同じ接近車の
    //     単独フライング周回の速度 `v_ref`。 ---
    let mut speed_realized = true;
    for (loc_idx, loc) in LOCATIONS.iter().enumerate() {
        let m = median(ratio_by_loc[loc_idx].clone());
        eprintln!(
            "S08 N-0 speed-realization loc={} median(v_approach/v_ref)={:.3} n={}",
            loc.name,
            m,
            ratio_by_loc[loc_idx].len()
        );
        if m.is_nan() || m < ONSET_REALIZATION_MIN_RATIO {
            speed_realized = false;
        }
    }
    eprintln!("S08 N-0 approach_not_flying_at_onset={approach_not_flying}");
    assert!(
        speed_realized && approach_not_flying == 0,
        "S08 N-0 違反: 是正 A（フライング周回）後も、いずれかの地点で onset 時の \
         v_approach/v_ref 中央値が {:.2} 未満、または接近車自身が onset 時にまだ \
         フライング周に達していないエピソードがある（{approach_not_flying} 件）。\
         ハーネスの欠陥として停止し、Architect へ返すこと。",
        ONSET_REALIZATION_MIN_RATIO
    );

    let secondary_rate_off = secondary_off as f64 / valid_off.max(1) as f64;
    let secondary_rate_realized = realized_secondary as f64 / realized_total.max(1) as f64;
    let secondary_rate_realized_old = realized_secondary_only as f64 / realized_total.max(1) as f64;
    eprintln!(
        "S08 SUMMARY (avoidance=OFF, all lateral, reference only): valid={valid_off} \
         secondary={secondary_off} ({:.1}%)",
        secondary_rate_off * 100.0
    );
    eprintln!(
        "S08 SUMMARY (avoidance=OFF, realized collision-config only, non-emptiness \
         denominator, new definition=secondary||blocked): n={realized_total} \
         numerator={realized_secondary} ({:.1}%)",
        secondary_rate_realized * 100.0
    );
    eprintln!(
        "S08 SUMMARY (avoidance=OFF, realized) breakdown: secondary_only={realized_secondary_only} \
         blocked_only={realized_blocked_only} both={realized_both} \
         (old definition=secondary_only rate={:.1}%)",
        secondary_rate_realized_old * 100.0
    );
    let mut per_type_ok = true;
    for &hazard_type in &HAZARD_TYPES {
        let ty = type_name_of(hazard_type);
        let n = by_type_realized_total.get(ty).copied().unwrap_or(0);
        let sec = by_type_realized_secondary.get(ty).copied().unwrap_or(0);
        if n == 0 {
            eprintln!("S08 SUMMARY (avoidance=OFF, realized) by-type {ty}: n=0 not_applicable");
            continue;
        }
        let rate = sec as f64 / n as f64;
        eprintln!(
            "S08 SUMMARY (avoidance=OFF, realized) by-type {ty}: n={n} secondary={sec} \
             rate={:.1}%",
            rate * 100.0
        );
        if rate < 0.30 {
            per_type_ok = false;
        }
    }

    // --- N-3（Q2 裁定 4 で置換）: 直線の宣言衝突配置 16 件（非スピン x OnLine/Partial x
    //     接近 2 x seed 2）が全件とも有効かつ実現した衝突配置であること。曲率区間の
    //     衝突配置が実現しないこと（F-4-7-11）を前提に、被覆を直線だけに絞る。 ---
    eprintln!(
        "S08 N-3 straight declared-collision pool: n={} (expect 16)",
        straight_declared_collision_check.len()
    );
    for (desc, ok) in &straight_declared_collision_check {
        eprintln!("S08 N-3 straight declared-collision spec: {desc} ok={ok}");
    }
    let n3_all_ok = straight_declared_collision_check.len() == 16
        && straight_declared_collision_check.iter().all(|(_, ok)| *ok);
    assert!(
        n3_all_ok,
        "S08 N-3 違反（Q2 裁定 4）: 直線の宣言衝突配置 16 件のうち、有効かつ実現した衝突配置で \
         なかったものがある（一覧は上記 eprintln）。ハーネスの欠陥として停止し、Architect へ \
         返すこと。"
    );

    // --- N-1 / N-2: 非空虚性（実現した衝突配置が分母。50%/30% は不変）。
    //     TASK-4-7c Step 2 監査（Opus 裁定 3）: F-1 の後、回避無効の stopped 型は
    //     追突ではなく停止（blocked）になる。回避有効のゲートが測る不利益
    //     （二次事故・blocked）の和で非空虚性を判定する——分母・閾値は変えていない。 ---
    assert!(
        secondary_rate_realized >= 0.50 && per_type_ok,
        "S08 N-2 非空虚性違反: 回避無効・実現した衝突配置での「二次事故または blocked」率が \
         全体 50% 未満、または分母 1 件以上の類型で 30% 未満（全体={:.1}% n={realized_total}・\
         旧定義=二次事故のみでは {:.1}%）。ハーネス・定義・閾値には触れず停止し、Architect へ \
         返すこと。",
        secondary_rate_realized * 100.0,
        secondary_rate_realized_old * 100.0
    );

    // --- N-1 が成立: 回避有効の計測とゲートへ進む。 ---
    // --- 主行列: 回避有効・T_ONSET=4.0s（ゲート・路肩を含む 108 エピソード全体）。
    //     Q2 裁定 4（是正 P）: 遅延侵入 spec は本ゲート（新定義）から無効にする。
    //     旧定義（無効にしない）は自己点検用に併記する（期待 13/105）。 ---
    let mut total = 0usize;
    let mut total_valid = 0usize;
    let mut secondary = 0usize;
    let mut blocked_count = 0usize;
    let mut by_type_total: std::collections::HashMap<&'static str, usize> =
        std::collections::HashMap::new();
    let mut by_type_secondary: std::collections::HashMap<&'static str, usize> =
        std::collections::HashMap::new();
    let mut old_def_valid = 0usize;
    let mut old_def_secondary = 0usize;
    // 是正 L 自己点検（Q2 裁定 4 の 4）: M-L の 8 spec（location=braking のみ）。
    let m_l_specs: [(HazardType, LateralLevel, ApproachKind, u64); 8] = [
        (
            HazardType::Stopped,
            LateralLevel::OnLine,
            ApproachKind::Balanced,
            1,
        ),
        (
            HazardType::Stopped,
            LateralLevel::OnLine,
            ApproachKind::Varied,
            1,
        ),
        (
            HazardType::Stopped,
            LateralLevel::Partial,
            ApproachKind::Balanced,
            1,
        ),
        (
            HazardType::Stopped,
            LateralLevel::Partial,
            ApproachKind::Balanced,
            2,
        ),
        (
            HazardType::Stopped,
            LateralLevel::Partial,
            ApproachKind::Varied,
            2,
        ),
        (
            HazardType::Slow,
            LateralLevel::OnLine,
            ApproachKind::Balanced,
            1,
        ),
        (
            HazardType::Slow,
            LateralLevel::OnLine,
            ApproachKind::Varied,
            1,
        ),
        (
            HazardType::Slow,
            LateralLevel::Partial,
            ApproachKind::Balanced,
            2,
        ),
    ];
    let mut m_l_check: Vec<(String, bool)> = Vec::new();

    for (spec_idx, spec) in specs.iter().enumerate() {
        total += 1;
        let Some(res) = run_or_invalid(spec, T_ONSET_MAIN_S, true, &gap_cache_4s, "on") else {
            continue;
        };
        if !res.valid_onset || !res.hazard_confirmed {
            continue;
        }

        if spec.location == 1
            && m_l_specs.contains(&(spec.hazard_type, spec.lateral, spec.approach, spec.seed))
        {
            m_l_check.push((
                format!(
                    "type={} lateral={:?} approach={:?} seed={}",
                    type_name_of(spec.hazard_type),
                    spec.lateral,
                    spec.approach,
                    spec.seed
                ),
                res.secondary_incident,
            ));
        }

        // 旧定義（遅延侵入を無効にしない。自己点検・対照用のみ）。
        old_def_valid += 1;
        if res.secondary_incident {
            old_def_secondary += 1;
        }

        // 新定義（是正 P）: 同じ spec の回避無効行が遅延侵入なら、このゲートから無効。
        if late_map[spec_idx].as_ref().is_some_and(|li| li.late) {
            continue;
        }

        // 分母は「有効なエピソードだけ」にする（無効エピソードを分母に含めると
        // 類型別の率が過小に出る）。
        let type_name = type_name_of(spec.hazard_type);
        *by_type_total.entry(type_name).or_insert(0) += 1;
        total_valid += 1;
        if res.secondary_incident {
            secondary += 1;
            *by_type_secondary.entry(type_name).or_insert(0) += 1;
        }
        if res.blocked {
            blocked_count += 1;
        }
    }

    eprintln!(
        "S08 self-check 是正L old-definition (late incursion NOT excluded): valid={old_def_valid} \
         secondary={old_def_secondary} (expect 13/105)"
    );
    eprintln!("S08 self-check M-L 8 specs (expect all secondary_incident=false):");
    for (desc, sec) in &m_l_check {
        eprintln!("S08 self-check M-L spec: {desc} secondary_incident={sec}");
    }

    let secondary_rate = secondary as f64 / total_valid.max(1) as f64;
    let blocked_rate = blocked_count as f64 / total_valid.max(1) as f64;
    eprintln!(
        "S08 SUMMARY (avoidance=on, T_ONSET=4.0s, late-incursion excluded): total={total} \
         valid={total_valid} secondary={secondary} ({:.1}%) blocked={blocked_count} ({:.1}%)",
        secondary_rate * 100.0,
        blocked_rate * 100.0,
    );
    for (ty, n) in &by_type_total {
        let sec = by_type_secondary.get(ty).copied().unwrap_or(0);
        eprintln!(
            "S08 SUMMARY by-type {ty}: n={n} secondary={sec} rate={:.1}%",
            100.0 * sec as f64 / (*n).max(1) as f64
        );
    }

    // --- 報告のみ: T_ONSET=2.0s（回避有効。是正 A・B も同様に適用される）。 ---
    let mut secondary_2s = 0usize;
    let mut valid_2s = 0usize;
    for spec in &specs {
        let Some(res) = run_or_invalid(spec, T_ONSET_REPORT_S, true, &gap_cache_2s, "on_2s") else {
            continue;
        };
        if !res.valid_onset || !res.hazard_confirmed {
            continue;
        }
        valid_2s += 1;
        if res.secondary_incident {
            secondary_2s += 1;
        }
    }
    eprintln!(
        "S08 SUMMARY (avoidance=on, T_ONSET=2.0s, REPORT ONLY): valid={valid_2s} \
         secondary={secondary_2s} ({:.1}%)",
        100.0 * secondary_2s as f64 / valid_2s.max(1) as f64
    );

    // --- ゲート: blocked 10% 超で停止。 ---
    assert!(
        blocked_rate <= 0.10,
        "S08 blocked 違反: 回避有効での blocked 率が {:.1}%（>10%）。しきい値を調整せず \
         Architect へ返すこと。",
        blocked_rate * 100.0
    );

    // --- ゲート: 二次事故率 < 10%。 ---
    assert!(
        secondary_rate < 0.10,
        "S08 違反: 回避有効での二次事故率が {:.1}%（目標 <10%）。",
        secondary_rate * 100.0
    );
}

// ============================================================= TASK-4-7c Step 0 (d)
// Q2 の M-B 件（低速 braking/corner の遅延侵入プール・回避有効でスピンに至った件）に、
// `task4_7_q3_diag_b2_trace.rs` の (b) と同じ T-12/T-other 分類を適用する。
// 判断・修正はしない。既存の `run_episode`/`EpisodeSpec` は変えない
// （`approach_hist`/`first_spin_onset_rel` の追加のみ・上記参照）。

#[derive(Debug, PartialEq, Eq)]
enum Step0DClass {
    T12,
    TOther,
}

fn classify_step0d(hist: &[(u64, f64, f64, f64, f64, f64)], onset_rel: u64) -> Step0DClass {
    // hist の要素は (tick_rel, brake, steer, throttle, yaw_rate, speed)。
    let window: Vec<&(u64, f64, f64, f64, f64, f64)> = hist
        .iter()
        .filter(|r| r.0 < onset_rel && r.0 + 120 >= onset_rel)
        .collect();
    let mut longest_run = 0u32;
    let mut cur_run = 0u32;
    for r in &window {
        let (_, brake, steer, _, yaw_rate, speed) = **r;
        let ok = brake >= 0.3 && steer.abs() >= 0.5 && (speed * yaw_rate).abs() < 2.0;
        if ok {
            cur_run += 1;
            longest_run = longest_run.max(cur_run);
        } else {
            cur_run = 0;
        }
    }
    let max_throttle_40 = hist
        .iter()
        .filter(|r| r.0 < onset_rel && r.0 + 40 >= onset_rel)
        .map(|r| r.3)
        .fold(0.0_f64, f64::max);
    let mut countersteer_before = false;
    let mut prev_sign = 0.0_f64;
    for r in &window {
        let steer = r.2;
        if steer.abs() > 0.05 {
            let sign = steer.signum();
            if prev_sign != 0.0 && sign != prev_sign {
                countersteer_before = true;
            }
            prev_sign = sign;
        }
    }
    if longest_run >= 20 && max_throttle_40 >= 0.5 && !countersteer_before {
        Step0DClass::T12
    } else {
        Step0DClass::TOther
    }
}

#[test]
#[ignore = "diagnostic: TASK-4-7c Step 0 (d) — T-12/T-other classification for Q2's M-B late-incursion spins"]
fn t_diag_4_7c_step0_d_mb() {
    // M-B の母集団 = 低速(Slow)・{braking,corner}・{OnLine,Partial}・接近2・seed2 = 16 spec
    // （是正Pの遅延侵入プールと同一。Q2裁定7で確認済み）。回避有効で走らせ、
    // secondary_spin=true になったものを M-B 件として扱う。
    let specs: Vec<EpisodeSpec> = all_specs()
        .into_iter()
        .filter(|s| {
            s.hazard_type == HazardType::Slow
                && (s.location == 1 || s.location == 2)
                && (s.lateral == LateralLevel::OnLine || s.lateral == LateralLevel::Partial)
        })
        .collect();
    assert_eq!(specs.len(), 16, "M-B母集団は16 specのはず");

    let gap_cache = build_gap_cache(T_ONSET_MAIN_S);
    let mut n_mb = 0usize;
    let mut n_t12 = 0usize;
    for spec in &specs {
        let Some(res) = run_or_invalid(spec, T_ONSET_MAIN_S, true, &gap_cache, "on") else {
            continue;
        };
        if !res.valid_onset || !res.hazard_confirmed || !res.secondary_spin {
            continue;
        }
        n_mb += 1;
        let Some(onset_rel) = res.first_spin_onset_rel else {
            eprintln!(
                "STEP0(d) type={} loc={} lateral={:?} approach={:?} seed={}: secondary_spin=true \
                 だが first_spin_onset_rel が無い（データ欠陥・報告のみ）",
                type_name_of(spec.hazard_type),
                LOCATIONS[spec.location].name,
                spec.lateral,
                spec.approach,
                spec.seed
            );
            continue;
        };
        let class = classify_step0d(&res.approach_hist, onset_rel);
        if class == Step0DClass::T12 {
            n_t12 += 1;
        }
        eprintln!(
            "STEP0(d) type={} loc={} lateral={:?} approach={:?} seed={} onset_rel={} class={:?}",
            type_name_of(spec.hazard_type),
            LOCATIONS[spec.location].name,
            spec.lateral,
            spec.approach,
            spec.seed,
            onset_rel,
            class
        );
    }
    eprintln!(
        "STEP0(d) summary: M-B (secondary_spin=true among 16-spec pool) n={n_mb} T-12={n_t12} \
         T-other={}",
        n_mb - n_t12
    );
}

/// A-1（M-B 再現・2026-09-28）: 回避無効・`slow`・`straight`・`Partial`
/// （横にずれた低速車）の 4 件（接近側 2 モデル × seed 2 個）は、`min_gap_m≈4.1m`
/// で二次接触する（`perception.rs` の同一レーン判定が生の `t` を異なる `s` 位置の
/// まま比較しているため、レースラインが横に振れる区間でガードが外れる）。
/// `corner`/`Partial` でも同様に 4/4 が再現する（`min_gap_m≈4.75〜5.03m`）ことを
/// Opus の再評価（2026-09-29）で確認済み。
///
/// **是正は REJECTED（Opus 監査・2026-09-28・再評価 2026-09-29）**: トラジェクトリ
/// 基準オフセット化（`e = t - trajectory.t_at(s)`）を試したが、H′（12 seed ×
/// 回避有効/無効）の母集団評価で B2-4 が悪化し（Σb2_4: 0→520、seed 11 で
/// B2-1/2/3 すべて FAIL・完走 0/24）、代替のフレーム（V2）も同様に悪化した。
/// **再評価（2026-09-29）**: `decision.rs`/`driver.rs` 側だけで直す狭い代替案も
/// 検討したが、いずれも Following/F-1 が消費する gap の入力自体を広げるもので、
/// 却下された是正と同じレバーを場所だけ変えるだけと判定された。一方、**回避有効
/// （製品既定）では straight・corner の Partial 計 8/8 が二次接触ゼロ**であることを
/// 確認した——回避有効時は `PerceivedTraffic`（同一レーン判定なし・4-1/4-3 述語）
/// だけが働き、`perception.rs` のこのバグは経路に入らない。M-B は**回避無効
/// （回帰試験・比較用の構成）限定の既知の制約**として、持ち越し優先順から除外する。
/// 再オープン条件（TODO.md参照）: 回避有効で contact が出て、かつ (a) mode が
/// Following でないか F-1 の gap が None、(b) 前走車がトラジェクトリ座標系で
/// 同一レーン内、(c) いずれの 4-x ハザードも立っていない、の 3 条件がすべて成立
/// した場合のみ。詳細は `TODO.md`「## M-B / F-4-7-15 再評価」参照。本テストは
/// M-B（回避無効側）の再現を記録するだけの診断で、ゲートではない（数値を出すだけで
/// assert しない）。
#[test]
#[ignore = "known limitation: avoidance-OFF only (M-B/F-4-7-15); default avoidance-ON unaffected, see TODO"]
fn t_core_task4_7_s08_a1_mb_slow_partial_straight_reproducer() {
    let cache = build_gap_cache(T_ONSET_MAIN_S);
    let mut checked = 0usize;
    for &approach in &APPROACH_KINDS {
        for &seed in &SEEDS {
            let spec = EpisodeSpec {
                hazard_type: HazardType::Slow,
                location: 0, // "straight"
                lateral: LateralLevel::Partial,
                approach,
                seed,
            };
            let Some(res) = run_or_invalid(&spec, T_ONSET_MAIN_S, false, &cache, "off") else {
                eprintln!("A-1: approach={approach:?} seed={seed}: hazard not reached (INVALID)");
                continue;
            };
            eprintln!(
                "A-1: approach={approach:?} seed={seed} valid_onset={} hazard_confirmed={} \
                 secondary_contact={} min_gap_m={:.2}",
                res.valid_onset, res.hazard_confirmed, res.secondary_contact, res.min_gap_m,
            );
            checked += 1;
        }
    }
    eprintln!("A-1: checked {checked}/4 declared slow/Partial/straight cases");
}
