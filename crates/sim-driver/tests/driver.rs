//! `sim-driver` 単体テスト（T-DRV-01/02/03/05/06）。**運動学プラントに依存しない**
//! （TASK-2-7 で `common::Plant` を廃止。`sim-driver` は `sim-core` に依存できない
//! ため、実物理の閉ループ検証——旧 T-AI-01〜08・旧 T-DRV-04——は
//! `crates/sim-core/tests/world_ai.rs` 側の `*R` テストが担う）。
//!
//! 検証は手組み `VehicleState` / `PerceivedSelf` に対する単体テストのみ。時間積分は
//! 一切含まない（T-DRV-03/05 も含め、全テストが「1 tick 分の状態を直接組み立てて
//! `Driver::update` / `Planner::update` を呼ぶ」方式）。

mod common;

use common::*;
use sim_driver::*;
use sim_line::Trajectory;
use sim_math::Rng;
use sim_track::{Track, TrackCoord};
use sim_vehicle::{ControlInput, VehicleState, WheelIndex, WheelState};

// ================================================================= T-DRV-01
#[test]
fn t_drv_01_perception_delay_stage_count() {
    for rt in [0.0_f64, 0.05, 0.20, 0.30] {
        let m = DriverModel {
            reaction_time: rt,
            spatial_awareness: 1.0,
            ..DriverModel::balanced()
        };
        let expect = (rt / SIM_DT).ceil() as usize;
        let mut p = Perception::new(&m, Rng::from_seed(1).derive("perception"));
        assert_eq!(p.preview_delay_ticks(), expect, "rt = {rt}");
        let track = track();

        // インパルス: しばらく s = 0、次の tick だけ s = 100。
        let base = PerceivedSelf {
            s: 0.0,
            ..PerceivedSelf::zeroed()
        };
        let mut base = base;
        base.within_limits = true;
        for _ in 0..40 {
            let _ = p.update(&base, &[], &track);
        }
        let mut spike = base;
        spike.s = 100.0;
        let (out, _) = p.update(&spike, &[], &track);
        // spatial_awareness = 1.0 なのでノイズは 0。s はノイズを載せていない。
        if expect == 0 {
            assert!(
                (out.s - 100.0).abs() < 1e-9,
                "rt=0 should pass through immediately"
            );
        } else {
            assert!(
                (out.s - 0.0).abs() < 1e-9,
                "spike arrived early (rt = {rt})"
            );
            for k in 1..expect {
                let (mid, _) = p.update(&base, &[], &track);
                assert!(
                    (mid.s - 0.0).abs() < 1e-9,
                    "spike arrived at stage {k} < {expect}"
                );
            }
            let (arrive, _) = p.update(&base, &[], &track);
            assert!(
                (arrive.s - 100.0).abs() < 1e-9,
                "spike did not arrive at stage {expect}"
            );
        }
    }
}

// ================================================================= T-DRV-02
/// 車体ヨーを `yaw`（ワールド）に合わせ、速度を「前方 v + 車体右方向 v·tan(beta)」で組む。
/// これで `assemble_truth` のヘディング誤差 ≈ 0、スリップ角 = `sideslip` になる。
fn synthetic_state(yaw: f64, sideslip: f64, yaw_rate: f64) -> VehicleState {
    use sim_math::{Quat, Vec3};
    let orientation = Quat::from_euler_yxz(yaw, 0.0, 0.0);
    let forward = orientation * Vec3::X;
    let right = orientation * Vec3::Z;
    let v = 40.0;
    let vel = forward * v + right * (v * sideslip.tan());
    let mut wheels = [WheelState::default(); 4];
    for &w in &WheelIndex::ALL {
        wheels[w as usize].grip_usage = 0.8;
        wheels[w as usize].grounded = true;
    }
    VehicleState {
        position: Vec3::ZERO,
        orientation,
        velocity: vel,
        angular_velocity: Vec3::new(0.0, yaw_rate, 0.0),
        wheels,
        engine_rpm: 5000.0,
        gear: 4,
        last_input: ControlInput::default(),
        aero_downforce: 0.0,
        recovered_steps: 0,
    }
}

/// [`synthetic_state`] の速度パラメータ版。sideslip = 0・yaw_rate = 0（T-DRV-05 の
/// 開ループ計測用。基準線上の実際の `v = SpeedProfile::v_at(s)` を渡す）。
fn synthetic_state_v(yaw: f64, v: f64) -> VehicleState {
    use sim_math::{Quat, Vec3};
    let orientation = Quat::from_euler_yxz(yaw, 0.0, 0.0);
    let forward = orientation * Vec3::X;
    let mut wheels = [WheelState::default(); 4];
    for &w in &WheelIndex::ALL {
        wheels[w as usize].grip_usage = 0.5;
        wheels[w as usize].grounded = true;
    }
    VehicleState {
        position: Vec3::ZERO,
        orientation,
        velocity: forward * v,
        angular_velocity: Vec3::ZERO,
        wheels,
        engine_rpm: 5000.0,
        gear: 4,
        last_input: ControlInput::default(),
        aero_downforce: 0.0,
        recovered_steps: 0,
    }
}

#[test]
fn t_drv_02_countersteer_sign_and_throttle_cut() {
    let track = track();
    let params = params();
    let line = Line::build(&track, &params);

    // 逆操舵: 合成 VehicleState を Driver に通し、sideslip 有無で steer / throttle を比較。
    let straight_s = track.start_finish_s();
    let frame = track.frame_at(straight_s);
    let track_yaw = (-frame.tangent.z).atan2(frame.tangent.x);
    let traj_t = line.trajectory.t_at(straight_s);
    let run_once = |sideslip: f64, yr: f64| -> ControlInput {
        let mut d = Driver::new(
            DriverModel {
                error_rate: 0.0,
                consistency: 1.0,
                ..DriverModel::balanced()
            },
            &params,
            driver_rng(0xD202, 0),
        )
        .unwrap();
        let mut input = ControlInput {
            gear: 4,
            ..Default::default()
        };
        // 数十 tick 回して内部フィルタを定常化させる。
        for _ in 0..90 {
            let vs = synthetic_state(track_yaw, sideslip, yr);
            let obs = DriverObservation {
                sim_tick: 0,
                blue_flag: None,
                track: &track,
                corridor: &line.corridor,
                trajectory: &line.trajectory,
                speed_profile: &line.speed,
                state: &vs,
                coord: TrackCoord::new(straight_s, traj_t),
                neighbours: &[],
                ego_id: 0,
                race_car_count: 1,
                target_offset_m: 0.0,
                traffic_candidates: &[],
                ego_half_length: 0.5 * params.dimensions.length,
                ego_half_width: 0.5 * params.dimensions.width,
                own_aero_wake: sim_vehicle::AeroWake::NEUTRAL,
                laps_completed: &[],
            };
            input = d.update(&obs);
        }
        input
    };
    let base = run_once(0.0, 0.0);
    let slip = run_once(0.25, 1.2);
    // sideslip + (速度が右) → 右へ切り増す（steer 出力 + が右）。滑りと逆向きの操舵補正。
    assert!(
        slip.steer > base.steer + 0.02,
        "countersteer did not add rightward steer: base {:.3} slip {:.3}",
        base.steer,
        slip.steer
    );
    assert!(
        slip.throttle <= base.throttle + 1e-6,
        "throttle not reduced during slide: base {:.3} slip {:.3}",
        base.throttle,
        slip.throttle
    );

    // 曲率フィードフォワードの符号: 基準線上を 1 周ぶんサンプリングし、左コーナーは
    // steer 負・右コーナーは steer 正（Driver::update を各 s で 1 回だけ呼ぶ開ループ判定。
    // 時間積分はしない）。
    let mut d = Driver::new(DriverModel::balanced(), &params, driver_rng(0xD202, 1)).unwrap();
    let mut best_left_kappa = 0.0_f64;
    let mut best_right_kappa = 0.0_f64;
    let mut steer_at_left_corner = 0.0_f64;
    let mut steer_at_right_corner = 0.0_f64;
    let n = 2000;
    for i in 0..n {
        let s = track.length() * i as f64 / n as f64;
        let frame = track.frame_at(s);
        let yaw = (-frame.tangent.z).atan2(frame.tangent.x);
        let t = line.trajectory.t_at(s);
        let v = line.speed.v_at(s);
        let vs = synthetic_state_v(yaw, v);
        let obs = DriverObservation {
            sim_tick: 0,
            blue_flag: None,
            track: &track,
            corridor: &line.corridor,
            trajectory: &line.trajectory,
            speed_profile: &line.speed,
            state: &vs,
            coord: TrackCoord::new(s, t),
            neighbours: &[],
            ego_id: 0,
            race_car_count: 1,
            target_offset_m: 0.0,
            traffic_candidates: &[],
            ego_half_length: 0.5 * params.dimensions.length,
            ego_half_width: 0.5 * params.dimensions.width,
            own_aero_wake: sim_vehicle::AeroWake::NEUTRAL,
            laps_completed: &[],
        };
        let out = d.update(&obs);
        let kap = line.trajectory.curvature_at(s);
        if kap > best_left_kappa {
            best_left_kappa = kap;
            steer_at_left_corner = out.steer;
        }
        if kap < best_right_kappa {
            best_right_kappa = kap;
            steer_at_right_corner = out.steer;
        }
    }
    assert!(
        steer_at_left_corner < -0.02,
        "left corner steer {:.3} not left",
        steer_at_left_corner
    );
    assert!(
        steer_at_right_corner > 0.02,
        "right corner steer {:.3} not right",
        steer_at_right_corner
    );
}

// ================================================================= TASK-2-26
/// TASK-2-26 §5-1（Architect 差し替え後の受け入れ基準・追加条件 A 込み）:
/// `Trajectory::linear_for_test`（`t(s)=slope·s`・曲率恒等ゼロ）上で Pure Pursuit の
/// フレーム整合是正を検証する。
///
/// ケース 1（`he=0`・ライン上）: 是正後は aim 点への角度 `alpha≈0`（`delta_pp≈0`）
/// となり、定常 `steer` はほぼ 0 に収束するはず（直線クラスタの定常オフセットが
/// 消えたことの直接確認。旧実装ではここで `alpha=atan(slope)≠0` の恒常的な誤操舵が
/// 出ていた）。
///
/// ケース 2（Architect 追加条件 A・`he=0`・ラインより右へ既知量ずれる）: 回転項の
/// 符号を取り違えた実装はケース 1 だけでは検出できないため追加する。是正後も
/// 追従誤差そのものには正しく反応し、`alpha>0`（左へ戻す要求）→ 負の `steer`
/// （出力規約は `+が右`）を出すはず。
#[test]
fn t_drv_task226_pure_pursuit_frame_fix() {
    let track = track();
    let params = params();
    let line = Line::build(&track, &params); // corridor / speed_profile のみ使う（trajectory は合成に差し替え）。

    // 曲率ゼロ・傾き一定（dt/ds=0.05）の合成トラジェクトリ。QP を経由しないので
    // 他のテストの計測系列に影響しない。`s0=300` はトラック自体が真に直線
    // （`frame_at(s).curvature≈0`）な区間 `s∈[240,649)` の内側——トラック自体が
    // 曲がっていると `world_at` 経由のワールド経路がこの合成 `t(s)=slope·s` でも
    // 直線にならず `alpha=0` の前提が崩れるため、実測で確認した区間を使う。
    // `t0=9.0 m` は当該区間のトラック実幅内（`s=300` は幅 ±8.0 m・`within_limits`
    // は t=9 でも true と実測済み・kerb 込みの許容ゾーン）。
    let slope = 0.03_f64;
    let traj = Trajectory::linear_for_test(&track, LINE_STEP_M, slope);

    let s0 = 300.0_f64;
    let t0 = traj.t_at(s0);
    let frame = track.frame_at(s0);
    let track_yaw = (-frame.tangent.z).atan2(frame.tangent.x);
    let traj_heading0 = traj.heading_offset_at(s0);
    // he=0 になるよう車体ヨーを設定（`assemble_truth` の逆演算: yaw = track_tan_yaw + traj_heading + he）。
    let vehicle_yaw = track_yaw + traj_heading0;

    let model = DriverModel {
        error_rate: 0.0,
        consistency: 1.0,
        spatial_awareness: 1.0,
        ..DriverModel::balanced()
    };

    let run_steady = |t: f64| -> f64 {
        let mut d = Driver::new(model, &params, driver_rng(0xD226, 0)).unwrap();
        let vs = synthetic_state_v(vehicle_yaw, 40.0);
        let mut out = ControlInput::default();
        // 知覚遅延（balanced() は 0.25 s ≈ 15 tick）+ steer フィルタが定常化するのに
        // 十分な tick 数（T-DRV-02 の 90 の 2 倍。開ループの一定入力なので過剰でも安全）。
        for _ in 0..180 {
            let obs = DriverObservation {
                sim_tick: 0,
                blue_flag: None,
                track: &track,
                corridor: &line.corridor,
                trajectory: &traj,
                speed_profile: &line.speed,
                state: &vs,
                coord: TrackCoord::new(s0, t),
                neighbours: &[],
                ego_id: 0,
                race_car_count: 1,
                target_offset_m: 0.0,
                traffic_candidates: &[],
                ego_half_length: 0.5 * params.dimensions.length,
                ego_half_width: 0.5 * params.dimensions.width,
                own_aero_wake: sim_vehicle::AeroWake::NEUTRAL,
                laps_completed: &[],
            };
            out = d.update(&obs);
        }
        out.steer
    };

    // ケース 1: ライン上（he=0, t=t0）→ 定常 steer はほぼ 0。
    let steer_on_line = run_steady(t0);
    assert!(
        steer_on_line.abs() < 0.01,
        "TASK-2-26: on-line steady steer should be ~0 after the frame fix, got {steer_on_line:.5}"
    );

    // ケース 2（Architect 追加条件 A）: ラインより右（t=t0-d）→ 左へ戻す負の steer。
    let d_offset = 1.0_f64;
    let steer_offset_right = run_steady(t0 - d_offset);
    assert!(
        steer_offset_right < -0.01,
        "TASK-2-26 cond A: displaced right should demand a leftward (negative) steer, got {steer_offset_right:.5}"
    );
}

// ================================================================= T-DRV-03
#[test]
fn t_drv_03_corridor_clamp_is_the_only_exit() {
    let track = track();
    let params = params();
    let line = Line::build(&track, &params);

    // 1) clamp_limits / clamp_white が異常入力を実際に閉じ込める。
    for i in 0..2000 {
        let s = i as f64 * (track.length() / 2000.0);
        let (r, l) = line.corridor.limit_bounds(s);
        let c = line.corridor.clamp_limits(s, 50.0);
        assert!(
            c <= l + 1e-9 && c >= r - 1e-9,
            "clamp_limits(+50) escaped at s={s:.0}"
        );
        let c = line.corridor.clamp_limits(s, -50.0);
        assert!(
            c <= l + 1e-9 && c >= r - 1e-9,
            "clamp_limits(-50) escaped at s={s:.0}"
        );
        let (wr, wl) = line.corridor.white_bounds(s);
        let cw = line.corridor.clamp_white(s, 50.0);
        assert!(
            cw <= wl + 1e-9 && cw >= wr - 1e-9,
            "clamp_white(+50) escaped at s={s:.0}"
        );
    }

    // 2) Planner を直接叩く。異常な intent を与えても t_target は clamp の内側。
    let mut planner = Planner::new();
    let envelope = line.envelope;
    let intents = [
        DriverIntent {
            mode: DriverMode::FreeAir,
            target_gap: 0.0,
            engagement: 0.0,
            risk_budget: 1.0,
            w_reference: 1e6,
            w_defensive: 0.0,
            w_overtake: 0.0,
            avoidance: None,
        },
        DriverIntent {
            mode: DriverMode::Defending,
            target_gap: 0.0,
            engagement: 0.0,
            risk_budget: 0.0,
            w_reference: 1.0,
            w_defensive: 0.0,
            w_overtake: 0.0,
            avoidance: None,
        },
    ];
    for intent in intents {
        for i in 0..1500 {
            let s = i as f64 * (track.length() / 1500.0);
            let perceived = PerceivedSelf {
                s,
                speed: 40.0,
                ..PerceivedSelf::zeroed()
            };
            let plan = planner.update(
                &intent,
                &perceived,
                &line.trajectory,
                &line.corridor,
                &line.speed,
                &track,
                &envelope,
                &DriverModel::balanced(),
                0.7,
                None,
                0.0,
                sim_vehicle::AeroWake::NEUTRAL,
            );
            let (r, l) = if intent.mode == DriverMode::Defending {
                line.corridor.white_bounds(s)
            } else {
                line.corridor.limit_bounds(s)
            };
            assert!(
                plan.t_target <= l + 1e-6 && plan.t_target >= r - 1e-6,
                "Planner t_target {:.3} escaped [{r:.3},{l:.3}] at s={s:.0} mode={:?}",
                plan.t_target,
                intent.mode
            );
            assert!(plan.v_target >= 0.0 && plan.v_target <= line.speed.v_at(s) + 1e-9);
        }
    }
}

// ================================================================= T-DRV-05
#[test]
fn t_drv_05_performance() {
    use std::time::Instant;
    let track = track();
    let params = params();
    let line = Line::build(&track, &params);

    let t0 = Instant::now();
    let mut d = Driver::new(DriverModel::balanced(), &params, driver_rng(5, 0)).unwrap();
    let new_us = t0.elapsed().as_secs_f64() * 1e6;
    assert!(new_us <= 1000.0, "Driver::new took {new_us:.1} us (> 1000)");

    // 開ループ計測（TASK-2-7・運動学プラント廃止）: 基準線上に事前構築した N 個の
    // 合成状態に対する `Driver::update` 単体の呼び出しコストだけを測る。時間積分は
    // しない。速度は `SpeedProfile::v_at(s)`、ヨーは基準線接線から取る
    // （恣意的な状態を作らない）。
    const N: usize = 2000;
    let states: Vec<(VehicleState, TrackCoord)> = (0..N)
        .map(|i| {
            let s = track.length() * i as f64 / N as f64;
            let frame = track.frame_at(s);
            let yaw = (-frame.tangent.z).atan2(frame.tangent.x);
            let v = line.speed.v_at(s);
            let t = line.trajectory.t_at(s);
            (synthetic_state_v(yaw, v), TrackCoord::new(s, t))
        })
        .collect();

    let ego_half_length = 0.5 * params.dimensions.length;
    let ego_half_width = 0.5 * params.dimensions.width;

    // ウォームアップ。
    for (vs, coord) in &states {
        let obs = DriverObservation {
            sim_tick: 0,
            blue_flag: None,
            track: &track,
            corridor: &line.corridor,
            trajectory: &line.trajectory,
            speed_profile: &line.speed,
            state: vs,
            coord: *coord,
            neighbours: &[],
            ego_id: 0,
            race_car_count: 1,
            target_offset_m: 0.0,
            traffic_candidates: &[],
            ego_half_length,
            ego_half_width,
            own_aero_wake: sim_vehicle::AeroWake::NEUTRAL,
            laps_completed: &[],
        };
        let _ = d.update(&obs);
    }

    let t1 = Instant::now();
    let mut sink = 0.0;
    for (vs, coord) in &states {
        let obs = DriverObservation {
            sim_tick: 0,
            blue_flag: None,
            track: &track,
            corridor: &line.corridor,
            trajectory: &line.trajectory,
            speed_profile: &line.speed,
            state: vs,
            coord: *coord,
            neighbours: &[],
            ego_id: 0,
            race_car_count: 1,
            target_offset_m: 0.0,
            traffic_candidates: &[],
            ego_half_length,
            ego_half_width,
            own_aero_wake: sim_vehicle::AeroWake::NEUTRAL,
            laps_completed: &[],
        };
        sink += d.update(&obs).steer;
    }
    let per = t1.elapsed().as_secs_f64() * 1e6 / N as f64;
    println!("Driver::update {per:.3} us/call (sink {sink:.1})");
    assert!(per <= 25.0, "Driver::update {per:.3} us/call exceeds 25 us");
}

// ================================================================= T-DRV-06
#[test]
fn t_drv_06_boundary_structure() {
    let files: [(&str, &str); 6] = [
        ("lib.rs", include_str!("../src/lib.rs")),
        ("model.rs", include_str!("../src/model.rs")),
        ("perception.rs", include_str!("../src/perception.rs")),
        ("decision.rs", include_str!("../src/decision.rs")),
        ("planner.rs", include_str!("../src/planner.rs")),
        ("controller.rs", include_str!("../src/controller.rs")),
    ];
    let driver_rs = include_str!("../src/driver.rs");
    let forbidden = [
        "sim_core",
        "sim_wasm",
        "thread_rng",
        "SystemTime",
        "Instant",
        "std::time",
        "static mut",
        "lazy_static",
        "once_cell",
    ];
    for (name, src) in files
        .iter()
        .chain(std::iter::once(&("driver.rs", driver_rs)))
    {
        for tok in forbidden {
            assert!(
                !src.contains(tok),
                "{name} contains forbidden token `{tok}`"
            );
        }
        // `rand` クレート（`rand::` / `use rand`）。`Rng` は sim_math のもの。
        assert!(!src.contains("use rand"), "{name} uses the rand crate");
        assert!(!src.contains("rand::"), "{name} uses the rand crate");
    }
    // `Driver::update` は dt 引数を取らない。
    assert!(
        driver_rs.contains("pub fn update(&mut self, obs: &DriverObservation<'_>) -> ControlInput")
    );
    assert!(
        !driver_rs.contains("&mut VehicleState"),
        "driver.rs takes &mut VehicleState"
    );
    // 公開 API に waypoint index を出さない（識別子として）。
    for (name, src) in files
        .iter()
        .chain(std::iter::once(&("driver.rs", driver_rs)))
    {
        assert!(
            !src.contains("waypoint_index"),
            "{name} has a waypoint_index identifier"
        );
        assert!(
            !src.contains("fn waypoint"),
            "{name} exposes a waypoint accessor"
        );
    }
}

// ========================================================== N5（TASK-3-8b Stage 3）
// TASK-3-8 監査 Note N5（単体テスト不足）の解消。`src` のロジックは変更しない。

/// N5-1: `target_gap`（`DriverIntent`）が `DriverModel` の能力値で変わることを
/// 確認する（`decision.rs::Decision::update` が `racecraft`/`risk_tolerance`/
/// `aggression` から `confident` を作り、目標車間時間を補間している回帰）。
#[test]
fn t_drv_n5_1_target_gap_varies_with_driver_model() {
    let track = track();
    let params = params();
    let line = Line::build(&track, &params);
    let traffic = PerceivedTraffic {
        cars: [None; TRAFFIC_K],
    };
    let ctx = HazardContext {
        track: &track,
        trajectory: &line.trajectory,
        corridor: &line.corridor,
        speed_profile: &line.speed,
        envelope: &line.envelope,
        committed_offset: None,
        scenario_offset: 0.0,
        ego_half_length: 0.5 * params.dimensions.length,
        ego_half_width: 0.5 * params.dimensions.width,
        preview_delay_s: 0.0,
        own_aero_wake: sim_vehicle::AeroWake::NEUTRAL,
    };
    let state = DriverState {
        confidence: 0.6,
        ticks_since_mistake: u64::MAX / 2,
        mistake_steer_bias: 0.0,
        mistake_brake_bias: 0.0,
    };
    let perceived = PerceivedSelf {
        speed: 30.0,
        ..PerceivedSelf::zeroed()
    };

    let cautious_model = DriverModel {
        racecraft: 0.1,
        risk_tolerance: 0.1,
        aggression: 0.1,
        ..DriverModel::balanced()
    };
    let confident_model = DriverModel {
        racecraft: 0.9,
        risk_tolerance: 0.9,
        aggression: 0.9,
        ..DriverModel::balanced()
    };

    // 同一 `PerceivedGap`（ここでは `None`。`target_gap` は gap の有無に依らず
    // 常に有効な値を持つ——`Planner` が `Following` のときだけ実際に使う）。
    let mut d_cautious = Decision::new(Rng::from_seed(1).derive("decision"));
    let intent_cautious =
        d_cautious.update(&cautious_model, &state, &perceived, None, &traffic, &ctx);

    let mut d_confident = Decision::new(Rng::from_seed(1).derive("decision"));
    let intent_confident =
        d_confident.update(&confident_model, &state, &perceived, None, &traffic, &ctx);

    assert!(
        (intent_cautious.target_gap - intent_confident.target_gap).abs() > 0.1,
        "target_gap should differ between a cautious ({:.3}) and a confident \
         ({:.3}) DriverModel",
        intent_cautious.target_gap,
        intent_confident.target_gap
    );
}

/// N5-2: `perception.rs` の前走車探索フィルタの境界外で `gap == None` になることを
/// 確認する——`SAME_LANE_HALF_WIDTH_M = 2.5 m`（`|Δt| = 2.6 m` は前走車として
/// 検出されない）と `FOLLOW_SEARCH_MAX_M = 120 m`（`Δs = 130 m` は検出されない）。
#[test]
fn t_drv_n5_2_perception_filters_reject_outside_thresholds() {
    let model = DriverModel {
        reaction_time: 0.0,
        spatial_awareness: 1.0,
        ..DriverModel::balanced()
    };
    let track = track();
    let params = params();
    let ego_half_length = 0.5 * params.dimensions.length;
    let ego_half_width = 0.5 * params.dimensions.width;
    let truth = PerceivedSelf {
        s: 0.0,
        t: 0.0,
        speed: 30.0,
        ..PerceivedSelf::zeroed()
    };

    // 横方向: |Δt| = 2.6 m > SAME_LANE_HALF_WIDTH_M (2.5 m)。
    let mut p_lat = Perception::new(&model, Rng::from_seed(2).derive("perception"));
    let neighbour_lat = NeighbourTruth {
        s: 50.0,
        t: 2.6,
        speed: 30.0,
        id: 1,
        s_dot: 30.0,
        t_dot: 0.0,
        yaw_rel: 0.0,
        half_length: ego_half_length,
        half_width: ego_half_width,
    };
    let (_, gap_lat) = p_lat.update(&truth, &[neighbour_lat], &track);
    assert!(
        gap_lat.is_none(),
        "|Δt|=2.6m should be outside SAME_LANE_HALF_WIDTH_M and not detected as a leader"
    );

    // 縦方向: Δs = 130 m > FOLLOW_SEARCH_MAX_M (120 m)。
    let mut p_far = Perception::new(&model, Rng::from_seed(2).derive("perception"));
    let neighbour_far = NeighbourTruth {
        s: 130.0,
        t: 0.0,
        speed: 30.0,
        id: 2,
        s_dot: 30.0,
        t_dot: 0.0,
        yaw_rel: 0.0,
        half_length: ego_half_length,
        half_width: ego_half_width,
    };
    let (_, gap_far) = p_far.update(&truth, &[neighbour_far], &track);
    assert!(
        gap_far.is_none(),
        "Δs=130m should be outside FOLLOW_SEARCH_MAX_M and not detected as a leader"
    );
}

/// N5-3: `neighbours: &[]` を渡した場合と、後方にのみ車がいる `neighbours` を
/// 渡した場合で、`Plan` が完全に一致することを確認する（`Track::signed_delta_s`
/// の符号フィルタ `d > 0.0` が後方車を除外することの回帰）。
#[test]
fn t_drv_n5_3_freeair_plan_is_bit_identical_with_or_without_rearward_car() {
    let track = track();
    let params = params();
    let line = Line::build(&track, &params);
    let model = DriverModel::balanced();

    fn run(track: &Track, line: &Line, model: &DriverModel, neighbours: &[NeighbourTruth]) -> Plan {
        let mut perception = Perception::new(model, Rng::from_seed(3).derive("perception"));
        let mut decision = Decision::new(Rng::from_seed(3).derive("decision"));
        let mut planner = Planner::new();

        let truth = PerceivedSelf {
            s: 100.0,
            t: 0.0,
            speed: 30.0,
            ..PerceivedSelf::zeroed()
        };
        let (perceived, gap) = perception.update(&truth, neighbours, track);
        let state = DriverState {
            confidence: 0.6,
            ticks_since_mistake: u64::MAX / 2,
            mistake_steer_bias: 0.0,
            mistake_brake_bias: 0.0,
        };
        let traffic = PerceivedTraffic {
            cars: [None; TRAFFIC_K],
        };
        let ctx = HazardContext {
            track,
            trajectory: &line.trajectory,
            corridor: &line.corridor,
            speed_profile: &line.speed,
            envelope: &line.envelope,
            committed_offset: None,
            scenario_offset: 0.0,
            ego_half_length: 1.0,
            ego_half_width: 1.0,
            preview_delay_s: 0.0,
            own_aero_wake: sim_vehicle::AeroWake::NEUTRAL,
        };
        let intent = decision.update(model, &state, &perceived, gap, &traffic, &ctx);
        assert_eq!(
            intent.mode,
            DriverMode::FreeAir,
            "a rearward-only neighbour must not trigger Following"
        );
        planner.update(
            &intent,
            &perceived,
            &line.trajectory,
            &line.corridor,
            &line.speed,
            track,
            &line.envelope,
            model,
            0.7,
            gap,
            0.0,
            sim_vehicle::AeroWake::NEUTRAL,
        )
    }

    let plan_alone = run(&track, &line, &model, &[]);
    // s=50 は自車（s=100）より後方 -> `signed_delta_s(100, 50) < 0` で除外されるはず。
    let rearward = [NeighbourTruth {
        s: 50.0,
        t: 0.0,
        speed: 30.0,
        id: 1,
        s_dot: 30.0,
        t_dot: 0.0,
        yaw_rel: 0.0,
        half_length: 0.5 * params.dimensions.length,
        half_width: 0.5 * params.dimensions.width,
    }];
    let plan_with_rear = run(&track, &line, &model, &rearward);

    assert_eq!(
        plan_alone.t_target.to_bits(),
        plan_with_rear.t_target.to_bits(),
        "t_target differs with a rearward-only car present"
    );
    assert_eq!(
        plan_alone.v_target.to_bits(),
        plan_with_rear.v_target.to_bits(),
        "v_target differs with a rearward-only car present"
    );
    assert_eq!(
        plan_alone.lookahead_m.to_bits(),
        plan_with_rear.lookahead_m.to_bits(),
        "lookahead_m differs with a rearward-only car present"
    );
    assert_eq!(
        plan_alone.aim_s.to_bits(),
        plan_with_rear.aim_s.to_bits(),
        "aim_s differs with a rearward-only car present"
    );
}

// ================================================================= lock release

/// 前輪 lock release（`docs/phase-4-lock-release.md`）の `Driver` 結線テスト。
///
/// 前輪スリップは **ブレーキ出力にしか** 効かない。同一入力列で前輪スリップだけ
/// 違う 2 台を回し、(1) スリップなしと、後輪のみスリップの出力が bit 一致、
/// (2) 前輪が lock（|κ|=0.9）なら定常で出力が厳密に 0.70 倍（非累積）、
/// (3) steer / throttle は不変、を確認する。
#[test]
fn t_drv_lock_release_front_slip_scales_brake_only() {
    let track = track();
    let params = params();
    let line = Line::build(&track, &params);
    let traj = Trajectory::linear_for_test(&track, LINE_STEP_M, 0.0);
    let s0 = 300.0_f64;
    let t0 = traj.t_at(s0);
    let frame = track.frame_at(s0);
    let yaw = (-frame.tangent.z).atan2(frame.tangent.x) + traj.heading_offset_at(s0);
    let model = DriverModel {
        error_rate: 0.0,
        consistency: 1.0,
        ..DriverModel::balanced()
    };

    // 速度 80 m/s は v_target を大きく超える → ブレーキ要求（タイヤ限界キャップ内）。
    let run = |slips: [f64; 4]| -> Vec<ControlInput> {
        let mut d = Driver::new(model, &params, driver_rng(0x10CC, 0)).unwrap();
        let mut vs = synthetic_state_v(yaw, 80.0);
        for &w in &WheelIndex::ALL {
            vs.wheels[w as usize].slip_ratio = slips[w as usize];
        }
        (0..180)
            .map(|k| {
                let obs = DriverObservation {
                    sim_tick: k,
                    blue_flag: None,
                    track: &track,
                    corridor: &line.corridor,
                    trajectory: &traj,
                    speed_profile: &line.speed,
                    state: &vs,
                    coord: TrackCoord::new(s0, t0),
                    neighbours: &[],
                    ego_id: 0,
                    race_car_count: 1,
                    target_offset_m: 0.0,
                    traffic_candidates: &[],
                    ego_half_length: 0.5 * params.dimensions.length,
                    ego_half_width: 0.5 * params.dimensions.width,
                    own_aero_wake: sim_vehicle::AeroWake::NEUTRAL,
                    laps_completed: &[],
                };
                d.update(&obs)
            })
            .collect()
    };

    let free = run([0.0; 4]);
    let rear_only = run([0.0, 0.0, -1.0, -1.0]);
    let fl_lock = run([-0.9, 0.0, 0.0, 0.0]);
    let fr_lock = run([0.0, 0.9, 0.0, 0.0]);

    let settled_brake = free[179].brake;
    assert!(
        settled_brake > 0.2,
        "precondition: the scenario must demand braking, got {settled_brake}"
    );
    for k in 0..180 {
        // Rear-wheel slip never releases the brake.
        assert_eq!(
            free[k].brake.to_bits(),
            rear_only[k].brake.to_bits(),
            "tick {k}"
        );
        // The release touches the brake pedal only.
        for (lk, name) in [(&fl_lock, "FL"), (&fr_lock, "FR")] {
            assert_eq!(
                free[k].steer.to_bits(),
                lk[k].steer.to_bits(),
                "{name} steer {k}"
            );
            assert_eq!(
                free[k].throttle.to_bits(),
                lk[k].throttle.to_bits(),
                "{name} thr {k}"
            );
            assert!(
                lk[k].brake <= free[k].brake,
                "{name} brake raised at tick {k}"
            );
        }
    }
    // The tactile delay: the first three Driver ticks are never released.
    for k in 0..3 {
        assert_eq!(
            free[k].brake.to_bits(),
            fl_lock[k].brake.to_bits(),
            "tick {k}"
        );
    }
    // Steady state: exactly 0.70 x the unreleased pedal (non-compounding), either front wheel.
    for k in 120..180 {
        for lk in [&fl_lock, &fr_lock] {
            assert!(
                (lk[k].brake - 0.70 * free[k].brake).abs() < 1e-12,
                "tick {k}: {} vs 0.7*{}",
                lk[k].brake,
                free[k].brake
            );
        }
    }
}

// ============================================== lateral blend (Amendment 2)
/// 契約 `docs/lateral-controller-redesign.md` Amendment 2 項目 1: 安定化速度が
/// 45 m/s 以下では、操舵指令は redesign 前（HEAD a1fb79a）の旧則と**ビット同一**。
///
/// 開ループの合成シナリオ（速度は 44 m/s で頭打ち、横ずれ・ヨー誤差・スリップ・
/// オフセット経路つき）で `Driver::update` の `steer` 全 tick の FNV-1a を取り、
/// 旧コード（HEAD）で記録した値と照合する。値は旧コードで 1 回だけ記録し、変更しない。
#[test]
fn t_drv_lateral_command_is_bitwise_head_at_or_below_45() {
    fn fnv(h: &mut u64, x: u64) {
        for b in x.to_le_bytes() {
            *h ^= u64::from(b);
            *h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    let track = track();
    let params = params();
    let line = Line::build(&track, &params);
    let models = [
        DriverModel::balanced(),
        DriverModel {
            consistency: 0.2,
            cornering_skill: 0.3,
            error_rate: 0.8,
            ..DriverModel::balanced()
        },
    ];
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for (mi, model) in models.iter().enumerate() {
        let mut d = Driver::new(*model, &params, driver_rng(77, mi as u32)).unwrap();
        const N: usize = 4000;
        for i in 0..N {
            let s = track.length() * (i as f64 / N as f64);
            let frame = track.frame_at(s);
            let phase = i as f64;
            let yaw = (-frame.tangent.z).atan2(frame.tangent.x) + 0.03 * (0.011 * phase).sin();
            let v = line.speed.v_at(s).min(44.0);
            let vs = if i % 7 == 0 {
                synthetic_state(yaw, 0.15 * (0.05 * phase).sin(), 0.2 * (0.03 * phase).sin())
            } else {
                synthetic_state_v(yaw, v)
            };
            let t = line.trajectory.t_at(s) + 1.2 * (0.013 * phase).sin();
            let obs = DriverObservation {
                sim_tick: i as u64,
                blue_flag: None,
                track: &track,
                corridor: &line.corridor,
                trajectory: &line.trajectory,
                speed_profile: &line.speed,
                state: &vs,
                coord: TrackCoord::new(s, t),
                neighbours: &[],
                ego_id: 0,
                race_car_count: 1,
                target_offset_m: if (i / 500) % 2 == 1 { 3.0 } else { 0.0 },
                traffic_candidates: &[],
                ego_half_length: 0.5 * params.dimensions.length,
                ego_half_width: 0.5 * params.dimensions.width,
                own_aero_wake: sim_vehicle::AeroWake::NEUTRAL,
                laps_completed: &[],
            };
            fnv(&mut h, d.update(&obs).steer.to_bits());
        }
    }
    println!("lateral golden hash: {h:#018x}");
    assert_eq!(h, 0xb5fa_29af_bd05_b38a, "steer drifted from the HEAD law");
}
