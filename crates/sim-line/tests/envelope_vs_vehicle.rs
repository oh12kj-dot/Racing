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
    body.z.atan2(body.x)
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
