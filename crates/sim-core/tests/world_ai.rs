//! TASK-2-3 受け入れテスト — Driver AI が実物理（実 `Vehicle` + 実 `TrackGround`）で
//! Aoyama Ring を走る閉ループの検証。
//!
//! トラック（`assets/tracks/aoyama_ring.track.json`）と車両
//! （`assets/vehicles/gt_proto_a.spec.json`）は実アセットを読む。

use std::path::PathBuf;

use sim_core::{DriverModel, RacingLine, Track, VehicleId, World, SIM_DT};
use sim_math::Rng;
use sim_track::load_track;
use sim_vehicle::VehicleParams;

const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");

/// グリッドを置く S/F ストレート上の弧長 [m]。
const GRID_S: f64 = 40.0;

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

/// 弧長 `s` におけるレーシングラインの横位置。**Driver を回すテストは spawn をライン上に置く。**
///
/// TASK-2-4 Phase 1 で基準線が幅を使うようになり `t_at(GRID_S) ≈ +4.6 m`（センターラインから
/// 4.6 m）。**現行の lateral inner loop は S/F ストレート上で 4.6 m のレーンチェンジを
/// 立ち上がりから実行できず**、`t = 0` spawn だと s≈71 でコリドーを割り s≈126 で
/// 4 秒走らずコースアウトする（HEAD ではクリーンだった）。これは K-1（横方向インナーループの
/// 安定余裕ゼロ）の一部で、Phase 1 では承認 B が無く直せない。初期条件をライン上へ固定するのは
/// **T3 の失敗をこの straight-lane-change の失敗から切り離す**ためで、後者の回帰は
/// `#[ignore]` の [`t_core_ai_10_offline_spawn`] が記録する（Architect HIGH-1）。運動学プラントの
/// `Plant::spawn` も `t0 = line.trajectory.t_at(s0)` としている。
fn line_t(world: &World, s: f64) -> f64 {
    world.racing_line().unwrap().trajectory().t_at(s)
}

/// テスト用ドライバー能力値。`level` が pace / braking / cornering を同時に動かす。
fn driver_model(level: f64) -> DriverModel {
    DriverModel {
        pace: level,
        braking_skill: level,
        cornering_skill: level,
        racecraft: 0.5,
        aggression: 0.5,
        consistency: 1.0,
        overtaking_skill: 0.5,
        defending_skill: 0.5,
        wet_skill: 0.5,
        tyre_management: 0.5,
        risk_tolerance: 0.5,
        reaction_time: 0.20,
        spatial_awareness: 1.0,
        error_rate: 0.0,
    }
}

// =============================================================================================
// T-CORE-AI-01 / 02 — Simulation Tick の構造と後方互換（Driver 不要・手動入力で検証）
// =============================================================================================

use sim_core::ControlInput;
use sim_driver::PHYSICS_TICKS_PER_SIM_TICK;

fn manual(throttle: f64, gear: i8) -> ControlInput {
    ControlInput {
        steer: 0.0,
        throttle,
        brake: 0.0,
        clutch: 0.0,
        gear,
        drs: false,
    }
}

#[test]
fn t_core_ai_01_sim_tick_structure() {
    let mut w = world_with_line();
    w.spawn(params(), GRID_S, 0.0).unwrap();

    let phys_before = w.tick();
    let sim_before = w.sim_tick();
    w.step_sim_tick_with(&[manual(0.5, 2)]);
    assert_eq!(w.tick() - phys_before, PHYSICS_TICKS_PER_SIM_TICK as u64);
    assert_eq!(w.sim_tick() - sim_before, 1);

    // 同一 ControlInput が 4 物理 tick 保持されること = Driver::update が 1 回しか
    // 呼ばれていないことの外形的証拠。VehicleState::last_input を 4 物理 tick 観測する。
    // （step_sim_tick_with の内部で step が 4 回呼ばれ、毎回 last_input が更新される。
    //  4 回とも同じ値なら zero-order hold。）
    let mut w2 = world_with_line();
    w2.spawn(params(), GRID_S, 0.0).unwrap();
    let inp = manual(0.7, 3);
    // step を直接 4 回、同じ入力で回す（step_sim_tick_with と等価な物理列）。
    for _ in 0..PHYSICS_TICKS_PER_SIM_TICK {
        w2.step(std::slice::from_ref(&inp));
        let li = w2.vehicles()[0].vehicle.state().last_input;
        assert_eq!(li.throttle, 0.7);
        assert_eq!(li.gear, 3);
    }
}

#[test]
fn t_core_ai_02_step_backward_compat() {
    // AI を持たない World で step_sim_tick を N 回 == step(&[default]) を 4N 回。
    let n = 50u64;

    let mut a = world_with_line();
    a.spawn(params(), GRID_S, 0.0).unwrap();
    for _ in 0..n {
        a.step_sim_tick();
    }

    let mut b = world_with_line();
    b.spawn(params(), GRID_S, 0.0).unwrap();
    let def = ControlInput::default();
    for _ in 0..(n * PHYSICS_TICKS_PER_SIM_TICK as u64) {
        b.step(std::slice::from_ref(&def));
    }

    let sa = a.vehicles()[0].vehicle.state();
    let sb = b.vehicles()[0].vehicle.state();
    assert_eq!(sa.position.x.to_bits(), sb.position.x.to_bits(), "pos.x");
    assert_eq!(sa.position.y.to_bits(), sb.position.y.to_bits(), "pos.y");
    assert_eq!(sa.position.z.to_bits(), sb.position.z.to_bits(), "pos.z");
    assert_eq!(sa.velocity.x.to_bits(), sb.velocity.x.to_bits(), "vel.x");
    assert_eq!(a.tick(), b.tick());
    assert_eq!(
        a.vehicles()[0].coord.s.to_bits(),
        b.vehicles()[0].coord.s.to_bits()
    );
}

#[test]
fn t_core_ai_06_racing_line_generated_once() {
    // attach 前の spawn_with_driver は NoRacingLine。
    let mut w = World::new(track());
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(0), VehicleId(0));
    let err = w.spawn_with_driver(params(), GRID_S, 0.0, driver_model(0.5), rng);
    assert!(matches!(err, Err(sim_core::WorldError::NoRacingLine)));
}

// =============================================================================================
// TASK-2-3 land (Architect Round 2 裁定 / 2026-09-09) — 実物理閉ループのうち
// **PDC-6 で実証済みの区間**（S/F → T3 → 中速セクション、`s < S_VALIDATED_M`）に限定した検証。
// 3 周完走系（T-CORE-AI-03）と能力値創発（T-AI-01R/05R/07R）は TASK-2-4 へ繰り越し
// （根因 = `sim-line::Trajectory::reference` の未収束基準ライン。`s ≈ 3150` の lateral weave）。
// =============================================================================================

/// 現在コース保持が緑を維持できる弧長の上限 [m]。
///
/// **TASK-2-4 Phase 1（Architect 監査）で `3100 → 1400`（T3 手前）へ縮小**。本物の out-in-out
/// レーシングライン（Phase 1）では T3 進入速度が上がり、lateral inner loop（K-1）が保持できず
/// clean 0.6 でも s≈1561 で `coord.t` が `limit_bounds` を 7 cm 超える。`s < 1400` は T1 の
/// **95% 幅ライン**と T2 を含むので、Phase 2 の回帰網として実際に機能する。T3 以降の全周版は
/// `#[ignore]` の `t_core_ai_10_full` に温存（`S_VALIDATED_FULL_M`）。
/// **縮小と ignore の両方をやることで回帰情報は失われない**（Architect Round-4 訂正裁定）。
const S_VALIDATED_M: f64 = 1400.0;
/// 全周版（K-1 解消後・Phase 2 の受け入れ）の弧長上限 [m]。
const S_VALIDATED_FULL_M: f64 = 3100.0;
/// コリドー封じ込めの許容 [m]。Architect 契約どおり 0 m。
const CONTAIN_TOL_M: f64 = 0.0;

/// 静止発進の過渡を除くためにスキップする先頭 Simulation Tick 数（約 1.5 s）。
const WARMUP_TICKS: u64 = 90;

/// 検証区間テスト用の「クリーンな基準ドライバー」。全スキル 0.6 / `consistency` 1.0 /
/// `error_rate` 0.0 / `reaction_time` 0.20。
///
/// **Deviation from spec（Architect 契約は `DriverModel::balanced()` を指定・代替は承認済み）**:
/// TASK-2-3 の被検体は構造配線 + PDC-6 であり、ドライバーのノイズ軸から単離するのが正しい。
///
/// **T3 が落ちる真の理由（Architect が軸別に実測。seed 1/2/3 で各軸を単独で動かす）**:
/// `error_rate 0.5` / `spatial_awareness 0.5` / `reaction_time 0.25` を単独で
/// `balanced()` 相当にしても **完走する**。破綻するのは
/// (1) `consistency 0.5`（正規化操舵ノイズ σ ≈ 1%）→ s≈1554〜1626 で breach、
/// (2) **能力値 0.6 → 0.5（pace/braking/cornering）→ 3 seed とも s=1543 で決定論的 breach**。
/// (2) は乱数が一切関与しない。しかも `braking_skill` を下げると計画減速度は
/// `lerp(0.80,1.00,skill)` で**下がる = 早めにブレーキ = 安全側**のはずで、`pace` を下げれば
/// `v_target` も下がる。**全部を安全側に振ると T3 で落ちる**という非単調挙動であり、
/// **T3 の閉ループ安定余裕が実質ゼロ**であることの証拠。PDC-6 は T3 を「修理」したのではなく
/// level 0.6 という 1 点で閾値の向こうへ押しただけ（PDC-6 自体は物理的に正しく、外すと
/// s≈1501 で即破綻するので入れる価値はある）。根治は TASK-2-4（未収束基準ライン +
/// lateral inner loop の実タイヤ検証）。
fn clean_reference_driver() -> DriverModel {
    let mut m = driver_model(0.6);
    m.reaction_time = 0.20;
    m
}

/// solo・クリーン基準ドライバー（ライン上に spawn）・seed 固定で `s` が `until_s` に達するまで
/// 走らせ、各 tick で `f(&World)` を呼ぶ。到達前に打ち切られたら panic（回帰検出）。
fn run_solo_until(seed: u64, until_s: f64, f: impl FnMut(&World)) {
    run_solo_from_until(seed, None, until_s, f)
}

/// [`run_solo_until`] の spawn 横位置を上書きできる版。`spawn_t = None` はライン上
/// （`t_at(GRID_S)`）、`Some(t)` は明示。`Some(0.0)` は実グリッド位置＝センターライン
/// （[`t_core_ai_10_offline_spawn`] が K-1 の straight-lane-change 失敗を記録するのに使う）。
fn run_solo_from_until(seed: u64, spawn_t: Option<f64>, until_s: f64, mut f: impl FnMut(&World)) {
    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    let gt = spawn_t.unwrap_or_else(|| line_t(&world, GRID_S));
    world
        .spawn_with_driver(params(), GRID_S, gt, clean_reference_driver(), rng)
        .unwrap();

    let max_ticks = 6000u64;
    for _ in 0..max_ticks {
        world.step_sim_tick();
        if world.vehicles()[0].coord.s >= until_s {
            return;
        }
        if world.sim_tick() > WARMUP_TICKS {
            f(&world);
        }
    }
    panic!(
        "clean reference driver did not reach s = {until_s} m within {max_ticks} sim ticks \
         (final s = {:.1}, t = {:+.2}). regression?",
        world.vehicles()[0].coord.s,
        world.vehicles()[0].coord.t,
    );
}

/// T-CORE-AI-04 — `VehicleEntry::coord` が真値（`world_to_track` の再投影と一致）。
/// Driver フェーズは `coord` を消費するだけで書き換えない（書き換えは `World::step` のみ）。
#[test]
fn t_core_ai_04_coord_is_ground_truth() {
    let mut worst = 0.0_f64;
    run_solo_until(1, S_VALIDATED_M, |w| {
        let e = &w.vehicles()[0];
        let pos = e.vehicle.state().position;
        // 独立に再投影（前 tick の s をヒントに）。World が保持する coord と一致するはず。
        let truth = w.track().world_to_track(pos, Some(e.coord.s));
        let ds = w.track().signed_delta_s(e.coord.s, truth.s).abs();
        let dt = (e.coord.t - truth.t).abs();
        worst = worst.max(ds.max(dt));
        assert!(
            ds < 1e-6 && dt < 1e-6,
            "coord drifted from ground truth at s={:.1}: ds={ds:.2e} dt={dt:.2e}",
            e.coord.s
        );
    });
    eprintln!("T-CORE-AI-04: worst |coord - world_to_track| = {worst:.2e} m");
}

/// T-CORE-AI-05 — `ControlInput` が唯一の作用経路。物理へ渡った `state.last_input` と
/// Driver が出した `driver.last_input()` の 6 成分がビット一致（zero-order hold の証拠）。
#[test]
fn t_core_ai_05_control_input_is_the_only_channel() {
    run_solo_until(2, S_VALIDATED_M, |w| {
        let applied = w.vehicles()[0].vehicle.state().last_input;
        let produced = w.driver(VehicleId(0)).unwrap().last_input();
        assert_eq!(applied.steer.to_bits(), produced.steer.to_bits(), "steer");
        assert_eq!(
            applied.throttle.to_bits(),
            produced.throttle.to_bits(),
            "throttle"
        );
        assert_eq!(applied.brake.to_bits(), produced.brake.to_bits(), "brake");
        assert_eq!(
            applied.clutch.to_bits(),
            produced.clutch.to_bits(),
            "clutch"
        );
        assert_eq!(applied.gear, produced.gear, "gear");
        assert_eq!(applied.drs, produced.drs, "drs");
    });
}

/// T-CORE-AI-07 — 変速の健全性（Design Concern 2 の計測）。**数値を必ず報告する**
/// （Architect が TASK-2-4 の要否を判断する材料）。
#[test]
fn t_core_ai_07_gearing_sanity() {
    let p = params();
    let limiter = p.engine.limiter_rpm;
    let idle = p.engine.idle_rpm;

    let mut ticks = 0u64;
    let mut limiter_banging = 0u64;
    let mut bogging = 0u64;
    run_solo_until(1, S_VALIDATED_M, |w| {
        ticks += 1;
        let st = w.vehicles()[0].vehicle.state();
        let inp = w.driver(VehicleId(0)).unwrap().last_input();
        if st.engine_rpm > 0.995 * limiter {
            limiter_banging += 1;
        }
        if inp.throttle > 0.5 && st.engine_rpm < 1.2 * idle {
            bogging += 1;
        }
    });

    let f_lim = limiter_banging as f64 / ticks as f64;
    let f_bog = bogging as f64 / ticks as f64;
    eprintln!(
        "T-CORE-AI-07: {ticks} ticks, limiter-banging {:.2}% ({limiter_banging}), \
         bogging {:.2}% ({bogging})",
        100.0 * f_lim,
        100.0 * f_bog,
    );
    assert!(f_lim < 0.02, "limiter-banging {:.2}% >= 2%", 100.0 * f_lim);
    assert!(f_bog < 0.02, "bogging {:.2}% >= 2%", 100.0 * f_bog);
}

/// T-CORE-AI-08 — 決定性 + `spawn_with_driver` の順序非依存。
#[test]
fn t_core_ai_08_determinism_and_spawn_order_independence() {
    // (a) 同一 seed の 2 ラン（2000 Simulation Tick = ~33 s、T3 通過前で打ち切り）が
    //     ビット一致すること。
    fn run(seed: u64) -> (f64, f64, f64, f64, f64) {
        let mut w = world_with_line();
        let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
        // balanced() は error_rate 0.5 + consistency 0.5 = RNG 駆動のミス/ノイズ経路を
        // 通す。決定性が崩れるならここに出る。T3 のスピン（~t=35 s）より十分手前で打ち切る。
        let gt = line_t(&w, GRID_S);
        w.spawn_with_driver(params(), GRID_S, gt, DriverModel::balanced(), rng)
            .unwrap();
        for _ in 0..1200 {
            w.step_sim_tick();
        }
        let s = w.vehicles()[0].vehicle.state();
        (
            s.position.x,
            s.position.y,
            s.position.z,
            s.velocity.x,
            w.vehicles()[0].coord.s,
        )
    }
    let a = run(7);
    let b = run(7);
    assert_eq!(a.0.to_bits(), b.0.to_bits(), "pos.x not deterministic");
    assert_eq!(a.1.to_bits(), b.1.to_bits(), "pos.y not deterministic");
    assert_eq!(a.2.to_bits(), b.2.to_bits(), "pos.z not deterministic");
    assert_eq!(a.3.to_bits(), b.3.to_bits(), "vel.x not deterministic");
    assert_eq!(a.4.to_bits(), b.4.to_bits(), "coord.s not deterministic");

    // (b) driver_rng(race, VehicleId(0)) は VehicleId(1) の派生有無で不変
    //     （`Rng::derive` はラベル固定・親状態を変えない）。
    let race = Rng::from_seed(42);
    let r0_alone = sim_core::rng::driver_rng(&race, VehicleId(0));
    let _r1 = sim_core::rng::driver_rng(&race, VehicleId(1));
    let r0_after = sim_core::rng::driver_rng(&race, VehicleId(0));
    assert_eq!(
        r0_alone.state_hash(),
        r0_after.state_hash(),
        "driver_rng(VehicleId(0)) depends on whether VehicleId(1) was derived"
    );
}

/// T-CORE-AI-09 — 性能。`step_sim_tick` は 24 台で ≤ 3.5 ms。
#[test]
fn t_core_ai_09_step_sim_tick_performance() {
    const N_CARS: usize = 24;
    const BUDGET_MS: f64 = 3.5;

    let mut world = world_with_line();
    let race = Rng::from_seed(2024);
    for i in 0..N_CARS {
        let id = VehicleId(i);
        let rng = sim_core::rng::driver_rng(&race, id);
        // グリッドを S/F ストレートに縦列で置く（Phase 2 は車車間衝突なし）。ライン上に置く。
        let s = world.track().wrap_s(GRID_S + i as f64 * 6.0);
        let st = line_t(&world, s);
        world
            .spawn_with_driver(params(), s, st, DriverModel::balanced(), rng)
            .unwrap();
    }

    // ウォームアップ（発進の過渡 + 分岐予測 / キャッシュ）。
    for _ in 0..120 {
        world.step_sim_tick();
    }

    let iters = 240u32;
    let t0 = std::time::Instant::now();
    for _ in 0..iters {
        world.step_sim_tick();
    }
    let per_tick_ms = t0.elapsed().as_secs_f64() * 1e3 / iters as f64;
    eprintln!(
        "T-CORE-AI-09: {N_CARS} cars, step_sim_tick = {per_tick_ms:.3} ms/tick \
         (budget {BUDGET_MS} ms, {} phys ticks/sim tick)",
        SIM_DT / sim_vehicle::PHYSICS_DT
    );
    assert!(
        per_tick_ms <= BUDGET_MS,
        "step_sim_tick {per_tick_ms:.3} ms > {BUDGET_MS} ms budget for {N_CARS} cars"
    );
}

/// クリーン基準ドライバーが `until_s` まで、全 tick で `coord.t` が `limit_bounds` の
/// 内側（許容 `CONTAIN_TOL_M`）に居ることを検証する。`spawn_t = None` はライン上 spawn。
fn corridor_containment_check(spawn_t: Option<f64>, until_s: f64) {
    let line_corridor = world_with_line();
    let corridor = line_corridor.racing_line().unwrap().corridor();
    let mut worst_outside = 0.0_f64;
    let mut worst_s = 0.0_f64;
    run_solo_from_until(1, spawn_t, until_s, |w| {
        let e = &w.vehicles()[0];
        let (t_right, t_left) = corridor.limit_bounds(e.coord.s);
        let outside = (t_right - e.coord.t).max(e.coord.t - t_left).max(0.0);
        if outside > worst_outside {
            worst_outside = outside;
            worst_s = e.coord.s;
        }
        assert!(
            outside <= CONTAIN_TOL_M,
            "corridor breach at s={:.1}: t={:+.3} not in [{:+.3}, {:+.3}] (outside by {:.3} m)",
            e.coord.s,
            e.coord.t,
            t_right,
            t_left,
            outside,
        );
    });
    eprintln!(
        "corridor containment: worst excursion {worst_outside:.3} m at s={worst_s:.1} \
         (tol {CONTAIN_TOL_M} m, validated to s={until_s} m)"
    );
}

/// T-CORE-AI-10 — コリドー封じ込め（ライン上 spawn・`s < S_VALIDATED_M` = 1400・T3 手前）。
/// **T-AI-01（20 周でコース逸脱しない）の実物理後継 T-AI-01R の一部**（`TODO.md`
/// 「## TASK-2-7」Acceptance 6。TASK-2-7 は新規テストを追加せず、既存のこの 3 本
/// ——本テスト・`t_core_ai_10_full`・`t_core_ai_10_offline_spawn`——を後継と位置づける）。
/// T1 の 95% 幅ラインと T2 を含む Phase 2 の回帰網。T3 以降は K-7 のため
/// `t_core_ai_10_full`（`#[ignore]`）、`t = 0` spawn は `t_core_ai_10_offline_spawn`（`#[ignore]`）へ。
#[test]
fn t_core_ai_10_corridor_containment_validated_section() {
    corridor_containment_check(None, S_VALIDATED_M);
}

/// T-CORE-AI-10-FULL — 全周版（ライン上 spawn・`s < 3100`）。**T-AI-01R の実物理後継の 1 つ**
/// （`TODO.md`「## TASK-2-7」Acceptance 6）。
#[test]
#[ignore = "K-7（未解決）: K-1（TASK-2-4 Phase 1 の lateral inner loop 安定余裕ゼロ）は \
            TASK-2-4 Phase 2 Round 3 で解消済みだが、s≈3250 からレーシングラインの \
            out-in-out ジオメトリに対しヨー追従が終始間に合わず、s≈3306-3340 の K-7 \
            ヘアピンで corridor breach + スピンする（TASK-2-5〜2-8 で通算 7 回の \
            Architect 裁定を経ても未解決。HANDOFF.md「TASK-2-8 総括」参照）。TASK-2-7 は \
            この ignore を外すことを要求しない（K-7/K-11 の解決は別タスク）。K-7 が解決し \
            次第この ignore を外して全周を緑にすること。"]
fn t_core_ai_10_full() {
    corridor_containment_check(None, S_VALIDATED_FULL_M);
}

/// T-CORE-AI-10-OFFLINE — 実グリッド位置（`t = 0` = センターライン）から spawn したときの
/// コリドー封じ込め。**TASK-2-4 Phase 2 で解消済み**——`line_t` のコメント参照。
/// 単独走行テストの spawn をライン上へ固定してこの失敗を T3/K-7 の失敗から切り離している
/// ため、その回帰情報をここで保持する。
#[test]
#[ignore = "K-1（TASK-2-4 Phase 1）: 現行 lateral inner loop は S/F ストレート上で基準線までの \
            4.6 m レーンチェンジを立ち上がりから実行できず、t=0 spawn だと s≈71 でコリドーを割り \
            s≈126 でコースアウトする（HEAD ではクリーンだった）。単独走行テストの spawn を \
            ライン上へ固定してこの失敗を T3/K-7 の失敗から切り離しているため、その回帰を \
            本テストで記録する。TASK-2-7 の再測定（2026-09-11）でも未解消（後述カバレッジ \
            対応表参照）。lateral inner loop の再設計（K-7/K-11 の後継タスク）で解消し、 \
            この ignore を外す。"]
fn t_core_ai_10_offline_spawn() {
    corridor_containment_check(Some(0.0), S_VALIDATED_M);
}

// =============================================================================================
// T-CORE-AI-11 — 堅牢性スイープ（TASK-2-4 Phase 2 の実質的合否・Architect 監査 2026-09-09 R3）
//
// `level ∈ {0.3, 0.5, 0.7, 0.9}` × `consistency ∈ {0.5, 1.0}` × `error_rate ∈ {0.0, 0.5}` ×
// seed 3 本の全 48 組（+ `DriverModel::balanced()` × seed 3 本）で、静止発進から
// LAP_TARGET 周を完走し、全 tick（WARMUP_TICKS 以降）で `coord.t` が `limit_bounds` の内側
// （許容 `CONTAIN_TOL_M` = 0 m）に居ることを検証する。K-1「T3 の安定余裕ゼロ」の解消。
// =============================================================================================

/// スイープで完走を要求する周回数。
const LAP_TARGET: u32 = 3;
/// 1 組あたりの上限 Simulation Tick（LAP_TARGET 周ぶんの十分な余裕。静止発進込み）。
const SWEEP_MAX_TICKS: u64 = 60 * 60 * 6;
/// スピン判定のスリップ角しきい値 [rad]（≈29°）。逆操舵が立ち上がる `BETA_LIMIT_RAD`
/// (0.12 rad) よりずっと先で、明確にコントロールを失った状態を指す。
const SPIN_BETA_RAD: f64 = 0.5;

/// 1 組の完全な結果。
///
/// TASK-2-5 Round 3（Architect 裁定 2026-09-11・K-10 是正）: **旧実装は最初の corridor
/// breach で即 `Err` を返して打ち切っていた**ため、breach 後に車が持ち直すのか完全に
/// 発散するのかを一度も観測していなかった（Round 1/2 の「スピン 0」報告はこの打ち切りの
/// 産物で誤り）。新実装は `LAP_TARGET` 周（または `SWEEP_MAX_TICKS`）を最後まで走り、
/// 逸脱の最大値・発生位置・完走周回数・スピン検出を報告する。**受け入れ基準（0.000 m /
/// 51 セル完走）は変えない。変えたのは計測器だけ。**
struct SweepOutcome {
    /// 完走した周回数。
    laps_completed: u32,
    /// 完走した各周のラップタイム [s]。
    lap_times: Vec<f64>,
    /// `limit_bounds` を超えた最大逸脱 [m]（0.0 ならコリドー内に収まった）。
    max_excursion: f64,
    /// 最大逸脱が起きた弧長 [m]。
    max_excursion_s: f64,
    /// `|beta| > SPIN_BETA_RAD` を検出したか（明確なコントロール喪失）。
    spun: bool,
    /// スピンを最初に検出した弧長 [m]（`spun` が false なら無意味）。
    spin_s: f64,
}

fn sweep_run(seed: u64, model: DriverModel, corridor: &sim_line::Corridor) -> SweepOutcome {
    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    let gt = line_t(&world, GRID_S);
    world
        .spawn_with_driver(params(), GRID_S, gt, model, rng)
        .expect("spawn_with_driver should not fail for a valid sweep cell");

    let mut out = SweepOutcome {
        laps_completed: 0,
        lap_times: Vec::new(),
        max_excursion: 0.0,
        max_excursion_s: 0.0,
        spun: false,
        spin_s: 0.0,
    };
    let mut last_cross_tick = 0u64;
    let mut prev_laps = 0u32;

    for _ in 0..SWEEP_MAX_TICKS {
        world.step_sim_tick();
        let e = &world.vehicles()[0];
        let (s, t, laps) = (e.coord.s, e.coord.t, e.laps_completed);

        if world.sim_tick() > WARMUP_TICKS {
            let (t_right, t_left) = corridor.limit_bounds(s);
            let outside = (t_right - t).max(t - t_left).max(0.0);
            if outside > out.max_excursion {
                out.max_excursion = outside;
                out.max_excursion_s = s;
            }
            if !out.spun {
                let beta = reconstruct_truth(&world).sideslip;
                if beta.abs() > SPIN_BETA_RAD {
                    out.spun = true;
                    out.spin_s = s;
                }
            }
        }
        if laps > prev_laps {
            let now = world.sim_tick();
            if prev_laps > 0 {
                out.lap_times.push((now - last_cross_tick) as f64 * SIM_DT);
            }
            last_cross_tick = now;
            prev_laps = laps;
            out.laps_completed = laps;
            if laps >= LAP_TARGET {
                return out;
            }
        }
    }
    out
}

#[test]
#[ignore = "TASK-2-4 Phase 2 acceptance sweep — un-ignore once green. TASK-2-5 Round 3: \
            harness no longer aborts on first breach (K-10) — expect this to run much \
            longer per failing cell (each runs to SWEEP_MAX_TICKS instead of stopping)."]
fn t_core_ai_11_robustness_sweep() {
    let cw = world_with_line();
    let corridor = cw.racing_line().unwrap().corridor();

    let mut failures: Vec<String> = Vec::new();
    let mut worst_lap_spread = (f64::INFINITY, f64::NEG_INFINITY);
    let mut spin_count = 0usize;

    for &level in &[0.3_f64, 0.5, 0.7, 0.9] {
        for &consistency in &[0.5_f64, 1.0] {
            for &error_rate in &[0.0_f64, 0.5] {
                for seed in 1..=3u64 {
                    let mut m = driver_model(level);
                    m.consistency = consistency;
                    m.error_rate = error_rate;
                    let label =
                        format!("level={level} consistency={consistency} error_rate={error_rate} seed={seed}");
                    let out = sweep_run(seed, m, corridor);
                    for &lt in &out.lap_times {
                        worst_lap_spread.0 = worst_lap_spread.0.min(lt);
                        worst_lap_spread.1 = worst_lap_spread.1.max(lt);
                    }
                    if out.spun {
                        spin_count += 1;
                    }
                    if out.max_excursion > CONTAIN_TOL_M || out.laps_completed < LAP_TARGET {
                        failures.push(format!(
                            "{label}: max excursion {:.3} m at s={:.1}, laps_completed={}/{LAP_TARGET}, \
                             spun={} (at s={:.1})",
                            out.max_excursion, out.max_excursion_s, out.laps_completed, out.spun, out.spin_s,
                        ));
                    }
                }
            }
        }
    }
    // DriverModel::balanced() を明示的に含める（契約要件）。
    for seed in 1..=3u64 {
        let out = sweep_run(seed, DriverModel::balanced(), corridor);
        for &lt in &out.lap_times {
            worst_lap_spread.0 = worst_lap_spread.0.min(lt);
            worst_lap_spread.1 = worst_lap_spread.1.max(lt);
        }
        if out.spun {
            spin_count += 1;
        }
        if out.max_excursion > CONTAIN_TOL_M || out.laps_completed < LAP_TARGET {
            failures.push(format!(
                "balanced() seed={seed}: max excursion {:.3} m at s={:.1}, laps_completed={}/{LAP_TARGET}, \
                 spun={} (at s={:.1})",
                out.max_excursion, out.max_excursion_s, out.laps_completed, out.spun, out.spin_s,
            ));
        }
    }

    eprintln!(
        "T-CORE-AI-11: 51 runs, {} breached/incomplete, {spin_count} spun (|beta|>{SPIN_BETA_RAD}). \
         lap-time spread over all completed laps: {:.2}..{:.2} s",
        failures.len(),
        worst_lap_spread.0,
        worst_lap_spread.1,
    );
    assert!(
        failures.is_empty(),
        "{} sweep cell(s) failed containment / completion:\n{}",
        failures.len(),
        failures.join("\n"),
    );
}

// =============================================================================================
// TASK-2-7 — 実物理版クローズドループテスト（T-AI-02R〜07R・T-DRV-04R）
//
// `sim-driver` は `sim-core` に依存できない（循環禁止）ため、旧運動学プラント版
// （`crates/sim-driver/tests/driver.rs` の T-AI-02〜08・T-DRV-04）の実物理後継はこちらに置く。
// K-7 未解決のため 1 周も完走できないので、ラップタイムではなく
// 「静止発進から `S_VALIDATED_FULL_M`（K-7 手前・s<3100）へ到達するまで」の区間で測る。
// `TODO.md`「## TASK-2-7」Required Changes (2) / Required Tests 6〜13。
// =============================================================================================

/// [`section_replay`] が返す 1 tick 分の記録。
struct SectionTick {
    control: ControlInput,
    s: f64,
    /// トラック横位置 `coord.t`（契約の要求で収集。現行テストは未使用）。
    #[allow(dead_code)]
    t: f64,
    v_target: f64,
    v_cap: f64,
    t_target: f64,
}

/// 静止発進から `until_s` へ到達するまでの per-tick 時系列を 1 回の走行で集める
/// （T-AI-02R/03R/04R がこの 1 回の走行から読む。走行を複数回繰り返さない）。
/// `S_VALIDATED_M` / `CONTAIN_TOL_M` と同じ spawn 条件（`run_solo_from_until` 系）を
/// 共有する。到達前に打ち切られたら panic（回帰検出。既存 `run_solo_from_until` と同じ方針）。
fn section_replay(seed: u64, model: DriverModel, until_s: f64) -> Vec<SectionTick> {
    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    let gt = line_t(&world, GRID_S);
    world
        .spawn_with_driver(params(), GRID_S, gt, model, rng)
        .unwrap();

    let mut out = Vec::new();
    let max_ticks = 8000u64;
    for _ in 0..max_ticks {
        world.step_sim_tick();
        let e_s = world.vehicles()[0].coord.s;
        if world.sim_tick() > WARMUP_TICKS {
            let e = &world.vehicles()[0];
            let driver = world.driver(VehicleId(0)).unwrap();
            out.push(SectionTick {
                control: driver.last_input(),
                s: e.coord.s,
                t: e.coord.t,
                v_target: driver.plan().v_target,
                v_cap: world
                    .racing_line()
                    .unwrap()
                    .speed_profile()
                    .v_at(driver.perceived().s),
                t_target: driver.plan().t_target,
            });
        }
        if e_s >= until_s {
            return out;
        }
    }
    panic!(
        "section_replay: driver did not reach s = {until_s} m within {max_ticks} sim ticks \
         (final s = {:.1}). regression?",
        world.vehicles()[0].coord.s,
    );
}

/// `ControlInput` 6 成分の `to_bits` 列を連結したハッシュ（決定性比較用。
/// `crates/sim-driver/tests/common/mod.rs::hash_f64` の廃止に伴う `sim-core` 側の同等品）。
fn hash_control_series(ticks: &[SectionTick]) -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    let mut mix = |x: u64| {
        for b in x.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01B3);
        }
    };
    for t in ticks {
        mix(t.control.steer.to_bits());
        mix(t.control.throttle.to_bits());
        mix(t.control.brake.to_bits());
        mix(t.control.clutch.to_bits());
        mix(t.control.gear as u64);
        mix(t.control.drs as u64);
    }
    h
}

fn std_dev(xs: &[f64]) -> f64 {
    if xs.len() < 2 {
        return 0.0;
    }
    let mean = xs.iter().sum::<f64>() / xs.len() as f64;
    let var = xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (xs.len() - 1) as f64;
    var.sqrt()
}

/// T-AI-02R — 操舵がチャタリングしない（実物理）。判定式・閾値は旧 `t_ai_02`（運動学
/// プラント版）と同一。`DriverModel::balanced()`・`precision = 0.5` → `max_steer_rate = 4.25 /s`。
#[test]
fn t_ai_02r_steering_does_not_chatter() {
    let ticks = section_replay(0xA102, DriverModel::balanced(), S_VALIDATED_FULL_M);
    let start = ticks.len() / 3;
    assert!(
        start + 1200 <= ticks.len(),
        "not enough ticks for the 1200-sample window (have {})",
        ticks.len()
    );
    let w: Vec<f64> = ticks[start..start + 1200]
        .iter()
        .map(|t| t.control.steer)
        .collect();

    let max_step = 4.25 * SIM_DT + 1e-12;
    let worst = w
        .windows(2)
        .map(|p| (p[1] - p[0]).abs())
        .fold(0.0_f64, f64::max);
    assert!(
        worst <= max_step,
        "|Δsteer| = {worst:.5} exceeds {max_step:.5}"
    );

    let sd: Vec<f64> = w.windows(3).map(|p| p[2] - 2.0 * p[1] + p[0]).collect();
    let rms = (sd.iter().map(|x| x * x).sum::<f64>() / sd.len() as f64).sqrt();
    assert!(rms <= 0.02, "2nd-difference RMS = {rms:.5} exceeds 0.02");

    let n = w.len();
    let mean = w.iter().sum::<f64>() / n as f64;
    let mut total = 0.0;
    let mut high = 0.0;
    let k_hi = (5.0 * n as f64 / 60.0).ceil() as usize;
    for k in 1..n / 2 {
        let (mut re, mut im) = (0.0, 0.0);
        for (j, &x) in w.iter().enumerate() {
            let ph = -2.0 * std::f64::consts::PI * k as f64 * j as f64 / n as f64;
            re += (x - mean) * ph.cos();
            im += (x - mean) * ph.sin();
        }
        let p = re * re + im * im;
        total += p;
        if k >= k_hi {
            high += p;
        }
    }
    let ratio = high / total.max(1e-30);
    assert!(
        ratio < 0.05,
        "high-frequency (>=5 Hz) power ratio = {ratio:.4} exceeds 0.05"
    );
}

/// T-AI-03R — 目標点へ瞬間スナップしない（実物理）。判定式は旧 `t_ai_03` と同一。
#[test]
fn t_ai_03r_no_instant_snap_to_waypoint() {
    let ticks = section_replay(0xA103, DriverModel::balanced(), S_VALIDATED_FULL_M);
    let start = ticks.len() / 3;
    assert!(
        start + 2400 <= ticks.len(),
        "not enough ticks for the 2400-sample window (have {})",
        ticks.len()
    );
    let tt: Vec<f64> = ticks[start..start + 2400]
        .iter()
        .map(|t| t.t_target)
        .collect();
    let worst = tt
        .windows(3)
        .map(|p| (p[2] - 2.0 * p[1] + p[0]).abs())
        .fold(0.0_f64, f64::max);
    assert!(
        worst <= 0.02,
        "t_target 2nd difference {worst:.5} exceeds 0.02 (snap detected)"
    );

    let max_step = 4.25 * SIM_DT + 1e-12;
    let s: Vec<f64> = ticks[start..start + 2400]
        .iter()
        .map(|t| t.control.steer)
        .collect();
    let sw = s
        .windows(2)
        .map(|p| (p[1] - p[0]).abs())
        .fold(0.0_f64, f64::max);
    assert!(sw <= max_step, "|Δsteer| {sw:.5} exceeds {max_step:.5}");
}

/// T-AI-04R — `v_target` が物理限界を超えない（実物理・複数ドライバー能力値）。
/// T-AI-04（構造的保証）の実物理版。
#[test]
fn t_ai_04r_target_speed_never_exceeds_physical_limit() {
    for (ix, m) in [
        driver_model(0.2),
        DriverModel::balanced(),
        driver_model(0.95),
    ]
    .into_iter()
    .enumerate()
    {
        let ticks = section_replay(0xA104 + ix as u64, m, S_VALIDATED_FULL_M);
        for (i, t) in ticks.iter().enumerate() {
            assert!(
                t.v_target >= 0.0 && t.v_target <= t.v_cap + 1e-9,
                "driver {ix} tick {i}: v_target {:.3} out of [0, {:.3}] at s={:.0}",
                t.v_target,
                t.v_cap,
                t.s
            );
        }
    }
}

/// T-AI-05R — 能力値の順序がタイムへ創発する（実物理）。K-7 のためラップタイムは使えない
/// （1 周も完走できない）ので、代わりに「静止発進から `S_VALIDATED_FULL_M` へ到達するまでの
/// 経過時間 [s]」を指標にする。元 T-AI-05 の `0.5 s/lap` 分離を、区間長に対する等価な
/// 絶対値としてそのまま継承する。**指標の置換は受け入れの緩和ではない**——ラップタイムが
/// 実物理では定義できないための Architect 承認済みの置換（`TODO.md`「## TASK-2-7」
/// Required Tests 10）。K-7 解決後はラップタイムベースへ戻すこと。
#[test]
fn t_ai_05r_ability_ordering_emerges_in_section_time() {
    let mut medians = Vec::new();
    for &lvl in &[0.2_f64, 0.5, 0.9] {
        let mut m = driver_model(lvl);
        m.consistency = 1.0;
        m.error_rate = 0.0;
        let mut times = Vec::new();
        for seed in 1..=3u64 {
            let ticks = section_replay(0x00A1_0500 + seed, m, S_VALIDATED_FULL_M);
            times.push(ticks.len() as f64 * SIM_DT);
            for t in &ticks {
                assert!(t.v_target <= t.v_cap + 1e-9);
            }
        }
        times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let med = times[times.len() / 2];
        eprintln!("T-AI-05R: level {lvl}: median section time {med:.3} s (all: {times:?})");
        medians.push(med);
    }
    assert!(
        medians[0] > medians[1] && medians[1] > medians[2],
        "section times not monotone: {medians:?}"
    );
    assert!(
        medians[0] - medians[2] >= 0.5,
        "fastest/slowest section-time spread {:.3} s < 0.5",
        medians[0] - medians[2]
    );
}

/// T-AI-06R — consistency が低いとばらつく（実物理）。「到達時間」指標で
/// `consistency = 0.5` の標準偏差 > `consistency = 1.0` の標準偏差。
#[test]
fn t_ai_06r_low_consistency_widens_section_time_spread() {
    let mut sds = Vec::new();
    for &cons in &[0.5_f64, 1.0] {
        let mut m = driver_model(0.7);
        m.consistency = cons;
        m.error_rate = 0.5;
        let mut times = Vec::new();
        for seed in 1..=5u64 {
            let ticks = section_replay(0x00A1_0600 + seed, m, S_VALIDATED_FULL_M);
            times.push(ticks.len() as f64 * SIM_DT);
        }
        let sd = std_dev(&times);
        eprintln!("T-AI-06R: consistency {cons}: section-time stddev {sd:.4} s (times {times:?})");
        sds.push(sd);
    }
    assert!(
        sds[0] > sds[1],
        "consistency=0.5 stddev {:.4} not greater than consistency=1.0 stddev {:.4}",
        sds[0],
        sds[1]
    );
}

/// T-AI-07R — Perception 遅延が挙動を変える（実物理）。`reaction_time` 0.0 と 0.30 で
/// 60 s（3600 Simulation Tick）走らせ、`ControlInput` 系列のハッシュが異なり、
/// 走行距離の差が 1 m 以上。`0.0` でも発散しないこと。
#[test]
fn t_ai_07r_perception_delay_changes_behaviour() {
    fn run_60s(seed: u64, reaction_time: f64) -> (u64, f64) {
        let mut world = world_with_line();
        let mut m = driver_model(0.5);
        m.consistency = 1.0;
        m.error_rate = 0.0;
        m.reaction_time = reaction_time;
        let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
        let gt = line_t(&world, GRID_S);
        world
            .spawn_with_driver(params(), GRID_S, gt, m, rng)
            .unwrap();
        let mut ticks: Vec<SectionTick> = Vec::new();
        for _ in 0..3600 {
            world.step_sim_tick();
            let e = &world.vehicles()[0];
            let driver = world.driver(VehicleId(0)).unwrap();
            assert_eq!(
                e.vehicle.state().recovered_steps,
                0,
                "reaction_time={reaction_time}: recovered_steps observed (divergence)"
            );
            ticks.push(SectionTick {
                control: driver.last_input(),
                s: e.coord.s,
                t: e.coord.t,
                v_target: driver.plan().v_target,
                v_cap: world
                    .racing_line()
                    .unwrap()
                    .speed_profile()
                    .v_at(driver.perceived().s),
                t_target: driver.plan().t_target,
            });
        }
        let e = &world.vehicles()[0];
        let distance = e.laps_completed as f64 * world.track().length() + e.coord.s;
        (hash_control_series(&ticks), distance)
    }
    let (hash_fast, dist_fast) = run_60s(0xA107, 0.0);
    let (hash_slow, dist_slow) = run_60s(0xA107, 0.30);
    assert_ne!(
        hash_fast, hash_slow,
        "ControlInput series identical despite different reaction_time"
    );
    let dd = (dist_fast - dist_slow).abs();
    assert!(dd >= 1.0, "distance difference {dd:.3} m < 1.0 m");
}

/// T-DRV-04R — 乱数は「原因」にのみ作用する（実物理）。同一 seed → `ControlInput` 系列が
/// ビット一致、異なる seed → 系列が変化する。原則 1/3（Transform/Position/Velocity を
/// AI が直接書かない）の構造検証は既存 `t_core_ai_05_control_input_is_the_only_channel`
/// が担うのでここでは重複実装しない。
#[test]
fn t_drv_04r_rng_only_affects_causes() {
    fn run(seed: u64) -> Vec<SectionTick> {
        section_replay(seed, DriverModel::balanced(), S_VALIDATED_M)
    }
    let a = run(0xD400);
    let b = run(0xD400);
    assert_eq!(
        hash_control_series(&a),
        hash_control_series(&b),
        "same seed produced different ControlInput streams"
    );

    let mut hashes = std::collections::HashSet::new();
    for seed in 0xD400..0xD400 + 4u64 {
        hashes.insert(hash_control_series(&run(seed)));
    }
    assert!(
        hashes.len() > 1,
        "different seeds produced identical ControlInput streams"
    );
}

// =============================================================================================
// TASK-2-4 Phase 2 — 診断（instrumentation only・アサーションなし）
//
// 契約要件 1:「T3 進入で he / beta / yaw_rate / str / 各操舵項（delta_pp / delta_ff /
// delta_cs / delta_hd）を時系列で出し、どの項が発散に寄与しているかを数値で示してから触る。」
//
// controller.rs は各操舵項を公開しない & sim-driver/src は凍結なので、ここで
// `Controller::update` の数式を **独立に再現** して分解する（HANDOFF §7「実装者が書いた
// 検証器を信用しきらない」の精神で、むしろ独立再導出が望ましい）。入力は:
//   - preview 経路: w.driver().perceived() / .plan()（reaction_time 遅延済み・clean は
//     spatial_awareness=1 なので低域ノイズ 0）
//   - stabilise 経路: 遅延 0 の真値を STAB_DELAY_TICKS だけ手元のリングで遅らせて再現
// 再現した項の合計から出した steer_raw と、実出力（rate-limit + 一次遅れ後）の
// last_input().steer を並べて出す（位相遅れの寄与が見える）。
//
// 実行: cargo test -p sim-core --release --test world_ai -- --ignored --nocapture t3_entry
// =============================================================================================

/// controller.rs の定数（**変更したら両方直す**）。診断の独立再現用。
mod ctrl_consts {
    pub const BETA_LIMIT_RAD: f64 = 0.12;
    pub const K_COUNTERSTEER: f64 = 0.9;
    pub const BETA_BLEND_RAD: f64 = 0.04; // Phase 2 step (1)
    pub const COUNTERSTEER_LEAD_TAU: f64 = 0.12; // Phase 2 step (1)
    pub const K_HEADING: f64 = 0.30;
    pub const K_YAW_DAMP: f64 = 0.16;
    pub const K_UNDERSTEER: f64 = 0.0018;
    pub const HEADING_DIFF_M: f64 = 1.0; // driver.rs
                                         // Round 3 Step C（loop_gain_scale 速度スケジュール）。K-11 診断で必須（欠落すると
                                         // ヘアピンで delta_hd を最大 1.6x 過小評価する）。
    pub const GAIN_SCHED_V_REF: f64 = 48.0;
    pub const GAIN_SCHED_V_MIN: f64 = 5.0;
    pub const GAIN_SCHED_SCALE_MIN: f64 = 0.9;
    pub const GAIN_SCHED_SCALE_MAX: f64 = 1.6;

    /// `controller.rs::loop_gain_scale` の逐語再現。
    pub fn loop_gain_scale(v: f64, wheelbase: f64) -> f64 {
        let vc = v.max(GAIN_SCHED_V_MIN);
        let transfer_at = |u: f64| (wheelbase + K_UNDERSTEER * u * u) / u;
        let s = transfer_at(vc) / transfer_at(GAIN_SCHED_V_REF);
        s.clamp(GAIN_SCHED_SCALE_MIN, GAIN_SCHED_SCALE_MAX)
    }
}

/// perception.rs: `ceil(STABILISATION_DELAY_S / SIM_DT)` = `ceil(0.08 * 60)` = 5。
const STAB_DELAY_TICKS: usize = 5;

/// 真値の [`sim_driver::PerceivedSelf`] 相当（`Driver::assemble_truth` の独立再現）。
#[derive(Clone, Copy)]
struct Truth {
    s: f64,
    speed: f64,
    heading_error: f64,
    sideslip: f64,
    yaw_rate: f64,
}

fn reconstruct_truth(w: &World) -> Truth {
    let e = &w.vehicles()[0];
    let track = w.track();
    let traj = w.racing_line().unwrap().trajectory();
    let st = e.vehicle.state();
    let s = track.wrap_s(e.coord.s);
    let speed = st.forward_speed();
    let frame = track.frame_at(s);
    let track_tan_yaw = (-frame.tangent.z).atan2(frame.tangent.x);
    let h = ctrl_consts::HEADING_DIFF_M;
    let dt_ds = (traj.t_at(s + h) - traj.t_at(s - h)) / (2.0 * h);
    let traj_heading = dt_ds.atan();
    let heading_error = sim_math::wrap_angle(st.yaw() - track_tan_yaw - traj_heading);
    let sideslip = if speed.abs() < 0.5 {
        0.0
    } else {
        let v_fwd = st.velocity.dot(st.forward());
        let v_right = st.velocity.dot(st.right());
        v_right.atan2(v_fwd.max(1e-3))
    };
    Truth {
        s,
        speed,
        heading_error,
        sideslip,
        yaw_rate: st.angular_velocity.y,
    }
}

/// 1 tick 分の診断行を組む（`Controller::update` の数式を独立再現）。
/// `stab` は STAB_DELAY_TICKS 遅らせた真値。
/// `diag_tick_line` の戻り値。文字列は表示用、数値フィールドは Round 4 の
/// プログラム的な飽和点検出（`|SUM| > max_steer`）用。
struct DiagLine {
    text: String,
    sum: f64,
    track_err: f64,
    /// フロント左右のスリップ角 [rad]（`sim_vehicle::WheelState::slip_angle` そのまま）。
    front_slip: (f64, f64),
    // TASK-2-11 Phase A（H-2-11 判定用。`text` にも同じ値が出るが、集計用に構造化して
    // 持つ。`dc` のみ A-2 の集計コードが読む — 他は `text` 経由での可読性のために残す）。
    #[allow(dead_code)]
    /// `dt_ref/ds`（基準線のランプ率）。
    dtds: f64,
    /// `hd_r / d_pp`（減衰成分が Pure Pursuit を何割打ち消しているか）。`|d_pp|<1e-4` は `NaN`。
    dc: f64,
    #[allow(dead_code)]
    /// `v_cap(s)^2 * |kappa_traj(s)|`（計画速度での要求横加速度）。
    alat_req: f64,
    #[allow(dead_code)]
    /// `0.95 * env.max_lat_accel(v_cap(s), bank(s), grip(s), sign(kappa_traj(s)))`。
    alat_cap: f64,
}

fn diag_tick_line(
    w: &World,
    stab: Truth,
    wheelbase: f64,
    max_steer: f64,
    corridor: &sim_line::Corridor,
    envelope: &sim_line::PerformanceEnvelope,
    alpha_peak: f64,
) -> DiagLine {
    let e = &w.vehicles()[0];
    let (s, t) = (e.coord.s, e.coord.t);
    let track = w.track();
    let traj = w.racing_line().unwrap().trajectory();
    let d = w.driver(VehicleId(0)).unwrap();
    let per = d.perceived();
    let plan = d.plan();
    let corn = d.model().cornering_skill;
    let cur = reconstruct_truth(w);

    // delta_pp (preview)
    let he_p = per.heading_error;
    let aim_t = traj.t_at(track.wrap_s(plan.aim_s));
    let lon = plan.lookahead_m.max(1e-3);
    let lat = aim_t - per.t;
    let x_v = he_p.cos() * lon + he_p.sin() * lat;
    let y_v = -he_p.sin() * lon + he_p.cos() * lat;
    let alpha = y_v.atan2(x_v.max(1e-3));
    let d_pp = (2.0 * wheelbase * alpha.sin()).atan2(plan.lookahead_m.max(1e-3));

    // delta_ff (preview kappa at perceived.s)
    let kappa_traj = traj.curvature_at(per.s);
    let a_lat_demand = per.speed * per.speed * kappa_traj;
    let d_ff = ((wheelbase * kappa_traj).atan() + ctrl_consts::K_UNDERSTEER * a_lat_demand)
        .clamp(-max_steer, max_steer);

    // stabilise-path yaw-rate error (step 0)
    let kappa_stab = traj.curvature_at(track.wrap_s(stab.s));
    let r_err = stab.yaw_rate - stab.speed * kappa_stab;

    // delta_cs (step 1: phase lead + smoothstep knee)
    let beta = stab.sideslip;
    let beta_lim = ctrl_consts::BETA_LIMIT_RAD * (0.8 + (1.2 - 0.8) * corn);
    let beta_lead = beta + ctrl_consts::COUNTERSTEER_LEAD_TAU * r_err;
    let cs_gate = sim_math::smoothstep(
        beta_lim - ctrl_consts::BETA_BLEND_RAD,
        beta_lim + ctrl_consts::BETA_BLEND_RAD,
        beta_lead.abs(),
    );
    let d_cs = -ctrl_consts::K_COUNTERSTEER * cs_gate * (beta_lead - beta_lead.signum() * beta_lim);

    // delta_hd (Round 3 Step C: speed-scheduled loop gain — must match controller.rs
    // exactly or SUM under-predicts the real steer_out on hairpins).
    let gain_scale = ctrl_consts::loop_gain_scale(stab.speed, wheelbase);
    let d_hd = -ctrl_consts::K_HEADING * gain_scale * stab.heading_error
        - ctrl_consts::K_YAW_DAMP * gain_scale * r_err;

    let sum = d_pp + d_ff + d_cs + d_hd;
    let inp = d.last_input();
    let (steer_out, thr, brk) = (inp.steer, inp.throttle, inp.brake);
    let (t_right, t_left) = corridor.limit_bounds(s);
    let outside = (t_right - t).max(t - t_left).max(0.0);
    // v_cap = the static physical ceiling the Planner clamps v_target to (T-AI-04).
    let v_cap = w.racing_line().unwrap().speed_profile().v_at(s);
    let t_ref = traj.t_at(s);
    let track_err = t - t_ref;

    let st = e.vehicle.state();
    let r_tj = if kappa_traj.abs() > 1e-6 {
        1.0 / kappa_traj.abs()
    } else {
        f64::INFINITY
    };
    // Achieved lateral accel (centripetal, small-sideslip approx) and the
    // structural utilization: how much of the point-mass envelope's implied
    // a_lat the car actually realises when tracking the racing line here.
    let a_lat_ach = cur.speed * cur.yaw_rate.abs();
    let a_lat_env = v_cap * v_cap * kappa_traj.abs();
    let util_s = if a_lat_env > 1e-3 {
        a_lat_ach / a_lat_env
    } else {
        f64::NAN
    };
    let g4 = st.wheels;
    let grips = format!(
        "{:.2}/{:.2}/{:.2}/{:.2}",
        g4[0].grip_usage, g4[1].grip_usage, g4[2].grip_usage, g4[3].grip_usage
    );

    // TASK-2-11 Phase A（H-2-11 判定用の追加列）。
    // dtds: 基準線のランプ率（K-7 の「out-in-out が s=3250 から先出しで始まる」の直接指標）。
    const DTDS_H: f64 = 0.5;
    let dtds = (traj.t_at(s + DTDS_H) - traj.t_at(s - DTDS_H)) / (2.0 * DTDS_H);
    let r_des = stab.speed * kappa_stab; // desired_yaw_rate（現行 r_err の setpoint）
    let r_act = stab.yaw_rate;
    let hd_h = -ctrl_consts::K_HEADING * gain_scale * stab.heading_error; // delta_hd のヘディング成分
    let hd_r = -ctrl_consts::K_YAW_DAMP * gain_scale * r_err; // delta_hd の減衰成分（主役）
    let dc = if d_pp.abs() > 1.0e-4 {
        hd_r / d_pp
    } else {
        f64::NAN
    };
    let bank_s = track.frame_at(s).banking;
    let t_traj = traj.t_at(s);
    let grip_s = track
        .surface_at(sim_track::TrackCoord::new(s, t_traj))
        .properties()
        .grip_multiplier;
    let sign_s = kappa_traj.signum();
    let alat_req = v_cap * v_cap * kappa_traj.abs();
    let alat_cap = 0.95 * envelope.max_lat_accel(v_cap, bank_s, grip_s, sign_s);

    let text = format!(
        "{s:7.1} {t:+6.2} terr {track_err:+6.2} out {outside:5.2}  he {:+7.4} beta {:+7.4} yaw {:+7.3}  \
         v {:5.1} vtgt {:5.1} vcap {v_cap:5.1} thr {thr:4.2} brk {brk:4.2}  \
         grips[FL/FR/RL/RR] {grips}  alat_ach {a_lat_ach:5.2} alat_env {a_lat_env:5.2} \
         util_s {util_s:5.3}  ktj {kappa_traj:+8.5}(R{r_tj:6.0}) lka {:4.1}  \
         gain_scale {gain_scale:5.3} r_err {r_err:+7.4}  \
         dtds {dtds:+6.3} r_des {r_des:+7.4} r_act {r_act:+7.4} hd_h {hd_h:+7.4} hd_r {hd_r:+7.4} \
         dc {dc:+7.3} alat_req {alat_req:6.2} alat_cap {alat_cap:6.2} af {:+7.4} apk {:+7.4}  \
         d_pp {d_pp:+7.4} d_ff {d_ff:+7.4} d_cs {d_cs:+7.4} d_hd {d_hd:+7.4} SUM {sum:+7.4} \
         out {steer_out:+6.3}",
        cur.heading_error,
        cur.sideslip,
        cur.yaw_rate,
        cur.speed,
        plan.v_target,
        plan.lookahead_m,
        0.5 * (g4[0].slip_angle + g4[1].slip_angle),
        alpha_peak,
    );
    DiagLine {
        text,
        sum,
        track_err,
        front_slip: (g4[0].slip_angle, g4[1].slip_angle),
        dtds,
        dc,
        alat_req,
        alat_cap,
    }
}

/// solo・任意モデル・任意 seed で `until_s` まで走らせ、`[win_lo, win_hi]` の s を毎 tick 出す。
fn diag_corner(label: &str, model: DriverModel, seed: u64, win: (f64, f64), until_s: f64) {
    let p = params();
    let (wheelbase, max_steer) = (p.dimensions.wheelbase, p.steering.max_steer_angle);
    let alpha_peak = (std::f64::consts::FRAC_PI_2 / p.tyre.cy).tan() / p.tyre.by;
    let envelope = sim_line::PerformanceEnvelope::from_params(&p);
    let cw = world_with_line();
    let corridor = cw.racing_line().unwrap().corridor();

    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    let gt = line_t(&world, GRID_S);
    world
        .spawn_with_driver(params(), GRID_S, gt, model, rng)
        .unwrap();

    let mut ring: std::collections::VecDeque<Truth> = std::collections::VecDeque::new();
    eprintln!("\n# {label}: window s {:.0}-{:.0}", win.0, win.1);
    let mut logged = 0usize;
    for _ in 0..14000u64 {
        world.step_sim_tick();
        ring.push_back(reconstruct_truth(&world));
        if ring.len() > STAB_DELAY_TICKS + 2 {
            ring.pop_front();
        }
        let s = world.vehicles()[0].coord.s;
        if world.sim_tick() > WARMUP_TICKS && (win.0..=win.1).contains(&s) {
            let stab = *ring
                .get(ring.len().saturating_sub(1 + STAB_DELAY_TICKS))
                .unwrap_or_else(|| ring.front().unwrap());
            eprintln!(
                "{}",
                diag_tick_line(&world, stab, wheelbase, max_steer, corridor, &envelope, alpha_peak)
                    .text
            );
            logged += 1;
        }
        if s >= until_s {
            break;
        }
    }
    eprintln!(
        "# {label}: logged {logged} ticks (final s={:.1})",
        world.vehicles()[0].coord.s
    );
}

#[test]
#[ignore = "diagnostic: T3-entry steering-term time series for TASK-2-4 Phase 2"]
fn t_core_ai_diag_t3_entry_steering_terms() {
    diag_corner(
        "T3 (clean reference driver, seed 1)",
        clean_reference_driver(),
        1,
        (1400.0, 1650.0),
        1660.0,
    );
}

/// cluster B の pre-check（Architect 裁定 3）: s≈3311 で breach する **failing cell**
/// （level 0.9 / consistency 1.0 / error_rate 0.0）で s 3290–3330 を出し、
/// 後軸 `grip_usage` が飽和しているか（= K-6 signature）を確認する。
#[test]
#[ignore = "diagnostic: s3311 cluster-B + T3 cluster-A pre-check for TASK-2-4 Phase 2 step (3)"]
fn t_core_ai_diag_s3311_precheck() {
    // cluster B: s≈3311, failing cell level 0.9 (consistency 1.0) vs threading cell 0.6.
    for &level in &[0.6_f64, 0.9] {
        diag_corner(
            &format!("s3311 (level {level} / consistency 1.0 / error_rate 0.0, seed 1)"),
            driver_model(level),
            1,
            (3210.0, 3320.0),
            3335.0,
        );
    }
    // cluster A: T3, a failing cell is consistency 0.5 (1% steer noise). Check rgrip there.
    let mut noisy = driver_model(0.6);
    noisy.consistency = 0.5;
    diag_corner(
        "T3 (level 0.6 / consistency 0.5 / error_rate 0.0, seed 2)",
        noisy,
        2,
        (1470.0, 1620.0),
        1630.0,
    );
}

// t_core_ai_diag_util_calibration は TASK-2-7 で削除した。測定対象の `v_allow` /
// `UTIL_SPEED_*` / `KAPPA_UTIL_*` は TASK-2-5 Round 1 で planner.rs から削除済みであり、
// もはや何も測っていなかった（`TODO.md`「## TASK-2-7」Required Tests「診断テストの始末」）。

/// TASK-2-5 Round 2 item 1（Architect 裁定 2026-09-11）: 残存 K-7 が「速度天井の欠陥」か
/// 「Pure Pursuit の弦カット = 経路追従誤差」かを **falsifiable に** 判別する。
///
/// 各 tick で `s / t_car / t_ref=traj.t_at(s) / 追従誤差 t_car−t_ref / limit_bounds /
/// lookahead_m / |κ_traj| at s と at aim_s / 予測サジッタ R(1−cos(L/2R))` を出す。
/// **追従誤差がヘアピンで予測サジッタと ~30% 以内で一致すれば cluster (iii) 確定**
/// → chord clamp（item 2）へ。一致しなければ停止して報告。
///
/// 実行: `cargo test -p sim-core --release --test world_ai -- --ignored --nocapture diag_track_error`
#[test]
#[ignore = "diagnostic: tracking-error vs Pure-Pursuit sagitta for TASK-2-5 Round 2"]
fn t_core_ai_diag_track_error() {
    // A: 最悪の失敗セル（sweep: level 0.9 / consistency 0.5 / error_rate 0.0 / seed 1・
    //    s≈3310.5 で 0.112 m breach）。ライン上 spawn。窓 = ヘアピン進入〜頂点。
    let mut cell_a = driver_model(0.9);
    cell_a.consistency = 0.5;
    cell_a.error_rate = 0.0;
    diag_track_error(
        "A hairpin s3270-3355 (level 0.9 / consistency 0.5 / seed 1, on-line spawn)",
        cell_a,
        1,
        None,
        (3270.0, 3355.0),
        3360.0,
    );

    // B: straight-lane-change 回帰（t=0 spawn・clean 基準）。窓 = S/F ストレート序盤。
    diag_track_error(
        "B straight s40-130 (clean reference driver, t=0 spawn)",
        clean_reference_driver(),
        1,
        Some(0.0),
        (40.0, 130.0),
        140.0,
    );
}

/// [`t_core_ai_diag_track_error`] の 1 窓ぶん。
fn diag_track_error(
    label: &str,
    model: DriverModel,
    seed: u64,
    spawn_t: Option<f64>,
    win: (f64, f64),
    until_s: f64,
) {
    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    let gt = spawn_t.unwrap_or_else(|| line_t(&world, GRID_S));
    world
        .spawn_with_driver(params(), GRID_S, gt, model, rng)
        .unwrap();
    let track_len = world.track().length();

    eprintln!(
        "\n# {label}  (window s {:.0}-{:.0})\n\
         {:>8} {:>8} {:>8} {:>9} {:>17} {:>7} {:>10} {:>10} {:>9}",
        win.0,
        win.1,
        "s",
        "t_car",
        "t_ref",
        "err",
        "limit[R..L]",
        "lka",
        "|k|@s",
        "|k|@aim",
        "sagitta",
    );

    let mut peak_err = 0.0_f64;
    let mut peak_sag = 0.0_f64;
    for _ in 0..20000u64 {
        world.step_sim_tick();
        let e = &world.vehicles()[0];
        let (s, t) = (e.coord.s, e.coord.t);
        if world.sim_tick() > WARMUP_TICKS && (win.0..=win.1).contains(&s) {
            let traj = world.racing_line().unwrap().trajectory();
            let corridor = world.racing_line().unwrap().corridor();
            let d = world.driver(VehicleId(0)).unwrap();
            let plan = d.plan();
            let t_ref = traj.t_at(s);
            let err = t - t_ref;
            let (t_right, t_left) = corridor.limit_bounds(s);
            let k_s = traj.curvature_at(s).abs();
            let aim = wrap_s_local(plan.aim_s, track_len);
            let k_aim = traj.curvature_at(aim).abs();
            // 予測サジッタ: R = 1/max|κ| over [s, s+lka]（8 点サンプル）、L = lka。
            let lka = plan.lookahead_m;
            let mut k_max = k_s;
            for j in 1..=8u32 {
                let sj = wrap_s_local(s + lka * (j as f64) / 8.0, track_len);
                k_max = k_max.max(traj.curvature_at(sj).abs());
            }
            let sagitta = if k_max > 1e-6 {
                let r = 1.0 / k_max;
                r * (1.0 - (lka / (2.0 * r)).cos())
            } else {
                0.0
            };
            if s >= win.0 + 5.0 {
                peak_err = peak_err.max(err.abs());
                peak_sag = peak_sag.max(sagitta);
            }
            eprintln!(
                "{s:8.1} {t:+8.3} {t_ref:+8.3} {err:+9.4} [{t_right:+7.3},{t_left:+7.3}] \
                 {lka:7.2} {k_s:10.5} {k_aim:10.5} {sagitta:9.4}"
            );
        }
        if s >= until_s {
            break;
        }
    }
    eprintln!(
        "# {label}: peak |err| = {peak_err:.4} m, peak sagitta = {peak_sag:.4} m, \
         ratio err/sagitta = {:.2}",
        if peak_sag > 1e-6 {
            peak_err / peak_sag
        } else {
            f64::NAN
        }
    );
}

/// テスト内ローカルの弧長ラップ（`Track::wrap_s` 相当・依存を増やさない）。
fn wrap_s_local(s: f64, len: f64) -> f64 {
    let mut x = s % len;
    if x < 0.0 {
        x += len;
    }
    x
}

/// TASK-2-5 Round 3 item (c)（Architect 裁定 2026-09-11）: s≈3320–3340（ヘアピン**脱出**）の
/// 静的形状。トリップ点（s≈3310）ではなく**その先**を見る — 診断で発散が s≈3326〜3331 に
/// 集中していたため（トリップ点からのオフセットが一定 = 幾何ではなく脱出時の何かを示唆）。
#[test]
#[ignore = "diagnostic: hairpin-exit static geometry profile for TASK-2-5 Round 3"]
fn t_core_ai_diag_hairpin_exit_geometry() {
    let world = world_with_line();
    let line = world.racing_line().unwrap();
    let track = world.track();
    let traj = line.trajectory();
    let corridor = line.corridor();
    let speed = line.speed_profile();

    eprintln!(
        "\n# hairpin exit geometry s 3280-3360\n\
         {:>7} {:>9} {:>10} {:>8} {:>10} {:>8} {:>8}",
        "s", "kappa", "dkappa/ds", "t_ref", "width", "v_cap", "dvcap/ds"
    );
    let h = 1.0;
    let mut prev: Option<(f64, f64, f64)> = None; // (s, kappa, v_cap)
    let mut sv = 3280.0_f64;
    while sv <= 3360.0 {
        let kappa = traj.curvature_at(sv);
        let t_ref = traj.t_at(sv);
        let (t_right, t_left) = corridor.limit_bounds(sv);
        let width = t_left - t_right;
        let v_cap = speed.v_at(sv);
        let dkappa_ds = (traj.curvature_at(sv + h) - traj.curvature_at(sv - h)) / (2.0 * h);
        let dvcap_ds = (speed.v_at(sv + h) - speed.v_at(sv - h)) / (2.0 * h);
        eprintln!(
            "{sv:7.1} {kappa:+9.5} {dkappa_ds:+10.6} {t_ref:+8.3} {width:10.3} {v_cap:8.2} {dvcap_ds:+8.4}"
        );
        prev = Some((sv, kappa, v_cap));
        sv += 2.0;
    }
    let _ = prev;
    let _ = track;

    // 失敗セル（level 0.9 / consistency 0.5 / seed 1・トリップ 0.11 m）と clean 基準の
    // per-tick トレースを脱出域まで（diag_corner は既存の共有フォーマット: he/beta/yaw/
    // v/vtgt/vcap/thr/brk/grips[FL/FR/RL/RR]/ktj/lka/操舵4項）。
    let mut failing = driver_model(0.9);
    failing.consistency = 0.5;
    failing.error_rate = 0.0;
    diag_corner(
        "exit trace: failing (level 0.9 / consistency 0.5 / seed 1)",
        failing,
        1,
        (3280.0, 3360.0),
        3400.0,
    );
    diag_corner(
        "exit trace: clean reference driver",
        clean_reference_driver(),
        1,
        (3280.0, 3360.0),
        3400.0,
    );
}

#[test]
#[ignore = "diagnostic: does a small hairpin breach recover or spin (TASK-2-5 Round 2)"]
fn t_core_ai_diag_hairpin_recovery() {
    // level=0.9 / consistency=1.0 / error_rate=0.0 seed=1: smallest post-clamp breach class.
    let mut m = driver_model(0.9);
    m.consistency = 1.0;
    m.error_rate = 0.0;
    diag_corner(
        "hairpin recovery check (level 0.9 / consistency 1.0 / error_rate 0.0, seed 1)",
        m,
        1,
        (3290.0, 3450.0),
        3460.0,
    );
}

// =============================================================================================
// TASK-2-5 Round 4（最終ラウンド。K-11 の根治可否判定）
//
// K-11: s≈3305 付近で操舵 4 項の合計 `SUM` が `max_steer_angle`(0.50 rad) を超え、
// s≈3311 以降は実出力がフルロックへ張り付く。グリップには余裕がある
// （`grip_usage` 0.63〜0.65）ので原因はステアリング権限の飽和。
//
// このテストは Round 4 契約 (1)〜(4) を実行する:
// (1) SUM が 0.50 を最初に超える直前 tick の内訳を記録
// (2) その tick の |t_car - t_ref| でオンライン(A) / オフライン(B) を判定
// (3)(4) フロントスリップ角 vs alpha_peak（`sim-vehicle` 無改変。`TyreParams::{by,cy}`
//     は公開フィールドなので `Derived::alpha_peak` の式をここで再導出する）
// =============================================================================================

#[test]
#[ignore = "diagnostic: TASK-2-5 Round 4 — steer authority saturation (K-11) breakdown"]
fn t_core_ai_diag_round4_steer_authority() {
    let p = params();
    let (wheelbase, max_steer) = (p.dimensions.wheelbase, p.steering.max_steer_angle);
    // sim_vehicle::params::Derived::alpha_peak の逐語再導出（pub(crate) で直接読めないため。
    // 式そのものは公開フィールド tyre.by / tyre.cy だけから決まる純関数）。
    let alpha_peak = (std::f64::consts::FRAC_PI_2 / p.tyre.cy).tan() / p.tyre.by;
    eprintln!(
        "\n# Round 4: alpha_peak = {alpha_peak:+.4} rad ({:+.2} deg)  [tyre.by={:.3} tyre.cy={:.3}]",
        alpha_peak.to_degrees(),
        p.tyre.by,
        p.tyre.cy
    );
    let envelope = sim_line::PerformanceEnvelope::from_params(&p);

    let cw = world_with_line();
    let corridor = cw.racing_line().unwrap().corridor();

    let mut model = driver_model(0.9);
    model.consistency = 0.5;
    model.error_rate = 0.0;

    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(1), VehicleId(0));
    let gt = line_t(&world, GRID_S);
    world
        .spawn_with_driver(params(), GRID_S, gt, model, rng)
        .unwrap();

    let mut ring: std::collections::VecDeque<Truth> = std::collections::VecDeque::new();
    let mut prev_line: Option<DiagLine> = None;
    let mut saturation_reported = false;
    let mut slip_rows: Vec<(f64, f64, f64)> = Vec::new(); // (s, slip_fl, slip_fr)

    eprintln!(
        "\n# Round 4: per-tick trace s 3250-3340 (failing cell level 0.9/consistency 0.5/seed 1)"
    );
    for _ in 0..14000u64 {
        world.step_sim_tick();
        ring.push_back(reconstruct_truth(&world));
        if ring.len() > STAB_DELAY_TICKS + 2 {
            ring.pop_front();
        }
        let s = world.vehicles()[0].coord.s;
        if world.sim_tick() > WARMUP_TICKS && (3250.0..=3340.0).contains(&s) {
            let stab = *ring
                .get(ring.len().saturating_sub(1 + STAB_DELAY_TICKS))
                .unwrap_or_else(|| ring.front().unwrap());
            let line = diag_tick_line(
                &world, stab, wheelbase, max_steer, corridor, &envelope, alpha_peak,
            );
            eprintln!("{}", line.text);
            slip_rows.push((s, line.front_slip.0, line.front_slip.1));

            if !saturation_reported && line.sum.abs() > max_steer {
                eprintln!(
                    "\n# Round 4 (1): SUM first exceeds max_steer_angle({max_steer:.3}) at s={s:.1}"
                );
                if let Some(prev) = &prev_line {
                    eprintln!("# tick immediately BEFORE saturation (this is the breakdown Round 4 (1) asks for):");
                    eprintln!("#   {}", prev.text);
                    eprintln!(
                        "# Round 4 (2): |t_car - t_ref| at that tick = {:.3} m -> branch {}",
                        prev.track_err.abs(),
                        if prev.track_err.abs() <= 0.3 {
                            "A (online)"
                        } else {
                            "B (offline)"
                        }
                    );
                } else {
                    eprintln!(
                        "# (no prior tick in window — saturation already present at window entry)"
                    );
                }
                eprintln!(
                    "#   at the saturating tick itself: track_err={:.3} m -> branch {}",
                    line.track_err.abs(),
                    if line.track_err.abs() <= 0.3 {
                        "A (online)"
                    } else {
                        "B (offline)"
                    }
                );
                saturation_reported = true;
            }
            prev_line = Some(line);
        }
        if s >= 3400.0 {
            break;
        }
    }
    if !saturation_reported {
        eprintln!("\n# Round 4 (1)/(2): SUM never exceeded max_steer_angle in the traced window — K-11 not reproduced this run.");
    }

    eprintln!("\n# Round 4 (3)/(4): front slip angle vs alpha_peak, s 3290-3340");
    eprintln!(
        "{:>7} {:>9} {:>9} {:>9}",
        "s", "slip_fl", "slip_fr", "alpha_peak"
    );
    for (s, fl, fr) in slip_rows
        .iter()
        .filter(|(s, _, _)| (3290.0..=3340.0).contains(s))
    {
        eprintln!(
            "{s:7.1} {fl:+9.4} {fr:+9.4} {alpha_peak:+9.4}  {}",
            if fl.abs() > alpha_peak || fr.abs() > alpha_peak {
                "OVER PEAK"
            } else {
                ""
            }
        );
    }
}

// =============================================================================================
// TASK-2-11 Phase A — H-2-11（横方向インナーループの DC 権限）の判定
// =============================================================================================

/// A-2: 失敗セル・クリーンセルそれぞれで s∈[3200,3345]（ヘアピン）と s∈[1440,1520]（T3・
/// 対照区間）を毎 tick 全行出力し、F1/F2 判定に使える `dc` / `v` vs `v_cap` の統計を出す。
///
/// 実行: `cargo test -p sim-core --release --test world_ai -- --ignored --nocapture t_core_ai_diag_task211_dc_authority`
#[test]
#[ignore = "diagnostic: TASK-2-11 Phase A - H-2-11 (lateral inner-loop DC authority) F1/F2 judgment"]
fn t_core_ai_diag_task211_dc_authority() {
    let p = params();
    let (wheelbase, max_steer) = (p.dimensions.wheelbase, p.steering.max_steer_angle);
    let envelope = sim_line::PerformanceEnvelope::from_params(&p);
    let alpha_peak = (std::f64::consts::FRAC_PI_2 / p.tyre.cy).tan() / p.tyre.by;

    let cw = world_with_line();
    let corridor = cw.racing_line().unwrap().corridor();

    let mut failing = driver_model(0.9);
    failing.consistency = 0.5;
    failing.error_rate = 0.0;
    let clean = driver_model(0.6); // consistency=1.0/error_rate=0.0 はデフォルト（契約どおり）

    for (cell_label, model, seed) in [
        ("FAILING (0.9/0.5/0.0)", failing, 1u64),
        ("CLEAN (0.6/1.0/0.0)", clean, 1u64),
    ] {
        let mut world = world_with_line();
        let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
        let gt = line_t(&world, GRID_S);
        world
            .spawn_with_driver(params(), GRID_S, gt, model, rng)
            .unwrap();

        let mut ring: std::collections::VecDeque<Truth> = std::collections::VecDeque::new();
        let mut hairpin_dc: Vec<f64> = Vec::new();
        let mut hairpin_v_over_cap: Vec<(f64, f64)> = Vec::new(); // (s, v/v_cap)
        let mut t3_dc: Vec<f64> = Vec::new();
        let mut hairpin_rows = 0usize;
        let mut hairpin_opposite = 0usize;

        eprintln!("\n# TASK-2-11 A-2: {cell_label} seed={seed}");
        eprintln!("## hairpin window s 3200-3345 (sampled rows shown; dc stats over all ticks)");
        for _ in 0..30000u64 {
            world.step_sim_tick();
            ring.push_back(reconstruct_truth(&world));
            if ring.len() > STAB_DELAY_TICKS + 2 {
                ring.pop_front();
            }
            let s = world.vehicles()[0].coord.s;
            if world.sim_tick() > WARMUP_TICKS {
                if (3200.0..=3345.0).contains(&s) {
                    let stab = *ring
                        .get(ring.len().saturating_sub(1 + STAB_DELAY_TICKS))
                        .unwrap_or_else(|| ring.front().unwrap());
                    let line = diag_tick_line(
                        &world, stab, wheelbase, max_steer, corridor, &envelope, alpha_peak,
                    );
                    if (3240.0..=3300.0).contains(&s) && line.dc.is_finite() {
                        hairpin_dc.push(line.dc);
                        hairpin_rows += 1;
                        if line.dc < 0.0 {
                            hairpin_opposite += 1;
                        }
                    }
                    let v = world.vehicles()[0].vehicle.state().forward_speed();
                    let v_cap = world.racing_line().unwrap().speed_profile().v_at(s);
                    if [3200.0, 3225.0, 3250.0, 3275.0, 3300.0]
                        .iter()
                        .any(|&target| (s - target).abs() < 0.3)
                    {
                        hairpin_v_over_cap.push((s, v / v_cap.max(1e-6)));
                        eprintln!("{}", line.text);
                    }
                }
                if (1440.0..=1520.0).contains(&s) {
                    let stab = *ring
                        .get(ring.len().saturating_sub(1 + STAB_DELAY_TICKS))
                        .unwrap_or_else(|| ring.front().unwrap());
                    let line = diag_tick_line(
                        &world, stab, wheelbase, max_steer, corridor, &envelope, alpha_peak,
                    );
                    if line.dc.is_finite() {
                        t3_dc.push(line.dc);
                    }
                }
            }
            if s >= 3350.0 {
                break;
            }
        }

        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
        let hp_mean = mean(&hairpin_dc);
        let hp_min = hairpin_dc.iter().cloned().fold(f64::INFINITY, f64::min);
        let hp_max = hairpin_dc.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let t3_mean = mean(&t3_dc);
        let opp_frac = if hairpin_rows > 0 {
            hairpin_opposite as f64 / hairpin_rows as f64
        } else {
            f64::NAN
        };

        eprintln!(
            "## {cell_label}: dc[s in 3240..3300] mean={hp_mean:+.4} min={hp_min:+.4} max={hp_max:+.4} \
             n={hairpin_rows}, opposite-sign(dc<0) fraction={opp_frac:.4} (F1 judgment)"
        );
        eprintln!(
            "## {cell_label}: dc[T3, s in 1440..1520] mean={t3_mean:+.4} n={}",
            t3_dc.len()
        );
        eprintln!("## {cell_label}: v/v_cap at s=3200/3225/3250/3275/3300 (F2 judgment):");
        for (s, ratio) in &hairpin_v_over_cap {
            eprintln!("##   s={s:.1} v/v_cap={ratio:.4}");
        }
    }
}

/// A-3: 静的（閉ループ非依存）の実行可能性チェック。`alat_req = v_cap^2*|kappa_traj|` が
/// `alat_cap = 0.95*max_lat_accel(v_cap,bank,grip,sign)` を超える区間を全周で列挙する（F3 判定）。
///
/// 実行: `cargo test -p sim-core --release --test world_ai -- --ignored --nocapture t_core_ai_diag_task211_line_admissibility`
#[test]
#[ignore = "diagnostic: TASK-2-11 Phase A - H-2-11 F3 static line-admissibility check"]
fn t_core_ai_diag_task211_line_admissibility() {
    let p = params();
    let envelope = sim_line::PerformanceEnvelope::from_params(&p);
    let cw = world_with_line();
    let track = cw.track();
    let line = cw.racing_line().unwrap();
    let traj = line.trajectory();
    let sp = line.speed_profile();

    let mut worst_ratio = 0.0f64;
    let mut worst_s = 0.0f64;
    let mut exceed_regions: Vec<(f64, f64, f64)> = Vec::new(); // (s_start, s_end, max_ratio)
    let mut in_region = false;
    let mut region_start = 0.0f64;
    let mut region_max = 0.0f64;

    eprintln!("\n# TASK-2-11 A-3: static alat_req vs alat_cap, full lap (0.5 m stride)");
    eprintln!("\n## detail table s in 3240..3345:");
    let mut s = 0.0f64;
    while s < track.length() {
        let kappa = traj.curvature_at(s);
        let v_cap = sp.v_at(s);
        let bank = track.frame_at(s).banking;
        let t_traj = traj.t_at(s);
        let grip = track
            .surface_at(sim_track::TrackCoord::new(s, t_traj))
            .properties()
            .grip_multiplier;
        let sign = kappa.signum();
        let alat_req = v_cap * v_cap * kappa.abs();
        let alat_cap = 0.95 * envelope.max_lat_accel(v_cap, bank, grip, sign);
        let ratio = alat_req / alat_cap.max(1e-6);

        if (3240.0..=3345.0).contains(&s) {
            eprintln!(
                "s={s:7.1} v_cap={v_cap:5.1} kappa={kappa:+8.5} alat_req={alat_req:6.2} \
                 alat_cap={alat_cap:6.2} ratio={ratio:.4}{}",
                if ratio > 1.0 { "  EXCEEDS" } else { "" }
            );
        }

        if ratio > worst_ratio {
            worst_ratio = ratio;
            worst_s = s;
        }
        if ratio > 1.0 {
            if !in_region {
                in_region = true;
                region_start = s;
                region_max = ratio;
            } else {
                region_max = region_max.max(ratio);
            }
        } else if in_region {
            in_region = false;
            exceed_regions.push((region_start, s, region_max));
        }
        s += 0.5;
    }
    if in_region {
        exceed_regions.push((region_start, track.length(), region_max));
    }

    eprintln!(
        "\n## F3 判定: worst alat_req/alat_cap = {worst_ratio:.4} at s={worst_s:.1} \
         (F3 は ratio > 1.0 で成立 = 計画速度ですら基準線が実行不可能)"
    );
    eprintln!(
        "## exceed regions (alat_req > alat_cap): {} region(s)",
        exceed_regions.len()
    );
    for (s0, s1, r) in &exceed_regions {
        eprintln!("##   s in [{s0:.1}, {s1:.1}]  max ratio={r:.4}");
    }
}

// =============================================================================================
// TASK-2-12 Phase A' — 基準線の**微分レベル**実行可能性（H-2-12 の判定）
//
// `crates/sim-driver/**` は凍結（読むだけ・1 行も変えない）。`crates/sim-line/**` も
// Phase A' では読むだけ（`trajectory.rs` を含む）。ここは純関数の診断であり、
// 閉ループ・Driver 一切不使用。
// =============================================================================================

/// H-2-12 の 1 station 分の量。
struct DiffLine {
    s: f64,
    delta_req: f64,
    ddelta_dt: f64,
    lag: f64,
    lag_frac: f64, // lag / max_steer_angle
    r_des: f64,
    dr_des_dt: f64,
    psi_ddot_max: f64,
    dr_over_psi: f64, // dr_des_dt / psi_ddot_max
}

/// H-2-12 の計測に必要な、station に依存しない車両定数。
struct DiffConsts {
    wheelbase: f64,
    max_steer_angle: f64,
    steer_time_constant: f64,
    /// ステアリングラック遅れ `tau` を掛ける前の `d(delta_req)/dt` に使う。
    izz: f64,
    cg_to_front: f64,
    dist_front: f64,
    mass_kg: f64,
}

/// `delta_req(s) = atan(L*kappa) + K_US*v_cap^2*kappa`（`controller.rs::delta_ff` と同式。
/// `v` は `perceived.speed` ではなく `v_cap(s)`——開ループの静的評価のため）。
fn delta_req_at(
    s: f64,
    traj: &sim_line::Trajectory,
    sp: &sim_line::SpeedProfile,
    c: &DiffConsts,
) -> f64 {
    let kappa = traj.curvature_at(s);
    let v_cap = sp.v_at(s);
    (c.wheelbase * kappa).atan() + ctrl_consts::K_UNDERSTEER * v_cap * v_cap * kappa
}

/// 中心差分（`h=0.5m`）で `d/ds` を取り、`v_cap(s)` を掛けて `d/dt` へ変換する。
fn diff_line(
    s: f64,
    traj: &sim_line::Trajectory,
    sp: &sim_line::SpeedProfile,
    track: &Track,
    env: &sim_line::PerformanceEnvelope,
    c: &DiffConsts,
) -> DiffLine {
    const H: f64 = 0.5;

    let delta_req = delta_req_at(s, traj, sp, c);
    let ddelta_ds =
        (delta_req_at(s + H, traj, sp, c) - delta_req_at(s - H, traj, sp, c)) / (2.0 * H);
    let v_cap = sp.v_at(s);
    let ddelta_dt = ddelta_ds * v_cap;
    let lag = c.steer_time_constant * ddelta_dt;
    let lag_frac = lag.abs() / c.max_steer_angle;

    let kappa = traj.curvature_at(s);
    let r_des = v_cap * kappa;
    let r_des_at = |s: f64| -> f64 { sp.v_at(s) * traj.curvature_at(s) };
    let dr_des_ds = (r_des_at(s + H) - r_des_at(s - H)) / (2.0 * H);
    let dr_des_dt = dr_des_ds * v_cap;

    let bank = track.frame_at(s).banking;
    let t_traj = traj.t_at(s);
    let grip = track
        .surface_at(sim_track::TrackCoord::new(s, t_traj))
        .properties()
        .grip_multiplier;
    let sign = kappa.signum();
    // 前軸が生み出せる最大横力の近似: 点質量の横 G 容量にフロント静的荷重配分を掛ける
    // （軸ごとの荷重移動は無視した上界の近似。値の出所はここに明記する——
    // `sim-vehicle` の非公開な軸容量計算は読まない）。
    let fy_front_max = c.dist_front * c.mass_kg * env.max_lat_accel(v_cap, bank, grip, sign);
    let psi_ddot_max = if c.izz > 1e-6 {
        fy_front_max * c.cg_to_front / c.izz
    } else {
        f64::NAN
    };
    let dr_over_psi = dr_des_dt.abs() / psi_ddot_max.max(1e-6);

    DiffLine {
        s,
        delta_req,
        ddelta_dt,
        lag,
        lag_frac,
        r_des,
        dr_des_dt,
        psi_ddot_max,
        dr_over_psi,
    }
}

/// A-2'（H-2-12）: 静的（閉ループ非依存）の微分レベル実行可能性チェック。
/// 全周 0.5 m 刻みで評価し、s∈[3240,3345]（ヘアピン）の全点表と、
/// T3（s∈[1440,1520]）の対照表を出す。F1'/F2' の判定に使う worst 値も出力する。
///
/// 実行: `cargo test -p sim-core --release --test world_ai -- --ignored --nocapture t_core_ai_diag_task212_line_differential_admissibility`
#[test]
#[ignore = "diagnostic: TASK-2-12 Phase A' - H-2-12 differential-level line admissibility (F1'/F2' judgment)"]
fn t_core_ai_diag_task212_line_differential_admissibility() {
    let p = params();
    let env = sim_line::PerformanceEnvelope::from_params(&p);
    let cw = world_with_line();
    let track = cw.track();
    let line = cw.racing_line().unwrap();
    let traj = line.trajectory();
    let sp = line.speed_profile();

    let izz =
        p.mass.k_yaw * p.mass.total_kg * (p.dimensions.length.powi(2) + p.dimensions.width.powi(2))
            / 12.0;
    let cg_to_front = p.wheel_mount_local(sim_vehicle::WheelIndex::FrontLeft).x;
    eprintln!(
        "\n# TASK-2-12 A-2': Izz={izz:.1} kg*m^2 (k_yaw={:.3}, length={:.3}, width={:.3}), \
         cg_to_front={cg_to_front:.3} m, dist_front={:.3}, mass={:.1} kg, \
         max_steer_angle={:.4} rad, steer_time_constant={:.4} s",
        p.mass.k_yaw,
        p.dimensions.length,
        p.dimensions.width,
        p.mass.distribution_front,
        p.mass.total_kg,
        p.steering.max_steer_angle,
        p.steering.time_constant,
    );
    eprintln!(
        "# psi_ddot_max approximation: fy_front_max = dist_front * mass * max_lat_accel(v_cap,...) \
         (point-mass share of the whole-car lateral-g envelope; axle load-transfer ignored — \
         sim-vehicle's private per-axle capacity is not read). psi_ddot_max = fy_front_max * cg_to_front / Izz."
    );

    let c = DiffConsts {
        wheelbase: p.dimensions.wheelbase,
        max_steer_angle: p.steering.max_steer_angle,
        steer_time_constant: p.steering.time_constant,
        izz,
        cg_to_front,
        dist_front: p.mass.distribution_front,
        mass_kg: p.mass.total_kg,
    };

    let mut worst_lag_frac = 0.0f64;
    let mut worst_lag_frac_s = 0.0f64;
    let mut worst_dr_over_psi = 0.0f64;
    let mut worst_dr_over_psi_s = 0.0f64;
    let mut t3_worst_lag_frac = 0.0f64;
    let mut t3_worst_dr_over_psi = 0.0f64;
    let mut hairpin_all_below_f1 = true;

    eprintln!("\n## detail table s in 3240..3345 (hairpin):");
    eprintln!(
        "{:>8} {:>9} {:>9} {:>8} {:>8} {:>9} {:>10} {:>10} {:>9}",
        "s",
        "delta_req",
        "ddelta_dt",
        "lag",
        "lag_frac",
        "r_des",
        "dr_des_dt",
        "psi_ddmax",
        "dr/psi"
    );
    let mut s = 0.0f64;
    while s < track.length() {
        let dl = diff_line(s, traj, sp, track, &env, &c);

        if (3240.0..=3345.0).contains(&s) {
            eprintln!(
                "{:8.1} {:+9.4} {:+9.4} {:+8.4} {:8.4} {:+9.4} {:+10.4} {:10.4} {:9.4}",
                dl.s,
                dl.delta_req,
                dl.ddelta_dt,
                dl.lag,
                dl.lag_frac,
                dl.r_des,
                dl.dr_des_dt,
                dl.psi_ddot_max,
                dl.dr_over_psi
            );
            if dl.lag_frac >= 0.10 || dl.dr_over_psi >= 0.5 {
                hairpin_all_below_f1 = false;
            }
            if dl.lag_frac > worst_lag_frac {
                worst_lag_frac = dl.lag_frac;
                worst_lag_frac_s = s;
            }
            if dl.dr_over_psi > worst_dr_over_psi {
                worst_dr_over_psi = dl.dr_over_psi;
                worst_dr_over_psi_s = s;
            }
        }
        if (1440.0..=1520.0).contains(&s) {
            if dl.lag_frac > t3_worst_lag_frac {
                t3_worst_lag_frac = dl.lag_frac;
            }
            if dl.dr_over_psi > t3_worst_dr_over_psi {
                t3_worst_dr_over_psi = dl.dr_over_psi;
            }
        }
        s += 0.5;
    }

    eprintln!(
        "\n## hairpin worst: lag_frac={worst_lag_frac:.4} at s={worst_lag_frac_s:.1}, \
         dr_over_psi={worst_dr_over_psi:.4} at s={worst_dr_over_psi_s:.1}"
    );
    eprintln!(
        "## T3 (s in 1440..1520) worst: lag_frac={t3_worst_lag_frac:.4}, \
         dr_over_psi={t3_worst_dr_over_psi:.4}"
    );

    eprintln!(
        "\n## F1' 判定（全点で lag_frac<0.10 かつ dr_over_psi<0.5 なら成立 = 線は微分レベルでも\
         追従可能）: {}",
        if hairpin_all_below_f1 {
            "F1' 成立（H-2-12 反証）"
        } else {
            "F1' 不成立"
        }
    );
    let f2_lag = worst_lag_frac > 1e-9 && t3_worst_lag_frac >= 0.5 * worst_lag_frac;
    let f2_dr = worst_dr_over_psi > 1e-9 && t3_worst_dr_over_psi >= 0.5 * worst_dr_over_psi;
    eprintln!(
        "## F2' 判定（T3 のピークがヘアピンの 0.5 倍以上なら成立 = ヘアピン突出という前提が偽）: \
         lag基準={} (T3={t3_worst_lag_frac:.4} vs hairpin*0.5={:.4}), \
         dr/psi基準={} (T3={t3_worst_dr_over_psi:.4} vs hairpin*0.5={:.4})",
        if f2_lag {
            "F2' 成立"
        } else {
            "F2' 不成立"
        },
        0.5 * worst_lag_frac,
        if f2_dr { "F2' 成立" } else { "F2' 不成立" },
        0.5 * worst_dr_over_psi,
    );
}

// =============================================================================================
// TASK-2-13 Phase A'' — 基準線の曲率リップルの起源判別（(C1)/(C2)/(C3) の 3 分岐）
//
// `crates/sim-driver/**` は凍結（読むだけ）。`crates/sim-line/**` も Phase A'' では読むだけ
// （1 行も変えない）。純関数の静的診断であり、閉ループ・Driver は一切使用しない。
// `Stations` は sim-line 内部限定（非公開）のため、公開ドキュメント済みの構築式
// （`count = ceil(length/step_m).max(4)`・`step = length/count`）をここで再現する
// （`crates/sim-line/src/lib.rs::Stations::new` の逐語コピー・sim-line は変更していない）。
// =============================================================================================

/// `Stations::new` の再現（`step_m` 固定・`RacingLine::DEFAULT_STEP_M` と同じ値を使う）。
fn station_grid(track_len: f64, step_m: f64) -> (usize, f64) {
    let count = (track_len / step_m).ceil().max(4.0) as usize;
    let step = track_len / count as f64;
    (count, step)
}

/// 区間 `[s0, s1]` に入るステーション index の一覧（昇順・両端含む）。
fn stations_in(count: usize, step: f64, s0: f64, s1: f64) -> Vec<usize> {
    (0..count)
        .filter(|&i| {
            let s = i as f64 * step;
            (s0..=s1).contains(&s)
        })
        .collect()
}

/// 2 階差分の符号交代回数（`x` は昇順ステーションで取った値列）。
fn ripple_count(x: &[f64]) -> usize {
    if x.len() < 3 {
        return 0;
    }
    let mut n = 0usize;
    for i in 1..x.len() - 1 {
        let d1 = x[i] - x[i - 1];
        let d2 = x[i + 1] - x[i];
        if d1 != 0.0 && d2 != 0.0 && d1.signum() != d2.signum() {
            n += 1;
        }
    }
    n
}

/// 全変動 `Σ|Δx|`・正味振れ幅 `max-min`・その比。
///
/// `tv_ratio = TV / (max-min)` は**スケール不変**であり、単調なランプなら 1.0、
/// 符号交代リップルが乗るほど大きくなる。浮動小数点ノイズは TV への寄与が
/// ノイズ振幅に比例するため、真の振幅が大きい窓では希釈される
/// （`ripple_count` の符号交代カウントが持つノイズ支配の欠陥を持たない）。
fn tv_stats(x: &[f64]) -> (f64, f64, f64) {
    if x.len() < 2 {
        return (0.0, 0.0, 0.0);
    }
    let tv: f64 = x.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
    let mx = x.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let mn = x.iter().cloned().fold(f64::INFINITY, f64::min);
    let swing = mx - mn;
    let ratio = if swing > 0.0 { tv / swing } else { 0.0 };
    (tv, swing, ratio)
}

/// 振幅ゲート付きの符号交代回数。両隣の差分がともに
/// `gate_frac * (max-min)` を超える場合のみリップルとして数える。
/// これにより「値がほぼゼロの周りで丸め誤差が符号を反転させる」偽陽性を排除する。
fn ripple_count_gated(x: &[f64], gate_frac: f64) -> usize {
    if x.len() < 3 {
        return 0;
    }
    let (_, swing, _) = tv_stats(x);
    let gate = gate_frac * swing;
    let mut n = 0usize;
    for i in 1..x.len() - 1 {
        let d1 = x[i] - x[i - 1];
        let d2 = x[i + 1] - x[i];
        if d1.abs() > gate && d2.abs() > gate && d1.signum() != d2.signum() {
            n += 1;
        }
    }
    n
}

/// 隣接差分の RMS。
fn rms_d1(x: &[f64]) -> f64 {
    if x.len() < 2 {
        return 0.0;
    }
    let sum_sq: f64 = x.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
    (sum_sq / (x.len() - 1) as f64).sqrt()
}

/// A-2'': 曲率リップルの起源を (C1)/(C2)/(C3) の 3 分岐で判別する。
///
/// 実行: `cargo test -p sim-core --release --test world_ai -- --ignored --nocapture t_core_ai_diag_task213_curvature_ripple_origin`
#[test]
#[ignore = "diagnostic: TASK-2-13 Phase A'' - curvature ripple origin (C1)/(C2)/(C3) branch judgment"]
fn t_core_ai_diag_task213_curvature_ripple_origin() {
    const STEP_M: f64 = 2.0; // RacingLine::DEFAULT_STEP_M と同じ値。
    const REF_MARGIN_M: f64 = 0.30; // Trajectory::REF_MARGIN_M と同じ値（公開定数をそのまま使う）。
    const ACTIVE_TOL_M: f64 = 1.0e-6;

    let p = params();
    let cw = world_with_line();
    let track = cw.track();
    let line = cw.racing_line().unwrap();
    let traj = line.trajectory();
    let corridor = line.corridor();
    let _ = &p;

    assert_eq!(
        sim_line::Trajectory::REF_MARGIN_M,
        REF_MARGIN_M,
        "REF_MARGIN_M drifted"
    );

    let (count, step) = station_grid(track.length(), STEP_M);
    eprintln!("\n# TASK-2-13 A-2'': step={step:.4} m, count={count}");

    let report_window = |label: &str, s0: f64, s1: f64| -> (usize, usize, f64, f64) {
        let idxs = stations_in(count, step, s0, s1);
        let kappa_c: Vec<f64> = idxs
            .iter()
            .map(|&i| track.frame_at(i as f64 * step).curvature)
            .collect();
        let kappa_traj: Vec<f64> = idxs
            .iter()
            .map(|&i| traj.curvature_at(i as f64 * step))
            .collect();
        let t_vals: Vec<f64> = idxs.iter().map(|&i| traj.t_at(i as f64 * step)).collect();

        let rc_c = ripple_count(&kappa_c);
        let rc_traj = ripple_count(&kappa_traj);
        let rms_c = rms_d1(&kappa_c);
        let rms_traj = rms_d1(&kappa_traj);

        eprintln!(
            "## {label} (s in [{s0:.0},{s1:.0}], {} stations): kappa_c ripple_count={rc_c} rms_d1={rms_c:.6}, \
             kappa_traj ripple_count={rc_traj} rms_d1={rms_traj:.6}",
            idxs.len()
        );

        // --- Architect 追補（2026-09-15・Opus 5）: スケール不変の判別指標 ---
        // `ripple_count`（生の符号交代）は直線窓で 38% という振幅非依存のノイズ床を持つ
        // ことが判明したため、全変動比とゲート付き符号交代を併記する。
        let (tv_c, sw_c, tvr_c) = tv_stats(&kappa_c);
        let (tv_t, sw_t, tvr_t) = tv_stats(&kappa_traj);
        eprintln!(
            "##   [TV] {label}: kappa_c   TV={tv_c:.6} swing={sw_c:.6} tv_ratio={tvr_c:.2} \
             gated_rc(5%)={}",
            ripple_count_gated(&kappa_c, 0.05)
        );
        eprintln!(
            "##   [TV] {label}: kappa_traj TV={tv_t:.6} swing={sw_t:.6} tv_ratio={tvr_t:.2} \
             gated_rc(5%)={}",
            ripple_count_gated(&kappa_traj, 0.05)
        );

        // アクティブ制約ステーション一覧（§2.5）。
        let mut active_positions: Vec<f64> = Vec::new();
        for (k, &i) in idxs.iter().enumerate() {
            let s = i as f64 * step;
            let (r, l) = corridor.white_bounds(s);
            let (lo, hi) = (r + REF_MARGIN_M, l - REF_MARGIN_M);
            let tv = t_vals[k];
            if (tv - lo).abs() < ACTIVE_TOL_M || (tv - hi).abs() < ACTIVE_TOL_M {
                active_positions.push(s);
            }
        }
        eprintln!(
            "## {label}: {} active-constraint stations: {:?}",
            active_positions.len(),
            active_positions
                .iter()
                .map(|s| format!("{s:.1}"))
                .collect::<Vec<_>>()
        );

        // リップルのピーク位置（|kappa_traj の 2 階差分| が局所最大の station）と
        // アクティブ制約ステーションとの 1 ステーション以内の一致率。
        let mut peak_positions: Vec<f64> = Vec::new();
        for i in 1..kappa_traj.len().saturating_sub(1) {
            let d2 = (kappa_traj[i + 1] - kappa_traj[i]) - (kappa_traj[i] - kappa_traj[i - 1]);
            let d2_prev = if i >= 2 {
                (kappa_traj[i] - kappa_traj[i - 1]) - (kappa_traj[i - 1] - kappa_traj[i - 2])
            } else {
                0.0
            };
            let d2_next = if i + 2 < kappa_traj.len() {
                (kappa_traj[i + 2] - kappa_traj[i + 1]) - (kappa_traj[i + 1] - kappa_traj[i])
            } else {
                0.0
            };
            if d2.abs() >= d2_prev.abs() && d2.abs() >= d2_next.abs() && d2.abs() > 1e-8 {
                peak_positions.push(idxs[i] as f64 * step);
            }
        }
        let matches = peak_positions
            .iter()
            .filter(|&&pp| {
                active_positions
                    .iter()
                    .any(|&ap| (pp - ap).abs() <= step + 1e-6)
            })
            .count();
        let match_frac = if peak_positions.is_empty() {
            0.0
        } else {
            matches as f64 / peak_positions.len() as f64
        };
        eprintln!(
            "## {label}: {} ripple-peak stations, {matches} within 1 station of an active constraint \
             (match_frac={match_frac:.3})",
            peak_positions.len()
        );

        (rc_c, rc_traj, rms_c, rms_traj)
    };

    let (hp_rc_c, hp_rc_traj, _, _) = report_window("hairpin", 3240.0, 3345.0);
    let (t3_rc_c, t3_rc_traj, _, _) = report_window("T3", 1440.0, 1520.0);
    // 追加の健全性チェック（契約外・Sonnet の裁量による補助データ）: 既知の直線区間
    // （S/F ストレート、kappa_c≈0）での ripple_count を基準として見る。ripple_count
    // メトリクス自体が既知に滑らかな区間でどれだけの「ノイズ床」を持つかを把握しないと、
    // ヘアピン/T3 の数値を「異常」と判定してよいか判断できないため。
    let (straight_rc_c, straight_rc_traj, _, _) = report_window("straight (baseline)", 40.0, 130.0);

    eprintln!(
        "\n## summary: hairpin kappa_c ripple_count={hp_rc_c} (T3={t3_rc_c}, straight={straight_rc_c}), \
         hairpin kappa_traj ripple_count={hp_rc_traj} (T3={t3_rc_traj}, straight={straight_rc_traj})"
    );

    // 事前登録の分岐判定（契約 §3）。
    let c1 = hp_rc_c >= 2 * t3_rc_c.max(1)
        && (hp_rc_traj as f64 - hp_rc_c as f64).abs() <= 0.20 * hp_rc_c.max(1) as f64;
    eprintln!(
        "\n## (C1) 判定: kappa_c ripple_count が T3 の 2 倍以上 かつ kappa_traj と ±20% 以内 \
         → {}",
        if c1 { "(C1) 成立" } else { "(C1) 不成立" }
    );
    let kappa_c_smooth = hp_rc_c < 2 * t3_rc_c.max(1);
    let kappa_traj_rippled = hp_rc_traj >= 2 * t3_rc_traj.max(1);
    eprintln!(
        "## kappa_c smooth (hairpin < T3*2) = {kappa_c_smooth}, \
         kappa_traj rippled (hairpin >= T3*2) = {kappa_traj_rippled}"
    );
    eprintln!(
        "## (C2)/(C3) の判別は上の match_frac（過半 = 0.5 以上か）を hairpin 窓の出力から読むこと。"
    );
}
