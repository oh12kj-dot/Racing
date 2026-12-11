//! TASK-2-10 の計測ジョブ。
//!
//! `PerformanceEnvelope::max_lat_accel`（`sim-line` が返す「定常旋回の横 G 容量」）と、
//! `sim-vehicle` の実車両が同じ条件の定常円旋回で実際に維持できる `a_lat` との乖離を
//! 計測し、`docs/phase-2-envelope-divergence.md` の乖離表を再現できるようにする。
//!
//! **これは修正タスクではない。** ここにある速度調整器（`throttle` のフィードバック）は
//! 計測器であって Driver AI ではない。`steer` は掃引中は定数で、横方向の閉ループ制御は
//! 一切書かない（=「開ループ定常旋回」）。`crates/sim-line/src/**` と `crates/sim-vehicle/**`
//! は一切変更しない（`TODO.md`「## TASK-2-10」Do Not Change 節）。

use sim_math::DetMath;
use sim_line::PerformanceEnvelope;
use sim_math::Vec3;
use sim_track::{load_track, Track};
use sim_vehicle::{
    ControlInput, FlatGround, Vehicle, VehicleParams, PHYSICS_DT,
};

const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");

fn track() -> Track {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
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

/// 静的つり合いの高さに置いた車両。`crates/sim-vehicle/tests/common/mod.rs::car` と同一の組み立て。
fn car(p: &VehicleParams, speed: f64) -> Vehicle {
    let h = p.mass.cg_height;
    Vehicle::new_with_velocity(
        p.clone(),
        Vec3::new(0.0, h, 0.0),
        0.0,
        Vec3::new(speed, 0.0, 0.0),
    )
    .expect("vehicle builds")
}

// --- M-1/M-2/M-3: 開ループ定常円旋回の掃引 ---------------------------------------------

const RUN_TICKS: usize = 240 * 12; // 12.0 s
const WINDOW_A_TICKS: usize = 240 * 2; // 評価窓: 最後の 2.0 s
const WINDOW_B_TICKS: usize = 240; // 直前窓: その手前 1.0 s
const WINDOW_A_START: usize = RUN_TICKS - WINDOW_A_TICKS; // 2400
const WINDOW_B_START: usize = WINDOW_A_START - WINDOW_B_TICKS; // 2160
const AIRBORNE_LIMIT_TICKS: u32 = 120; // 0.5 s

/// 評価窓 1 tick 分のスナップショット（ステップ後の状態から作る）。
#[derive(Clone, Copy)]
struct Sample {
    v: f64,
    yaw_rate: f64,
    beta: f64,
    recovered_steps: u64,
    all_grounded: bool,
    finite: bool,
    fz: [f64; 4], // FL, FR, RL, RR
    alpha_f: f64,
    alpha_r: f64,
    steer_angle_f: f64,
}

/// 車体系での前後・左右速度から車体スリップ角 `beta = atan2(v_lat, v_long)` を求める。
/// 車両ローカルは `+X` 前方・`+Z` 右（`CLAUDE.md` 座標系）。
fn beta_of(orientation: sim_math::Quat, velocity: Vec3) -> f64 {
    let body = orientation.inverse().rotate_vec3(velocity);
    body.z.datan2(body.x)
}

#[allow(dead_code)] // `Departed` の理由文字列はデバッグ用（`eprintln!` で読める）。
enum RunOutcome {
    Converged(Measurement),
    Unsteady,
    Departed(&'static str),
}

#[derive(Clone, Copy)]
struct Measurement {
    a_lat: f64,
    r: f64,
    beta: f64,
    alpha_f: f64,
    alpha_r: f64,
    fz: [f64; 4],
    steer_angle_f: f64,
}

fn mean(xs: &[f64]) -> f64 {
    xs.iter().sum::<f64>() / xs.len() as f64
}

/// 最小二乗直線の傾き（`x` は等間隔でなくてよい）。
fn least_squares_slope(xs: &[f64], ys: &[f64]) -> f64 {
    let n = xs.len() as f64;
    let mx = mean(xs);
    let my = mean(ys);
    let mut num = 0.0;
    let mut den = 0.0;
    for i in 0..xs.len() {
        num += (xs[i] - mx) * (ys[i] - my);
        den += (xs[i] - mx) * (xs[i] - mx);
    }
    if den.abs() < 1e-15 {
        return 0.0;
    }
    let _ = n;
    num / den
}

/// M-3: 与えられた窓が「定常」の条件 1〜5 をすべて満たすか。
fn window_ok(samples: &[Sample], v_target: f64, dt: f64) -> bool {
    if samples.is_empty() {
        return false;
    }
    // 1. 速度が目標から 0.5 m/s 以内。
    if !samples.iter().all(|s| (s.v - v_target).abs() <= 0.5) {
        return false;
    }
    // 2. ヨーレートの変動が平均の 2% 以内。
    let abs_yr: Vec<f64> = samples.iter().map(|s| s.yaw_rate.abs()).collect();
    let mean_abs_yr = mean(&abs_yr);
    if mean_abs_yr < 1.0e-6 {
        return false;
    }
    let max_yr = abs_yr.iter().cloned().fold(f64::MIN, f64::max);
    let min_yr = abs_yr.iter().cloned().fold(f64::MAX, f64::min);
    if (max_yr - min_yr) / mean_abs_yr > 0.02 {
        return false;
    }
    // 3. ヨーレートの窓内ドリフトが 0.02 rad/s^2 以内。
    let ts: Vec<f64> = (0..samples.len()).map(|i| i as f64 * dt).collect();
    if least_squares_slope(&ts, &abs_yr).abs() > 0.02 {
        return false;
    }
    // 4. 車体スリップ角が 0.30 rad 以内・振れ幅 0.02 rad 以内。
    let betas: Vec<f64> = samples.iter().map(|s| s.beta).collect();
    if !betas.iter().all(|b| b.abs() <= 0.30) {
        return false;
    }
    let max_b = betas.iter().cloned().fold(f64::MIN, f64::max);
    let min_b = betas.iter().cloned().fold(f64::MAX, f64::min);
    if max_b - min_b > 0.02 {
        return false;
    }
    // 5. 破綻回復なし・全輪接地・全量有限。
    let rs0 = samples[0].recovered_steps;
    if !samples.iter().all(|s| s.recovered_steps == rs0) {
        return false;
    }
    if !samples.iter().all(|s| s.all_grounded) {
        return false;
    }
    if !samples.iter().all(|s| s.finite) {
        return false;
    }
    true
}

/// M-1/M-2: 定速・定舵角の開ループ走行を 1 本行う。
fn run_one(p: &VehicleParams, v_target: f64, steer: f64) -> RunOutcome {
    let g = FlatGround::asphalt(0.0);
    let mut v = car(p, v_target);
    let mut throttle = 0.15_f64;
    let gear: i8 = if v_target < 24.0 { 3 } else { 4 };
    let mut airborne_run = [0u32; 4];
    let mut samples: Vec<Sample> = Vec::with_capacity(WINDOW_A_TICKS + WINDOW_B_TICKS);

    for i in 0..RUN_TICKS {
        let s = v.state();
        let speed = s.velocity.length();
        if speed < v_target * 0.6 {
            return RunOutcome::Departed("velocity collapsed below 0.6x target");
        }
        let beta = beta_of(s.orientation, s.velocity);
        if beta.abs() > 0.5 {
            return RunOutcome::Departed("spin (|beta| > 0.5 rad)");
        }
        if s.recovered_steps != 0 {
            return RunOutcome::Departed("recovered_steps != 0");
        }
        if !(s.velocity.x.is_finite()
            && s.velocity.y.is_finite()
            && s.velocity.z.is_finite()
            && s.angular_velocity.y.is_finite())
        {
            return RunOutcome::Departed("non-finite state");
        }
        for (wi, wheel) in s.wheels.iter().enumerate() {
            if wheel.grounded {
                airborne_run[wi] = 0;
            } else {
                airborne_run[wi] += 1;
                if airborne_run[wi] > AIRBORNE_LIMIT_TICKS {
                    return RunOutcome::Departed("wheel airborne > 0.5s");
                }
            }
        }

        throttle = (throttle + (v_target - speed) * 1.5 * PHYSICS_DT).clamp(0.0, 1.0);
        v.step(
            &ControlInput {
                steer,
                throttle,
                gear,
                ..Default::default()
            },
            &g,
            &[],
            PHYSICS_DT,
        );

        if i >= WINDOW_B_START {
            let s2 = v.state();
            let speed2 = s2.velocity.length();
            let beta2 = beta_of(s2.orientation, s2.velocity);
            let finite = s2.velocity.x.is_finite()
                && s2.velocity.y.is_finite()
                && s2.velocity.z.is_finite()
                && s2.angular_velocity.y.is_finite()
                && s2.wheels.iter().all(|w| {
                    w.load.is_finite() && w.slip_angle.is_finite() && w.steer_angle.is_finite()
                });
            samples.push(Sample {
                v: speed2,
                yaw_rate: s2.angular_velocity.y,
                beta: beta2,
                recovered_steps: s2.recovered_steps,
                all_grounded: s2.wheels.iter().all(|w| w.grounded),
                finite,
                fz: [
                    s2.wheels[0].load,
                    s2.wheels[1].load,
                    s2.wheels[2].load,
                    s2.wheels[3].load,
                ],
                alpha_f: 0.5 * (s2.wheels[0].slip_angle + s2.wheels[1].slip_angle),
                alpha_r: 0.5 * (s2.wheels[2].slip_angle + s2.wheels[3].slip_angle),
                steer_angle_f: 0.5 * (s2.wheels[0].steer_angle + s2.wheels[1].steer_angle),
            });
        }
    }

    debug_assert_eq!(samples.len(), WINDOW_A_TICKS + WINDOW_B_TICKS);
    let window_b = &samples[0..WINDOW_B_TICKS];
    let window_a = &samples[WINDOW_B_TICKS..];

    if !window_ok(window_b, v_target, PHYSICS_DT) || !window_ok(window_a, v_target, PHYSICS_DT) {
        return RunOutcome::Unsteady;
    }

    let a_lat = mean(
        &window_a
            .iter()
            .map(|s| s.v * s.yaw_rate.abs())
            .collect::<Vec<_>>(),
    );
    let r = mean(
        &window_a
            .iter()
            .map(|s| s.v / s.yaw_rate.abs().max(1e-9))
            .collect::<Vec<_>>(),
    );
    let beta = mean(&window_a.iter().map(|s| s.beta).collect::<Vec<_>>());
    let alpha_f = mean(&window_a.iter().map(|s| s.alpha_f).collect::<Vec<_>>());
    let alpha_r = mean(&window_a.iter().map(|s| s.alpha_r).collect::<Vec<_>>());
    let mut fz = [0.0_f64; 4];
    for (k, fz_k) in fz.iter_mut().enumerate() {
        *fz_k = mean(&window_a.iter().map(|s| s.fz[k]).collect::<Vec<_>>());
    }
    let steer_angle_f = mean(&window_a.iter().map(|s| s.steer_angle_f).collect::<Vec<_>>());

    RunOutcome::Converged(Measurement {
        a_lat,
        r,
        beta,
        alpha_f,
        alpha_r,
        fz,
        steer_angle_f,
    })
}

/// `v_target` について `k` を掃引し、CONVERGED の中で `a_lat` 最大の代表走行を返す。
///
/// `k` は `k_min..=k_max` を掃引する。最大値が `k_max` で出た場合は呼び出し側が
/// 範囲を広げて再掃引すること（M-2「掃引不足」）。
struct SweepResult {
    best: Option<(i64, Measurement)>,
    hit_upper_bound: bool,
    n_converged: usize,
    n_unsteady: usize,
    n_departed: usize,
}

fn sweep(p: &VehicleParams, v_target: f64, k_min: i64, k_max: i64) -> SweepResult {
    let mut best: Option<(i64, Measurement)> = None;
    let (mut n_converged, mut n_unsteady, mut n_departed) = (0usize, 0usize, 0usize);
    for k in k_min..=k_max {
        let steer = -(k as f64) * 0.005;
        match run_one(p, v_target, steer) {
            RunOutcome::Converged(m) => {
                n_converged += 1;
                if best.map(|(_, b)| m.a_lat > b.a_lat).unwrap_or(true) {
                    best = Some((k, m));
                }
            }
            RunOutcome::Unsteady => n_unsteady += 1,
            RunOutcome::Departed(_) => n_departed += 1,
        }
    }
    let hit_upper_bound = best.map(|(k, _)| k == k_max).unwrap_or(false);
    SweepResult {
        best,
        hit_upper_bound,
        n_converged,
        n_unsteady,
        n_departed,
    }
}

// --- M-4: モデル側の比較値 --------------------------------------------------------------

// --- M-6: K-7 ヘアピンの現物取得 ---------------------------------------------------------

struct HairpinGeometry {
    s_hairpin: f64,
    kappa_hairpin: f64,
    bank_hairpin: f64,
    grip_hairpin: f64,
    v_hairpin: f64,
    a_lat_plan: f64,
}

fn hairpin_geometry() -> HairpinGeometry {
    use sim_line::{Corridor, SpeedProfile, Trajectory};

    const STEP_M: f64 = 2.0;
    const CAR_HALF_WIDTH: f64 = 1.03;
    const SAFETY: f64 = 0.15;

    let tr = track();
    let p = params();
    let corridor = Corridor::from_track(&tr, STEP_M, CAR_HALF_WIDTH, SAFETY);
    let traj = Trajectory::reference(&corridor, &tr, STEP_M);
    let env = PerformanceEnvelope::from_params(&p);
    let sp = SpeedProfile::generate(&traj, &tr, &env, STEP_M);

    let mut s_hairpin = 3311.0_f64;
    let mut best_k = 0.0_f64;
    let mut s = 3280.0_f64;
    while s < 3345.0 {
        let k = traj.curvature_at(s).abs();
        if k > best_k {
            best_k = k;
            s_hairpin = s;
        }
        s += 0.5;
    }

    let kappa_hairpin = traj.curvature_at(s_hairpin);
    let v_hairpin = sp.v_at(s_hairpin);
    let bank_hairpin = tr.frame_at(s_hairpin).banking;
    let t_traj = traj.t_at(s_hairpin);
    let grip_hairpin = tr
        .surface_at(sim_track::TrackCoord::new(s_hairpin, t_traj))
        .properties()
        .grip_multiplier;
    let a_lat_plan = v_hairpin * v_hairpin * kappa_hairpin.abs();

    HairpinGeometry {
        s_hairpin,
        kappa_hairpin,
        bank_hairpin,
        grip_hairpin,
        v_hairpin,
        a_lat_plan,
    }
}

// --- M-7: ロール剛性配分の再現（`axle_state` を公開フィールドだけで再現する） -------------

// --- テスト本体 ---------------------------------------------------------------------------

/// T-LINE-29（常設・緑必須）: `v_hairpin` 1 点の短縮掃引で `a_lat_sus` が
/// T-MEAS-2-10-A の実測値から機械的に決めた帯に収まることを固定する。
///
/// **計測日 2026-09-15。** `v_hairpin` は `hairpin_geometry()` が K-7 ヘアピン
/// （実測 `s_hairpin=3333.0 m`、`aoyama_ring.track.json` + `gt_proto_a` の本番
/// `Trajectory::reference` / `SpeedProfile::generate` 経路）から導出する値と一致し、
/// `v_hairpin≈15.5605 m/s`。T-MEAS-2-10-A 実行時、この速度での代表走行の `k` は
/// 4..=60 の掃引では境界（k=60）に張り付いたため 4..=80 へ拡張した結果 `k=72` で
/// 見つかった（`docs/phase-2-envelope-divergence.md` 表 A 参照）。帯は測定値の ±10%
/// として機械的に決めた（§15: 「通るように」選んだ帯ではない）。掃引窓を代表 `k`
/// の近傍 ±6 本に絞ることで release ビルドで 1.0 s 未満に収める。
#[test]
fn t_line_29_steady_state_capacity_is_not_optimistic() {
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);
    let hp = hairpin_geometry();

    // T-MEAS-2-10-A 実測時に見つかった代表 k=72 の近傍 ±6 本だけを掃引する（短縮版）。
    const REPRESENTATIVE_K: i64 = 72;
    let r = sweep(
        &p,
        hp.v_hairpin,
        (REPRESENTATIVE_K - 6).max(1),
        REPRESENTATIVE_K + 6,
    );
    let (_, m) = r
        .best
        .expect("v_hairpin must produce a CONVERGED run near the representative k");

    // 2026-09-15 計測: a_lat_sus(v_hairpin) = 12.6644 m/s^2
    // (T-MEAS-2-10-A の出力・docs/phase-2-envelope-divergence.md 表 A / 表 C を転記)。
    const MEASURED_A_LAT_SUS: f64 = 12.6644;
    let lo = MEASURED_A_LAT_SUS * 0.90;
    let hi = MEASURED_A_LAT_SUS * 1.10;
    assert!(
        (lo..=hi).contains(&m.a_lat),
        "a_lat_sus(v_hairpin) drifted outside the measured ±10% band: {:.4} not in {lo:.4}..={hi:.4} \
         (measured 2026-09-15: {MEASURED_A_LAT_SUS})",
        m.a_lat
    );

    let model = env.max_lat_accel(hp.v_hairpin, 0.0, 1.0, hp.kappa_hairpin.signum());
    let rho = m.a_lat / model;
    // rho < 1.0（2026-09-15 実測: rho ≈ 0.94）: 実機の持続可能容量はモデルの
    // 定常上限よりわずかに低い。閾値には使わない（doc として記録するのみ）。
    eprintln!(
        "T-LINE-29: rho = a_lat_sus/max_lat_accel = {rho:.4} ({})",
        if rho < 1.0 { "<1" } else { ">=1" }
    );
}

// ============================================================================================
// TASK-2-15: sim-vehicle 実機の縦方向制動能力を PerformanceEnvelope と突き合わせる
// ============================================================================================
//
// 契約: `TODO.md` `## TASK-2-15`。これは計測タスクである（修正タスクではない）。
// `crates/sim-driver/**` は一切呼ばない。`car()` / `window_ok()` / `least_squares_slope()` /
// `beta_of()`（すべて上で定義済み）を再利用する。

// ============================================================================================
// TASK-2-16: 制動ロックアップの膝区間を 0.01 刻みで再掃引し、実機の真の最適制動能力を確定する
// ============================================================================================
//
// 契約: `TODO.md` `## TASK-2-16`。これは計測タスクである（修正タスクではない）。TASK-2-15 の
// 表 A（0.1 刻み）にセルを足すだけの精密化であり、`run_straight_brake` / `brake_decel_verbatim` /
// `plan_brake_decel_verbatim` / `kappa_peak_verbatim` / `least_squares_slope`（すべて上の
// TASK-2-15 節で定義済み）を逐語で再利用する。`t_meas_2_15_*` 本体は 1 行も変更しない。

// ============================================================================================
// TASK-2-17: tyre_brake_decel の軸認識化と F-2-17 の判定（表 D）
// ============================================================================================
//
// 契約: `TODO.md` `## TASK-2-17`。`crates/sim-line/src/speed.rs::tyre_brake_decel` を
// 軸認識化した後の再計測。TASK-2-16 のハーネス（`run_straight_brake` / `measure_brake_cell` /
// `argmax_rho` / `brake_cmd_grid` / `KNEE_RANGES` / `KneeRow` / `kappa_peak_verbatim` /
// `least_squares_slope`）を逐語で再利用する。`t_meas_2_16_*` 本体は 1 行も変更しない。

// ============================================================================================
// TASK-2-18: (M2) 是正 — ブレーキペダルのタイヤ限界フィードフォワードと F-2-18 の判定
// ============================================================================================
//
// 契約: `TODO.md` `## TASK-2-18`。§2.1 の導出式
// `pedal_cap(v,κ) = tyre_brake_decel(v,0,1,v²|κ|) / max_brake_decel` を直線制動（κ=0）で
// 評価し、TASK-2-16 が独立に測った `b_opt(v0)` と比較する。`b_opt` はテスト内の参照定数
// としてのみ使う（契約 §3.2）——`controller.rs`/`speed.rs` には一切書かない。

// ============================================================================================
// TASK-2-19 §3: pedal_cap の安全余裕を測る（G-2-19）— 計測のみ・新しい定数は導入しない
// ============================================================================================
//
// 契約: `TODO.md` `## TASK-2-19` §3。`run_straight_brake` / `brake_decel_verbatim` /
// `kappa_peak_verbatim` / `pedal_cap_verbatim`（すべて上で定義済み）を逐語で再利用する。
// `f` は掃引パラメータであり、実装に定着させる定数ではない（§1・CRITICAL）。

// ============================================================================================
// TASK-2-20 §2: 崖の位置を決める（所見 O・H-2-20-a） — 計測のみ・コード凍結
// ============================================================================================
//
// 契約: `TODO.md` `## TASK-2-20` §2。`run_straight_brake` / `pedal_cap_verbatim`
// （すべて上で定義済み）を逐語で再利用する。`t_meas_2_19_*` の本体は変更しない。

// ============================================================================================
// TASK-2-20 §3: 複合荷重での利用率（所見 R・H-2-20-b・本タスクの中心） — 計測のみ・コード凍結
// ============================================================================================
//
// 契約: `TODO.md` `## TASK-2-20` §3。`run_one` / `sweep_with_extension` / `ComboMeasurement`
// （TASK-2-10/2-15 で導入済み）を逐語で再利用する。`run_corner_then_brake`
// （`brake=1.0` 固定・`t_meas_2_15_*` が使う）は変更しない——可変 `brake_cmd` 版として
// 新規に `run_corner_then_brake_at` を追加する（構造はフェーズ 1/フェーズ 2 とも逐語同型）。

// ============================================================================================
// TASK-2-21: 評価点を契約どおり `v_mid` に戻し、複合荷重の余裕が「定数」で閉じるか
// 「モデル」側の欠陥かを切り分ける — 計測のみ・コード凍結（所見 S/T/U/V の追検証）
// ============================================================================================
//
// 契約: `TODO.md` `## TASK-2-21`。`run_one` / `sweep_with_extension` / `run_corner_then_brake_at`
// / `pedal_cap_verbatim_with_alat` / `kappa_peak_verbatim` / `window_ok`（すべて TASK-2-10/2-20
// で導入済み・無改変）を逐語で再利用する。新しい `steer` 値・新しいハーネスは発明しない。

// ============================================================================================
// TASK-2-22: H-2-21-c の交絡（非タイヤ縦減速）を除去して複合荷重モデルの健全性を確定する
// — 計測のみ・コード凍結（Phase 0）。Phase 1（`A_BRAKE_UTIL` 定数導入）は分岐 (i) 成立時のみ、
// この計測結果を受けて別途 `controller.rs` へ実装する（本ファイルには含めない）。
// ============================================================================================
//
// 契約: `TODO.md` `## TASK-2-22`。`run_corner_then_brake_at` / `two_pass_fixed_point` /
// `run_one` / `K_GRID_2_21` / `kappa_peak_verbatim`（すべて TASK-2-10/2-20/2-21 で
// 導入済み・無改変）を逐語で再利用する。新しい `steer` 値・新しいハーネスは発明しない。

// ============================================================================================
// TASK-2-23 Pre-step: k=8 セルの f を細かく刻み、TASK-2-22 監査 所見 2 が予言した
// 「rho_corr(8) はグリッド分解能による過小評価で、真の f_safe(8) は (0.99,1.00) にある」を
// 閉じる。**レポート専用（ゲートではない）——Phase 1 はこの結果に関わらず実施する**
// （契約: `TODO.md` `## TASK-2-23` Pre-step。Architect 監査 2026-09-17 のルーリング）。
// ============================================================================================

/// S0 (a) (docs/overtaking-v3-s0.md): the cornering capacity held by a closed-loop steer (PI on the
/// yaw rate, so an open-loop divergence does not end it) while the demand is ramped at constant speed,
/// against the envelope, 15-60 m/s, both combined-slip forms (measurement).
#[test]
#[ignore = "overtaking v3 S0 measurement"]
fn s0_steady_capacity() {
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);
    let g = FlatGround::asphalt(0.0);
    for mode in [sim_vehicle::CombinedSlip::Scaled, sim_vehicle::CombinedSlip::Similarity] {
        let mut q = p.clone();
        q.tyre.combined_slip = mode;
        for vt in [15.0f64, 20.0, 25.0, 30.0, 35.0, 40.0, 50.0, 60.0] {
            let model = env.max_lat_accel(vt, 0.0, 1.0, 1.0);
            let mut v = car(&q, vt);
            let (mut thr, mut integ) = (0.15f64, 0.0f64);
            let gear: i8 = if vt < 24.0 { 3 } else { 4 };
            let n = (40.0 / PHYSICS_DT) as usize;
            let win = (1.0 / PHYSICS_DT) as usize;
            let (mut sum, mut ring) = (0.0f64, vec![0.0f64; win]);
            let (mut best, mut last_ok) = (0.0f64, 0.0f64);
            for i in 0..n {
                let s = v.state();
                let speed = s.velocity.length();
                let r = s.angular_velocity.y;
                let beta = beta_of(s.orientation, s.velocity);
                let t = i as f64 * PHYSICS_DT;
                if beta.abs() > 0.4 || speed < 0.9 * vt {
                    break;
                }
                let a_d = model * (0.3 + 0.9 * (t / 40.0));
                let e = a_d / vt - r;
                integ = (integ + e * 0.6 * PHYSICS_DT).clamp(-0.25, 0.25);
                let steer = -(0.25 * e + integ + a_d / vt * 0.06).clamp(-0.6, 0.6);
                thr = (thr + (vt - speed) * 1.5 * PHYSICS_DT).clamp(0.0, 1.0);
                v.step(&ControlInput { steer, throttle: thr, gear, ..Default::default() }, &g, &[], PHYSICS_DT);
                let a = v.state().angular_velocity.y.abs() * v.state().velocity.length();
                sum += a - ring[i % win];
                ring[i % win] = a;
                if i > win {
                    let m = sum / win as f64;
                    best = best.max(m);
                    // the largest demand the car still follows within 3 %
                    if (m - a_d).abs() < 0.03 * a_d {
                        last_ok = a_d;
                    }
                }
            }
            println!("S0a {mode:?} v {vt}: peak held {best:.2} (1 s mean), followed to {last_ok:.2}; envelope {model:.2}; ratio followed {:.3} peak {:.3}", last_ok / model, best / model);
        }
    }
}

/// S0 (e): the road-wheel steer beyond `L kappa` the car needs in a steady turn, against the inverse
/// tyre formula at the axle usage (measurement).
#[test]
#[ignore = "overtaking v3 S0 measurement"]
fn s0_steer_map() {
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);
    let g = FlatGround::asphalt(0.0);
    let wb = p.dimensions.wheelbase;
    for mode in [sim_vehicle::CombinedSlip::Scaled, sim_vehicle::CombinedSlip::Similarity] {
        let mut q = p.clone();
        q.tyre.combined_slip = mode;
        for vt in [20.0f64, 30.0, 40.0, 50.0, 60.0] {
            let model = env.max_lat_accel(vt, 0.0, 1.0, 1.0);
            let mut line = String::new();
            for frac in [0.3, 0.5, 0.7, 0.8, 0.85, 0.9, 0.93] {
                let mut v = car(&q, vt);
                let (mut thr, mut integ) = (0.15f64, 0.0f64);
                let gear: i8 = if vt < 24.0 { 3 } else { 4 };
                let n = (20.0 / PHYSICS_DT) as usize;
                let (mut us, mut al, mut k, mut bt) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
                let (mut amax, mut bad) = (0.0f64, false);
                for i in 0..n {
                    let s = v.state();
                    let speed = s.velocity.length();
                    let r = s.angular_velocity.y;
                    if beta_of(s.orientation, s.velocity).abs() > 0.4 || speed < 0.8 * vt {
                        bad = true;
                        break;
                    }
                    let a_d = frac * model * ((i as f64 * PHYSICS_DT) / 6.0).min(1.0);
                    let e = a_d / vt - r;
                    integ = (integ + e * 0.6 * PHYSICS_DT).clamp(-0.25, 0.25);
                    let steer = -(0.25 * e + integ + a_d / vt * 0.06).clamp(-0.6, 0.6);
                    thr = (thr + (vt - speed) * 1.5 * PHYSICS_DT).clamp(0.0, 1.0);
                    v.step(&ControlInput { steer, throttle: thr, gear, ..Default::default() }, &g, &[], PHYSICS_DT);
                    if i > n * 3 / 4 {
                        let s2 = v.state();
                        let delta = 0.5 * (s2.wheels[0].steer_angle + s2.wheels[1].steer_angle).abs();
                        let rr = s2.angular_velocity.y.abs();
                        us += delta - wb * rr / s2.velocity.length();
                        al += rr * s2.velocity.length();
                        bt += beta_of(s2.orientation, s2.velocity) * s2.angular_velocity.y.signum();
                        k += 1.0;
                        amax = amax.max(rr * s2.velocity.length());
                    }
                }
                if bad || k == 0.0 {
                    line += &format!(" {frac:.2}:--");
                    continue;
                }
                let (us, a, bt) = (us / k, al / k, bt / k);
                let (qf, qr) = env.axle_usage(vt, a);
                let inv = |q: f64| DetMath::dtan(DetMath::dasin(q.min(0.99)) / p.tyre.cy) / p.tyre.by;
                line += &format!(" {frac:.2}:a {a:.1} us {us:+.4} beta {bt:+.4} form {:+.4}", inv(qf) - inv(qr));
            }
            println!("S0e {mode:?} v {vt}:{line}");
        }
    }
}
