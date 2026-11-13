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
    ControlInput, FlatGround, Vehicle, VehicleParams, AIR_DENSITY, GRAVITY, PHYSICS_DT,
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

/// 掃引不足なら `k` の上限を 80 まで伸ばして再掃引する（M-2）。
fn sweep_with_extension(p: &VehicleParams, v_target: f64) -> SweepResult {
    let mut r = sweep(p, v_target, 4, 60);
    if r.hit_upper_bound {
        eprintln!("v={v_target}: best a_lat hit the k=60 sweep boundary, extending to k=80");
        r = sweep(p, v_target, 4, 80);
    }
    r
}

/// **既存 `scenario_steady_state_cornering_at_fifty_metre_radius`（`crates/sim-vehicle/tests/scenarios.rs`。
/// 凍結・触らない）の測定方法を逐語で再現したクロスチェック専用ヘルパー。**
///
/// M-3 の厳密な定常判定（5 条件）とは異なり、こちらは `i > 240*9` 以降（最後の 3.0 s）を
/// 無条件（`yaw_rate > 1e-9` のみ）で平均する旧来の緩い方式である。**これは計測ではない**
/// ——「この計測ハーネスの基礎物理（`car()`/`params()`/throttle 調整器/steer 掃引）が
/// 既存の凍結シナリオと同じ挙動を再現していること」を確かめるためだけに存在する
/// （Architect 裁定・2026-09-15。TASK-2-10 Required Test 1 の当初案は M-3 の厳密判定を
/// 旧来の緩い帯 1.4..=2.2 G へ直接突き合わせていたが、両者は測定方法が異なるため
/// 数 % のずれが出ることが判明し、比較対象をこちらへ差し替えた）。
fn legacy_best_g(p: &VehicleParams, v_target: f64) -> (f64, f64) {
    let g = FlatGround::asphalt(0.0);
    let mut best_g = 0.0f64;
    let mut best_radius = 0.0f64;
    for k in 10..=40 {
        let steer = -(k as f64) * 0.005;
        let mut v = car(p, v_target);
        let mut throttle = 0.15f64;
        let (mut sum_g, mut sum_r, mut n) = (0.0f64, 0.0f64, 0.0f64);
        let mut departed = false;
        for i in 0..(240 * 12) {
            let s = v.state();
            if s.velocity.length() < v_target * 0.6 {
                departed = true;
                break;
            }
            throttle =
                (throttle + (v_target - s.velocity.length()) * 1.5 * PHYSICS_DT).clamp(0.0, 1.0);
            v.step(
                &ControlInput {
                    steer,
                    throttle,
                    gear: 4,
                    ..Default::default()
                },
                &g,
                &[],
                PHYSICS_DT,
            );
            if i > 240 * 9 {
                let s = v.state();
                let yaw_rate = s.angular_velocity.y.abs();
                if yaw_rate > 1.0e-9 {
                    sum_g += s.velocity.length() * yaw_rate / GRAVITY;
                    sum_r += s.velocity.length() / yaw_rate;
                    n += 1.0;
                }
            }
        }
        if v.state().recovered_steps != 0 || departed || n == 0.0 {
            continue;
        }
        if sum_g / n > best_g {
            best_g = sum_g / n;
            best_radius = sum_r / n;
        }
    }
    (best_g, best_radius)
}

// --- M-4: モデル側の比較値 --------------------------------------------------------------

fn point_mass_upper(env: &PerformanceEnvelope, v: f64) -> f64 {
    let q = 0.5 * AIR_DENSITY * v * v;
    env.mu * (GRAVITY + q * env.cl_a_total / env.mass_kg)
}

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

struct PredictedAxle {
    frac_f: f64,
    fz_front: f64,
    fz_rear: f64,
    dfz_y_f: f64,
    dfz_y_r: f64,
}

/// `crates/sim-line/src/speed.rs::PerformanceEnvelope::axle_state`（`bank=0`・`a_long=0`）
/// を公開フィールドのみで再現する。`speed.rs` は呼ばない。
fn predict_axle(env: &PerformanceEnvelope, v: f64, a_lat: f64) -> PredictedAxle {
    let a_lat = a_lat.abs();
    let w_static = env.mass_kg * GRAVITY;
    let q = 0.5 * AIR_DENSITY * v * v;
    let df_front = q * env.cl_a_front;
    let df_rear = q * env.cl_a_rear;

    let fz_front = (w_static * env.distribution_front + df_front).max(0.0);
    let fz_rear = (w_static * (1.0 - env.distribution_front) + df_rear).max(0.0);
    let w_total = (fz_front + fz_rear).max(1.0);
    let frac_f = fz_front / w_total;
    let frac_r = fz_rear / w_total;

    let dfz_y_f = env.mass_kg * a_lat * env.cg_height / env.track_front * frac_f;
    let dfz_y_r = env.mass_kg * a_lat * env.cg_height / env.track_rear * frac_r;

    PredictedAxle {
        frac_f,
        fz_front,
        fz_rear,
        dfz_y_f,
        dfz_y_r,
    }
}

// --- テスト本体 ---------------------------------------------------------------------------

/// T-MEAS-2-10-A（計測ジョブ）: 表 A（定常横 G 容量の乖離）と表 C（K-7 ヘアピンの要求と能力）。
///
/// `cargo test --release -p sim-line --test envelope_vs_vehicle -- --ignored --nocapture t_meas_2_10_lat_capacity_divergence_sweep`
#[test]
#[ignore = "TASK-2-10 の計測ジョブ（数十秒かかる）。--ignored --nocapture で実行し docs/phase-2-envelope-divergence.md へ転記する。"]
fn t_meas_2_10_lat_capacity_divergence_sweep() {
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);
    let hp = hairpin_geometry();

    let speeds = [20.0_f64, 26.0, 33.0, hp.v_hairpin, 36.76, 41.0];

    println!("=== T-MEAS-2-10-A: table A (steady-state lateral capacity divergence) ===");
    println!(
        "v[m/s]  a_lat_sus[m/s^2]  max_lat_accel[m/s^2]  rho     a_pm[m/s^2]  R_meas[m]  \
         steer_f[rad]  beta[rad]  alpha_f[rad]  alpha_r[rad]  classification"
    );

    let mut sustained: std::collections::HashMap<u64, (f64, Measurement)> =
        std::collections::HashMap::new();
    let mut representative_k: std::collections::HashMap<u64, i64> =
        std::collections::HashMap::new();

    for &v_target in &speeds {
        let r = sweep_with_extension(&p, v_target);
        assert!(
            !r.hit_upper_bound,
            "v={v_target}: a_lat_sus still at the sweep boundary after extending to k=80; \
             increase the extended range and re-measure"
        );
        match r.best {
            Some((k, m)) => {
                representative_k.insert(v_target.to_bits(), k);
                let model = env.max_lat_accel(v_target, 0.0, 1.0, 1.0);
                let rho = m.a_lat / model;
                let a_pm = point_mass_upper(&env, v_target);
                println!(
                    "{v_target:6.2}  {:16.4}  {:20.4}  {rho:.4}  {a_pm:11.4}  {:9.3}  \
                     {:13.4}  {:9.4}  {:12.4}  {:12.4}  CONVERGED (k={k}, {}/{}/{} conv/unsteady/departed)",
                    m.a_lat,
                    model,
                    m.r,
                    m.steer_angle_f,
                    m.beta,
                    m.alpha_f,
                    m.alpha_r,
                    r.n_converged,
                    r.n_unsteady,
                    r.n_departed
                );
                sustained.insert(v_target.to_bits(), (m.a_lat, m));
                assert!(m.a_lat.is_finite());
            }
            None => {
                println!(
                    "{v_target:6.2}  n/a (no CONVERGED run: {}/{}/{} conv/unsteady/departed)",
                    r.n_converged, r.n_unsteady, r.n_departed
                );
            }
        }
    }

    // Acceptance Criteria 3（決定性）: 各 v_target の代表 k で run_one をもう一度実行し、
    // a_lat / R_meas / Fz が to_bits() でビット一致することを確認する。
    for &v_target in &speeds {
        let Some(&k) = representative_k.get(&v_target.to_bits()) else {
            continue; // n/a だった速度は再実行の対象がない
        };
        let steer = -(k as f64) * 0.005;
        let (_, m1) = sustained.get(&v_target.to_bits()).expect("recorded above");
        match run_one(&p, v_target, steer) {
            RunOutcome::Converged(m2) => {
                assert_eq!(
                    m1.a_lat.to_bits(),
                    m2.a_lat.to_bits(),
                    "v={v_target} k={k}: a_lat not bit-identical across two runs"
                );
                assert_eq!(
                    m1.r.to_bits(),
                    m2.r.to_bits(),
                    "v={v_target} k={k}: R_meas not bit-identical across two runs"
                );
                for i in 0..4 {
                    assert_eq!(
                        m1.fz[i].to_bits(),
                        m2.fz[i].to_bits(),
                        "v={v_target} k={k}: fz[{i}] not bit-identical across two runs"
                    );
                }
            }
            _ => panic!("v={v_target} k={k}: second run did not reproduce CONVERGED"),
        }
    }
    println!("determinism check: a_lat/R_meas/fz bit-identical across two runs for all speeds");

    // v=26.0 検算（Architect 裁定・2026-09-15 でクロスチェック方式へ訂正）。
    // (a) legacy_best_g がまず既存凍結シナリオの帯 1.4..=2.2 G を再現すること
    //     （= このハーネスの基礎物理が既存シナリオと同じであることの確認）。
    let (legacy_g26, legacy_r26) = legacy_best_g(&p, 26.0);
    println!(
        "v=26.0 legacy cross-check (loose 3.0s average, scenario replica): \
         best_g = {legacy_g26:.4} G, best_radius = {legacy_r26:.2} m (expect 1.4..=2.2 G)"
    );
    assert!(
        (1.4..=2.2).contains(&legacy_g26),
        "legacy_best_g(26.0) cross-check against scenario_steady_state_cornering_at_fifty_metre_radius \
         failed: {legacy_g26} G outside 1.4..=2.2 G (this indicates a real harness bug in the shared \
         car()/params()/throttle-controller/steer-sweep setup)"
    );
    // (b) M-3 の厳密判定による a_lat_sus は、緩い方式の legacy_best_g に対し
    //     0.90..=1.00 倍に収まること（厳密な定常判定は G を「削る」方向にしか
    //     効かないはずであり、増やすことはない。どれだけ削れるかは計測対象）。
    let (a26, _) = *sustained
        .get(&26.0_f64.to_bits())
        .expect("v=26.0 must produce a CONVERGED run (existing scenario does)");
    let g26 = a26 / GRAVITY;
    let ratio = g26 / legacy_g26;
    println!(
        "v=26.0 strict M-3 a_lat_sus = {a26:.4} m/s^2 = {g26:.4} G; \
         strict/legacy ratio = {ratio:.4} (expect 0.90..=1.00)"
    );
    assert!(
        (0.90..=1.00).contains(&ratio),
        "strict/legacy ratio at v=26.0 was {ratio:.4}, outside 0.90..=1.00 \
         (strict={g26:.4} G, legacy={legacy_g26:.4} G) — either a harness bug \
         (ratio > 1.00: strict gating produced MORE g than the loose average, which should \
         never happen) or the M-3 criteria are tightening far more than expected (ratio < 0.90)"
    );

    println!("\n=== T-MEAS-2-10-A: table C (K-7 hairpin demand vs capacity) ===");
    let a_lat_sus_hp = sustained.get(&hp.v_hairpin.to_bits()).map(|(a, _)| *a);
    let model_hp = env.max_lat_accel(hp.v_hairpin, 0.0, 1.0, hp.kappa_hairpin.signum());
    println!("s_hairpin = {:.2} m", hp.s_hairpin);
    println!(
        "kappa_hairpin = {:.6} 1/m (R_ref = {:.2} m)",
        hp.kappa_hairpin,
        1.0 / hp.kappa_hairpin.abs()
    );
    println!(
        "bank_hairpin = {:.6} rad, grip_hairpin = {:.4}",
        hp.bank_hairpin, hp.grip_hairpin
    );
    println!("v_hairpin (SpeedProfile::v_at) = {:.4} m/s", hp.v_hairpin);
    println!("a_lat_plan = v^2*|kappa| = {:.4} m/s^2", hp.a_lat_plan);
    println!("max_lat_accel(v_hairpin, bank=0, grip=1) = {model_hp:.4} m/s^2");
    match a_lat_sus_hp {
        Some(a) => {
            println!("a_lat_sus(v_hairpin) measured = {a:.4} m/s^2");
            println!("rho = a_lat_sus/max_lat_accel = {:.4}", a / model_hp);
            println!("rho_plan = a_lat_sus/a_lat_plan = {:.4}", a / hp.a_lat_plan);
        }
        None => println!("a_lat_sus(v_hairpin): n/a (no CONVERGED run at this speed)"),
    }
    assert!(hp.s_hairpin.is_finite() && hp.v_hairpin.is_finite());
}

/// T-MEAS-2-10-B（計測ジョブ）: 表 B（中立ロール剛性配分の乖離）。
///
/// `cargo test --release -p sim-line --test envelope_vs_vehicle -- --ignored --nocapture t_meas_2_10_roll_distribution_divergence`
#[test]
#[ignore = "TASK-2-10 の計測ジョブ。--ignored --nocapture で実行し docs/phase-2-envelope-divergence.md へ転記する。"]
fn t_meas_2_10_roll_distribution_divergence() {
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);
    let hp = hairpin_geometry();

    println!("=== T-MEAS-2-10-B: table B (neutral roll-distribution divergence) ===");

    for &v_target in &[hp.v_hairpin, 33.0_f64] {
        let r = sweep_with_extension(&p, v_target);
        let (_, m) = match r.best {
            Some(x) => x,
            None => {
                println!("v={v_target}: n/a (no CONVERGED run)");
                continue;
            }
        };

        // 実測: 左旋回（steer < 0）なので外側 = 右輪（FR/RR）。
        let fz_fl = m.fz[0];
        let fz_fr = m.fz[1];
        let fz_rl = m.fz[2];
        let fz_rr = m.fz[3];
        let fz_front_meas = fz_fl + fz_fr;
        let fz_rear_meas = fz_rl + fz_rr;
        let frac_f_meas = fz_front_meas / (fz_front_meas + fz_rear_meas);
        let dfz_y_f_meas = (fz_fr - fz_fl) / 2.0;
        let dfz_y_r_meas = (fz_rr - fz_rl) / 2.0;
        let lambda_meas = dfz_y_f_meas / (dfz_y_f_meas + dfz_y_r_meas);

        let pred = predict_axle(&env, v_target, m.a_lat);
        let lambda_pred = pred.dfz_y_f / (pred.dfz_y_f + pred.dfz_y_r);

        println!(
            "--- v = {v_target:.2} m/s (a_lat_sus = {:.4} m/s^2) ---",
            m.a_lat
        );
        println!(
            "frac_f:    predicted={:.4}  measured={:.4}  diff={:.4}",
            pred.frac_f,
            frac_f_meas,
            pred.frac_f - frac_f_meas
        );
        println!(
            "dFz_y_f[N]: predicted={:.1}  measured={:.1}  diff={:.1}",
            pred.dfz_y_f,
            dfz_y_f_meas,
            pred.dfz_y_f - dfz_y_f_meas
        );
        println!(
            "dFz_y_r[N]: predicted={:.1}  measured={:.1}  diff={:.1}",
            pred.dfz_y_r,
            dfz_y_r_meas,
            pred.dfz_y_r - dfz_y_r_meas
        );
        println!(
            "lambda:    predicted={:.4}  measured={:.4}  diff={:.4}",
            lambda_pred,
            lambda_meas,
            lambda_pred - lambda_meas
        );

        assert!(fz_front_meas + fz_rear_meas > 0.0);
        assert!(fz_front_meas.is_finite() && fz_rear_meas.is_finite());
        assert!(lambda_meas.is_finite() && lambda_pred.is_finite());
        let _ = pred.fz_front;
        let _ = pred.fz_rear;
    }
}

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

/// `speed.rs::brake_decel`（private のため呼べない）の逐語再現。`kappa=0`（直線）。
fn brake_decel_verbatim(env: &PerformanceEnvelope, v: f64) -> f64 {
    let a_lat = 0.0_f64; // kappa=0 の直線区間
    let drag = 0.5 * AIR_DENSITY * v * v * env.cd_a;
    let tyre_limit = env.tyre_brake_decel(v, 0.0, 1.0, a_lat);
    env.max_brake_decel.min(tyre_limit) + drag / env.mass_kg
}

/// `planner.rs::plan_brake_decel`（private のため呼べない）の逐語再現。`kappa=0`（直線）。
fn plan_brake_decel_verbatim(env: &PerformanceEnvelope, v_ref: f64) -> f64 {
    let v = v_ref.max(0.0);
    let a_lat = 0.0_f64;
    env.tyre_brake_decel(v, 0.0, 1.0, a_lat)
        .min(env.max_brake_decel)
}

/// `params.rs::Derived::from_params` の `kappa_peak`（Magic Formula ピークのスリップ比）
/// 導出の逐語再現。production はこの値を公開していないため、ロックアップ判定の参考値
/// としてのみ式を写す（`sim-vehicle` は凍結のため呼べない）。
fn kappa_peak_verbatim(p: &VehicleParams) -> f64 {
    (std::f64::consts::FRAC_PI_2 / p.tyre.cx).dtan() / p.tyre.bx
}

const BRAKE_SETTLE_TICKS: usize = 48; // 0.2 s: タイヤ緩和（relaxation_length=0.30m）の時定数は
                                      // v>=30 m/s で <=10 ms なので十分な整定時間。
const BRAKE_WINDOW_TICKS: usize = 72; // 0.3 s: 回帰窓。
const BRAKE_RUN_TICKS: usize = BRAKE_SETTLE_TICKS + BRAKE_WINDOW_TICKS;

struct BrakeMeasurement {
    a_ach: f64,
    v_mid: f64,
    slip_f_mean: f64,
    slip_f_max: f64,
    slip_r_mean: f64,
    slip_r_max: f64,
    bias_used: f64,
}

enum BrakeOutcome {
    Converged(BrakeMeasurement),
    Departed(&'static str),
}

/// production と同じ自動変速則には（`sim-driver` が凍結のため）アクセスできない。
/// `run_one`（TASK-2-10・本ファイル上部）と同じ規則で v0 ごとに固定する。
fn gear_for(v0: f64) -> i8 {
    if v0 < 24.0 {
        3
    } else {
        4
    }
}

/// 表 A: 直線・定舵角 0・`throttle=0`・クラッチ接続でのフルブレーキ計測 1 本。
/// `least_squares_slope` による回帰で `a_ach` を求める（tick 差分は使わない・契約 §2）。
fn run_straight_brake(p: &VehicleParams, v0: f64, brake_cmd: f64) -> BrakeOutcome {
    let g = FlatGround::asphalt(0.0);
    let mut v = car(p, v0);
    let gear = gear_for(v0);

    let mut ts: Vec<f64> = Vec::with_capacity(BRAKE_WINDOW_TICKS);
    let mut vs: Vec<f64> = Vec::with_capacity(BRAKE_WINDOW_TICKS);
    let mut slip_f: Vec<f64> = Vec::with_capacity(BRAKE_WINDOW_TICKS);
    let mut slip_r: Vec<f64> = Vec::with_capacity(BRAKE_WINDOW_TICKS);
    let mut force_f: Vec<f64> = Vec::with_capacity(BRAKE_WINDOW_TICKS);
    let mut force_r: Vec<f64> = Vec::with_capacity(BRAKE_WINDOW_TICKS);
    // `car()` は静的つり合いの高さに置くだけでサスペンションは伸びきり（`run_one` と同じ）。
    // 最初の数 tick は沈み込みで跳ねうる（`run_one` の `airborne_run`/`AIRBORNE_LIMIT_TICKS`
    // と同じ許容）。
    let mut airborne_run = [0u32; 4];

    for i in 0..BRAKE_RUN_TICKS {
        let s = v.state();
        let speed = s.velocity.length();
        if speed < v0 * 0.3 {
            return BrakeOutcome::Departed("velocity collapsed below 0.3x v0");
        }
        let beta = beta_of(s.orientation, s.velocity);
        if beta.abs() > 0.5 {
            return BrakeOutcome::Departed("spin (|beta| > 0.5 rad)");
        }
        if s.recovered_steps != 0 {
            return BrakeOutcome::Departed("recovered_steps != 0");
        }
        for (wi, wheel) in s.wheels.iter().enumerate() {
            if wheel.grounded {
                airborne_run[wi] = 0;
            } else {
                airborne_run[wi] += 1;
                if airborne_run[wi] > AIRBORNE_LIMIT_TICKS {
                    return BrakeOutcome::Departed("wheel airborne > 0.5s");
                }
            }
        }
        if !(s.velocity.x.is_finite() && s.velocity.y.is_finite() && s.velocity.z.is_finite()) {
            return BrakeOutcome::Departed("non-finite state");
        }

        v.step(
            &ControlInput {
                steer: 0.0,
                throttle: 0.0,
                brake: brake_cmd,
                clutch: 0.0, // 接続（契約 §2「クラッチ接続」の指定）
                gear,
                drs: false,
            },
            &g,
            &[],
            PHYSICS_DT,
        );

        if i >= BRAKE_SETTLE_TICKS {
            let s2 = v.state();
            ts.push((i - BRAKE_SETTLE_TICKS) as f64 * PHYSICS_DT);
            vs.push(s2.velocity.length());
            slip_f.push(0.5 * (s2.wheels[0].slip_ratio.abs() + s2.wheels[1].slip_ratio.abs()));
            slip_r.push(0.5 * (s2.wheels[2].slip_ratio.abs() + s2.wheels[3].slip_ratio.abs()));
            // force_long は「車輪の前方向が正」。制動中は逆向き（負）に出るので符号反転。
            force_f.push(-(s2.wheels[0].force_long + s2.wheels[1].force_long));
            force_r.push(-(s2.wheels[2].force_long + s2.wheels[3].force_long));
        }
    }

    let a_ach = -least_squares_slope(&ts, &vs);
    let v_mid = vs[vs.len() / 2];
    let force_f_mean = mean(&force_f);
    let force_r_mean = mean(&force_r);
    let bias_used = force_f_mean / (force_f_mean + force_r_mean).max(1e-6);

    BrakeOutcome::Converged(BrakeMeasurement {
        a_ach,
        v_mid,
        slip_f_mean: mean(&slip_f),
        slip_f_max: slip_f.iter().cloned().fold(f64::MIN, f64::max),
        slip_r_mean: mean(&slip_r),
        slip_r_max: slip_r.iter().cloned().fold(f64::MIN, f64::max),
        bias_used,
    })
}

struct ComboMeasurement {
    a_lat: f64,
    a_ach: f64,
    v_mid: f64,
    slip_f_mean: f64,
    slip_f_max: f64,
    slip_r_mean: f64,
    slip_r_max: f64,
}

enum ComboOutcome {
    Converged(ComboMeasurement),
    UnsteadyCornering,
    Departed(&'static str),
}

/// 表 B: `run_one`（TASK-2-10・本ファイル上部）のフェーズ 1（定常旋回への収束・判定）を
/// 逐語で再利用したうえで、収束後の車両状態からそのまま `brake=1.0` を入れるフェーズ 2 を
/// 続ける。フェーズ 1 が `window_ok` を満たさない、またはフェーズ 2 で破綻する場合は
/// 契約 §2 の指示どおり「実施不能」として扱う（呼び出し側で報告）。
fn run_corner_then_brake(p: &VehicleParams, v_target: f64, steer: f64) -> ComboOutcome {
    let g = FlatGround::asphalt(0.0);
    let mut v = car(p, v_target);
    let mut throttle = 0.15_f64;
    let gear: i8 = if v_target < 24.0 { 3 } else { 4 };
    let mut airborne_run = [0u32; 4];
    let mut samples: Vec<Sample> = Vec::with_capacity(WINDOW_A_TICKS + WINDOW_B_TICKS);

    // --- フェーズ 1: 定常旋回への収束（`run_one` と同一の設定・判定）。---
    for i in 0..RUN_TICKS {
        let s = v.state();
        let speed = s.velocity.length();
        if speed < v_target * 0.6 {
            return ComboOutcome::Departed("cornering: velocity collapsed below 0.6x target");
        }
        let beta = beta_of(s.orientation, s.velocity);
        if beta.abs() > 0.5 {
            return ComboOutcome::Departed("cornering: spin (|beta| > 0.5 rad)");
        }
        if s.recovered_steps != 0 {
            return ComboOutcome::Departed("cornering: recovered_steps != 0");
        }
        if !(s.velocity.x.is_finite()
            && s.velocity.y.is_finite()
            && s.velocity.z.is_finite()
            && s.angular_velocity.y.is_finite())
        {
            return ComboOutcome::Departed("cornering: non-finite state");
        }
        for (wi, wheel) in s.wheels.iter().enumerate() {
            if wheel.grounded {
                airborne_run[wi] = 0;
            } else {
                airborne_run[wi] += 1;
                if airborne_run[wi] > AIRBORNE_LIMIT_TICKS {
                    return ComboOutcome::Departed("cornering: wheel airborne > 0.5s");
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
                fz: [0.0; 4],
                alpha_f: 0.0,
                alpha_r: 0.0,
                steer_angle_f: 0.0,
            });
        }
    }

    debug_assert_eq!(samples.len(), WINDOW_A_TICKS + WINDOW_B_TICKS);
    let window_b = &samples[0..WINDOW_B_TICKS];
    let window_a = &samples[WINDOW_B_TICKS..];
    if !window_ok(window_b, v_target, PHYSICS_DT) || !window_ok(window_a, v_target, PHYSICS_DT) {
        return ComboOutcome::UnsteadyCornering;
    }
    let a_lat = mean(
        &window_a
            .iter()
            .map(|s| s.v * s.yaw_rate.abs())
            .collect::<Vec<_>>(),
    );

    // --- フェーズ 2: 同じ steer を保持したまま `brake=1.0` を入れる。---
    let mut ts: Vec<f64> = Vec::with_capacity(BRAKE_WINDOW_TICKS);
    let mut vs: Vec<f64> = Vec::with_capacity(BRAKE_WINDOW_TICKS);
    let mut slip_f: Vec<f64> = Vec::with_capacity(BRAKE_WINDOW_TICKS);
    let mut slip_r: Vec<f64> = Vec::with_capacity(BRAKE_WINDOW_TICKS);

    for i in 0..BRAKE_RUN_TICKS {
        let s = v.state();
        let speed = s.velocity.length();
        if speed < v_target * 0.3 {
            return ComboOutcome::Departed("braking: velocity collapsed below 0.3x v_target");
        }
        let beta = beta_of(s.orientation, s.velocity);
        if beta.abs() > 0.5 {
            return ComboOutcome::Departed("braking: spin (|beta| > 0.5 rad)");
        }
        if s.recovered_steps != 0 {
            return ComboOutcome::Departed("braking: recovered_steps != 0");
        }
        if !s.wheels.iter().all(|w| w.grounded) {
            return ComboOutcome::Departed("braking: wheel airborne");
        }

        v.step(
            &ControlInput {
                steer,
                throttle: 0.0,
                brake: 1.0,
                clutch: 0.0,
                gear,
                drs: false,
            },
            &g,
            &[],
            PHYSICS_DT,
        );

        if i >= BRAKE_SETTLE_TICKS {
            let s2 = v.state();
            ts.push((i - BRAKE_SETTLE_TICKS) as f64 * PHYSICS_DT);
            vs.push(s2.velocity.length());
            slip_f.push(0.5 * (s2.wheels[0].slip_ratio.abs() + s2.wheels[1].slip_ratio.abs()));
            slip_r.push(0.5 * (s2.wheels[2].slip_ratio.abs() + s2.wheels[3].slip_ratio.abs()));
        }
    }

    let a_ach = -least_squares_slope(&ts, &vs);
    let v_mid = vs[vs.len() / 2];

    ComboOutcome::Converged(ComboMeasurement {
        a_lat,
        a_ach,
        v_mid,
        slip_f_mean: mean(&slip_f),
        slip_f_max: slip_f.iter().cloned().fold(f64::MIN, f64::max),
        slip_r_mean: mean(&slip_r),
        slip_r_max: slip_r.iter().cloned().fold(f64::MIN, f64::max),
    })
}

/// T-MEAS-2-15（計測ジョブ）: 表 A（直線フルブレーキの計画 vs 実機）と表 B（複合制動）。
///
/// `cargo test --release -p sim-line --test envelope_vs_vehicle -- --ignored --nocapture t_meas_2_15_brake_capacity_divergence`
#[test]
#[ignore = "TASK-2-15 の計測ジョブ。--ignored --nocapture で実行し docs/phase-2-longitudinal-capacity.md へ転記する。"]
fn t_meas_2_15_brake_capacity_divergence() {
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);
    let kappa_peak = kappa_peak_verbatim(&p);

    let speeds = [70.0_f64, 60.0, 50.0, 40.0, 30.0];
    let brake_cmds = [0.5_f64, 0.6, 0.7, 0.8, 0.9, 1.0];

    println!("=== T-MEAS-2-15: table A (straight-line full-brake plan vs vehicle) ===");
    println!(
        "gear fixed by v0（production の自動変速則には sim-driver 凍結のためアクセスできない。\
         run_one/TASK-2-10 と同じ規則で固定する）: v0<24 -> gear 3, else gear 4"
    );
    println!(
        "v0[m/s]  brake_cmd  a_ach[m/s^2]  v_mid[m/s]  a_brk_prof  a_brk_plan  a_tyre  a_torque  \
         rho_brake  slip_f(mean/max)  slip_r(mean/max)  bias_f_used"
    );

    let mut table: Vec<(f64, Vec<(f64, BrakeMeasurement)>)> = Vec::new();

    for &v0 in &speeds {
        let mut row: Vec<(f64, BrakeMeasurement)> = Vec::new();
        for &bc in &brake_cmds {
            match run_straight_brake(&p, v0, bc) {
                BrakeOutcome::Converged(m) => {
                    let a_prof = brake_decel_verbatim(&env, m.v_mid);
                    let a_plan = plan_brake_decel_verbatim(&env, m.v_mid);
                    let a_tyre = env.tyre_brake_decel(m.v_mid, 0.0, 1.0, 0.0);
                    let rho = m.a_ach / a_prof;
                    println!(
                        "{v0:6.1}  {bc:8.2}  {:12.4}  {:10.4}  {a_prof:10.4}  {a_plan:10.4}  \
                         {a_tyre:6.4}  {:8.4}  {rho:9.4}  {:6.4}/{:6.4}  {:6.4}/{:6.4}  {:11.4}",
                        m.a_ach,
                        m.v_mid,
                        env.max_brake_decel,
                        m.slip_f_mean,
                        m.slip_f_max,
                        m.slip_r_mean,
                        m.slip_r_max,
                        m.bias_used
                    );
                    row.push((bc, m));
                }
                BrakeOutcome::Departed(reason) => {
                    println!("{v0:6.1}  {bc:8.2}  DEPARTED: {reason}");
                }
            }
        }
        table.push((v0, row));
    }

    // --- F-2-15（反証条件） ---
    println!("\n=== F-2-15 判定 ===");
    let mut min_max_rho = f64::INFINITY;
    let mut per_v0_max_rho: Vec<(f64, f64, f64)> = Vec::new(); // (v0, max_rho, rho_at_full)
    for (v0, row) in &table {
        assert!(
            !row.is_empty(),
            "v0={v0}: no CONVERGED brake run at any brake_cmd; cannot judge F-2-15"
        );
        let mut max_rho = f64::MIN;
        let mut rho_at_full = f64::NAN;
        for (bc, m) in row {
            let a_prof = brake_decel_verbatim(&env, m.v_mid);
            let rho = m.a_ach / a_prof;
            if rho > max_rho {
                max_rho = rho;
            }
            if (*bc - 1.0).abs() < 1e-9 {
                rho_at_full = rho;
            }
        }
        println!("v0={v0}: max(rho_brake) = {max_rho:.4}");
        if max_rho < min_max_rho {
            min_max_rho = max_rho;
        }
        per_v0_max_rho.push((*v0, max_rho, rho_at_full));
    }
    let f_2_15_holds = min_max_rho >= 0.95;
    println!(
        "min over v0 of max(rho_brake) = {min_max_rho:.4} ({})",
        if f_2_15_holds {
            ">= 0.95 -> F-2-15 成立"
        } else {
            "< 0.95 -> F-2-15 不成立"
        }
    );

    if f_2_15_holds {
        println!(
            "\n=== 結論: F-2-15 成立 -> H-2-15 は反証された。分岐判定は行わない（契約 §6）。 ==="
        );
        assert!(min_max_rho.is_finite());
        return;
    }

    // --- 分岐判定 (M1)/(M2)/(M3) ---
    println!("\n=== 分岐判定 (M1)/(M2)/(M3) ===");
    for (v0, row) in &table {
        let mut best: Option<(f64, f64)> = None; // (brake_cmd, rho)
        for (bc, m) in row {
            let a_prof = brake_decel_verbatim(&env, m.v_mid);
            let rho = m.a_ach / a_prof;
            if best.map(|(_, br)| rho > br).unwrap_or(true) {
                best = Some((*bc, rho));
            }
        }
        let Some((best_bc, best_rho)) = best else {
            continue;
        };
        let rho_at_full = row
            .iter()
            .find(|(bc, _)| (*bc - 1.0).abs() < 1e-9)
            .map(|(_, m)| m.a_ach / brake_decel_verbatim(&env, m.v_mid));
        let m1 = (best_bc - 1.0).abs() < 1e-9 && best_rho < 0.95;
        let m2 = match rho_at_full {
            Some(r_full) => best_bc < 1.0 && best_rho > r_full * 1.03,
            None => false,
        };
        println!(
            "v0={v0}: best rho_brake={best_rho:.4} @ brake_cmd={best_bc:.2}; rho@1.0={rho_at_full:?}; \
             (M1)={m1} (M2)={m2}"
        );
    }

    // (M1) 報告必須値: 全 v0 を通じた min(rho_brake @ brake_cmd=1.0)（安全率の候補値）。
    let min_rho_at_full = per_v0_max_rho
        .iter()
        .filter_map(|(_, _, r)| if r.is_finite() { Some(*r) } else { None })
        .fold(f64::INFINITY, f64::min);
    println!("\n(M1) 報告必須値: min(rho_brake @ brake_cmd=1.0) across v0 = {min_rho_at_full:.4}");

    // (M3) トルク律速チェック（brake_cmd=1.0 の各 v0）。
    println!("\n(M3) トルク律速チェック（brake_cmd=1.0）:");
    for (v0, row) in &table {
        if let Some((_, m)) = row.iter().find(|(bc, _)| (*bc - 1.0).abs() < 1e-9) {
            let a_tyre = env.tyre_brake_decel(m.v_mid, 0.0, 1.0, 0.0);
            let a_torque = env.max_brake_decel;
            println!(
                "v0={v0}: a_ach={:.4} a_torque={a_torque:.4} a_tyre={a_tyre:.4} \
                 (a_ach≈a_torque<a_tyre なら M3 該当)",
                m.a_ach
            );
        }
    }

    println!("\nkappa_peak (Magic Formula, 参考・ロックアップ判定の目安) = {kappa_peak:.4}");

    // --- 表 B（複合制動） ---
    println!("\n=== T-MEAS-2-15: table B (combined cornering + full brake) ===");
    let mut table_b_any_converged = false;
    for &v0 in &speeds {
        let r = sweep_with_extension(&p, v0);
        let Some((k, _)) = r.best else {
            println!("v0={v0}: 実施不能（定常旋回が CONVERGED しない）");
            continue;
        };
        let steer = -(k as f64) * 0.005;
        match run_corner_then_brake(&p, v0, steer) {
            ComboOutcome::Converged(m) => {
                table_b_any_converged = true;
                let a_prof = env.tyre_brake_decel(m.v_mid, 0.0, 1.0, m.a_lat);
                let rho = m.a_ach / a_prof;
                println!(
                    "v0={v0} steer={steer:.4} (k={k}): a_lat={:.4} a_ach={:.4} v_mid={:.4} \
                     tyre_brake_decel(v_mid,0,1,a_lat)={a_prof:.4} rho={rho:.4} \
                     slip_f(mean/max)={:.4}/{:.4} slip_r(mean/max)={:.4}/{:.4}",
                    m.a_lat,
                    m.a_ach,
                    m.v_mid,
                    m.slip_f_mean,
                    m.slip_f_max,
                    m.slip_r_mean,
                    m.slip_r_max
                );
            }
            ComboOutcome::UnsteadyCornering => {
                println!(
                    "v0={v0} steer={steer:.4} (k={k}): 実施不能（定常旋回の window_ok が不成立）"
                );
            }
            ComboOutcome::Departed(reason) => {
                println!("v0={v0} steer={steer:.4} (k={k}): 実施不能（DEPARTED: {reason}）");
            }
        }
    }
    if !table_b_any_converged {
        println!(
            "表 B: 全 v0 で実施不能（旋回を維持したまま定常判定に至らない、または制動中に破綻）。\
             表 A が主表なのでこれは受け入れの妨げにならない（契約 §2）。"
        );
    }
}

// ============================================================================================
// TASK-2-16: 制動ロックアップの膝区間を 0.01 刻みで再掃引し、実機の真の最適制動能力を確定する
// ============================================================================================
//
// 契約: `TODO.md` `## TASK-2-16`。これは計測タスクである（修正タスクではない）。TASK-2-15 の
// 表 A（0.1 刻み）にセルを足すだけの精密化であり、`run_straight_brake` / `brake_decel_verbatim` /
// `plan_brake_decel_verbatim` / `kappa_peak_verbatim` / `least_squares_slope`（すべて上の
// TASK-2-15 節で定義済み）を逐語で再利用する。`t_meas_2_15_*` 本体は 1 行も変更しない。

/// 契約 §2 の膝区間（`v0` ごとに固定・両端含む）。`(v0, 下端, 上端)`。
const KNEE_RANGES: [(f64, f64, f64); 5] = [
    (30.0, 0.50, 0.60),
    (40.0, 0.60, 0.70),
    (50.0, 0.60, 0.70),
    (60.0, 0.65, 0.75),
    (70.0, 0.70, 0.80),
];

/// 整数インデックスから `0.01` 刻みの `brake_cmd` を生成する（契約 §2: 浮動小数の累積加算による
/// 転記事故を避ける）。
fn brake_cmd_grid(lo: f64, hi: f64) -> Vec<f64> {
    let lo_c = (lo * 100.0).round() as i64;
    let hi_c = (hi * 100.0).round() as i64;
    (lo_c..=hi_c).map(|c| c as f64 / 100.0).collect()
}

/// 表 A/表 C 共通の 1 セル計測 + 表示（`t_meas_2_15_*` の印字形式を再利用）。
fn measure_brake_cell(
    p: &VehicleParams,
    env: &PerformanceEnvelope,
    v0: f64,
    bc: f64,
) -> Option<(f64, BrakeMeasurement)> {
    match run_straight_brake(p, v0, bc) {
        BrakeOutcome::Converged(m) => {
            let a_prof = brake_decel_verbatim(env, m.v_mid);
            let a_plan = plan_brake_decel_verbatim(env, m.v_mid);
            let a_tyre = env.tyre_brake_decel(m.v_mid, 0.0, 1.0, 0.0);
            let rho = m.a_ach / a_prof;
            println!(
                "{v0:6.1}  {bc:8.2}  {:12.4}  {:10.4}  {a_prof:10.4}  {a_plan:10.4}  \
                 {a_tyre:6.4}  {:8.4}  {rho:9.4}  {:6.4}/{:6.4}  {:6.4}/{:6.4}  {:11.4}",
                m.a_ach,
                m.v_mid,
                env.max_brake_decel,
                m.slip_f_mean,
                m.slip_f_max,
                m.slip_r_mean,
                m.slip_r_max,
                m.bias_used
            );
            Some((bc, m))
        }
        BrakeOutcome::Departed(reason) => {
            println!("{v0:6.1}  {bc:8.2}  DEPARTED: {reason}");
            None
        }
    }
}

/// `cells` の中で `rho_brake` 最大のセルを `(brake_cmd, rho)` で返す。
fn argmax_rho(env: &PerformanceEnvelope, cells: &[(f64, BrakeMeasurement)]) -> (f64, f64) {
    let mut best_bc = f64::NAN;
    let mut best_rho = f64::MIN;
    for (bc, m) in cells {
        let rho = m.a_ach / brake_decel_verbatim(env, m.v_mid);
        if rho > best_rho {
            best_rho = rho;
            best_bc = *bc;
        }
    }
    (best_bc, best_rho)
}

struct KneeRow {
    v0: f64,
    lo: f64,
    hi: f64,
    cells: Vec<(f64, BrakeMeasurement)>,
    extended: bool,
}

/// T-MEAS-2-16（計測ジョブ）: 表 C（膝区間の 0.01 刻み再掃引）+ F-2-16 判定 + (G1)/(G2)。
///
/// `cargo test --release -p sim-line --test envelope_vs_vehicle -- --ignored --nocapture t_meas_2_16_brake_knee_refine`
#[test]
#[ignore = "TASK-2-16 の計測ジョブ。--ignored --nocapture で実行し docs/phase-2-longitudinal-capacity.md へ転記する。"]
fn t_meas_2_16_brake_knee_refine() {
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);
    let kappa_peak = kappa_peak_verbatim(&p);

    println!("=== T-MEAS-2-16: table C (knee-region 0.01-step resweep) ===");
    println!(
        "v0[m/s]  brake_cmd  a_ach[m/s^2]  v_mid[m/s]  a_brk_prof  a_brk_plan  a_tyre  a_torque  \
         rho_brake  slip_f(mean/max)  slip_r(mean/max)  bias_f_used"
    );

    let mut rows: Vec<KneeRow> = Vec::new();
    for &(v0, lo, hi) in &KNEE_RANGES {
        let mut cells: Vec<(f64, BrakeMeasurement)> = Vec::new();
        for bc in brake_cmd_grid(lo, hi) {
            if let Some(cell) = measure_brake_cell(&p, &env, v0, bc) {
                cells.push(cell);
            }
        }
        assert!(
            !cells.is_empty(),
            "v0={v0}: no CONVERGED cell in the knee range [{lo}, {hi}]; cannot judge F-2-16"
        );
        rows.push(KneeRow {
            v0,
            lo,
            hi,
            cells,
            extended: false,
        });
    }

    // --- 端点規則（契約 §2。Round 2 ではなく本手順に内包された 1 回限りの延長） ---
    println!("\n=== 端点規則チェック ===");
    for row in rows.iter_mut() {
        let (b_opt, _) = argmax_rho(&env, &row.cells);
        let at_lo = (b_opt - row.lo).abs() < 1e-9;
        let at_hi = (b_opt - row.hi).abs() < 1e-9;
        if !(at_lo || at_hi) {
            continue;
        }
        row.extended = true;
        let (ext_lo, ext_hi) = if at_lo {
            (row.lo - 0.05, row.lo - 0.01)
        } else {
            (row.hi + 0.01, row.hi + 0.05)
        };
        println!(
            "v0={}: b_opt={b_opt:.2} は{}端に一致 -> {ext_lo:.2}..={ext_hi:.2} を追加掃引",
            row.v0,
            if at_lo { "下" } else { "上" }
        );
        for bc in brake_cmd_grid(ext_lo, ext_hi) {
            if let Some(cell) = measure_brake_cell(&p, &env, row.v0, bc) {
                row.cells.push(cell);
            }
        }
        if at_lo {
            row.lo = ext_lo;
        } else {
            row.hi = ext_hi;
        }
    }

    // --- (G1)/(G2): rho_opt(v0) / b_opt(v0)（延長後）+ 停止条件チェック ---
    println!("\n=== rho_opt / b_opt（延長後） ===");
    let mut rho_opt_table: Vec<(f64, f64, f64)> = Vec::new(); // (v0, b_opt, rho_opt)
    let mut still_at_edge = false;
    let mut knee_off_target = false;
    for row in &rows {
        let (b_opt, rho_opt) = argmax_rho(&env, &row.cells);
        let at_edge =
            row.extended && ((b_opt - row.lo).abs() < 1e-9 || (b_opt - row.hi).abs() < 1e-9);
        if at_edge {
            still_at_edge = true;
        }
        let slip_f_at_opt = row
            .cells
            .iter()
            .find(|(bc, _)| (*bc - b_opt).abs() < 1e-9)
            .map(|(_, m)| m.slip_f_mean)
            .unwrap_or(f64::NAN);
        let slip_ratio = slip_f_at_opt / kappa_peak;
        if !(0.5..=2.0).contains(&slip_ratio) {
            knee_off_target = true;
        }
        println!(
            "v0={}: b_opt={b_opt:.2} rho_opt={rho_opt:.4} extended={} at_edge_after_extension={at_edge} \
             slip_f(b_opt)/kappa_peak={slip_ratio:.4}",
            row.v0, row.extended
        );
        rho_opt_table.push((row.v0, b_opt, rho_opt));
    }
    if still_at_edge {
        println!(
            "\n⚠ 停止条件（契約 §6）該当: 端点延長後もなお b_opt が区間端に留まる v0 がある。\
             これ以上区間を広げる判断は本タスクの裁量外——Architect へ報告する。"
        );
    }
    if knee_off_target {
        println!(
            "\n⚠ 停止条件（契約 §6）該当: slip_f(b_opt)/kappa_peak が 0.5..=2.0 の帯を外れた v0 がある。\
             膝を外している可能性——Architect が掃引範囲を引き直す必要がある。"
        );
    }

    // --- F-2-16 判定 ---
    println!("\n=== F-2-16 判定 ===");
    let mut min_rho_opt = f64::INFINITY;
    for &(v0, b_opt, rho_opt) in &rho_opt_table {
        println!("v0={v0}: rho_opt={rho_opt:.4} @ b_opt={b_opt:.2}");
        if rho_opt < min_rho_opt {
            min_rho_opt = rho_opt;
        }
    }
    let all_above = rho_opt_table.iter().all(|(_, _, r)| *r >= 0.95);
    let any_above = rho_opt_table.iter().any(|(_, _, r)| *r >= 0.95);
    println!("min(rho_opt) over v0 = {min_rho_opt:.4}; all v0 >= 0.95: {all_above}");
    if all_above {
        println!(
            "=== 結論: F-2-16 成立 -> (N2) (M2) 単独。モデル側に楽観は無く A_BRAKE_SAFETY は不要。 ==="
        );
    } else if !any_above {
        println!(
            "=== 結論: F-2-16 不成立（全 v0 が 0.95 未満）-> (N1) (M1) は (M2) と独立に成立。\
             min(rho_opt) = {min_rho_opt:.4} が A_BRAKE_SAFETY 候補値（Sonnet は値を選ばない）。 ==="
        );
    } else {
        println!(
            "⚠ 停止条件（契約 §6）該当: rho_opt が v0 間でばらつき、0.95 の境界を跨いで混在している。\
             自己判断で (N1)/(N2) を確定させず Architect へ報告する。"
        );
    }

    // --- b_opt(v0) の単回帰（記述統計のみ・実装の目標値選定には使わない） ---
    println!("\n=== b_opt(v0) 単回帰（記述統計） ===");
    let v0s: Vec<f64> = rho_opt_table.iter().map(|(v0, _, _)| *v0).collect();
    let b_opts: Vec<f64> = rho_opt_table.iter().map(|(_, b, _)| *b).collect();
    let beta = least_squares_slope(&v0s, &b_opts);
    let alpha = mean(&b_opts) - beta * mean(&v0s);
    let max_resid = v0s
        .iter()
        .zip(b_opts.iter())
        .map(|(&v0, &b)| (b - (alpha + beta * v0)).abs())
        .fold(f64::MIN, f64::max);
    println!("b_opt ≈ {alpha:.4} + {beta:.6}*v0 (max residual = {max_resid:.4})");

    // --- 表 A（0.1 刻み・TASK-2-15）との差分 ---
    println!("\n=== 表 A（0.1 刻み・TASK-2-15）との比較 ===");
    let coarse_brake_cmds = [0.5_f64, 0.6, 0.7, 0.8, 0.9, 1.0];
    for &(v0, _, rho_opt) in &rho_opt_table {
        let mut coarse_max_rho = f64::MIN;
        for &bc in &coarse_brake_cmds {
            if let BrakeOutcome::Converged(m) = run_straight_brake(&p, v0, bc) {
                let rho = m.a_ach / brake_decel_verbatim(&env, m.v_mid);
                if rho > coarse_max_rho {
                    coarse_max_rho = rho;
                }
            }
        }
        let delta = rho_opt - coarse_max_rho;
        println!(
            "v0={v0}: coarse max(rho_brake)(0.1刻み)={coarse_max_rho:.4}  \
             refined rho_opt(0.01刻み)={rho_opt:.4}  delta={delta:.4}"
        );
    }

    assert!(min_rho_opt.is_finite());
}

// ============================================================================================
// TASK-2-17: tyre_brake_decel の軸認識化と F-2-17 の判定（表 D）
// ============================================================================================
//
// 契約: `TODO.md` `## TASK-2-17`。`crates/sim-line/src/speed.rs::tyre_brake_decel` を
// 軸認識化した後の再計測。TASK-2-16 のハーネス（`run_straight_brake` / `measure_brake_cell` /
// `argmax_rho` / `brake_cmd_grid` / `KNEE_RANGES` / `KneeRow` / `kappa_peak_verbatim` /
// `least_squares_slope`）を逐語で再利用する。`t_meas_2_16_*` 本体は 1 行も変更しない。

/// `(v0, brake_cmd, a_tyre_old, a_ach, v_mid, slip_f_mean, slip_f_max, slip_r_mean, slip_r_max, bias_used)`。
type TableCRow = (f64, f64, f64, f64, f64, f64, f64, f64, f64, f64);

/// 表 C（TASK-2-16・軸認識化以前のモデル）から転記した参照値（契約 §3.3）。
/// 出所: `docs/phase-2-longitudinal-capacity.md`「# TASK-2-16」§1 表 C（間引きなし・全 55 セル）。
#[rustfmt::skip]
const TABLE_C_REFERENCE: [TableCRow; 55] = [
    (30.0, 0.50, 16.0109, 13.2519, 25.3411, 0.0613, 0.0625, 0.0423, 0.0439, 0.6233),
    (30.0, 0.51, 16.0001, 13.5005, 25.2550, 0.0637, 0.0651, 0.0439, 0.0457, 0.6236),
    (30.0, 0.52, 15.9893, 13.7492, 25.1690, 0.0662, 0.0679, 0.0457, 0.0477, 0.6239),
    (30.0, 0.53, 15.9786, 13.9980, 25.0832, 0.0690, 0.0710, 0.0476, 0.0498, 0.6242),
    (30.0, 0.54, 15.9680, 14.2469, 24.9977, 0.0721, 0.0744, 0.0496, 0.0521, 0.6244),
    (30.0, 0.55, 15.9574, 14.4960, 24.9124, 0.0756, 0.0782, 0.0518, 0.0546, 0.6247),
    (30.0, 0.56, 15.9468, 14.7454, 24.8274, 0.0797, 0.0827, 0.0542, 0.0574, 0.6249),
    (30.0, 0.57, 15.9364, 14.9953, 24.7429, 0.0847, 0.0884, 0.0567, 0.0605, 0.6252),
    (30.0, 0.58, 15.9261, 15.2432, 24.6594, 0.0908, 0.0949, 0.0597, 0.0640, 0.6250),
    (30.0, 0.59, 15.9176, 15.5611, 24.5894, 0.1194, 0.1318, 0.0635, 0.0683, 0.6270),
    (30.0, 0.60, 15.9836, 12.2046, 25.1229, 0.8328, 1.0000, 0.0560, 0.0619, 0.5101),
    (40.0, 0.60, 17.2989, 16.1583, 34.3397, 0.0847, 0.0874, 0.0500, 0.0532, 0.6224),
    (40.0, 0.61, 17.2858, 16.4047, 34.2573, 0.0907, 0.0941, 0.0519, 0.0555, 0.6225),
    (40.0, 0.62, 17.2731, 16.6446, 34.1777, 0.0991, 0.1045, 0.0540, 0.0580, 0.6224),
    (40.0, 0.63, 17.2616, 16.8324, 34.1048, 0.1150, 0.1342, 0.0562, 0.0606, 0.6209),
    (40.0, 0.64, 17.2536, 16.4827, 34.0546, 0.1891, 0.4134, 0.0576, 0.0597, 0.6022),
    (40.0, 0.65, 17.2996, 14.1203, 34.3444, 0.6230, 1.0000, 0.0548, 0.0583, 0.5289),
    (40.0, 0.66, 17.3332, 13.6039, 34.5551, 0.7998, 1.0000, 0.0550, 0.0584, 0.5014),
    (40.0, 0.67, 17.3477, 13.5443, 34.6454, 0.8757, 1.0000, 0.0562, 0.0590, 0.4899),
    (40.0, 0.68, 17.3547, 13.5826, 34.6892, 0.9189, 1.0000, 0.0578, 0.0611, 0.4828),
    (40.0, 0.69, 17.3581, 13.6546, 34.7104, 0.9466, 1.0000, 0.0596, 0.0633, 0.4775),
    (40.0, 0.70, 17.3594, 13.7412, 34.7186, 0.9654, 1.0000, 0.0615, 0.0657, 0.4730),
    (50.0, 0.60, 19.0005, 16.6919, 44.1421, 0.0713, 0.0731, 0.0402, 0.0422, 0.6191),
    (50.0, 0.61, 18.9849, 16.9384, 44.0581, 0.0744, 0.0765, 0.0414, 0.0436, 0.6194),
    (50.0, 0.62, 18.9693, 17.1848, 43.9744, 0.0779, 0.0804, 0.0426, 0.0450, 0.6196),
    (50.0, 0.63, 18.9539, 17.4308, 43.8913, 0.0820, 0.0850, 0.0439, 0.0465, 0.6198),
    (50.0, 0.64, 18.9386, 17.6756, 43.8090, 0.0869, 0.0908, 0.0453, 0.0480, 0.6200),
    (50.0, 0.65, 18.9236, 17.9168, 43.7284, 0.0932, 0.0986, 0.0467, 0.0497, 0.6200),
    (50.0, 0.66, 18.9093, 18.1443, 43.6512, 0.1022, 0.1113, 0.0481, 0.0514, 0.6196),
    (50.0, 0.67, 18.8964, 18.2976, 43.5811, 0.1191, 0.1482, 0.0496, 0.0530, 0.6173),
    (50.0, 0.68, 18.8858, 18.1231, 43.5242, 0.1621, 0.3016, 0.0508, 0.0531, 0.6052),
    (50.0, 0.69, 18.8803, 17.5548, 43.4939, 0.2453, 0.5658, 0.0515, 0.0528, 0.5839),
    (50.0, 0.70, 18.8945, 16.5075, 43.5712, 0.4218, 0.9567, 0.0517, 0.0525, 0.5515),
    (60.0, 0.65, 20.8248, 18.5654, 53.4831, 0.0748, 0.0775, 0.0382, 0.0401, 0.6172),
    (60.0, 0.66, 20.8079, 18.8103, 53.4001, 0.0783, 0.0813, 0.0392, 0.0412, 0.6174),
    (60.0, 0.67, 20.7912, 19.0544, 53.3176, 0.0822, 0.0859, 0.0402, 0.0423, 0.6176),
    (60.0, 0.68, 20.7747, 19.2966, 53.2361, 0.0868, 0.0916, 0.0412, 0.0435, 0.6177),
    (60.0, 0.69, 20.7585, 19.5342, 53.1562, 0.0927, 0.0992, 0.0423, 0.0447, 0.6177),
    (60.0, 0.70, 20.7430, 19.7585, 53.0793, 0.1006, 0.1108, 0.0434, 0.0460, 0.6173),
    (60.0, 0.71, 20.7285, 19.9340, 53.0078, 0.1133, 0.1358, 0.0445, 0.0472, 0.6157),
    (60.0, 0.72, 20.7160, 19.9291, 52.9460, 0.1391, 0.2134, 0.0455, 0.0480, 0.6093),
    (60.0, 0.73, 20.7065, 19.6125, 52.8990, 0.1871, 0.3741, 0.0463, 0.0479, 0.5949),
    (60.0, 0.74, 20.7014, 19.1256, 52.8738, 0.2543, 0.5636, 0.0470, 0.0480, 0.5776),
    (60.0, 0.75, 20.7048, 18.5228, 52.8905, 0.3481, 0.7755, 0.0477, 0.0484, 0.5581),
    (70.0, 0.70, 22.7552, 20.5367, 62.7860, 0.0777, 0.0812, 0.0365, 0.0382, 0.6154),
    (70.0, 0.71, 22.7379, 20.7793, 62.7040, 0.0813, 0.0855, 0.0373, 0.0391, 0.6156),
    (70.0, 0.72, 22.7208, 21.0198, 62.6228, 0.0855, 0.0907, 0.0381, 0.0400, 0.6157),
    (70.0, 0.73, 22.7040, 21.2561, 62.5431, 0.0907, 0.0975, 0.0389, 0.0409, 0.6157),
    (70.0, 0.74, 22.6876, 21.4823, 62.4656, 0.0973, 0.1070, 0.0398, 0.0419, 0.6154),
    (70.0, 0.75, 22.6721, 21.6807, 62.3920, 0.1066, 0.1232, 0.0407, 0.0429, 0.6145),
    (70.0, 0.76, 22.6580, 21.7950, 62.3249, 0.1219, 0.1598, 0.0415, 0.0437, 0.6116),
    (70.0, 0.77, 22.6460, 21.7065, 62.2681, 0.1498, 0.2463, 0.0423, 0.0443, 0.6036),
    (70.0, 0.78, 22.6370, 21.3873, 62.2255, 0.1931, 0.3808, 0.0430, 0.0445, 0.5905),
    (70.0, 0.79, 22.6318, 20.9606, 62.2008, 0.2484, 0.5289, 0.0437, 0.0449, 0.5758),
    (70.0, 0.80, 22.6318, 20.4926, 62.2004, 0.3156, 0.6820, 0.0443, 0.0454, 0.5604),
];

/// T-MEAS-2-17（計測ジョブ）: 表 D（軸認識化後の膝区間再計測）+ F-2-17 判定 + G-2-17。
///
/// `cargo test --release -p sim-line --test envelope_vs_vehicle -- --ignored --nocapture t_meas_2_17_brake_axle_aware_remeasure`
#[test]
#[ignore = "TASK-2-17 の計測ジョブ。--ignored --nocapture で実行し docs/phase-2-longitudinal-capacity.md へ転記する。"]
fn t_meas_2_17_brake_axle_aware_remeasure() {
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);
    let kappa_peak = kappa_peak_verbatim(&p);

    println!("=== T-MEAS-2-17: table D (axle-aware tyre_brake_decel resweep) ===");
    println!(
        "v0[m/s]  brake_cmd  a_ach[m/s^2]  v_mid[m/s]  a_brk_prof  a_brk_plan  a_tyre  a_torque  \
         rho_brake  slip_f(mean/max)  slip_r(mean/max)  bias_f_used"
    );

    let mut rows: Vec<KneeRow> = Vec::new();
    for &(v0, lo, hi) in &KNEE_RANGES {
        let mut cells: Vec<(f64, BrakeMeasurement)> = Vec::new();
        for bc in brake_cmd_grid(lo, hi) {
            if let Some(cell) = measure_brake_cell(&p, &env, v0, bc) {
                cells.push(cell);
            }
        }
        assert!(
            !cells.is_empty(),
            "v0={v0}: no CONVERGED cell in the knee range [{lo}, {hi}]; cannot judge F-2-17"
        );
        rows.push(KneeRow {
            v0,
            lo,
            hi,
            cells,
            extended: false,
        });
    }

    // --- 端点規則（TASK-2-16 §2 と同一手順。契約 §3.2 で再適用が指定されている） ---
    println!("\n=== 端点規則チェック ===");
    for row in rows.iter_mut() {
        let (b_opt, _) = argmax_rho(&env, &row.cells);
        let at_lo = (b_opt - row.lo).abs() < 1e-9;
        let at_hi = (b_opt - row.hi).abs() < 1e-9;
        if !(at_lo || at_hi) {
            continue;
        }
        row.extended = true;
        let (ext_lo, ext_hi) = if at_lo {
            (row.lo - 0.05, row.lo - 0.01)
        } else {
            (row.hi + 0.01, row.hi + 0.05)
        };
        println!(
            "v0={}: b_opt={b_opt:.2} は{}端に一致 -> {ext_lo:.2}..={ext_hi:.2} を追加掃引",
            row.v0,
            if at_lo { "下" } else { "上" }
        );
        for bc in brake_cmd_grid(ext_lo, ext_hi) {
            if let Some(cell) = measure_brake_cell(&p, &env, row.v0, bc) {
                row.cells.push(cell);
            }
        }
        if at_lo {
            row.lo = ext_lo;
        } else {
            row.hi = ext_hi;
        }
    }

    // --- 表 C との新旧比較 + 実機側ビット同一性チェック（契約 §3.3・本タスク最強の自己検証） ---
    println!("\n=== 表 C（TASK-2-16・旧モデル）との新旧比較 + 実機側ビット同一性チェック ===");
    let mut any_monotonicity_violation = false;
    let mut any_vehicle_mismatch = false;
    let mut checked_cells = 0usize;
    let mut match_count = 0usize;
    for row in &rows {
        for (bc, m) in &row.cells {
            let Some(&(
                _,
                _,
                a_tyre_old,
                a_ach_ref,
                v_mid_ref,
                sfm_ref,
                sfx_ref,
                srm_ref,
                srx_ref,
                bias_ref,
            )) = TABLE_C_REFERENCE
                .iter()
                .find(|(rv0, rbc, ..)| (*rv0 - row.v0).abs() < 1e-9 && (*rbc - *bc).abs() < 1e-9)
            else {
                // 端点規則で延長したセルは表 C に存在しない（対象外・比較しない）。
                continue;
            };
            checked_cells += 1;
            let a_tyre_new = env.tyre_brake_decel(m.v_mid, 0.0, 1.0, 0.0);
            let ratio = a_tyre_new / a_tyre_old;
            if ratio > 1.0 + 1e-9 {
                any_monotonicity_violation = true;
                println!(
                    "⚠ v0={} bc={bc}: a_tyre_new/a_tyre_old = {ratio:.6} > 1.0（単調性補題違反）",
                    row.v0
                );
            }
            let vehicle_match = (m.a_ach - a_ach_ref).abs() < 5e-5
                && (m.v_mid - v_mid_ref).abs() < 5e-5
                && (m.slip_f_mean - sfm_ref).abs() < 5e-5
                && (m.slip_f_max - sfx_ref).abs() < 5e-5
                && (m.slip_r_mean - srm_ref).abs() < 5e-5
                && (m.slip_r_max - srx_ref).abs() < 5e-5
                && (m.bias_used - bias_ref).abs() < 5e-5;
            if vehicle_match {
                match_count += 1;
            } else {
                any_vehicle_mismatch = true;
                println!(
                    "⚠ v0={} bc={bc}: 実機側測定量が表 C と印字精度で一致しない \
                     (a_ach={:.4} vs {a_ach_ref:.4}, v_mid={:.4} vs {v_mid_ref:.4})",
                    row.v0, m.a_ach, m.v_mid
                );
            }
            println!(
                "v0={} bc={bc:.2}: a_tyre_old={a_tyre_old:.4} a_tyre_new={a_tyre_new:.4} ratio={ratio:.4}",
                row.v0
            );
        }
    }
    if any_monotonicity_violation {
        println!(
            "\n⚠ 停止条件（契約 §6）該当: a_tyre_new が a_tyre_old を上回るセルがある \
             （単調性補題 §2.3 違反 = 実装バグ）。Architect へ報告する。"
        );
    } else {
        println!("\n単調性補題（§2.3）: 全セルで a_tyre_new <= a_tyre_old を確認。");
    }
    if any_vehicle_mismatch {
        println!(
            "\n⚠ 停止条件（契約 §6）該当: 実機側測定量が表 C とビット一致しない \
             （修正が sim-line の外へ漏れている）。Architect へ報告する。"
        );
    } else {
        println!(
            "\n実機側測定量（a_ach/v_mid/slip_*/bias_used）は表 C と全 {checked_cells} セル中 \
             {match_count} セルで印字精度で一致。"
        );
    }

    // --- rho_opt / b_opt（延長後） ---
    println!("\n=== rho_opt / b_opt（延長後） ===");
    let mut rho_opt_table: Vec<(f64, f64, f64)> = Vec::new();
    let mut still_at_edge = false;
    let mut knee_off_target = false;
    for row in &rows {
        let (b_opt, rho_opt) = argmax_rho(&env, &row.cells);
        let at_edge =
            row.extended && ((b_opt - row.lo).abs() < 1e-9 || (b_opt - row.hi).abs() < 1e-9);
        if at_edge {
            still_at_edge = true;
        }
        let slip_f_at_opt = row
            .cells
            .iter()
            .find(|(bc, _)| (*bc - b_opt).abs() < 1e-9)
            .map(|(_, m)| m.slip_f_mean)
            .unwrap_or(f64::NAN);
        let slip_ratio = slip_f_at_opt / kappa_peak;
        if !(0.5..=2.0).contains(&slip_ratio) {
            knee_off_target = true;
        }
        println!(
            "v0={}: b_opt={b_opt:.2} rho_opt={rho_opt:.4} extended={} at_edge_after_extension={at_edge} \
             slip_f(b_opt)/kappa_peak={slip_ratio:.4}",
            row.v0, row.extended
        );
        rho_opt_table.push((row.v0, b_opt, rho_opt));
    }
    if still_at_edge {
        println!(
            "\n⚠ 停止条件（契約 §6）該当: 端点延長後もなお b_opt が区間端に留まる v0 がある。\
             Architect へ報告する。"
        );
    }
    if knee_off_target {
        println!(
            "\n⚠ 停止条件（契約 §6）該当: slip_f(b_opt)/kappa_peak が 0.5..=2.0 の帯を外れた v0 がある。\
             Architect へ報告する。"
        );
    }

    // --- G-2-17: 1.0 - rho_opt（符号付き。悲観側チェック） ---
    println!("\n=== G-2-17: 1.0 - rho_opt（符号付き） ===");
    let mut any_pessimistic = false;
    for &(v0, _, rho_opt) in &rho_opt_table {
        let g = 1.0 - rho_opt;
        println!(
            "v0={v0}: 1.0 - rho_opt = {g:.4}{}",
            if g < 0.0 {
                "（rho_opt > 1.0: 悲観側）"
            } else {
                ""
            }
        );
        if g < 0.0 {
            any_pessimistic = true;
        }
    }
    if any_pessimistic {
        println!(
            "\n補足報告義務 G-2-17 該当: rho_opt > 1.0 の v0 が存在する（実機が新モデルの計画を \
             上回る＝悲観側）。是正判断は Architect に委ねる。モデルを悲観方向へ戻すための \
             追加の係数・クランプ・調整はここでは入れていない。"
        );
    }

    // --- F-2-17 判定（契約 §1 の述語を一字一句そのまま適用） ---
    println!("\n=== F-2-17 判定 ===");
    let min_rho_opt = rho_opt_table
        .iter()
        .map(|(_, _, r)| *r)
        .fold(f64::INFINITY, f64::min);
    let max_rho_opt = rho_opt_table
        .iter()
        .map(|(_, _, r)| *r)
        .fold(f64::MIN, f64::max);
    let spread = max_rho_opt - min_rho_opt;
    let all_above = rho_opt_table.iter().all(|(_, _, r)| *r >= 0.95);
    println!(
        "min(rho_opt)={min_rho_opt:.4} max(rho_opt)={max_rho_opt:.4} spread={spread:.4} \
         all_v0_>=0.95:{all_above}"
    );
    if all_above && spread <= 0.03 {
        println!(
            "=== 結論: F-2-17 成立 -> 軸認識化で速度依存性が原因側から消えた。\
             A_BRAKE_SAFETY は不要。 ==="
        );
    } else if !all_above {
        println!(
            "=== 結論: F-2-17 不成立（5 点すべてが >= 0.95 ではない）。\
             min(rho_opt)={min_rho_opt:.4}, spread={spread:.4} が「真に定数安全率が要る分」の候補 \
             （Sonnet は値を選ばない・A_BRAKE_SAFETY を定義しない）。 ==="
        );
    } else {
        println!(
            "⚠ 停止条件（契約 §6）該当: F-2-17 が成立・不成立のどちらにも素直に落ちない \
             （全点 >= 0.95 だがスプレッド {spread:.4} > 0.03）。自己判断で解釈を作らずに \
             Architect へ報告する。"
        );
    }

    assert!(min_rho_opt.is_finite());
}

// ============================================================================================
// TASK-2-18: (M2) 是正 — ブレーキペダルのタイヤ限界フィードフォワードと F-2-18 の判定
// ============================================================================================
//
// 契約: `TODO.md` `## TASK-2-18`。§2.1 の導出式
// `pedal_cap(v,κ) = tyre_brake_decel(v,0,1,v²|κ|) / max_brake_decel` を直線制動（κ=0）で
// 評価し、TASK-2-16 が独立に測った `b_opt(v0)` と比較する。`b_opt` はテスト内の参照定数
// としてのみ使う（契約 §3.2）——`controller.rs`/`speed.rs` には一切書かない。

/// `controller.rs::Controller::tyre_brake_pedal_cap`（private のため呼べない）の逐語再現。
/// κ=0（直線制動）なので `a_lat=0`。
fn pedal_cap_verbatim(env: &PerformanceEnvelope, v: f64) -> f64 {
    let a_tyre = env.tyre_brake_decel(v, 0.0, 1.0, 0.0);
    let a_full = env.max_brake_decel;
    if a_tyre < a_full && a_full > 1.0e-6 {
        (a_tyre / a_full).clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// TASK-2-16 が独立に測った `b_opt(v0)`（検証標的。実装には使わない）。
/// 出所: `docs/phase-2-longitudinal-capacity.md`「# TASK-2-16」§2。
const B_OPT_REFERENCE: [(f64, f64); 5] = [
    (30.0, 0.59),
    (40.0, 0.63),
    (50.0, 0.67),
    (60.0, 0.72),
    (70.0, 0.76),
];

/// T-MEAS-2-18（計測ジョブ）: F-2-18 判定（`pedal_cap` vs 独立実測 `b_opt`）。
///
/// `cargo test --release -p sim-line --test envelope_vs_vehicle -- --ignored --nocapture t_meas_2_18_brake_pedal_cap_vs_measured_optimum`
#[test]
#[ignore = "TASK-2-18 の計測ジョブ。--ignored --nocapture で実行し docs/phase-2-longitudinal-capacity.md へ転記する。"]
fn t_meas_2_18_brake_pedal_cap_vs_measured_optimum() {
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);

    // TASK-2-16 表 D（膝区間再掃引）の `b_opt` 行における `v_mid`（独立に実測済みの参照値）。
    // 出所: `docs/phase-2-longitudinal-capacity.md`「# TASK-2-16」§1 表 C。
    // v0=30->0.59行, 40->0.63行, 50->0.67行, 60->0.72行, 70->0.76行の v_mid 列。
    const V_MID_AT_B_OPT_REFERENCE: [(f64, f64); 5] = [
        (30.0, 24.5894),
        (40.0, 34.1048),
        (50.0, 43.5811),
        (60.0, 52.9460),
        (70.0, 62.3249),
    ];

    println!("=== T-MEAS-2-18: F-2-18 / F-2-18' (pedal_cap vs measured b_opt) ===");
    println!(
        "v0[m/s]  pedal_cap(v0)  pedal_cap(v_mid)  b_opt(TASK-2-16)  diff_v0  diff_mid  \
         v0_in[0,0.01]?  mid_in[0,0.01]?"
    );

    let mut all_in_range_v0 = true;
    let mut all_in_range_mid = true;
    for (&(v0, b_opt), &(v0_check, v_mid)) in
        B_OPT_REFERENCE.iter().zip(V_MID_AT_B_OPT_REFERENCE.iter())
    {
        debug_assert!((v0 - v0_check).abs() < 1e-9);
        // 契約 §2.1 の導出式（κ=0・直線制動なので a_lat=0）。所見 K: 正しい述語は v_mid 評価。
        let pedal_cap_v0 = pedal_cap_verbatim(&env, v0);
        let pedal_cap_mid = pedal_cap_verbatim(&env, v_mid);
        let diff_v0 = pedal_cap_v0 - b_opt;
        let diff_mid = pedal_cap_mid - b_opt;
        let in_range_v0 = (0.0..=0.01).contains(&diff_v0);
        let in_range_mid = (0.0..=0.01).contains(&diff_mid);
        if !in_range_v0 {
            all_in_range_v0 = false;
        }
        if !in_range_mid {
            all_in_range_mid = false;
        }
        println!(
            "{v0:6.1}  {pedal_cap_v0:12.4}  {pedal_cap_mid:16.4}  {b_opt:16.4}  {diff_v0:+8.4}  \
             {diff_mid:+8.4}  {}  {}",
            if in_range_v0 { "yes" } else { "NO" },
            if in_range_mid { "yes" } else { "NO" }
        );
    }

    println!("\n=== F-2-18 判定（v0 評価・撤回済みの旧述語。履歴として保持） ===");
    if all_in_range_v0 {
        println!("結論: F-2-18 成立 -> 5 点すべてで pedal_cap(v0)-b_opt が [0.0, 0.01] に収まる。");
    } else {
        println!(
            "結論: F-2-18 不成立: pedal_cap(v0)-b_opt が [0.0, 0.01] を外れる点がある（上表参照）。\
             TASK-2-18 監査 所見 K: この述語自体が誤り（正しくは v_mid 評価）——下記 F-2-18' を見よ。"
        );
    }

    println!("\n=== F-2-18' 判定（v_mid 評価・所見 K で訂正・本タスクで定着） ===");
    if all_in_range_mid {
        println!(
            "=== 結論: F-2-18' 成立 -> 5 点すべてで pedal_cap(v_mid)-b_opt が [0.0, 0.01] に収まる。\
             (M2) の是正は較正なしの導出として妥当である。 ==="
        );
    } else {
        println!(
            "⚠ 停止条件（契約 §6）該当: F-2-18' が不成立（所見 K の訂正自体が誤っていることになる。\
             重大）。Architect へ報告する。"
        );
    }

    assert!(env.max_brake_decel.is_finite());
}

// ============================================================================================
// TASK-2-19 §3: pedal_cap の安全余裕を測る（G-2-19）— 計測のみ・新しい定数は導入しない
// ============================================================================================
//
// 契約: `TODO.md` `## TASK-2-19` §3。`run_straight_brake` / `brake_decel_verbatim` /
// `kappa_peak_verbatim` / `pedal_cap_verbatim`（すべて上で定義済み）を逐語で再利用する。
// `f` は掃引パラメータであり、実装に定着させる定数ではない（§1・CRITICAL）。

const F_SWEEP: [f64; 9] = [1.00, 0.99, 0.98, 0.97, 0.96, 0.95, 0.94, 0.92, 0.90];

struct SweepRow {
    v0: f64,
    f: f64,
    m: BrakeMeasurement,
}

/// T-MEAS-2-19（計測ジョブ）: `pedal_cap(v_mid)·f` 掃引 + `f_safe(v0)`/`f_loss(v0)` 判定（G-2-19）。
///
/// `cargo test --release -p sim-line --test envelope_vs_vehicle -- --ignored --nocapture t_meas_2_19_brake_cap_margin_sweep`
#[test]
#[ignore = "TASK-2-19 の計測ジョブ。--ignored --nocapture で実行し docs/phase-2-longitudinal-capacity.md へ転記する。"]
fn t_meas_2_19_brake_cap_margin_sweep() {
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);
    let kappa_peak = kappa_peak_verbatim(&p);

    // TASK-2-16 表 D の `b_opt` 行における `v_mid`（§2 と同一の参照値）。
    const V_MID_AT_B_OPT_REFERENCE: [(f64, f64); 5] = [
        (30.0, 24.5894),
        (40.0, 34.1048),
        (50.0, 43.5811),
        (60.0, 52.9460),
        (70.0, 62.3249),
    ];

    println!("=== T-MEAS-2-19: pedal_cap(v_mid)*f sweep (G-2-19)。kappa_peak={kappa_peak:.4} ===");
    println!(
        "v0[m/s]  f     brake_cmd  a_ach[m/s^2]  v_mid[m/s]  slip_f(mean/max)  \
         slip_r(mean/max)  bias_f_used  rho"
    );

    let mut all_rows: Vec<SweepRow> = Vec::new();
    for &(v0, v_mid_ref) in &V_MID_AT_B_OPT_REFERENCE {
        let pedal_cap = pedal_cap_verbatim(&env, v_mid_ref);
        for &f in &F_SWEEP {
            let brake_cmd = pedal_cap * f;
            match run_straight_brake(&p, v0, brake_cmd) {
                BrakeOutcome::Converged(m) => {
                    let rho = m.a_ach / brake_decel_verbatim(&env, m.v_mid);
                    println!(
                        "{v0:6.1}  {f:.2}  {brake_cmd:9.4}  {:12.4}  {:10.4}  {:6.4}/{:6.4}  \
                         {:6.4}/{:6.4}  {:11.4}  {rho:7.4}",
                        m.a_ach,
                        m.v_mid,
                        m.slip_f_mean,
                        m.slip_f_max,
                        m.slip_r_mean,
                        m.slip_r_max,
                        m.bias_used
                    );
                    all_rows.push(SweepRow { v0, f, m });
                }
                BrakeOutcome::Departed(reason) => {
                    println!("{v0:6.1}  {f:.2}  {brake_cmd:9.4}  DEPARTED: {reason}");
                }
            }
        }
    }

    // --- f_safe(v0) / f_loss(v0) ---
    println!(
        "\n=== f_safe(v0) / f_loss(v0)（判定式: slip_f_max <= kappa_peak={kappa_peak:.4}、\
         出所は kappa_peak_verbatim=TASK-2-17 と同一式） ==="
    );
    let mut f_safe_table: Vec<(f64, f64, f64)> = Vec::new(); // (v0, f_safe, f_loss)
    let mut any_f_safe_missing = false;
    for &(v0, _) in &V_MID_AT_B_OPT_REFERENCE {
        let rows_for_v0: Vec<&SweepRow> = all_rows
            .iter()
            .filter(|r| (r.v0 - v0).abs() < 1e-9)
            .collect();
        let a_ach_at_f1 = rows_for_v0
            .iter()
            .find(|r| (r.f - 1.00).abs() < 1e-9)
            .map(|r| r.m.a_ach);
        let mut candidates: Vec<&SweepRow> = rows_for_v0
            .iter()
            .copied()
            .filter(|r| r.m.slip_f_max <= kappa_peak)
            .collect();
        candidates.sort_by(|a, b| b.f.partial_cmp(&a.f).unwrap());
        if let Some(best) = candidates.first() {
            let f_loss = match a_ach_at_f1 {
                Some(a1) if a1 > 1e-9 => (a1 - best.m.a_ach) / a1,
                _ => f64::NAN,
            };
            println!(
                "v0={v0}: f_safe={:.2} a_ach={:.4} slip_f_max={:.4}  f_loss={:.4} ({:.2}%)",
                best.f,
                best.m.a_ach,
                best.m.slip_f_max,
                f_loss,
                f_loss * 100.0
            );
            f_safe_table.push((v0, best.f, f_loss));
        } else {
            any_f_safe_missing = true;
            println!("v0={v0}: f=0.90 でも slip_f_max <= kappa_peak を満たすセルが無い");
        }
    }

    if any_f_safe_missing {
        println!(
            "\n⚠ 停止条件（契約 §6）該当: f=0.90 でも f_safe が見つからない v0 がある。\
             利用率係数では届かない——設計判断が変わる。Architect へ報告する。"
        );
        assert!(env.max_brake_decel.is_finite());
        return;
    }

    // --- G-2-19 判定 ---
    println!("\n=== G-2-19 判定 ===");
    let min_f_safe = f_safe_table
        .iter()
        .map(|(_, f, _)| *f)
        .fold(f64::INFINITY, f64::min);
    let max_f_safe = f_safe_table
        .iter()
        .map(|(_, f, _)| *f)
        .fold(f64::MIN, f64::max);
    let spread = max_f_safe - min_f_safe;
    let max_f_loss = f_safe_table
        .iter()
        .map(|(_, _, l)| *l)
        .fold(f64::MIN, f64::max);
    println!(
        "min(f_safe)={min_f_safe:.2} max(f_safe)={max_f_safe:.2} spread={spread:.2} \
         max(f_loss)={max_f_loss:.4} ({:.2}%)",
        max_f_loss * 100.0
    );
    if spread <= 0.03 && max_f_loss < 0.03 {
        println!(
            "=== 結論: G-2-19 成立 -> f_safe は速度に対しておおむね平坦（spread <= 0.03）で \
             f_loss は 3% 未満。単一の速度非依存な利用率係数（A_LAT_SAFETY と同型）で足りる。 ==="
        );
    } else if spread > 0.03 {
        println!(
            "=== 結論: G-2-19 不成立（f_safe が速度依存・spread={spread:.2} > 0.03）-> \
             余裕もまた構造的に速度依存であり、「定数ではなくモデルを直す」判断になる。 ==="
        );
    } else {
        println!(
            "=== 結論: G-2-19 不成立（f_loss={max_f_loss:.4} が 3% 以上）-> \
             余裕の代償（ラップタイム損失）が大きい。 ==="
        );
    }

    println!(
        "\nSonnet はここで停止する。f_safe/f_loss の値がどちらに転んでも根拠として実装へ\
         係数を入れない（契約 §3/§6・Round 2 は無い）。"
    );

    assert!(env.max_brake_decel.is_finite());
}

// ============================================================================================
// TASK-2-20 §2: 崖の位置を決める（所見 O・H-2-20-a） — 計測のみ・コード凍結
// ============================================================================================
//
// 契約: `TODO.md` `## TASK-2-20` §2。`run_straight_brake` / `pedal_cap_verbatim`
// （すべて上で定義済み）を逐語で再利用する。`t_meas_2_19_*` の本体は変更しない。

/// v0=30 の `f` を 0.002 刻みで掃引する（`t_meas_2_19_brake_cap_margin_sweep` より細かい）。
const F_CLIFF_SWEEP_30: [f64; 11] = [
    0.990, 0.988, 0.986, 0.984, 0.982, 0.980, 0.978, 0.976, 0.974, 0.972, 0.970,
];

/// T-MEAS-2-20-a（計測ジョブ）: v0=30 の崖の位置を 0.002 刻みで特定する（H-2-20-a）。
///
/// `cargo test --release -p sim-line --test envelope_vs_vehicle -- --ignored --nocapture t_meas_2_20_cliff_localisation`
#[test]
#[ignore = "TASK-2-20 の計測ジョブ。--ignored --nocapture で実行し docs/phase-2-longitudinal-capacity.md へ転記する。"]
fn t_meas_2_20_cliff_localisation() {
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);

    const V0: f64 = 30.0;
    const V_MID_REF: f64 = 24.5894; // TASK-2-16 表 D の b_opt 行（v0=30）と同一の参照値。
    let pedal_cap = pedal_cap_verbatim(&env, V_MID_REF);

    println!("=== T-MEAS-2-20-a: v0=30 の崖の位置（H-2-20-a・0.002 刻み） ===");
    println!("pedal_cap(v_mid={V_MID_REF})={pedal_cap:.4}");
    println!("f       brake_cmd  a_ach[m/s^2]  v_mid[m/s]  slip_f(mean/max)  slip_r(mean/max)");

    let mut f_cliff: Option<f64> = None; // slip_f_max > 0.5 を満たす最小の f。
    for &f in &F_CLIFF_SWEEP_30 {
        let brake_cmd = pedal_cap * f;
        match run_straight_brake(&p, V0, brake_cmd) {
            BrakeOutcome::Converged(m) => {
                println!(
                    "{f:.3}  {brake_cmd:9.4}  {:12.4}  {:10.4}  {:6.4}/{:6.4}  {:6.4}/{:6.4}",
                    m.a_ach, m.v_mid, m.slip_f_mean, m.slip_f_max, m.slip_r_mean, m.slip_r_max
                );
                if m.slip_f_max > 0.5 {
                    // 降順に掃引しているので、最後に上書きされた値が「0.5 を超える最小の f」。
                    f_cliff = Some(f);
                }
            }
            BrakeOutcome::Departed(reason) => {
                println!("{f:.3}  {brake_cmd:9.4}  DEPARTED: {reason}");
            }
        }
    }

    println!("\n=== H-2-20-a 判定 ===");
    match f_cliff {
        Some(fc) => {
            println!("f_cliff(30) = {fc:.3}（slip_f_max > 0.5 を満たす最小の f）");
            if fc >= 0.980 {
                println!(
                    "=== 結論: H-2-20-a 成立 -> f_cliff(30)={fc:.3} >= 0.980。\
                     f=0.95 は崖から f にして {:.3} 以上離れている。 ===",
                    fc - 0.95
                );
            } else {
                println!(
                    "⚠ 停止条件（契約 §6）該当: H-2-20-a 不成立（崖が 0.98 より下にある・\
                     f_cliff={fc:.3}）。余裕の見積もりが崩れる——Architect へ報告する。"
                );
            }
        }
        None => {
            println!(
                "掃引範囲 {:.3}..={:.3} の全点で slip_f_max <= 0.5 だった（崖はこの範囲より \
                 f が小さい側、または既に検出できない）。",
                F_CLIFF_SWEEP_30[F_CLIFF_SWEEP_30.len() - 1],
                F_CLIFF_SWEEP_30[0]
            );
            println!(
                "=== 結論: H-2-20-a 成立（保守的な読み方）-> 掃引範囲内に崖が見つからず、\
                 少なくとも 0.970 まで安全側。 ==="
            );
        }
    }

    assert!(env.max_brake_decel.is_finite());
}

// ============================================================================================
// TASK-2-20 §3: 複合荷重での利用率（所見 R・H-2-20-b・本タスクの中心） — 計測のみ・コード凍結
// ============================================================================================
//
// 契約: `TODO.md` `## TASK-2-20` §3。`run_one` / `sweep_with_extension` / `ComboMeasurement`
// （TASK-2-10/2-15 で導入済み）を逐語で再利用する。`run_corner_then_brake`
// （`brake=1.0` 固定・`t_meas_2_15_*` が使う）は変更しない——可変 `brake_cmd` 版として
// 新規に `run_corner_then_brake_at` を追加する（構造はフェーズ 1/フェーズ 2 とも逐語同型）。

/// `controller.rs::tyre_brake_pedal_cap` の逐語再現（`a_lat` を直接受け取る版）。
/// `pedal_cap_verbatim`（κ=0 の直線制動専用・上で定義済み）はそのまま残し、
/// 複合荷重（`a_lat != 0`）用にこちらを追加する。
fn pedal_cap_verbatim_with_alat(env: &PerformanceEnvelope, v: f64, a_lat: f64) -> f64 {
    let a_tyre = env.tyre_brake_decel(v, 0.0, 1.0, a_lat);
    let a_full = env.max_brake_decel;
    if a_tyre < a_full && a_full > 1.0e-6 {
        (a_tyre / a_full).clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// `run_corner_then_brake`（上で定義済み・`t_meas_2_15_*` が使う・変更禁止）の
/// フェーズ 1（定常旋回への収束）はそのまま、フェーズ 2 の `brake: 1.0` 固定を
/// 可変 `brake_cmd` に置き換えただけの構造同型コピー。
fn run_corner_then_brake_at(
    p: &VehicleParams,
    v_target: f64,
    steer: f64,
    brake_cmd: f64,
) -> ComboOutcome {
    let g = FlatGround::asphalt(0.0);
    let mut v = car(p, v_target);
    let mut throttle = 0.15_f64;
    let gear: i8 = if v_target < 24.0 { 3 } else { 4 };
    let mut airborne_run = [0u32; 4];
    let mut samples: Vec<Sample> = Vec::with_capacity(WINDOW_A_TICKS + WINDOW_B_TICKS);

    // --- フェーズ 1: 定常旋回への収束（`run_corner_then_brake` と同一）。---
    for i in 0..RUN_TICKS {
        let s = v.state();
        let speed = s.velocity.length();
        if speed < v_target * 0.6 {
            return ComboOutcome::Departed("cornering: velocity collapsed below 0.6x target");
        }
        let beta = beta_of(s.orientation, s.velocity);
        if beta.abs() > 0.5 {
            return ComboOutcome::Departed("cornering: spin (|beta| > 0.5 rad)");
        }
        if s.recovered_steps != 0 {
            return ComboOutcome::Departed("cornering: recovered_steps != 0");
        }
        if !(s.velocity.x.is_finite()
            && s.velocity.y.is_finite()
            && s.velocity.z.is_finite()
            && s.angular_velocity.y.is_finite())
        {
            return ComboOutcome::Departed("cornering: non-finite state");
        }
        for (wi, wheel) in s.wheels.iter().enumerate() {
            if wheel.grounded {
                airborne_run[wi] = 0;
            } else {
                airborne_run[wi] += 1;
                if airborne_run[wi] > AIRBORNE_LIMIT_TICKS {
                    return ComboOutcome::Departed("cornering: wheel airborne > 0.5s");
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
                fz: [0.0; 4],
                alpha_f: 0.0,
                alpha_r: 0.0,
                steer_angle_f: 0.0,
            });
        }
    }

    debug_assert_eq!(samples.len(), WINDOW_A_TICKS + WINDOW_B_TICKS);
    let window_b = &samples[0..WINDOW_B_TICKS];
    let window_a = &samples[WINDOW_B_TICKS..];
    if !window_ok(window_b, v_target, PHYSICS_DT) || !window_ok(window_a, v_target, PHYSICS_DT) {
        return ComboOutcome::UnsteadyCornering;
    }
    let a_lat = mean(
        &window_a
            .iter()
            .map(|s| s.v * s.yaw_rate.abs())
            .collect::<Vec<_>>(),
    );

    // --- フェーズ 2: 同じ steer を保持したまま、可変 `brake_cmd` を入れる。---
    let mut ts: Vec<f64> = Vec::with_capacity(BRAKE_WINDOW_TICKS);
    let mut vs: Vec<f64> = Vec::with_capacity(BRAKE_WINDOW_TICKS);
    let mut slip_f: Vec<f64> = Vec::with_capacity(BRAKE_WINDOW_TICKS);
    let mut slip_r: Vec<f64> = Vec::with_capacity(BRAKE_WINDOW_TICKS);

    for i in 0..BRAKE_RUN_TICKS {
        let s = v.state();
        let speed = s.velocity.length();
        if speed < v_target * 0.3 {
            return ComboOutcome::Departed("braking: velocity collapsed below 0.3x v_target");
        }
        let beta = beta_of(s.orientation, s.velocity);
        if beta.abs() > 0.5 {
            return ComboOutcome::Departed("braking: spin (|beta| > 0.5 rad)");
        }
        if s.recovered_steps != 0 {
            return ComboOutcome::Departed("braking: recovered_steps != 0");
        }
        if !s.wheels.iter().all(|w| w.grounded) {
            return ComboOutcome::Departed("braking: wheel airborne");
        }

        v.step(
            &ControlInput {
                steer,
                throttle: 0.0,
                brake: brake_cmd,
                clutch: 0.0,
                gear,
                drs: false,
            },
            &g,
            &[],
            PHYSICS_DT,
        );

        if i >= BRAKE_SETTLE_TICKS {
            let s2 = v.state();
            ts.push((i - BRAKE_SETTLE_TICKS) as f64 * PHYSICS_DT);
            vs.push(s2.velocity.length());
            slip_f.push(0.5 * (s2.wheels[0].slip_ratio.abs() + s2.wheels[1].slip_ratio.abs()));
            slip_r.push(0.5 * (s2.wheels[2].slip_ratio.abs() + s2.wheels[3].slip_ratio.abs()));
        }
    }

    let a_ach = -least_squares_slope(&ts, &vs);
    let v_mid = vs[vs.len() / 2];

    ComboOutcome::Converged(ComboMeasurement {
        a_lat,
        a_ach,
        v_mid,
        slip_f_mean: mean(&slip_f),
        slip_f_max: slip_f.iter().cloned().fold(f64::MIN, f64::max),
        slip_r_mean: mean(&slip_r),
        slip_r_max: slip_r.iter().cloned().fold(f64::MIN, f64::max),
    })
}

const F_SWEEP_2_20: [f64; 7] = [1.00, 0.98, 0.96, 0.95, 0.94, 0.92, 0.90];

/// T-MEAS-2-20-b（計測ジョブ）: 複合荷重（旋回 + 制動）での `f=0.95` の妥当性判定（H-2-20-b）。
///
/// `cargo test --release -p sim-line --test envelope_vs_vehicle -- --ignored --nocapture t_meas_2_20_combined_load_utilisation`
#[test]
#[ignore = "TASK-2-20 の計測ジョブ。--ignored --nocapture で実行し docs/phase-2-longitudinal-capacity.md へ転記する。"]
fn t_meas_2_20_combined_load_utilisation() {
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);
    let kappa_peak = kappa_peak_verbatim(&p);

    println!("=== T-MEAS-2-20-b: combined cornering + braking utilisation sweep (H-2-20-b) ===");
    println!("kappa_peak={kappa_peak:.4}");

    struct ComboRow {
        v0: f64,
        level_label: &'static str,
        k: i64,
        f: f64,
        m: ComboMeasurement,
    }

    let mut rows: Vec<ComboRow> = Vec::new();
    let mut any_infeasible_level = false;

    for &v0 in &[30.0_f64, 50.0, 70.0] {
        // `t_meas_2_10_*`/`t_meas_2_15_*` と同一のグリッド（`steer = -(k)*0.005`）で
        // 最大 a_lat 点（`k_max`）を求め、0%（k=0）/約 30%/約 60% の 3 水準を作る
        // （新しい steer パラメータ化は発明しない・契約 §3）。
        let sweep = sweep_with_extension(&p, v0);
        let Some((k_max, m_max)) = sweep.best else {
            println!("v0={v0}: 定常旋回が CONVERGED しないため実施不能（全水準スキップ）");
            any_infeasible_level = true;
            continue;
        };
        println!(
            "v0={v0}: k_max={k_max} (a_lat_max={:.4}) — 3 水準を導出",
            m_max.a_lat
        );

        let levels: [(&'static str, i64); 3] = [
            ("~0%", 0),
            ("~30%", (0.3 * k_max as f64).round() as i64),
            ("~60%", (0.6 * k_max as f64).round() as i64),
        ];

        println!(
            "v0[m/s]  level  k     f     steer     brake_cmd  a_lat[m/s^2]  a_ach[m/s^2]  \
             v_mid[m/s]  slip_f(mean/max)/kpeak  slip_r(mean/max)"
        );

        for &(label, k) in &levels {
            let steer = -(k as f64) * 0.005;
            // フェーズ 1 のみ（`run_one`・既存・凍結）を先に走らせ、この steer/v0 での
            // 定常 `a_lat` を得る（`pedal_cap` の引数に必要。契約 §3 の `v_mid` は
            // ブレーキ開始時点の速度 = 定常旋回速度 `v0` で近似する——直線制動の
            // 表 D のような事前計測済み `v_mid`参照値は複合荷重には存在しないため）。
            let a_lat = match run_one(&p, v0, steer) {
                RunOutcome::Converged(m) => m.a_lat,
                RunOutcome::Unsteady => {
                    println!(
                        "v0={v0} level={label} k={k}: 実施不能（定常旋回の window_ok が不成立）"
                    );
                    any_infeasible_level = true;
                    continue;
                }
                RunOutcome::Departed(reason) => {
                    println!("v0={v0} level={label} k={k}: 実施不能（DEPARTED: {reason}）");
                    any_infeasible_level = true;
                    continue;
                }
            };
            let pedal_cap = pedal_cap_verbatim_with_alat(&env, v0, a_lat);

            for &f in &F_SWEEP_2_20 {
                let brake_cmd = pedal_cap * f;
                match run_corner_then_brake_at(&p, v0, steer, brake_cmd) {
                    ComboOutcome::Converged(m) => {
                        let ratio = m.slip_f_max / kappa_peak;
                        println!(
                            "{v0:6.1}  {label:5}  {k:4}  {f:.2}  {steer:8.4}  {brake_cmd:9.4}  \
                             {:12.4}  {:12.4}  {:10.4}  {:6.4}/{:6.4} ({ratio:.3})  {:6.4}/{:6.4}",
                            m.a_lat,
                            m.a_ach,
                            m.v_mid,
                            m.slip_f_mean,
                            m.slip_f_max,
                            m.slip_r_mean,
                            m.slip_r_max
                        );
                        rows.push(ComboRow {
                            v0,
                            level_label: label,
                            k,
                            f,
                            m,
                        });
                    }
                    ComboOutcome::UnsteadyCornering => {
                        println!(
                            "{v0:6.1}  {label:5}  {k:4}  {f:.2}  {steer:8.4}  {brake_cmd:9.4}  \
                             実施不能（定常旋回の window_ok が不成立）"
                        );
                        any_infeasible_level = true;
                    }
                    ComboOutcome::Departed(reason) => {
                        println!(
                            "{v0:6.1}  {label:5}  {k:4}  {f:.2}  {steer:8.4}  {brake_cmd:9.4}  \
                             DEPARTED: {reason}"
                        );
                        // f=0.95 での DEPARTED は H-2-20-b の直接の不成立条件（下で判定）。
                    }
                }
            }
        }
    }

    if any_infeasible_level {
        println!(
            "\n注: 一部の水準/セルが実施不能（定常旋回が CONVERGED しない）だった。\
             H-2-20-b の判定は CONVERGED したセルのみで行う。"
        );
    }

    // --- H-2-20-b 判定（f=0.95 に限定） ---
    println!("\n=== H-2-20-b 判定（f=0.95 限定） ===");
    let f95_rows: Vec<&ComboRow> = rows.iter().filter(|r| (r.f - 0.95).abs() < 1e-9).collect();
    let mut worst_ratio = 0.0_f64;
    let mut worst_desc = String::new();
    for r in &f95_rows {
        let ratio = r.m.slip_f_max / kappa_peak;
        println!(
            "v0={} level={} k={}: slip_f_max={:.4} ratio_to_kpeak={:.4} \
             (threshold 0.90 = {:.4})",
            r.v0,
            r.level_label,
            r.k,
            r.m.slip_f_max,
            ratio,
            0.90 * kappa_peak
        );
        if ratio > worst_ratio {
            worst_ratio = ratio;
            worst_desc = format!("v0={} level={} k={}", r.v0, r.level_label, r.k);
        }
    }
    // f=0.95 の全対象セルのうち Departed が出たものを数える（f95_rows は Converged のみを
    // 含むため、対象セル総数との差分で検出する）。
    let f95_attempted: usize = [30.0_f64, 50.0, 70.0].len() * 3; // v0 x level(0/30/60%) の理論値
    let f95_departed = f95_attempted.saturating_sub(f95_rows.len());

    println!(
        "\nf=0.95 で観測された最悪比 slip_f_max/kappa_peak = {worst_ratio:.4} ({worst_desc})。\
         CONVERGED セル数 = {}/{f95_attempted}（不足分は Unsteady/Departed/実施不能を含む）。",
        f95_rows.len()
    );

    if worst_ratio <= 0.90 && f95_departed == 0 && !f95_rows.is_empty() {
        println!(
            "=== 結論: H-2-20-b 成立 -> f=0.95 は全水準・全速度で slip_f_max <= 0.90*kappa_peak \
             かつ Departed ゼロ。単一定数 0.95 は複合荷重でも成立する。Phase 1 へ進んでよい。 ==="
        );
    } else {
        println!(
            "⚠ 停止条件（契約 §6）該当: H-2-20-b 不成立（worst_ratio={worst_ratio:.4} > 0.90、\
             または Departed セルあり、または CONVERGED セルが無い）。f=0.95 では足りない\
             可能性がある——Sonnet は値を自分で下げて再掃引しない。Architect へ報告する。"
        );
    }

    assert!(env.max_brake_decel.is_finite());
}

// ============================================================================================
// TASK-2-21: 評価点を契約どおり `v_mid` に戻し、複合荷重の余裕が「定数」で閉じるか
// 「モデル」側の欠陥かを切り分ける — 計測のみ・コード凍結（所見 S/T/U/V の追検証）
// ============================================================================================
//
// 契約: `TODO.md` `## TASK-2-21`。`run_one` / `sweep_with_extension` / `run_corner_then_brake_at`
// / `pedal_cap_verbatim_with_alat` / `kappa_peak_verbatim` / `window_ok`（すべて TASK-2-10/2-20
// で導入済み・無改変）を逐語で再利用する。新しい `steer` 値・新しいハーネスは発明しない。

/// §2/§3/§4 共通: `pedal_cap(v_mid, a_lat)` の 2 パス不動点。
///
/// パス 1 は `v0` を評価点にした TASK-2-20 と同一（再現確認のため残す）。
/// パス 2 はパス 1 で得た `v_mid` を評価点に取り直して同じセルを回し直す。
/// 反復はデータ依存の打ち切りをせず 2 パスで固定する（契約 §2）。
fn two_pass_fixed_point(
    p: &VehicleParams,
    env: &PerformanceEnvelope,
    v0: f64,
    steer: f64,
    a_lat: f64,
    f: f64,
) -> (f64, ComboOutcome, f64, ComboOutcome) {
    let brake_cmd1 = pedal_cap_verbatim_with_alat(env, v0, a_lat) * f;
    let outcome1 = run_corner_then_brake_at(p, v0, steer, brake_cmd1);
    match &outcome1 {
        ComboOutcome::Converged(m1) => {
            let brake_cmd2 = pedal_cap_verbatim_with_alat(env, m1.v_mid, a_lat) * f;
            let outcome2 = run_corner_then_brake_at(p, v0, steer, brake_cmd2);
            (brake_cmd1, outcome1, brake_cmd2, outcome2)
        }
        _ => {
            // パス 1 が CONVERGED しなければ `v_mid1` が得られずパス 2 は評価点を作れない。
            // brake_cmd2 はパス 1 と同じ値として報告し、パス 2 は「未実施」を意味する
            // Departed で埋める（黙って欠落させない）。
            (
                brake_cmd1,
                outcome1,
                brake_cmd1,
                ComboOutcome::Departed("pass 1 not CONVERGED; pass 2 has no v_mid to evaluate at"),
            )
        }
    }
}

const K_GRID_2_21: [i64; 9] = [2, 4, 6, 8, 10, 12, 15, 18, 21];

/// T-MEAS-2-21-a（計測ジョブ）: 評価点を `v_mid` に戻した複合荷重利用率（H-2-21-a）。
///
/// `cargo test --release -p sim-line --test envelope_vs_vehicle -- --ignored --nocapture t_meas_2_21_combined_load_at_vmid`
#[test]
#[ignore = "TASK-2-21 の計測ジョブ。--ignored --nocapture で実行し docs/phase-2-longitudinal-capacity.md へ転記する。"]
fn t_meas_2_21_combined_load_at_vmid() {
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);
    let kappa_peak = kappa_peak_verbatim(&p);

    println!("=== T-MEAS-2-21-a: combined load utilisation, evaluated at v_mid (H-2-21-a) ===");
    println!("kappa_peak={kappa_peak:.4}");

    struct Row2 {
        v0: f64,
        level_label: &'static str,
        k: i64,
        f: f64,
        outcome2: ComboOutcome,
    }

    let mut rows: Vec<Row2> = Vec::new();
    let mut any_infeasible_level = false;

    for &v0 in &[30.0_f64, 50.0, 70.0] {
        let sweep = sweep_with_extension(&p, v0);
        let Some((k_max, m_max)) = sweep.best else {
            println!("v0={v0}: 定常旋回が CONVERGED しないため実施不能（全水準スキップ）");
            any_infeasible_level = true;
            continue;
        };
        println!(
            "v0={v0}: k_max={k_max} (a_lat_max={:.4}) — 3 水準を導出",
            m_max.a_lat
        );

        let levels: [(&'static str, i64); 3] = [
            ("~0%", 0),
            ("~30%", (0.3 * k_max as f64).round() as i64),
            ("~60%", (0.6 * k_max as f64).round() as i64),
        ];

        println!(
            "v0[m/s]  level  k     f     brake_cmd1  brake_cmd2  v_mid1[m/s]  v_mid2[m/s]  \
             |dv_mid|  slip_f2(mean/max)/kpeak  a_ach2"
        );

        for &(label, k) in &levels {
            let steer = -(k as f64) * 0.005;
            let a_lat = match run_one(&p, v0, steer) {
                RunOutcome::Converged(m) => m.a_lat,
                RunOutcome::Unsteady => {
                    println!(
                        "v0={v0} level={label} k={k}: 実施不能（定常旋回の window_ok が不成立）"
                    );
                    any_infeasible_level = true;
                    continue;
                }
                RunOutcome::Departed(reason) => {
                    println!("v0={v0} level={label} k={k}: 実施不能（DEPARTED: {reason}）");
                    any_infeasible_level = true;
                    continue;
                }
            };

            for &f in &F_SWEEP_2_20 {
                let (brake_cmd1, outcome1, brake_cmd2, outcome2) =
                    two_pass_fixed_point(&p, &env, v0, steer, a_lat, f);

                let v_mid1 = match &outcome1 {
                    ComboOutcome::Converged(m1) => m1.v_mid,
                    _ => f64::NAN,
                };

                match &outcome2 {
                    ComboOutcome::Converged(m2) => {
                        let ratio = m2.slip_f_max / kappa_peak;
                        println!(
                            "{v0:6.1}  {label:5}  {k:4}  {f:.2}  {brake_cmd1:10.4}  \
                             {brake_cmd2:10.4}  {v_mid1:11.4}  {:11.4}  {:8.4}  \
                             {:6.4}/{:6.4} ({ratio:.3})  {:6.4}",
                            m2.v_mid,
                            (m2.v_mid - v_mid1).abs(),
                            m2.slip_f_mean,
                            m2.slip_f_max,
                            m2.a_ach
                        );
                    }
                    ComboOutcome::UnsteadyCornering => {
                        println!(
                            "{v0:6.1}  {label:5}  {k:4}  {f:.2}  {brake_cmd1:10.4}  \
                             {brake_cmd2:10.4}  {v_mid1:11.4}  実施不能（パス 2: window_ok 不成立）"
                        );
                        any_infeasible_level = true;
                    }
                    ComboOutcome::Departed(reason) => {
                        println!(
                            "{v0:6.1}  {label:5}  {k:4}  {f:.2}  {brake_cmd1:10.4}  \
                             {brake_cmd2:10.4}  {v_mid1:11.4}  DEPARTED: {reason}"
                        );
                    }
                }

                rows.push(Row2 {
                    v0,
                    level_label: label,
                    k,
                    f,
                    outcome2,
                });
            }
        }
    }

    if any_infeasible_level {
        println!(
            "\n注: 一部の水準/セルが実施不能だった。H-2-21-a の判定は CONVERGED した\
             パス 2 セルのみで行う。"
        );
    }

    println!("\n=== H-2-21-a 判定（f=0.95・パス 2 評価） ===");
    let f95_rows: Vec<&Row2> = rows.iter().filter(|r| (r.f - 0.95).abs() < 1e-9).collect();
    let mut worst_ratio = 0.0_f64;
    let mut worst_desc = String::new();
    let mut f95_departed = 0usize;
    let mut f95_converged = 0usize;
    for r in &f95_rows {
        match &r.outcome2 {
            ComboOutcome::Converged(m2) => {
                f95_converged += 1;
                let ratio = m2.slip_f_max / kappa_peak;
                println!(
                    "v0={} level={} k={}: slip_f_max={:.4} ratio_to_kpeak={:.4} \
                     (threshold 0.90 = {:.4})",
                    r.v0,
                    r.level_label,
                    r.k,
                    m2.slip_f_max,
                    ratio,
                    0.90 * kappa_peak
                );
                if ratio > worst_ratio {
                    worst_ratio = ratio;
                    worst_desc = format!("v0={} level={} k={}", r.v0, r.level_label, r.k);
                }
            }
            ComboOutcome::UnsteadyCornering => {
                f95_departed += 1;
                println!(
                    "v0={} level={} k={}: パス 2 実施不能（UnsteadyCornering）",
                    r.v0, r.level_label, r.k
                );
            }
            ComboOutcome::Departed(reason) => {
                f95_departed += 1;
                println!(
                    "v0={} level={} k={}: パス 2 DEPARTED: {reason}",
                    r.v0, r.level_label, r.k
                );
            }
        }
    }

    println!(
        "\nf=0.95 で観測された最悪比 slip_f_max/kappa_peak = {worst_ratio:.4} ({worst_desc})。\
         CONVERGED セル数 = {f95_converged}/{}（不足分は Unsteady/Departed/実施不能を含む）。",
        f95_rows.len()
    );

    if worst_ratio <= 0.90 && f95_departed == 0 && f95_converged > 0 {
        println!(
            "=== 結論: H-2-21-a 成立 -> パス 2（v_mid 評価）で f=0.95 は全水準・全速度で \
             slip_f_max <= 0.90*kappa_peak かつ Departed ゼロ。TASK-2-20 の不成立は評価点の \
             産物であったと確定し、所見 P の 0.95 が生き残る。 ==="
        );
    } else {
        println!(
            "⚠ H-2-21-a 不成立（worst_ratio={worst_ratio:.4} > 0.90、または Departed セルあり、\
             または CONVERGED セルが無い）。複合荷重下の余裕不足は評価点の産物ではなく本物である。\
             Sonnet は f を自分で選ばない——Architect（TASK-2-22）へ報告する。"
        );
    }

    assert!(env.max_brake_decel.is_finite());
}

/// T-MEAS-2-21-b（計測ジョブ）: `v0=30` で `a_lat` 格子を埋め、比の形を確定する（H-2-21-b）。
///
/// `cargo test --release -p sim-line --test envelope_vs_vehicle -- --ignored --nocapture t_meas_2_21_alat_shape_at_v30`
#[test]
#[ignore = "TASK-2-21 の計測ジョブ。--ignored --nocapture で実行し docs/phase-2-longitudinal-capacity.md へ転記する。"]
fn t_meas_2_21_alat_shape_at_v30() {
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);
    let kappa_peak = kappa_peak_verbatim(&p);
    const V0: f64 = 30.0;
    const F: f64 = 0.95;

    println!("=== T-MEAS-2-21-b: a_lat shape at v0=30, f=0.95, evaluated at v_mid (H-2-21-b) ===");
    println!("kappa_peak={kappa_peak:.4}");

    // k=0（旋回なし）は既知の実施不能ケース。ハーネス内で「a_lat≈0 の代用点」として
    // 参考のために実測しておく（新しい steer 値の発明ではない——TASK-2-20 §3 の levels
    // "~0%" と同一の k=0 をそのまま再利用）。
    match run_one(&p, V0, 0.0) {
        RunOutcome::Converged(m) => println!(
            "k=0 (参考・a_lat≈0 代用点候補): 定常旋回 CONVERGED（a_lat={:.4}）",
            m.a_lat
        ),
        RunOutcome::Unsteady => {
            println!("k=0 (参考): 定常旋回 window_ok 不成立（既知・実施不能）")
        }
        RunOutcome::Departed(reason) => {
            println!("k=0 (参考): 定常旋回 DEPARTED: {reason}（既知・実施不能）")
        }
    }

    struct Row3 {
        k: i64,
        a_lat: f64,
        ratio: f64,
    }
    let mut rows: Vec<Row3> = Vec::new();
    let mut min_converged_k: Option<i64> = None;

    println!(
        "\nk     a_lat[m/s^2]  brake_cmd1  brake_cmd2  v_mid1[m/s]  v_mid2[m/s]  \
         slip_f2(mean/max)/kpeak  a_ach2  Departed"
    );

    for &k in &K_GRID_2_21 {
        let steer = -(k as f64) * 0.005;
        let a_lat = match run_one(&p, V0, steer) {
            RunOutcome::Converged(m) => m.a_lat,
            RunOutcome::Unsteady => {
                println!("{k:4}  実施不能（定常旋回の window_ok が不成立）");
                continue;
            }
            RunOutcome::Departed(reason) => {
                println!("{k:4}  実施不能（DEPARTED: {reason}）");
                continue;
            }
        };

        let (brake_cmd1, outcome1, brake_cmd2, outcome2) =
            two_pass_fixed_point(&p, &env, V0, steer, a_lat, F);
        let v_mid1 = match &outcome1 {
            ComboOutcome::Converged(m1) => m1.v_mid,
            _ => f64::NAN,
        };

        match &outcome2 {
            ComboOutcome::Converged(m2) => {
                let ratio = m2.slip_f_max / kappa_peak;
                println!(
                    "{k:4}  {a_lat:12.4}  {brake_cmd1:10.4}  {brake_cmd2:10.4}  {v_mid1:11.4}  \
                     {:11.4}  {:6.4}/{:6.4} ({ratio:.3})  {:6.4}  no",
                    m2.v_mid, m2.slip_f_mean, m2.slip_f_max, m2.a_ach
                );
                if min_converged_k.is_none() {
                    min_converged_k = Some(k);
                }
                rows.push(Row3 { k, a_lat, ratio });
            }
            ComboOutcome::UnsteadyCornering => {
                println!(
                    "{k:4}  {a_lat:12.4}  {brake_cmd1:10.4}  {brake_cmd2:10.4}  {v_mid1:11.4}  \
                     実施不能（パス 2: window_ok 不成立）"
                );
            }
            ComboOutcome::Departed(reason) => {
                println!(
                    "{k:4}  {a_lat:12.4}  {brake_cmd1:10.4}  {brake_cmd2:10.4}  {v_mid1:11.4}  \
                     DEPARTED: {reason}  yes"
                );
            }
        }
    }

    match min_converged_k {
        Some(k) => println!(
            "\nグリッド {K_GRID_2_21:?} 内で CONVERGED した最小の k = {k}\
             （a_lat≈0 の代用点候補）。"
        ),
        None => println!("\nグリッド全体で CONVERGED したセルが無い。"),
    }

    println!("\n=== H-2-21-b 判定 ===");
    let mut monotone_non_increasing = true;
    for w in rows.windows(2) {
        println!(
            "k={} a_lat={:.4} ratio={:.4}  ->  k={} a_lat={:.4} ratio={:.4}  (Δratio={:+.4})",
            w[0].k,
            w[0].a_lat,
            w[0].ratio,
            w[1].k,
            w[1].a_lat,
            w[1].ratio,
            w[1].ratio - w[0].ratio
        );
        if w[1].ratio > w[0].ratio + 1e-9 {
            monotone_non_increasing = false;
        }
    }

    if rows.len() < 2 {
        println!(
            "⚠ CONVERGED セルが 2 点未満のため単調性を判定できない\
             （契約 §7: CONVERGED しないセルは実施不能として明示済み）。"
        );
    } else if monotone_non_increasing {
        println!(
            "=== 結論: H-2-21-b 成立 -> slip_f_max/kappa_peak は CONVERGED した全セルで \
             a_lat に対して単調非増加。最悪点はハーネス内の最小 a_lat であり、余裕の設計は \
             直線制動+最小旋回荷重を押さえれば足りる（単一定数で閉じる）。 ==="
        );
    } else {
        println!(
            "⚠ H-2-21-b 不成立（内部に極大あり = 真の山が存在する）。決着は定数ではなく \
             tyre_brake_decel の複合荷重項というモデル側にある可能性が高い \
             （TASK-2-16/2-17 と同型）。Sonnet はモデルを直さない——Architect へ報告する。"
        );
    }

    assert!(env.max_brake_decel.is_finite());
}

const F_SWEEP_2_21_FINE: [f64; 11] = [
    1.00, 0.99, 0.98, 0.97, 0.96, 0.95, 0.94, 0.93, 0.92, 0.91, 0.90,
];

/// T-MEAS-2-21-c（計測ジョブ）: 複合荷重版 `rho_opt` の平坦性で「定数か モデルか」を切り分ける
/// （H-2-21-c）。
///
/// `cargo test --release -p sim-line --test envelope_vs_vehicle -- --ignored --nocapture t_meas_2_21_combined_rho_opt`
#[test]
#[ignore = "TASK-2-21 の計測ジョブ。--ignored --nocapture で実行し docs/phase-2-longitudinal-capacity.md へ転記する。"]
fn t_meas_2_21_combined_rho_opt() {
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);
    let kappa_peak = kappa_peak_verbatim(&p);
    const V0: f64 = 30.0;

    println!("=== T-MEAS-2-21-c: combined-load rho_opt(k) flatness (H-2-21-c) ===");
    println!("kappa_peak={kappa_peak:.4}");
    println!(
        "k     a_lat[m/s^2]  f_safe  v_mid2[m/s]  a_ach2[m/s^2]  tyre_brake_decel  rho_opt(k)"
    );

    struct Row4 {
        rho_opt: f64,
    }
    let mut rows: Vec<Row4> = Vec::new();

    for &k in &K_GRID_2_21 {
        let steer = -(k as f64) * 0.005;
        let a_lat = match run_one(&p, V0, steer) {
            RunOutcome::Converged(m) => m.a_lat,
            RunOutcome::Unsteady => {
                println!("{k:4}  実施不能（定常旋回の window_ok が不成立）");
                continue;
            }
            RunOutcome::Departed(reason) => {
                println!("{k:4}  実施不能（DEPARTED: {reason}）");
                continue;
            }
        };

        // f_safe(k) = slip_f_max <= kappa_peak を満たす最大の f（0.01 刻み・降順で最初の適合）。
        let mut f_safe: Option<(f64, f64, f64, f64)> = None; // (f, v_mid2, a_ach2, slip_f_max2)
        for &f in &F_SWEEP_2_21_FINE {
            let (_, _, _, outcome2) = two_pass_fixed_point(&p, &env, V0, steer, a_lat, f);
            if let ComboOutcome::Converged(m2) = outcome2 {
                if m2.slip_f_max <= kappa_peak {
                    f_safe = Some((f, m2.v_mid, m2.a_ach, m2.slip_f_max));
                    break; // 降順掃引なので最初に適合した f が最大。
                }
            }
        }

        match f_safe {
            Some((f, v_mid2, a_ach2, slip_f_max2)) => {
                let denom = env.tyre_brake_decel(v_mid2, 0.0, 1.0, a_lat);
                let rho_opt = a_ach2 / denom;
                println!(
                    "{k:4}  {a_lat:12.4}  {f:6.2}  {v_mid2:11.4}  {a_ach2:13.4}  {denom:16.4}  \
                     {rho_opt:.4}  (slip_f_max={slip_f_max2:.4})"
                );
                rows.push(Row4 { rho_opt });
            }
            None => {
                println!(
                    "{k:4}  {a_lat:12.4}  実施不能（掃引 {F_SWEEP_2_21_FINE:?} 内に \
                     slip_f_max<=kappa_peak を満たす f が無い）"
                );
            }
        }
    }

    println!("\n=== H-2-21-c 判定 ===");
    if rows.len() < 2 {
        println!(
            "⚠ f_safe(k) が求まったセルが 2 点未満のため spread を判定できない \
             （契約 §7: 実施不能として明示済み）。"
        );
    } else {
        let max_rho = rows.iter().map(|r| r.rho_opt).fold(f64::MIN, f64::max);
        let min_rho = rows.iter().map(|r| r.rho_opt).fold(f64::MAX, f64::min);
        let spread = max_rho - min_rho;
        println!(
            "rho_opt(k) range = [{min_rho:.4}, {max_rho:.4}]  spread = {spread:.4} \
             (threshold 0.03)"
        );
        if spread <= 0.03 {
            println!(
                "=== 結論: H-2-21-c 成立 -> spread={spread:.4} <= 0.03。tyre_brake_decel の \
                 複合荷重項に構造的な a_lat 依存の誤りは無く、余裕は単一定数で表せる（決着 (i)）。 ==="
            );
        } else {
            println!(
                "⚠ H-2-21-c 不成立（spread={spread:.4} > 0.03）。TASK-2-16 が旧モデルで観測した \
                 速度依存（spread 0.0827）と同型の構造的誤りが a_lat 軸に存在する（決着 (ii)）。 \
                 tyre_brake_decel の複合荷重項を直すタスクを Architect が別途起票すべきである。 \
                 Sonnet は余裕係数を導入しない——Architect（TASK-2-22）へ報告する。"
            );
        }
    }

    assert!(env.max_brake_decel.is_finite());
}

// ============================================================================================
// TASK-2-22: H-2-21-c の交絡（非タイヤ縦減速）を除去して複合荷重モデルの健全性を確定する
// — 計測のみ・コード凍結（Phase 0）。Phase 1（`A_BRAKE_UTIL` 定数導入）は分岐 (i) 成立時のみ、
// この計測結果を受けて別途 `controller.rs` へ実装する（本ファイルには含めない）。
// ============================================================================================
//
// 契約: `TODO.md` `## TASK-2-22`。`run_corner_then_brake_at` / `two_pass_fixed_point` /
// `run_one` / `K_GRID_2_21` / `kappa_peak_verbatim`（すべて TASK-2-10/2-20/2-21 で
// 導入済み・無改変）を逐語で再利用する。新しい `steer` 値・新しいハーネスは発明しない。

/// T-MEAS-2-22（計測ジョブ）: 非タイヤ縦減速 `c(k)` を実測し、交絡を除いた `rho_corr(k)` の
/// 平坦性を判定する（H-2-22-a）。TASK-2-21 監査 訂正 2（H-2-21-c の交絡）への対応。
///
/// `cargo test --release -p sim-line --test envelope_vs_vehicle -- --ignored --nocapture t_meas_2_22_decontaminated_rho_opt`
#[test]
#[ignore = "TASK-2-22 の計測ジョブ。--ignored --nocapture で実行し docs/phase-2-longitudinal-capacity.md へ転記する。"]
fn t_meas_2_22_decontaminated_rho_opt() {
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);
    let kappa_peak = kappa_peak_verbatim(&p);
    const V0: f64 = 30.0;

    println!("=== T-MEAS-2-22: decontaminated rho_corr(k) flatness (H-2-22-a) ===");
    println!("kappa_peak={kappa_peak:.4}");
    println!(
        "k     a_lat[m/s^2]  f_safe  v_mid2[m/s]  a_ach2[m/s^2]  c(k)[m/s^2]  tyre_brake_decel  \
         rho_opt(k)[交絡込・参考]  rho_corr(k)[交絡除去]"
    );

    struct Row5 {
        k: i64,
        c: f64,
        rho_opt: f64,
        rho_corr: f64,
    }
    let mut rows: Vec<Row5> = Vec::new();

    for &k in &K_GRID_2_21 {
        let steer = -(k as f64) * 0.005;
        let a_lat = match run_one(&p, V0, steer) {
            RunOutcome::Converged(m) => m.a_lat,
            RunOutcome::Unsteady => {
                println!("{k:4}  実施不能（定常旋回の window_ok が不成立）");
                continue;
            }
            RunOutcome::Departed(reason) => {
                println!("{k:4}  実施不能（DEPARTED: {reason}）");
                continue;
            }
        };

        // c(k): ブレーキペダル 0（`run_corner_then_brake_at` をそのまま `brake_cmd=0.0` で
        // 呼ぶ）で計測した非タイヤ縦減速。`a_ach` の符号規約（正 = 減速）をそのまま使う。
        let c = match run_corner_then_brake_at(&p, V0, steer, 0.0) {
            ComboOutcome::Converged(m) => m.a_ach,
            ComboOutcome::UnsteadyCornering => {
                println!("{k:4}  c(k) 実施不能（定常旋回の window_ok が不成立）");
                continue;
            }
            ComboOutcome::Departed(reason) => {
                println!("{k:4}  c(k) 実施不能（DEPARTED: {reason}）");
                continue;
            }
        };

        // f_safe(k)（TASK-2-21 §4 と同一手順・自己検証のため再計測）。
        // 契約 §7 の是正: 非 CONVERGED な f を黙って continue せず、全件をログに残す。
        let mut f_safe: Option<(f64, f64, f64, f64)> = None; // (f, v_mid2, a_ach2, slip_f_max2)
        for &f in &F_SWEEP_2_21_FINE {
            let (_, _, _, outcome2) = two_pass_fixed_point(&p, &env, V0, steer, a_lat, f);
            match outcome2 {
                ComboOutcome::Converged(m2) => {
                    if f_safe.is_none() && m2.slip_f_max <= kappa_peak {
                        f_safe = Some((f, m2.v_mid, m2.a_ach, m2.slip_f_max));
                    }
                }
                ComboOutcome::UnsteadyCornering => {
                    println!("{k:4}  f={f:.2}: パス 2 実施不能（window_ok 不成立）");
                }
                ComboOutcome::Departed(reason) => {
                    println!("{k:4}  f={f:.2}: パス 2 DEPARTED: {reason}");
                }
            }
        }

        match f_safe {
            Some((f, v_mid2, a_ach2, slip_f_max2)) => {
                let denom = env.tyre_brake_decel(v_mid2, 0.0, 1.0, a_lat);
                let rho_opt = a_ach2 / denom;
                let rho_corr = (a_ach2 - c) / denom;
                println!(
                    "{k:4}  {a_lat:12.4}  {f:6.2}  {v_mid2:11.4}  {a_ach2:13.4}  {c:11.4}  \
                     {denom:16.4}  {rho_opt:.4}  {rho_corr:.4}  (slip_f_max={slip_f_max2:.4})"
                );
                rows.push(Row5 {
                    k,
                    c,
                    rho_opt,
                    rho_corr,
                });
            }
            None => {
                println!(
                    "{k:4}  {a_lat:12.4}  c(k)={c:.4}  実施不能（掃引 {F_SWEEP_2_21_FINE:?} 内に \
                     slip_f_max<=kappa_peak を満たす f が無い）"
                );
            }
        }
    }

    println!("\n=== TASK-2-21 との自己検証（rho_opt(k) がビット一致するか） ===");
    for r in &rows {
        println!("k={}: rho_opt={:.4}", r.k, r.rho_opt);
    }

    println!("\n=== H-2-22-a 判定 ===");
    if rows.len() < 2 {
        println!(
            "⚠ f_safe(k) が求まったセルが 2 点未満のため spread を判定できない \
             （契約 §7: 実施不能として明示済み）。"
        );
    } else {
        let max_corr = rows.iter().map(|r| r.rho_corr).fold(f64::MIN, f64::max);
        let min_corr = rows.iter().map(|r| r.rho_corr).fold(f64::MAX, f64::min);
        let spread_corr = max_corr - min_corr;
        let max_opt = rows.iter().map(|r| r.rho_opt).fold(f64::MIN, f64::max);
        let min_opt = rows.iter().map(|r| r.rho_opt).fold(f64::MAX, f64::min);
        let spread_opt = max_opt - min_opt;
        println!(
            "c(k) range = [{:.4}, {:.4}]",
            rows.iter().map(|r| r.c).fold(f64::MAX, f64::min),
            rows.iter().map(|r| r.c).fold(f64::MIN, f64::max)
        );
        println!(
            "rho_opt(k)  [交絡込・TASK-2-21 参考] range = [{min_opt:.4}, {max_opt:.4}]  \
             spread = {spread_opt:.4}"
        );
        println!(
            "rho_corr(k) [交絡除去]              range = [{min_corr:.4}, {max_corr:.4}]  \
             spread = {spread_corr:.4}  (threshold 0.03)"
        );
        if spread_corr <= 0.03 {
            println!(
                "=== 結論: H-2-22-a 成立 -> spread_corr={spread_corr:.4} <= 0.03。交絡を除去すると \
                 tyre_brake_decel の複合荷重項に構造的な a_lat 依存の誤りは見られない。\
                 TASK-2-21 H-2-21-c の不成立は非タイヤ縦減速の交絡が主因だったと確定する \
                 （分岐 (i)）。契約 §3 の手順で Phase 1（A_BRAKE_UTIL=0.95 の導入）へ \
                 進んでよい。 ==="
            );
        } else {
            println!(
                "⚠ H-2-22-a 不成立（spread_corr={spread_corr:.4} > 0.03）。交絡を除去しても \
                 a_lat 依存の構造的誤りが残る（分岐 (ii)）。A_BRAKE_UTIL は導入しない —— \
                 tyre_brake_decel の複合荷重項の是正を Architect が別途起票すべきである。"
            );
        }
    }

    assert!(env.max_brake_decel.is_finite());
}

// ============================================================================================
// TASK-2-23 Pre-step: k=8 セルの f を細かく刻み、TASK-2-22 監査 所見 2 が予言した
// 「rho_corr(8) はグリッド分解能による過小評価で、真の f_safe(8) は (0.99,1.00) にある」を
// 閉じる。**レポート専用（ゲートではない）——Phase 1 はこの結果に関わらず実施する**
// （契約: `TODO.md` `## TASK-2-23` Pre-step。Architect 監査 2026-09-17 のルーリング）。
// ============================================================================================

const F_SWEEP_2_23_K8_FINE: [f64; 6] = [1.000, 0.998, 0.996, 0.994, 0.992, 0.990];

/// T-MEAS-2-23-pre（計測ジョブ・レポート専用）: `k=8` セルだけ `f` を 0.002 刻みで細分し、
/// `rho_corr(8)` がグリッド分解能の上限だったことを閉じる。
///
/// `cargo test --release -p sim-line --test envelope_vs_vehicle -- --ignored --nocapture t_meas_2_23_k8_refine`
#[test]
#[ignore = "TASK-2-23 Pre-step の計測ジョブ（レポート専用・ゲートではない）。--ignored --nocapture で実行し docs/phase-2-longitudinal-capacity.md へ転記する。"]
fn t_meas_2_23_k8_refine() {
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);
    let kappa_peak = kappa_peak_verbatim(&p);
    const V0: f64 = 30.0;
    const K: i64 = 8;

    println!("=== T-MEAS-2-23-pre: k=8 の f を 0.002 刻みで細分（レポート専用） ===");
    println!("kappa_peak={kappa_peak:.4}");

    let steer = -(K as f64) * 0.005;
    let a_lat = match run_one(&p, V0, steer) {
        RunOutcome::Converged(m) => m.a_lat,
        RunOutcome::Unsteady => {
            println!("k={K}: 実施不能（定常旋回の window_ok が不成立）");
            assert!(env.max_brake_decel.is_finite());
            return;
        }
        RunOutcome::Departed(reason) => {
            println!("k={K}: 実施不能（DEPARTED: {reason}）");
            assert!(env.max_brake_decel.is_finite());
            return;
        }
    };

    let c = match run_corner_then_brake_at(&p, V0, steer, 0.0) {
        ComboOutcome::Converged(m) => m.a_ach,
        ComboOutcome::UnsteadyCornering => {
            println!("k={K}: c(k) 実施不能（window_ok 不成立）");
            assert!(env.max_brake_decel.is_finite());
            return;
        }
        ComboOutcome::Departed(reason) => {
            println!("k={K}: c(k) 実施不能（DEPARTED: {reason}）");
            assert!(env.max_brake_decel.is_finite());
            return;
        }
    };
    println!("c(k=8)={c:.4}（TASK-2-22 と同一手順で再計測・自己検証用）");

    println!("f       v_mid2[m/s]  a_ach2  slip_f_max  slip_f_max/kpeak  rho_opt  rho_corr");
    let mut f_safe: Option<(f64, f64, f64)> = None; // (f, v_mid2, a_ach2)
    for &f in &F_SWEEP_2_23_K8_FINE {
        let (_, _, _, outcome2) = two_pass_fixed_point(&p, &env, V0, steer, a_lat, f);
        match outcome2 {
            ComboOutcome::Converged(m2) => {
                let ratio = m2.slip_f_max / kappa_peak;
                let denom = env.tyre_brake_decel(m2.v_mid, 0.0, 1.0, a_lat);
                let rho_opt = m2.a_ach / denom;
                let rho_corr = (m2.a_ach - c) / denom;
                println!(
                    "{f:.3}   {:11.4}  {:6.4}  {:10.4}  {ratio:.4}            {rho_opt:.4}   \
                     {rho_corr:.4}",
                    m2.v_mid, m2.a_ach, m2.slip_f_max
                );
                if f_safe.is_none() && m2.slip_f_max <= kappa_peak {
                    f_safe = Some((f, m2.v_mid, m2.a_ach));
                }
            }
            ComboOutcome::UnsteadyCornering => {
                println!("{f:.3}   実施不能（パス 2: window_ok 不成立）");
            }
            ComboOutcome::Departed(reason) => {
                println!("{f:.3}   DEPARTED: {reason}");
            }
        }
    }

    println!("\n=== レポート（ゲートではない） ===");
    match f_safe {
        Some((f, v_mid, a_ach)) => {
            let denom = env.tyre_brake_decel(v_mid, 0.0, 1.0, a_lat);
            let rho_corr_refined = (a_ach - c) / denom;
            println!(
                "細分後の f_safe(8)={f:.3}（0.002 刻み）・rho_corr(8)={rho_corr_refined:.4} \
                 （TASK-2-22 の粗い f_safe(8)=0.99・rho_corr(8)=0.9371 から更新）。"
            );
            // TASK-2-22 の他 5 点（k=10..21）は f=1.00 の掃引上限で張り付いており
            // この細分では動かない。TASK-2-22 で報告した交絡除去後の 5 点 rho_corr:
            const RHO_CORR_K10_TO_21: [f64; 5] = [0.9517, 0.9576, 0.9653, 0.9690, 0.9699];
            let max_other = RHO_CORR_K10_TO_21.iter().cloned().fold(f64::MIN, f64::max);
            let min_all =
                rho_corr_refined.min(RHO_CORR_K10_TO_21.iter().cloned().fold(f64::MAX, f64::min));
            let spread_refined = max_other.max(rho_corr_refined) - min_all;
            println!(
                "6 点再計算後の spread = {spread_refined:.4}（閾値 0.03・TASK-2-22 の \
                 0.0328 から更新。Phase 1 はこの結果に関わらず実施する——レポート専用）。"
            );
        }
        None => println!(
            "細分掃引 {F_SWEEP_2_23_K8_FINE:?} 内に slip_f_max<=kappa_peak を満たす f が無かった \
             （実施不能として報告。Phase 1 はこの結果に関わらず実施する）。"
        ),
    }

    assert!(env.max_brake_decel.is_finite());
}
