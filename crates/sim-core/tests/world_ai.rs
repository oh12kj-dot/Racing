//! TASK-2-3 受け入れテスト — Driver AI が実物理（実 `Vehicle` + 実 `TrackGround`）で
//! Aoyama Ring を走る閉ループの検証。
//!
//! トラック（`assets/tracks/aoyama_ring.track.json`）と車両
//! （`assets/vehicles/gt_proto_a.spec.json`）は実アセットを読む。

use sim_math::DetMath;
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
/// 4.6 m）。**実グリッド位置（`t = 0`）spawn は残存事象を持つ**——TASK-3-1（2026-09-19）の
/// 再測定では `s = 218.2` で `limit_bounds`（±8.500 m）を 0.051 m 超過するがコースアウトは
/// しない（旧理由文の「s≈71 で割り s≈126 でコースアウト」は TASK-2-4 Phase 2 で解消済みの
/// 別事象であり陳腐化していた）。初期条件をライン上へ固定するのは
/// **T3 の失敗をこの straight-lane-change の失敗から切り離す**ためで、後者の回帰は
/// [`t_core_ai_10_offline_spawn`]（TASK-4-4 で解消・常設）が記録する（K-1・Phase 3 スコープ・
/// `TODO.md`「## TASK-3-1」「## TASK-3-2」）。運動学プラントの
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
/// T1 の 95% 幅ラインと T2 を含む Phase 2 の回帰網。T3 以降は `t_core_ai_10_full`、
/// `t = 0` spawn は `t_core_ai_10_offline_spawn`（TASK-4-4 で解消・常設）へ。
#[test]
fn t_core_ai_10_corridor_containment_validated_section() {
    corridor_containment_check(None, S_VALIDATED_M);
}

/// T-CORE-AI-10-FULL — 全周版（ライン上 spawn・`s < 3100`）。**T-AI-01R の実物理後継の 1 つ**
/// （`TODO.md`「## TASK-2-7」Acceptance 6）。**TASK-2-34: K-7 は TASK-2-33 で統計的に
/// 決着し（DIST 群 9.38% < 事前宣言 10%）本テストは緑になったため `#[ignore]` を解除した。**
#[test]
fn t_core_ai_10_full() {
    corridor_containment_check(None, S_VALIDATED_FULL_M);
}

/// T-CORE-AI-10-OFFLINE — 実グリッド位置（`t = 0` = センターライン）から spawn したときの
/// コリドー封じ込め。**TASK-4-4（オフセット経路の spawn 取り込み・`e0 ≈ -4.6`）で解消し
/// `#[ignore]` を解除した（K-1-R・TASK-4-4 P3）。** 経緯は `line_t` のコメント参照。
/// 単独走行テストの spawn をライン上へ固定してこの失敗を T3/K-7 の失敗から切り離している
/// ため、その回帰情報をここで保持する。
#[test]
fn t_core_ai_10_offline_spawn() {
    corridor_containment_check(Some(0.0), S_VALIDATED_M);
}

// =============================================================================================
// TASK-3-1 診断 — グリッド spawn 横方向過渡の特性評価（診断のみ・`crates/**/src` 凍結）
//
// K-1 残存事象（`t_core_ai_10_offline_spawn`・`s=218.2` で `limit_bounds` を 0.051 m 超過）の
// 機構を反証可能な形で特定する。事前登録仮説は `TODO.md`「## TASK-3-1」参照:
//   H-3-1-a（Planner 起因・本命）: `planner.rs` の `t_target` は横加速度予算によるレート制限を
//     持たず、spawn 直後の要求横加速度 `a_lat_req = |d^2 t_target/dt^2|` が `max_lat_accel` を
//     超えて未達分が持ち越される。
//   H-3-1-b（Controller 起因）: `a_lat_req` は実現可能範囲内（`max_lat_accel` 以下）なのに
//     インナーループが追従できていない。
// 本節は表を出して停止する。**Sonnet は仮説の採否を自分で決めない**——Architect の裁定を待つ。
// =============================================================================================

/// [`t_core_ai_diag_grid_spawn_transient`] 用の 1 tick 分の生記録。
struct GridSpawnDiagRow {
    s: f64,
    t_actual: f64,
    t_target: f64,
    speed: f64,
    sideslip: f64,
}

/// 診断サマリ（1 spawn 条件あたり）。
struct GridSpawnDiagSummary {
    label: String,
    /// (a) `limit_bounds` 超過の最大値とその `s`。
    worst_outside: f64,
    worst_outside_s: f64,
    /// 最初に `limit_bounds` を割った `s`（`worst_*` と異なりうる——割った後さらに
    /// 発散するケースの区別に使う）。`None` は逸脱なし。
    first_breach_s: Option<f64>,
    /// (b) 基準線への合流距離（`|t_actual - t_ref(s)| < 0.01` に達する最初の `s`）。`None` は未達。
    merge_s: Option<f64>,
    /// (c) spawn 直後 3 秒間の要求横加速度 `|d^2 t_target/dt^2|` の最大値 [m/s^2]。
    a_lat_req_max: f64,
    /// (d) (c) が最大になった同 tick の `PerformanceEnvelope::max_lat_accel` [m/s^2]。
    a_lat_max_at_req: f64,
    /// run 中の `|sideslip|` 最大値 [rad]（`SPIN_BETA_RAD` 超過 = スピン相当）。
    max_abs_sideslip: f64,
}

/// 指定 spawn 横位置から `until_s` まで走り、毎 tick `(s, t_actual, t_target, speed, sideslip)`
/// を記録する。**`crates/**/src` は変更しない**（既存の読み出し専用 API のみ使用）。
fn collect_grid_spawn_transient(
    seed: u64,
    spawn_t: Option<f64>,
    until_s: f64,
) -> Vec<GridSpawnDiagRow> {
    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    let gt = spawn_t.unwrap_or_else(|| line_t(&world, GRID_S));
    world
        .spawn_with_driver(params(), GRID_S, gt, clean_reference_driver(), rng)
        .unwrap();

    let mut rows = Vec::new();
    let max_ticks = 6000u64;
    for _ in 0..max_ticks {
        world.step_sim_tick();
        let truth = reconstruct_truth(&world);
        let e = &world.vehicles()[0];
        let s = e.coord.s;
        let t_actual = e.coord.t;
        let speed = e.vehicle.state().forward_speed();
        let t_target = world.driver(VehicleId(0)).unwrap().plan().t_target;
        rows.push(GridSpawnDiagRow {
            s,
            t_actual,
            t_target,
            speed,
            sideslip: truth.sideslip,
        });
        if s >= until_s {
            break;
        }
    }
    rows
}

/// [`collect_grid_spawn_transient`] の生記録から診断サマリを作る。
fn summarize_grid_spawn_transient(
    label: &str,
    rows: &[GridSpawnDiagRow],
    trajectory: &sim_line::Trajectory,
    corridor: &sim_line::Corridor,
    envelope: &sim_line::PerformanceEnvelope,
    track: &Track,
) -> GridSpawnDiagSummary {
    let mut worst_outside = 0.0_f64;
    let mut worst_outside_s = 0.0_f64;
    let mut first_breach_s = None;
    let mut merge_s = None;
    let mut max_abs_sideslip = 0.0_f64;
    for r in rows {
        let (t_right, t_left) = corridor.limit_bounds(r.s);
        let outside = (t_right - r.t_actual).max(r.t_actual - t_left).max(0.0);
        if outside > 0.0 && first_breach_s.is_none() {
            first_breach_s = Some(r.s);
        }
        if outside > worst_outside {
            worst_outside = outside;
            worst_outside_s = r.s;
        }
        if merge_s.is_none() && (r.t_actual - trajectory.t_at(r.s)).abs() < 0.01 {
            merge_s = Some(r.s);
        }
        if r.sideslip.abs() > max_abs_sideslip {
            max_abs_sideslip = r.sideslip.abs();
        }
    }

    // (c)/(d): spawn 直後 3 秒間（Driver ループは 60 Hz = SIM_DT 間隔）の `t_target` の
    // 中心差分二階微分から要求横加速度を求め、同 tick の `max_lat_accel` と突き合わせる。
    let window_ticks = (3.0 / SIM_DT).round() as usize;
    let n = rows.len().min(window_ticks);
    let mut a_lat_req_max = 0.0_f64;
    let mut a_lat_max_at_req = 0.0_f64;
    for i in 1..n.saturating_sub(1) {
        let d2t = rows[i + 1].t_target - 2.0 * rows[i].t_target + rows[i - 1].t_target;
        let a_lat_req = (d2t / (SIM_DT * SIM_DT)).abs();
        if a_lat_req > a_lat_req_max {
            a_lat_req_max = a_lat_req;
            let s = rows[i].s;
            let bank_s = track.frame_at(s).banking;
            let grip_s = track
                .surface_at(sim_track::TrackCoord::new(s, rows[i].t_actual))
                .properties()
                .grip_multiplier;
            a_lat_max_at_req = envelope.max_lat_accel(rows[i].speed, bank_s, grip_s, 1.0);
        }
    }

    GridSpawnDiagSummary {
        label: label.to_string(),
        worst_outside,
        worst_outside_s,
        first_breach_s,
        merge_s,
        a_lat_req_max,
        a_lat_max_at_req,
        max_abs_sideslip,
    }
}

/// TASK-3-1 診断本体 — グリッド spawn 8 点（`t ∈ {-6,-4,-2,0,+2,+4,+4.6,+6}`）＋
/// ライン上対照の横方向過渡を表示する。**`crates/**/src` の diff はゼロ**
/// （`git diff --stat` で確認すること）。表は `docs/phase-3-grid-spawn.md` へ転記する。
#[test]
#[ignore = "TASK-3-1 診断専用。src 凍結・表を出すだけで仮説の採否は決めない \
            （Architect の裁定待ち）。"]
fn t_core_ai_diag_grid_spawn_transient() {
    let line_world = world_with_line();
    let trajectory = line_world.racing_line().unwrap().trajectory();
    let corridor = line_world.racing_line().unwrap().corridor();
    let envelope = sim_line::PerformanceEnvelope::from_params(&params());
    let track = line_world.track();

    let until_s = 400.0;
    let seed = 1;

    let spawn_points: [(&str, Option<f64>); 9] = [
        ("t=-6.0", Some(-6.0)),
        ("t=-4.0", Some(-4.0)),
        ("t=-2.0", Some(-2.0)),
        ("t=0.0 (grid)", Some(0.0)),
        ("t=+2.0", Some(2.0)),
        ("t=+4.0", Some(4.0)),
        ("t=+4.6", Some(4.6)),
        ("t=+6.0", Some(6.0)),
        ("line (control)", None),
    ];

    println!(
        "{:<16} {:>10} {:>9} {:>9} {:>9} {:>12} {:>12} {:>10}",
        "spawn",
        "worst_out",
        "worst_s",
        "1st_brch",
        "merge_s",
        "a_lat_req",
        "a_lat_max",
        "max|beta|"
    );
    for (label, spawn_t) in spawn_points {
        let rows = collect_grid_spawn_transient(seed, spawn_t, until_s);
        let summary =
            summarize_grid_spawn_transient(label, &rows, trajectory, corridor, &envelope, track);
        println!(
            "{:<16} {:>10.4} {:>9.1} {:>9} {:>9} {:>12.3} {:>12.3} {:>10.4}",
            summary.label,
            summary.worst_outside,
            summary.worst_outside_s,
            summary
                .first_breach_s
                .map(|s| format!("{s:.1}"))
                .unwrap_or_else(|| "N/A".to_string()),
            summary
                .merge_s
                .map(|s| format!("{s:.1}"))
                .unwrap_or_else(|| "N/A".to_string()),
            summary.a_lat_req_max,
            summary.a_lat_max_at_req,
            summary.max_abs_sideslip,
        );
    }
}

// =============================================================================================
// TASK-3-1b 診断 — グリッド spawn スピンの機構同定（診断のみ・`crates/**/src` 凍結）
//
// TASK-3-1 で H-3-1-a（横加速度予算によるレート制限欠如）は反証され、実体は
// `t=-2.0`（s=86.7）と `t=0.0`（s=218.2）でのみ発生する局所的スピンだと判明した
// （`docs/phase-3-grid-spawn.md`「# TASK-3-1」）。Architect 裁定（`TODO.md`
// 「### TASK-3-1 Architect 裁定」）により、`s=0〜235` が同一の R≈130 m・101° スイーパー
// であることが判明し、6 つの事前登録仮説（H-3-1b-A〜F）で機構を同定する
// （`TODO.md`「## TASK-3-1b」）。**本節は表を出して停止する。
// Sonnet は仮説の採否・設計判断を自分で決めない。**
// =============================================================================================

/// [`collect_grid_spawn_transient`] の一般形 — spawn 弧長も変えられる版
/// （TASK-3-1b §2: ライン上 spawn を `GRID_S` 以外の `s` へ動かし、
/// 「合流の有無に関係なくコーナー自体が限界張り付きで不安定か」（H-3-1b-E）を切り分ける）。
/// `crates/**/src` は変更しない（既存の読み出し専用 API のみ使用）。
fn collect_line_spawn_transient_at_s(
    seed: u64,
    spawn_s: f64,
    until_s: f64,
) -> Vec<GridSpawnDiagRow> {
    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    let gt = line_t(&world, spawn_s);
    world
        .spawn_with_driver(params(), spawn_s, gt, clean_reference_driver(), rng)
        .unwrap();

    let mut rows = Vec::new();
    let max_ticks = 6000u64;
    for _ in 0..max_ticks {
        world.step_sim_tick();
        let truth = reconstruct_truth(&world);
        let e = &world.vehicles()[0];
        let s = e.coord.s;
        let t_actual = e.coord.t;
        let speed = e.vehicle.state().forward_speed();
        let t_target = world.driver(VehicleId(0)).unwrap().plan().t_target;
        rows.push(GridSpawnDiagRow {
            s,
            t_actual,
            t_target,
            speed,
            sideslip: truth.sideslip,
        });
        if s >= until_s {
            break;
        }
    }
    rows
}

/// TASK-3-1b §1 — spawn `t` を 0.25 m 刻みで掃引し、スピンする `t` の集合が
/// 連続帯かまだらか（H-3-1b-D）を見る。**`crates/**/src` の diff はゼロ。**
#[test]
#[ignore = "TASK-3-1b §1 診断専用。src 凍結・表を出すだけで仮説の採否は決めない \
            （Architect の裁定待ち）。"]
fn t_core_ai_diag_grid_spawn_band() {
    let line_world = world_with_line();
    let trajectory = line_world.racing_line().unwrap().trajectory();
    let corridor = line_world.racing_line().unwrap().corridor();
    let envelope = sim_line::PerformanceEnvelope::from_params(&params());
    let track = line_world.track();

    let until_s = 400.0;
    let seed = 1;

    println!(
        "{:>7} {:>6} {:>9} {:>10} {:>9} {:>9} {:>9}",
        "t", "spun", "max|beta|", "worst_out", "worst_s", "1st_brch", "merge_s"
    );
    let steps = 57usize; // (-8.0..=6.0) を 0.25 m 刻み。
    for i in 0..steps {
        let t = -8.0 + 0.25 * i as f64;
        let rows = collect_grid_spawn_transient(seed, Some(t), until_s);
        let summary =
            summarize_grid_spawn_transient("band", &rows, trajectory, corridor, &envelope, track);
        let spun = summary.max_abs_sideslip > SPIN_BETA_RAD;
        println!(
            "{t:+7.2} {:>6} {:>9.4} {:>10.4} {:>9.1} {:>9} {:>9}",
            spun,
            summary.max_abs_sideslip,
            summary.worst_outside,
            summary.worst_outside_s,
            summary
                .first_breach_s
                .map(|s| format!("{s:.1}"))
                .unwrap_or_else(|| "N/A".to_string()),
            summary
                .merge_s
                .map(|s| format!("{s:.1}"))
                .unwrap_or_else(|| "N/A".to_string()),
        );
    }
}

/// TASK-3-1b §2 — ライン上 spawn（合流なし）のまま spawn 弧長だけを
/// `s ∈ {0,10,...,220}` へ動かす。H-3-1b-E（コーナー自体が原因か）の反証条件:
/// spun が 1 件も出ないこと。**`crates/**/src` の diff はゼロ。**
#[test]
#[ignore = "TASK-3-1b §2 診断専用。src 凍結・表を出すだけで仮説の採否は決めない \
            （Architect の裁定待ち）。"]
fn t_core_ai_diag_grid_spawn_line_s() {
    let line_world = world_with_line();
    let trajectory = line_world.racing_line().unwrap().trajectory();
    let corridor = line_world.racing_line().unwrap().corridor();
    let envelope = sim_line::PerformanceEnvelope::from_params(&params());
    let track = line_world.track();

    let until_s = 400.0;
    let seed = 1;

    println!(
        "{:>7} {:>6} {:>9} {:>10} {:>9} {:>9}",
        "spawn_s", "spun", "max|beta|", "worst_out", "worst_s", "1st_brch"
    );
    for i in 0..=22u32 {
        let spawn_s = 10.0 * i as f64;
        let rows = collect_line_spawn_transient_at_s(seed, spawn_s, until_s);
        let summary =
            summarize_grid_spawn_transient("line_s", &rows, trajectory, corridor, &envelope, track);
        let spun = summary.max_abs_sideslip > SPIN_BETA_RAD;
        println!(
            "{spawn_s:7.1} {:>6} {:>9.4} {:>10.4} {:>9.1} {:>9}",
            spun,
            summary.max_abs_sideslip,
            summary.worst_outside,
            summary.worst_outside_s,
            summary
                .first_breach_s
                .map(|s| format!("{s:.1}"))
                .unwrap_or_else(|| "N/A".to_string()),
        );
    }
}

/// TASK-3-1b §3 診断 1 tick 分の生記録。`diag_tick_line` と同じ再現式を用いるが、
/// 契約が要求する列をそのまま構造化して持つ（他の診断の出力形式には影響しない）。
struct Task31bTraceRow {
    tick: u64,
    s: f64,
    v: f64,
    gear: i8,
    t: f64,
    t_target: f64,
    t_err: f64,
    kappa_traj: f64,
    alat_ref: f64,
    alat_actual: f64,
    grip_usage_max: f64,
    beta: f64,
    yaw_rate: f64,
    r_err: f64,
    heading_error: f64,
    d_pp: f64,
    d_ff: f64,
    d_cs: f64,
    d_hd: f64,
    delta_sum: f64,
    saturated: bool,
    gain_scale: f64,
    cs_gate: f64,
    throttle: f64,
    brake: f64,
    steer_out: f64,
    v_target: f64,
    v_cap: f64,
    aim_s: f64,
}

/// [`diag_tick_line`] と同じ `Controller::update` 再現式を使って TASK-3-1b §3 の
/// 1 tick 分を構造化して返す（既存の `ctrl_consts` / `Truth` をそのまま使う。
/// 再現式を新規に書き起こさない）。
fn trace_task31b_tick(
    w: &World,
    stab: Truth,
    wheelbase: f64,
    max_steer: f64,
    tick: u64,
) -> Task31bTraceRow {
    let e = &w.vehicles()[0];
    let (s, t) = (e.coord.s, e.coord.t);
    let track = w.track();
    let traj = w.racing_line().unwrap().trajectory();
    let d = w.driver(VehicleId(0)).unwrap();
    let per = d.perceived();
    let plan = d.plan();
    let corn = d.model().cornering_skill;
    let cur = reconstruct_truth(w);
    let st = e.vehicle.state();

    // delta_pp（`diag_tick_line` と同一の再現式）。
    let he_p = per.heading_error;
    let aim_t = traj.t_at(track.wrap_s(plan.aim_s));
    let lon = plan.lookahead_m.max(1e-3);
    let lat = aim_t - per.t;
    let x_v = he_p.dcos() * lon + he_p.dsin() * lat;
    let y_v = -he_p.dsin() * lon + he_p.dcos() * lat;
    let alpha = y_v.datan2(x_v.max(1e-3));
    let d_pp = (2.0 * wheelbase * alpha.dsin()).datan2(plan.lookahead_m.max(1e-3));

    // delta_ff
    let kappa_traj = traj.curvature_at(per.s);
    let a_lat_demand = per.speed * per.speed * kappa_traj;
    let d_ff = ((wheelbase * kappa_traj).datan() + ctrl_consts::K_UNDERSTEER * a_lat_demand)
        .clamp(-max_steer, max_steer);

    let kappa_stab = traj.curvature_at(track.wrap_s(stab.s));
    let r_err = stab.yaw_rate - stab.speed * kappa_stab;

    // delta_cs
    let beta = stab.sideslip;
    let beta_lim = ctrl_consts::BETA_LIMIT_RAD * (0.8 + (1.2 - 0.8) * corn);
    let beta_lead = beta + ctrl_consts::COUNTERSTEER_LEAD_TAU * r_err;
    let cs_gate = sim_math::smoothstep(
        beta_lim - ctrl_consts::BETA_BLEND_RAD,
        beta_lim + ctrl_consts::BETA_BLEND_RAD,
        beta_lead.abs(),
    );
    let d_cs = -ctrl_consts::K_COUNTERSTEER * cs_gate * (beta_lead - beta_lead.signum() * beta_lim);

    // delta_hd
    let gain_scale = ctrl_consts::loop_gain_scale(stab.speed, wheelbase);
    let d_hd = -ctrl_consts::K_HEADING * gain_scale * stab.heading_error
        - ctrl_consts::K_YAW_DAMP * gain_scale * r_err;

    let delta_sum = d_pp + d_ff + d_cs + d_hd;
    let inp = d.last_input();

    let t_ref = traj.t_at(s);
    let v_cap = w.racing_line().unwrap().speed_profile().v_at(s);
    let grip_usage_max = st
        .wheels
        .iter()
        .fold(0.0_f64, |acc, wh| acc.max(wh.grip_usage));
    let a_lat_actual = cur.speed * cur.yaw_rate.abs();
    let alat_ref = v_cap * v_cap * kappa_traj.abs();

    Task31bTraceRow {
        tick,
        s,
        v: cur.speed,
        gear: st.gear,
        t,
        t_target: plan.t_target,
        t_err: t - t_ref,
        kappa_traj,
        alat_ref,
        alat_actual: a_lat_actual,
        grip_usage_max,
        beta: cur.sideslip,
        yaw_rate: cur.yaw_rate,
        r_err,
        heading_error: cur.heading_error,
        d_pp,
        d_ff,
        d_cs,
        d_hd,
        delta_sum,
        saturated: delta_sum.abs() >= max_steer - 1e-9,
        gain_scale,
        cs_gate,
        throttle: inp.throttle,
        brake: inp.brake,
        steer_out: inp.steer,
        v_target: plan.v_target,
        v_cap,
        aim_s: plan.aim_s,
    }
}

/// spawn から `|beta| > SPIN_BETA_RAD`（初回逸脱の機構）に達するまで、または `until_s`
/// まで、毎 tick [`Task31bTraceRow`] を記録する。
fn run_task31b_trace(spawn_t: Option<f64>, seed: u64, until_s: f64) -> Vec<Task31bTraceRow> {
    let p = params();
    let (wheelbase, max_steer) = (p.dimensions.wheelbase, p.steering.max_steer_angle);
    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    let gt = spawn_t.unwrap_or_else(|| line_t(&world, GRID_S));
    world
        .spawn_with_driver(params(), GRID_S, gt, clean_reference_driver(), rng)
        .unwrap();

    let mut ring: std::collections::VecDeque<Truth> = std::collections::VecDeque::new();
    let mut rows = Vec::new();
    let max_ticks = 6000u64;
    for _ in 0..max_ticks {
        world.step_sim_tick();
        ring.push_back(reconstruct_truth(&world));
        if ring.len() > STAB_DELAY_TICKS + 2 {
            ring.pop_front();
        }
        let stab = *ring
            .get(ring.len().saturating_sub(1 + STAB_DELAY_TICKS))
            .unwrap_or_else(|| ring.front().unwrap());
        let row = trace_task31b_tick(&world, stab, wheelbase, max_steer, world.sim_tick());
        let (beta_now, s_now) = (row.beta, row.s);
        rows.push(row);
        if beta_now.abs() > SPIN_BETA_RAD || s_now >= until_s {
            break;
        }
    }
    rows
}

/// TASK-3-1b §3（本タスクの主目的）— スピンする 2 点（`t=-2.0`/`t=0.0`）と
/// 対照 2 点（`t=-4.0`/`t=+2.0`）の毎 tick 時系列を出す。H-3-1b-A/B/C の反証条件を
/// 判定できる列を含む。**`crates/**/src` の diff はゼロ。**
#[test]
#[ignore = "TASK-3-1b §3 診断専用。src 凍結・表を出すだけで仮説の採否は決めない \
            （Architect の裁定待ち）。"]
fn t_core_ai_diag_grid_spawn_trace() {
    let seed = 1;
    let until_s = 260.0;
    let cases: [(&str, Option<f64>); 4] = [
        ("t=-2.0 (spin)", Some(-2.0)),
        ("t=0.0 (spin, grid)", Some(0.0)),
        ("t=-4.0 (control)", Some(-4.0)),
        ("t=+2.0 (control)", Some(2.0)),
    ];

    for (label, spawn_t) in cases {
        let rows = run_task31b_trace(spawn_t, seed, until_s);
        let last = rows.last().unwrap();
        println!(
            "\n# {label}: {} ticks logged, final s={:.1} max|beta| reached={:.4}",
            rows.len(),
            last.s,
            rows.iter().fold(0.0_f64, |acc, r| acc.max(r.beta.abs())),
        );
        println!(
            "{:>5} {:>6.1} {:>5} {:>3} {:>6} {:>7} {:>7} {:>8} {:>8} {:>8} {:>6} {:>7} {:>7} \
             {:>8} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>4} {:>6} {:>6} {:>5} {:>5} {:>7} {:>6} {:>6} {:>7}",
            "tick", "s", "v", "gr", "t", "t_tgt", "t_err", "k_traj", "alat_rf", "alat_ac", "gripU",
            "beta", "yaw", "r_err", "he", "d_pp", "d_ff", "d_cs", "d_hd", "sum", "sat", "gain",
            "cs_g", "thr", "brk", "steer", "v_tgt", "v_cap", "aim_s",
        );
        for r in &rows {
            println!(
                "{:>5} {:>6.1} {:>5.1} {:>3} {:>6.2} {:>7.2} {:>7.3} {:>8.5} {:>8.3} {:>8.3} \
                 {:>6.3} {:>7.4} {:>7.3} {:>8.4} {:>7.4} {:>7.4} {:>7.4} {:>7.4} {:>7.4} {:>7.4} \
                 {:>4} {:>6.3} {:>6.3} {:>5.2} {:>5.2} {:>7.3} {:>6.1} {:>6.1} {:>7.1}",
                r.tick,
                r.s,
                r.v,
                r.gear,
                r.t,
                r.t_target,
                r.t_err,
                r.kappa_traj,
                r.alat_ref,
                r.alat_actual,
                r.grip_usage_max,
                r.beta,
                r.yaw_rate,
                r.r_err,
                r.heading_error,
                r.d_pp,
                r.d_ff,
                r.d_cs,
                r.d_hd,
                r.delta_sum,
                r.saturated,
                r.gain_scale,
                r.cs_gate,
                r.throttle,
                r.brake,
                r.steer_out,
                r.v_target,
                r.v_cap,
                r.aim_s,
            );
        }
    }
}

/// TASK-3-1b §4 — トラック幾何の確認（新規計算ロジックなし・値の転記用）。
/// `s = 0〜235` が単一のコーナーであること・`s ≈ 220〜240` の曲率段差・
/// `t=0.0` spawn の発散点（`s ≈ 218`）付近で `aim_s` がその段差に載ることを確認する。
#[test]
#[ignore = "TASK-3-1b §4 診断専用。幾何の確認・転記用（新規計算ロジックなし）。"]
fn t_core_ai_diag_grid_spawn_geometry() {
    let w = world_with_line();
    let track = w.track();
    let traj = w.racing_line().unwrap().trajectory();
    let sp = w.racing_line().unwrap().speed_profile();

    println!("# curvature / speed profile (s = 0..260, 10 m step)");
    println!(
        "{:>7} {:>10} {:>8} {:>8}",
        "s", "kappa_traj", "v_cap", "R[m]"
    );
    let mut s = 0.0_f64;
    while s <= 260.0 {
        let k = traj.curvature_at(s);
        let v = sp.v_at(s);
        let r = if k.abs() > 1e-9 {
            1.0 / k.abs()
        } else {
            f64::INFINITY
        };
        println!("{s:7.1} {k:+10.5} {v:8.2} {r:8.1}");
        s += 10.0;
    }
    // 参考: センターライン曲率も併記（基準線と大きく乖離していないことの確認）。
    println!("# centerline curvature (s = 0..260, 10 m step)");
    s = 0.0;
    while s <= 260.0 {
        let k = track.frame_at(s).curvature;
        println!("{s:7.1} {k:+10.5}");
        s += 10.0;
    }

    // t=0.0 spawn の発散点（s≈218.2）付近で aim_s が曲率段差（s≈220〜240）へ
    // 載っているかを確認する（H-3-1b-F）。
    println!("# t=0.0 spawn: aim_s near the divergence point (s in [210, 225])");
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(1), VehicleId(0));
    let mut world = world_with_line();
    world
        .spawn_with_driver(params(), GRID_S, 0.0, clean_reference_driver(), rng)
        .unwrap();
    for _ in 0..6000u64 {
        world.step_sim_tick();
        let s = world.vehicles()[0].coord.s;
        if (210.0..=225.0).contains(&s) {
            let plan = world.driver(VehicleId(0)).unwrap().plan();
            println!(
                "s={s:7.2} aim_s={:7.2} lookahead={:6.2}",
                plan.aim_s, plan.lookahead_m
            );
        }
        if s >= 230.0 {
            break;
        }
    }
}

// =============================================================================================
// TASK-3-1c 診断 — 実グリッド位置（S/F 手前ストレート）でのオフライン spawn 帯マップ
// （診断＋条件付きゲート追加・`crates/**/src` 凍結）
//
// TASK-3-1b の Architect 裁定（`TODO.md`「### TASK-3-1b Architect 裁定」）により、
// K-1（グリッド spawn スピン）を「回帰網固有の負荷条件」へ再分類する方向（案 c）が
// 条件付きで採用された。ただし実グリッド（TASK-3-4 の設計制約で `s≈4019〜4138` の
// S/F 手前ストレート）はコーナー入口（`s=0`）からわずか約 80 m の位置にあり、
// TASK-3-1 実測の合流距離（`merge_s` 40〜79 m）と競合しうるため、無条件では
// 宣言せず本タスクで実測する。**事前宣言した PASS/FAIL 規則に従うだけで、
// 結果を見てから規則を変えてはならない。**
// =============================================================================================

/// TASK-3-1c §0 — S/F 手前ストレート範囲の実測（新規計算ロジックなし・値の転記用）。
/// TASK-3-1 裁定が推定した `s≈4019〜4138`（手前 3972〜4019 は R≈291）を実測で確認する
/// （TASK-3-1b §4 で `s=0〜260` の推定に符号の取り違えがあった前例があるため必ず実測する）。
#[test]
#[ignore = "TASK-3-1c §0 診断専用。幾何の確認・転記用（新規計算ロジックなし）。"]
fn t_core_ai_diag_grid_straight_geometry() {
    let w = world_with_line();
    let track = w.track();
    let traj = w.racing_line().unwrap().trajectory();
    let sp = w.racing_line().unwrap().speed_profile();
    let corridor = w.racing_line().unwrap().corridor();

    println!("# track length = {:.3} m", track.length());
    println!("# straight range check (s = 3950..4138, 10 m step; wraps to 0 at length)");
    println!(
        "{:>7} {:>10} {:>10} {:>8} {:>9} {:>9}",
        "s", "kappa_traj", "kappa_ctr", "v_cap", "white_r", "white_l"
    );
    let mut s = 3950.0_f64;
    while s <= 4138.0 {
        let sw = track.wrap_s(s);
        let k = traj.curvature_at(sw);
        let kc = track.frame_at(sw).curvature;
        let v = sp.v_at(sw);
        let (wr, wl) = corridor.white_bounds(sw);
        println!("{s:7.1} {k:+10.5} {kc:+10.5} {v:8.2} {wr:9.3} {wl:9.3}");
        s += 10.0;
    }
}

/// [`collect_grid_spawn_transient`] の一般化版 — spawn 弧長・spawn 横位置の両方を
/// 指定し、打ち切りを絶対 `s` ではなく**走行距離**（`signed_delta_s` の積算）で行う
/// （TASK-3-1c: spawn 弧長がストレート終端付近だと `s` がトラック終端でラップするため、
/// 絶対 `s` による打ち切り判定が無意味になる）。`crates/**/src` は変更しない。
fn collect_straight_spawn_transient(
    seed: u64,
    spawn_s: f64,
    spawn_t: f64,
    until_dist: f64,
) -> Vec<GridSpawnDiagRow> {
    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    world
        .spawn_with_driver(params(), spawn_s, spawn_t, clean_reference_driver(), rng)
        .unwrap();

    let mut rows = Vec::new();
    let mut prev_s = spawn_s;
    let mut traveled = 0.0_f64;
    let max_ticks = 20_000u64;
    for _ in 0..max_ticks {
        world.step_sim_tick();
        let truth = reconstruct_truth(&world);
        let e = &world.vehicles()[0];
        let s = e.coord.s;
        let t_actual = e.coord.t;
        let speed = e.vehicle.state().forward_speed();
        let t_target = world.driver(VehicleId(0)).unwrap().plan().t_target;
        let track = world.track();
        traveled += track.signed_delta_s(prev_s, s);
        prev_s = s;
        rows.push(GridSpawnDiagRow {
            s,
            t_actual,
            t_target,
            speed,
            sideslip: truth.sideslip,
        });
        if traveled >= until_dist {
            break;
        }
    }
    rows
}

/// TASK-3-1c §1 — 実グリッド領域の 2 次元帯マップ（本タスクの主目的）。
///
/// **事前宣言した判定規則（実行前に固定。結果を見てから変えない）**:
/// PASS 条件 = 全セルで `spun`（`max|β| > SPIN_BETA_RAD`）が 0 件、かつ
/// `worst_out`（`limit_bounds` 超過）が全セルで 0.000 m。1 セルでも満たさなければ
/// FAIL とし、該当セルを列挙して停止する（Scope 3 は実施しない）。
/// **`[-2.75, 0.00]` のような特定の `t` だけを狙い撃ちしない**——各 `spawn_s` の
/// `white_bounds` 内側を 0.25 m 刻みで全掃引する。
#[test]
#[ignore = "TASK-3-1c §1 診断専用。src 凍結・事前宣言した PASS/FAIL 規則に従うのみ \
            （Architect の裁定待ち）。壁時計が長い（12 spawn_s × white_bounds 幅 \
            / 0.25 m 刻み × 1200 m 走行）。"]
fn t_core_ai_diag_grid_straight_band() {
    let line_world = world_with_line();
    let trajectory = line_world.racing_line().unwrap().trajectory();
    let corridor = line_world.racing_line().unwrap().corridor();
    let envelope = sim_line::PerformanceEnvelope::from_params(&params());
    let track = line_world.track();

    let seed = 1;
    let until_dist = 1200.0;
    let t_step = 0.25;

    // TASK-3-1 裁定の推定（`s≈4019〜4138`）に基づく実グリッド領域。§0 の実測で
    // 範囲が異なると分かった場合はここを実測値に合わせて更新すること。
    let spawn_ss: [f64; 12] = [
        4020.0, 4030.0, 4040.0, 4050.0, 4060.0, 4070.0, 4080.0, 4090.0, 4100.0, 4110.0, 4120.0,
        4130.0,
    ];

    println!(
        "{:>8} {:>7} {:>8} {:>8} {:>6} {:>9} {:>10} {:>9} {:>9}",
        "spawn_s", "t", "t_ref", "trk_err", "spun", "max|beta|", "worst_out", "1st_brch", "merge_s"
    );

    let mut fail_rows: Vec<String> = Vec::new();
    let mut cell_count = 0usize;

    for &spawn_s in &spawn_ss {
        let sw = track.wrap_s(spawn_s);
        let t_ref = trajectory.t_at(sw);
        let (wr, wl) = corridor.white_bounds(sw);
        let mut t = wr;
        while t <= wl + 1e-9 {
            let rows = collect_straight_spawn_transient(seed, spawn_s, t, until_dist);
            let summary = summarize_grid_spawn_transient(
                "straight", &rows, trajectory, corridor, &envelope, track,
            );
            let spun = summary.max_abs_sideslip > SPIN_BETA_RAD;
            let track_err = t - t_ref;
            cell_count += 1;
            println!(
                "{spawn_s:8.1} {t:+7.2} {t_ref:+8.3} {track_err:+8.3} {:>6} {:>9.4} {:>10.4} \
                 {:>9} {:>9}",
                spun,
                summary.max_abs_sideslip,
                summary.worst_outside,
                summary
                    .first_breach_s
                    .map(|s| format!("{s:.1}"))
                    .unwrap_or_else(|| "N/A".to_string()),
                summary
                    .merge_s
                    .map(|s| format!("{s:.1}"))
                    .unwrap_or_else(|| "N/A".to_string()),
            );
            if spun || summary.worst_outside > 0.0 {
                fail_rows.push(format!(
                    "spawn_s={spawn_s:.1} spawn_t={t:+.2} track_err={track_err:+.3} \
                     spun={spun} max|beta|={:.4} worst_out={:.4} at s={:.1}",
                    summary.max_abs_sideslip, summary.worst_outside, summary.worst_outside_s,
                ));
            }
            t += t_step;
        }
    }

    println!(
        "\n# TASK-3-1c §1: {cell_count} cells, {} FAIL. Verdict: {}",
        fail_rows.len(),
        if fail_rows.is_empty() { "PASS" } else { "FAIL" }
    );
    if !fail_rows.is_empty() {
        println!("# FAIL cells:");
        for r in &fail_rows {
            println!("#   {r}");
        }
    }
}

// =============================================================================================
// TASK-3-1d 診断 — 横方向収束の実現可能性上限の同定（診断のみ・`crates/**/src` 凍結）
//
// TASK-3-1c の FAIL を受けた Architect 再裁定（`TODO.md`「### TASK-3-1c Architect 裁定」）
// により、「Pure Pursuit の指令横加速度が実現可能な横グリップを超えることが K-1-A の
// 単一 trigger である」という仮説（導出であり実測ではない）を反証可能な定量述語で
// 判定する。**本節は述語を評価するだけで、採否・設計判断はしない。**
// =============================================================================================

/// TASK-3-1d §2 — `e_crit(v)` 設計曲線（新規計算ロジックなし・値の転記用）。
/// `L_a(v) = clamp(3.0+0.45v, 5, 45)`・`a_lat_avail(v) = envelope.max_lat_accel(v,0,1,1)`・
/// `e_crit(v) = 0.95·a_lat_avail(v)·L_a(v)² / (2v²)`。TASK-3-4 のグリッド横オフセット
/// 上限の根拠に使う。
#[test]
#[ignore = "TASK-3-1d §2 診断専用。設計曲線の確認・転記用。"]
fn t_core_ai_diag_merge_ecrit_curve() {
    let envelope = sim_line::PerformanceEnvelope::from_params(&params());
    println!(
        "{:>6} {:>8} {:>10} {:>9}",
        "v", "L_a[m]", "a_lat_avail", "e_crit[m]"
    );
    let mut v = 10.0_f64;
    while v <= 70.0 {
        let l_a = (3.0 + 0.45 * v).clamp(5.0, 45.0);
        let a_lat_avail = envelope.max_lat_accel(v, 0.0, 1.0, 1.0);
        let e_crit = 0.95 * a_lat_avail * l_a * l_a / (2.0 * v * v);
        println!("{v:6.1} {l_a:8.3} {a_lat_avail:10.4} {e_crit:9.4}");
        v += 10.0;
    }
}

/// [`t_core_ai_diag_merge_feasibility`] 用の 1 tick 分の生記録。
struct MergeFeasRow {
    s: f64,
    t_actual: f64,
    speed: f64,
    /// `e = perceived.t − trajectory.t_at(perceived.s)`（Pure Pursuit が実際に見る誤差）。
    e: f64,
    /// `R = a_lat_cmd / (0.95 · a_lat_avail)`。
    r_ratio: f64,
    a_lat_cmd: f64,
    grip_usage_max: f64,
    beta: f64,
}

/// spawn から「発散（`|β|>SPIN_BETA_RAD`）または合流完了（`|e|<0.25 m`）」または
/// 走行距離 `until_dist` に達するまで、毎 tick `controller.rs::update` の
/// 1-1〜1-3（Pure Pursuit の `delta_pp` 生成）を**逐語複製**して `κ_cmd`/`R` を求める。
/// **`src` は読むだけで触らない。式は `controller.rs:249-273` と 1 文字も変えない
/// （唯一の違いは `κ_cmd = 2·sinα/chord` を明示的に取り出す点——`delta_pp` 自体は
/// 使わない）。**
fn collect_merge_feasibility(
    seed: u64,
    spawn_s: f64,
    spawn_t: f64,
    until_dist: f64,
    envelope: &sim_line::PerformanceEnvelope,
) -> Vec<MergeFeasRow> {
    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    world
        .spawn_with_driver(params(), spawn_s, spawn_t, clean_reference_driver(), rng)
        .unwrap();
    let wheelbase = params().dimensions.wheelbase;

    let mut rows = Vec::new();
    let mut prev_s = spawn_s;
    let mut traveled = 0.0_f64;
    let max_ticks = 20_000u64;
    for _ in 0..max_ticks {
        world.step_sim_tick();
        let truth = reconstruct_truth(&world);
        let e_entry = &world.vehicles()[0];
        let s = e_entry.coord.s;
        let t_actual = e_entry.coord.t;
        let speed = e_entry.vehicle.state().forward_speed();
        let track = world.track();
        traveled += track.signed_delta_s(prev_s, s);
        prev_s = s;

        let d = world.driver(VehicleId(0)).unwrap();
        let per = d.perceived();
        let plan = d.plan();
        let traj = world.racing_line().unwrap().trajectory();

        // --- controller.rs:249-273 の逐語複製（1-1〜1-3。κ_cmd を明示的に取り出す）。
        let he = per.heading_error;
        let aim_s = track.wrap_s(plan.aim_s);
        let veh_frame = track.frame_at(per.s);
        let veh_pos = veh_frame.position + veh_frame.lateral * per.t;
        let track_tan_yaw = (-veh_frame.tangent.z).datan2(veh_frame.tangent.x);
        let traj_heading = traj.heading_offset_at(per.s);
        let veh_yaw = track_tan_yaw + traj_heading + he;
        let forward_v = sim_math::Vec3::new(veh_yaw.dcos(), 0.0, -veh_yaw.dsin());
        let left_v = sim_math::Vec3::new(-veh_yaw.dsin(), 0.0, -veh_yaw.dcos());
        let aim_world = traj.world_at(aim_s, track);
        let diff = aim_world - veh_pos;
        let x_v = diff.dot(forward_v);
        let y_v = diff.dot(left_v);
        let alpha = y_v.datan2(x_v.max(1e-3));
        let chord = (x_v * x_v + y_v * y_v).sqrt().max(1e-3);
        let kappa_cmd = 2.0 * alpha.dsin() / chord;
        let _ = wheelbase; // `delta_pp` 自体は使わない（κ_cmd のみ必要）ため未使用警告を抑止。

        let e = per.t - traj.t_at(per.s);
        let a_lat_cmd = per.speed * per.speed * kappa_cmd;
        let a_lat_avail = envelope.max_lat_accel(speed, 0.0, 1.0, kappa_cmd.signum());
        let r_ratio = a_lat_cmd.abs() / (0.95 * a_lat_avail);

        let st = e_entry.vehicle.state();
        let grip_usage_max = st
            .wheels
            .iter()
            .fold(0.0_f64, |acc, wh| acc.max(wh.grip_usage));

        rows.push(MergeFeasRow {
            s,
            t_actual,
            speed,
            e,
            r_ratio,
            a_lat_cmd,
            grip_usage_max,
            beta: truth.sideslip,
        });

        if truth.sideslip.abs() > SPIN_BETA_RAD || e.abs() < 0.25 || traveled >= until_dist {
            break;
        }
    }
    rows
}

/// TASK-3-1d §1 — 実現可能性 `R` の帯マップ（本タスクの主目的）。
///
/// **事前登録した仮説（実行前に固定。結果を見てから変更しない）**:
/// - H-3-1d-A（本命）: 単一閾値 `θ ∈ [0.8, 1.2]` で spun/clean を誤判別 5% 以下で
///   分離できる。全域探索でも誤判別最小が 15% を超えれば H-3-1d-A は棄却。
/// - H-3-1d-B（支持証拠）: `v>=50` の全 tick で `a_lat_cmd/|e|` の中央値が
///   `[6.0, 11.0] s^-2` に入る。
/// - H-3-1d-C（観察のみ）: 帯中心の符号と `sign(kappa_traj(spawn_s))` の関係を表にする
///   （説明はしない。事実の列挙のみ）。
#[test]
#[ignore = "TASK-3-1d §1 診断専用。src 凍結・事前登録述語を評価するのみ \
            （Architect の裁定待ち）。"]
fn t_core_ai_diag_merge_feasibility() {
    let line_world = world_with_line();
    let trajectory = line_world.racing_line().unwrap().trajectory();
    let corridor = line_world.racing_line().unwrap().corridor();
    let envelope = sim_line::PerformanceEnvelope::from_params(&params());
    let track = line_world.track();

    let seed = 1;
    let until_dist = 1200.0;
    let t_step = 0.25;
    let spawn_ss: [f64; 4] = [4020.0, 4060.0, 4100.0, 4130.0];

    #[allow(dead_code)]
    struct CellSummary {
        spawn_s: f64,
        spawn_t: f64,
        e0: f64,
        r_max: f64,
        /// 出力表示のみに使う（表示時点で消費済み・以後の判定では読まない）。
        r_max_s: f64,
        v_at_r_max: f64,
        spun: bool,
        max_beta: f64,
        worst_out: f64,
        first_breach_s: Option<f64>,
        merge_dist: Option<f64>,
    }

    let mut cells: Vec<CellSummary> = Vec::new();
    // H-3-1d-B 用に全セル・全 tick の (v, a_lat_cmd, e) を集める。
    let mut ratio_hi_v: Vec<f64> = Vec::new();

    println!(
        "{:>8} {:>7} {:>8} {:>8} {:>8} {:>6} {:>6} {:>9} {:>10} {:>9} {:>9}",
        "spawn_s",
        "t",
        "e0",
        "R_max",
        "R_max_s",
        "v@Rmx",
        "spun",
        "max|beta|",
        "worst_out",
        "1st_brch",
        "merge_d"
    );

    for &spawn_s in &spawn_ss {
        let sw = track.wrap_s(spawn_s);
        let (wr, wl) = corridor.white_bounds(sw);
        let mut t = wr;
        while t <= wl + 1e-9 {
            let rows = collect_merge_feasibility(seed, spawn_s, t, until_dist, &envelope);
            let e0 = rows.first().map(|r| r.e).unwrap_or(0.0);

            let mut r_max = 0.0_f64;
            let mut r_max_s = 0.0_f64;
            let mut v_at_r_max = 0.0_f64;
            let mut max_beta = 0.0_f64;
            let mut worst_out = 0.0_f64;
            let mut worst_out_s = 0.0_f64;
            let mut first_breach_s = None;
            let mut traveled = 0.0_f64;
            let mut prev_s = spawn_s;
            for r in &rows {
                if r.r_ratio > r_max {
                    r_max = r.r_ratio;
                    r_max_s = r.s;
                    v_at_r_max = r.speed;
                }
                if r.beta.abs() > max_beta {
                    max_beta = r.beta.abs();
                }
                let (t_right, t_left) = corridor.limit_bounds(r.s);
                let outside = (t_right - r.t_actual).max(r.t_actual - t_left).max(0.0);
                if outside > 0.0 && first_breach_s.is_none() {
                    first_breach_s = Some(r.s);
                }
                if outside > worst_out {
                    worst_out = outside;
                    worst_out_s = r.s;
                }
                traveled += track.signed_delta_s(prev_s, r.s);
                prev_s = r.s;
                if r.speed >= 50.0 && r.e.abs() > 1e-3 {
                    ratio_hi_v.push(r.a_lat_cmd.abs() / r.e.abs());
                }
            }
            let spun = max_beta > SPIN_BETA_RAD;
            let merge_dist = if !spun && rows.last().map(|r| r.e.abs() < 0.25).unwrap_or(false) {
                Some(traveled)
            } else {
                None
            };

            println!(
                "{spawn_s:8.1} {t:+7.2} {e0:+8.3} {r_max:8.3} {r_max_s:8.1} {v_at_r_max:6.1} \
                 {:>6} {max_beta:9.4} {worst_out:10.4} {:>9} {:>9}",
                spun,
                first_breach_s
                    .map(|s| format!("{s:.1}"))
                    .unwrap_or_else(|| "N/A".to_string()),
                merge_dist
                    .map(|d| format!("{d:.1}"))
                    .unwrap_or_else(|| "N/A".to_string()),
            );
            let _ = worst_out_s;

            cells.push(CellSummary {
                spawn_s,
                spawn_t: t,
                e0,
                r_max,
                r_max_s,
                v_at_r_max,
                spun,
                max_beta,
                worst_out,
                first_breach_s,
                merge_dist,
            });
            t += t_step;
        }
    }

    // --- H-3-1d-A: 閾値 θ を 0.05 刻みで走査し、誤判別率が最小になる点を探す。
    let mut best_theta = 0.0_f64;
    let mut best_miss = f64::INFINITY;
    let mut best_in_range_theta = 0.0_f64;
    let mut best_in_range_miss = f64::INFINITY;
    let mut theta = 0.05_f64;
    while theta <= 5.0 {
        let miss = cells.iter().filter(|c| (c.r_max > theta) != c.spun).count() as f64
            / cells.len() as f64;
        if miss < best_miss {
            best_miss = miss;
            best_theta = theta;
        }
        if (0.8..=1.2).contains(&theta) && miss < best_in_range_miss {
            best_in_range_miss = miss;
            best_in_range_theta = theta;
        }
        theta += 0.05;
    }
    println!(
        "\n# H-3-1d-A: best theta (all range) = {best_theta:.2} (misclass {:.1}%), \
         best theta in [0.8,1.2] = {best_in_range_theta:.2} (misclass {:.1}%). \
         Verdict: {}",
        best_miss * 100.0,
        best_in_range_miss * 100.0,
        if best_in_range_miss <= 0.05 {
            "SUPPORTED (in-range separator found)"
        } else if best_miss > 0.15 {
            "REFUTED (no separator anywhere)"
        } else {
            "INCONCLUSIVE (separator exists but outside [0.8,1.2])"
        }
    );

    // --- H-3-1d-B: v>=50 の全 tick で a_lat_cmd/|e| の中央値。
    ratio_hi_v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = if ratio_hi_v.is_empty() {
        f64::NAN
    } else {
        ratio_hi_v[ratio_hi_v.len() / 2]
    };
    println!(
        "# H-3-1d-B: median(a_lat_cmd/|e|) for v>=50 = {median:.3} s^-2 (n={}). Verdict: {}",
        ratio_hi_v.len(),
        if (6.0..=11.0).contains(&median) {
            "SUPPORTED"
        } else {
            "REFUTED"
        }
    );

    // --- H-3-1d-C: 帯中心の符号と sign(kappa_traj(spawn_s)) の関係（観察のみ）。
    println!("\n# H-3-1d-C (observation only, no interpretation):");
    println!(
        "{:>8} {:>10} {:>10} {:>10} {:>8}",
        "spawn_s", "kappa_traj", "band_ctr", "sign_match", "n_clean"
    );
    for &spawn_s in &spawn_ss {
        let clean: Vec<&CellSummary> = cells
            .iter()
            .filter(|c| c.spawn_s == spawn_s && !c.spun)
            .collect();
        if clean.is_empty() {
            continue;
        }
        let e_min = clean.iter().map(|c| c.e0).fold(f64::INFINITY, f64::min);
        let e_max = clean.iter().map(|c| c.e0).fold(f64::NEG_INFINITY, f64::max);
        let band_ctr = 0.5 * (e_min + e_max);
        let kappa_traj = trajectory.curvature_at(track.wrap_s(spawn_s));
        let sign_match = band_ctr.signum() == kappa_traj.signum();
        println!(
            "{spawn_s:8.1} {kappa_traj:+10.5} {band_ctr:+10.3} {:>10} {:>8}",
            sign_match,
            clean.len(),
        );
    }

    // --- 代表 4 セルの全 tick 生ログ（境界付近の clean 2 / spun 2）。
    println!("\n# Representative full traces (boundary cells, clean 2 / spun 2):");
    for &spawn_s in &[spawn_ss[0], spawn_ss[3]] {
        let mut same_s: Vec<&CellSummary> = cells.iter().filter(|c| c.spawn_s == spawn_s).collect();
        same_s.sort_by(|a, b| a.spawn_t.partial_cmp(&b.spawn_t).unwrap());
        let clean_edge = same_s
            .iter()
            .filter(|c| !c.spun)
            .max_by(|a, b| a.e0.abs().partial_cmp(&b.e0.abs()).unwrap());
        let spun_edge = same_s
            .iter()
            .filter(|c| c.spun)
            .min_by(|a, b| a.e0.abs().partial_cmp(&b.e0.abs()).unwrap());
        for label_cell in [("clean_edge", clean_edge), ("spun_edge", spun_edge)] {
            if let (label, Some(c)) = label_cell {
                println!(
                    "\n## spawn_s={:.1} spawn_t={:+.2} ({label}, e0={:+.3}, spun={})",
                    c.spawn_s, c.spawn_t, c.e0, c.spun
                );
                let rows =
                    collect_merge_feasibility(seed, c.spawn_s, c.spawn_t, until_dist, &envelope);
                println!(
                    "{:>6} {:>7} {:>7} {:>8} {:>8} {:>8} {:>7} {:>7}",
                    "tick", "s", "v", "e", "a_lat_cmd", "R", "gripU", "beta"
                );
                for (i, r) in rows.iter().enumerate() {
                    println!(
                        "{:>6} {:>7.1} {:>7.1} {:>8.3} {:>8.3} {:>8.3} {:>7.3} {:>7.4}",
                        i + 1,
                        r.s,
                        r.speed,
                        r.e,
                        r.a_lat_cmd,
                        r.r_ratio,
                        r.grip_usage_max,
                        r.beta,
                    );
                }
            }
        }
    }
}

// =============================================================================================
// TASK-3-1f 診断 — K-1-A 破綻機構の直接観測（**最終診断**・診断のみ・`crates/**/src` 凍結）
//
// TASK-3-1d の判定は Architect 裁定（`TODO.md`「### TASK-3-1d Architect 裁定」）により
// VOID とされた——「合流完了 = `|e|<0.25 m` に初到達」という窓の打ち切り条件が
// 収束ではなく交差を検出しており、TASK-3-1c の失敗 91 件中 81 件（89%）がこの窓の
// 外で起きていた。本節は仮説駆動の述語評価をやめ、破綻過程を打ち切りなしで直接
// 記述する。**事前登録した述語は無い（記述的診断）。Sonnet は機構の命名・採否・
// 設計判断をしない。**
// =============================================================================================

/// TASK-3-1f Part 1 — 破綻位置はトラック固定か、発進からの経過に固定か。
/// 既存の `collect_straight_spawn_transient` / `summarize_grid_spawn_transient`
/// （TASK-3-1c が使ったものと同一）を条件を変えずに再利用し、集計だけを追加する。
#[test]
#[ignore = "TASK-3-1f Part 1 診断専用。既存データの集計のみ（事前登録した述語は無い）。"]
fn t_core_ai_diag_grid_breach_stats() {
    let line_world = world_with_line();
    let trajectory = line_world.racing_line().unwrap().trajectory();
    let corridor = line_world.racing_line().unwrap().corridor();
    let envelope = sim_line::PerformanceEnvelope::from_params(&params());
    let track = line_world.track();

    let seed = 1;
    let until_dist = 1200.0;
    let t_step = 0.25;
    // TASK-3-1c と同一の 12 点。
    let spawn_ss: [f64; 12] = [
        4020.0, 4030.0, 4040.0, 4050.0, 4060.0, 4070.0, 4080.0, 4090.0, 4100.0, 4110.0, 4120.0,
        4130.0,
    ];
    // TASK-3-1d が使った 4 点の部分集合（項目 4 で使う）。
    let subset_ss: [f64; 4] = [4020.0, 4060.0, 4100.0, 4130.0];

    #[derive(Clone, Copy)]
    struct Cell {
        spawn_s: f64,
        spun: bool,
        first_breach_s: Option<f64>,
        merge_s: Option<f64>,
    }

    let mut cells: Vec<Cell> = Vec::new();
    for &spawn_s in &spawn_ss {
        let sw = track.wrap_s(spawn_s);
        let (wr, wl) = corridor.white_bounds(sw);
        let mut t = wr;
        while t <= wl + 1e-9 {
            let rows = collect_straight_spawn_transient(seed, spawn_s, t, until_dist);
            let summary = summarize_grid_spawn_transient(
                "stats", &rows, trajectory, corridor, &envelope, track,
            );
            cells.push(Cell {
                spawn_s,
                spun: summary.max_abs_sideslip > SPIN_BETA_RAD,
                first_breach_s: summary.first_breach_s,
                merge_s: summary.merge_s,
            });
            t += t_step;
        }
    }

    let failed: Vec<Cell> = cells.iter().filter(|c| c.spun).copied().collect();
    println!(
        "# TASK-3-1f Part 1: {} FAIL cells out of {} total",
        failed.len(),
        cells.len()
    );

    // --- 1. first_breach_s のヒストグラム（10 m ビン・spawn_s 別）。
    println!("\n## 1. Histogram: first_breach_s (10 m bins), by spawn_s");
    for &spawn_s in &spawn_ss {
        let bs: Vec<f64> = failed
            .iter()
            .filter(|c| c.spawn_s == spawn_s)
            .filter_map(|c| c.first_breach_s)
            .collect();
        if bs.is_empty() {
            continue;
        }
        let mut bins: std::collections::BTreeMap<i64, usize> = std::collections::BTreeMap::new();
        for b in &bs {
            *bins.entry((b / 10.0).floor() as i64).or_insert(0) += 1;
        }
        println!("spawn_s={spawn_s:.1} (n={}):", bs.len());
        for (bin, count) in bins {
            let lo = bin as f64 * 10.0;
            println!("  s in [{lo:.0},{:.0}) : {count}", lo + 10.0);
        }
    }

    // --- 2. d_breach = signed_delta_s(spawn_s, first_breach_s) のヒストグラム
    //        （5 m ビン・全セルと spawn_s 別）。絶対 s 比較はしない。
    println!("\n## 2. d_breach = signed_delta_s(spawn_s, first_breach_s), by spawn_s");
    let mut all_d: Vec<f64> = Vec::new();
    for &spawn_s in &spawn_ss {
        let ds: Vec<f64> = failed
            .iter()
            .filter(|c| c.spawn_s == spawn_s)
            .filter_map(|c| c.first_breach_s.map(|b| track.signed_delta_s(spawn_s, b)))
            .collect();
        if ds.is_empty() {
            continue;
        }
        all_d.extend(ds.iter().copied());
        let mean = ds.iter().sum::<f64>() / ds.len() as f64;
        let var = ds.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / ds.len() as f64;
        let lo = ds.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = ds.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        println!(
            "spawn_s={spawn_s:.1}: n={} mean={:.1} sd={:.1} min={:.1} max={:.1}",
            ds.len(),
            mean,
            var.sqrt(),
            lo,
            hi
        );
    }
    if !all_d.is_empty() {
        let mean = all_d.iter().sum::<f64>() / all_d.len() as f64;
        let var = all_d.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / all_d.len() as f64;
        println!(
            "overall: n={} mean={:.1} sd={:.1} min={:.1} max={:.1}",
            all_d.len(),
            mean,
            var.sqrt(),
            all_d.iter().copied().fold(f64::INFINITY, f64::min),
            all_d.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        );
    }

    // --- 3. merge_s と first_breach_s の前後関係（全 FAIL セル）。
    let mut merge_before = 0usize;
    let mut breach_before = 0usize;
    let mut merge_na = 0usize;
    for c in &failed {
        match (c.merge_s, c.first_breach_s) {
            (Some(m), Some(b)) => {
                if m < b {
                    merge_before += 1;
                } else {
                    breach_before += 1;
                }
            }
            (None, Some(_)) => merge_na += 1,
            _ => {}
        }
    }
    println!(
        "\n## 3. Classification (all {} FAIL cells): merge<breach={merge_before} \
         breach<merge={breach_before} merge=N/A={merge_na}",
        failed.len(),
    );

    // --- 4. 項目 3 を TASK-3-1d が使った 4 点の部分集合に限定して再掲。
    let failed_subset: Vec<Cell> = failed
        .iter()
        .filter(|c| subset_ss.contains(&c.spawn_s))
        .copied()
        .collect();
    let mut m2 = 0usize;
    let mut b2 = 0usize;
    let mut na2 = 0usize;
    for c in &failed_subset {
        match (c.merge_s, c.first_breach_s) {
            (Some(m), Some(b)) => {
                if m < b {
                    m2 += 1;
                } else {
                    b2 += 1;
                }
            }
            (None, Some(_)) => na2 += 1,
            _ => {}
        }
    }
    println!(
        "## 4. Classification restricted to TASK-3-1d's 4-spawn_s subset (n={}): \
         merge<breach={m2} breach<merge={b2} merge=N/A={na2}",
        failed_subset.len(),
    );
}

/// TASK-3-1f Part 2 用の 1 tick 分の生記録（打ち切りなし）。
struct BreachTraceRow {
    tick: u64,
    s: f64,
    d_from_spawn: f64,
    v: f64,
    e: f64,
    he: f64,
    beta: f64,
    yaw_rate: f64,
    r_err: f64,
    kappa_traj: f64,
    kappa_stab: f64,
    l_a: f64,
    aim_s: f64,
    alpha: f64,
    chord: f64,
    kappa_cmd: f64,
    a_lat_cmd: f64,
    a_lat_avail: f64,
    r_ratio: f64,
    delta_pp: f64,
    delta_ff: f64,
    delta_cs: f64,
    delta_hd: f64,
    gain_scale: f64,
    gain_clamped: bool,
    delta_target: f64,
    steer_raw: f64,
    steer_out: f64,
    rate_limit_active: bool,
    throttle: f64,
    brake: f64,
    gear: i8,
    grip_usage: [f64; 4],
    outside: f64,
}

/// spawn から `|β|>SPIN_BETA_RAD` に達するまで、または走行距離 `until_dist` まで
/// **打ち切りなし**で全 tick を記録する。`delta_pp` は TASK-3-1d が作った複製
/// （`controller.rs:249-273` の逐語複製）と同じ式を使う。`delta_ff`/`delta_cs`/
/// `delta_hd`/`gain_scale` は `ctrl_consts`（`controller.rs:23-139` と 1 行ずつ
/// 突き合わせ済み・定数値・式ともに完全一致を確認済み）を使う。
fn run_breach_trace(
    seed: u64,
    spawn_s: f64,
    spawn_t: f64,
    until_dist: f64,
    envelope: &sim_line::PerformanceEnvelope,
) -> Vec<BreachTraceRow> {
    let p = params();
    let wheelbase = p.dimensions.wheelbase;
    let max_steer = p.steering.max_steer_angle;

    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    world
        .spawn_with_driver(params(), spawn_s, spawn_t, clean_reference_driver(), rng)
        .unwrap();

    let mut ring: std::collections::VecDeque<Truth> = std::collections::VecDeque::new();
    let mut rows = Vec::new();
    let mut prev_s = spawn_s;
    let mut traveled = 0.0_f64;
    let mut prev_steer_raw = 0.0_f64;
    let max_ticks = 20_000u64;
    for _ in 0..max_ticks {
        world.step_sim_tick();
        let truth = reconstruct_truth(&world);
        ring.push_back(truth);
        if ring.len() > STAB_DELAY_TICKS + 2 {
            ring.pop_front();
        }
        let stab = *ring
            .get(ring.len().saturating_sub(1 + STAB_DELAY_TICKS))
            .unwrap_or_else(|| ring.front().unwrap());

        let e_entry = &world.vehicles()[0];
        let s = e_entry.coord.s;
        let t_actual = e_entry.coord.t;
        let speed = e_entry.vehicle.state().forward_speed();
        let track = world.track();
        traveled += track.signed_delta_s(prev_s, s);
        prev_s = s;

        let d = world.driver(VehicleId(0)).unwrap();
        let per = d.perceived();
        let plan = d.plan();
        let corn = d.model().cornering_skill;
        let precision = d.model().precision();
        let traj = world.racing_line().unwrap().trajectory();

        // --- delta_pp（controller.rs:249-273 の逐語複製。TASK-3-1d と同一）。
        let he = per.heading_error;
        let aim_s = track.wrap_s(plan.aim_s);
        let veh_frame = track.frame_at(per.s);
        let veh_pos = veh_frame.position + veh_frame.lateral * per.t;
        let track_tan_yaw = (-veh_frame.tangent.z).datan2(veh_frame.tangent.x);
        let traj_heading = traj.heading_offset_at(per.s);
        let veh_yaw = track_tan_yaw + traj_heading + he;
        let forward_v = sim_math::Vec3::new(veh_yaw.dcos(), 0.0, -veh_yaw.dsin());
        let left_v = sim_math::Vec3::new(-veh_yaw.dsin(), 0.0, -veh_yaw.dcos());
        let aim_world = traj.world_at(aim_s, track);
        let diff = aim_world - veh_pos;
        let x_v = diff.dot(forward_v);
        let y_v = diff.dot(left_v);
        let alpha = y_v.datan2(x_v.max(1e-3));
        let chord = (x_v * x_v + y_v * y_v).sqrt().max(1e-3);
        let kappa_cmd = 2.0 * alpha.dsin() / chord;
        let delta_pp = (2.0 * wheelbase * alpha.dsin()).datan2(chord);

        // --- delta_ff（controller.rs:288-294）。
        let kappa_traj = traj.curvature_at(per.s);
        let a_lat_demand = per.speed * per.speed * kappa_traj;
        let delta_ff = sim_math::clamp(
            ctrl_consts::K_UNDERSTEER * a_lat_demand,
            -max_steer,
            max_steer,
        );

        // --- desired yaw rate / r_err（controller.rs:304-308）。
        let kappa_stab = traj.curvature_at(stab.s);
        let desired_yaw_rate = stab.speed * kappa_stab;
        let r_err = stab.yaw_rate - desired_yaw_rate;

        // --- delta_cs（controller.rs:310-325）。
        let beta = stab.sideslip;
        let beta_lim = ctrl_consts::BETA_LIMIT_RAD * sim_math::lerp(0.8, 1.2, corn);
        let beta_lead = beta + ctrl_consts::COUNTERSTEER_LEAD_TAU * r_err;
        let cs_gate = sim_math::smoothstep(
            beta_lim - ctrl_consts::BETA_BLEND_RAD,
            beta_lim + ctrl_consts::BETA_BLEND_RAD,
            beta_lead.abs(),
        );
        let delta_cs =
            -ctrl_consts::K_COUNTERSTEER * cs_gate * (beta_lead - beta_lead.signum() * beta_lim);

        // --- delta_hd（controller.rs:331-337）。
        let gain_scale = ctrl_consts::loop_gain_scale(stab.speed, wheelbase);
        let gain_clamped = gain_scale >= ctrl_consts::GAIN_SCHED_SCALE_MAX - 1e-9
            || gain_scale <= ctrl_consts::GAIN_SCHED_SCALE_MIN + 1e-9;
        let delta_hd = -ctrl_consts::K_HEADING * gain_scale * stab.heading_error
            - ctrl_consts::K_YAW_DAMP * gain_scale * r_err;

        // --- 合成（controller.rs:339-341。`clean_reference_driver` は
        //     `error_rate=0.0` なので `mistake_steer_bias` は恒常的に 0）。
        let delta_target = delta_pp + delta_ff + delta_cs + delta_hd;
        // `consistency=1.0` なので `steer_noise` は恒常的に 0（controller.rs:344-347）。
        let steer_raw = sim_math::clamp(-delta_target / max_steer, -1.0, 1.0);
        let max_steer_rate = sim_math::lerp(2.5, 6.0, precision);
        let rate_limit_active = (steer_raw - prev_steer_raw).abs() > max_steer_rate * SIM_DT;
        prev_steer_raw = steer_raw;

        let inp = d.last_input();
        let a_lat_cmd = per.speed * per.speed * kappa_cmd;
        let a_lat_avail = envelope.max_lat_accel(speed, 0.0, 1.0, kappa_cmd.signum());
        let r_ratio = a_lat_cmd.abs() / (0.95 * a_lat_avail);

        let st = e_entry.vehicle.state();
        let grip_usage = [
            st.wheels[0].grip_usage,
            st.wheels[1].grip_usage,
            st.wheels[2].grip_usage,
            st.wheels[3].grip_usage,
        ];
        let (t_right, t_left) = world.racing_line().unwrap().corridor().limit_bounds(s);
        let outside = (t_right - t_actual).max(t_actual - t_left).max(0.0);

        rows.push(BreachTraceRow {
            tick: world.sim_tick(),
            s,
            d_from_spawn: traveled,
            v: speed,
            e: per.t - traj.t_at(per.s),
            he,
            beta: truth.sideslip,
            yaw_rate: truth.yaw_rate,
            r_err,
            kappa_traj,
            kappa_stab,
            l_a: plan.lookahead_m,
            aim_s,
            alpha,
            chord,
            kappa_cmd,
            a_lat_cmd,
            a_lat_avail,
            r_ratio,
            delta_pp,
            delta_ff,
            delta_cs,
            delta_hd,
            gain_scale,
            gain_clamped,
            delta_target,
            steer_raw,
            steer_out: inp.steer,
            rate_limit_active,
            throttle: inp.throttle,
            brake: inp.brake,
            gear: st.gear,
            grip_usage,
            outside,
        });

        if truth.sideslip.abs() > SPIN_BETA_RAD || traveled >= until_dist {
            break;
        }
    }
    rows
}

/// 指定 `spawn_s` で `t` を `from` から `step` 刻みに動かし、`max_steps` 以内で
/// 最初に見つかった spun（`true`）/ clean（`false`）セルの `t` を返す。
/// TASK-3-1f Part 2 の代表セル選定にのみ使う（本番判定には使わない）。
#[allow(clippy::too_many_arguments)]
fn find_cell_with_spun(
    seed: u64,
    spawn_s: f64,
    from: f64,
    step: f64,
    max_steps: usize,
    want_spun: bool,
    until_dist: f64,
    trajectory: &sim_line::Trajectory,
    corridor: &sim_line::Corridor,
    envelope: &sim_line::PerformanceEnvelope,
    track: &Track,
) -> Option<f64> {
    let mut t = from;
    for _ in 0..max_steps {
        let rows = collect_straight_spawn_transient(seed, spawn_s, t, until_dist);
        let summary =
            summarize_grid_spawn_transient("sel", &rows, trajectory, corridor, envelope, track);
        let spun = summary.max_abs_sideslip > SPIN_BETA_RAD;
        if spun == want_spun {
            return Some(t);
        }
        t += step;
    }
    None
}

/// TASK-3-1f Part 2 — 破綻セルの全 tick トレース（本タスクの主目的・打ち切りなし）。
/// **事前登録した述語は無い。Sonnet は (a)〜(d) の数値を出すだけで、機構の命名・
/// 採否・設計判断はしない。**
#[test]
#[ignore = "TASK-3-1f Part 2 診断専用。記述的診断（事前登録した述語は無い）。"]
fn t_core_ai_diag_breach_trace() {
    let line_world = world_with_line();
    let trajectory = line_world.racing_line().unwrap().trajectory();
    let corridor = line_world.racing_line().unwrap().corridor();
    let envelope = sim_line::PerformanceEnvelope::from_params(&params());
    let track = line_world.track();

    let seed = 1;
    let until_dist = 1200.0;

    println!(
        "# ctrl_consts cross-check: controller.rs:23-139 と 1 行ずつ突き合わせ済み \
         （BETA_LIMIT_RAD/K_COUNTERSTEER/BETA_BLEND_RAD/COUNTERSTEER_LEAD_TAU/K_HEADING/ \
         K_YAW_DAMP/K_UNDERSTEER/GAIN_SCHED_*/loop_gain_scale の定数値・式ともに完全一致。\
         不一致なし。）"
    );

    // --- 代表セルの選定。
    // A1（契約が必須指定）。
    let a1 = (4020.0_f64, -6.33_f64);
    // A2/A3: 他の 2 spawn_s で、white_bounds の両端から探索した最初の spun セル。
    let (wr2, wl2) = corridor.white_bounds(track.wrap_s(4060.0));
    let a2_t = find_cell_with_spun(
        seed, 4060.0, wr2, 0.25, 40, true, until_dist, trajectory, corridor, &envelope, track,
    )
    .expect("TASK-3-1f Part 2: expected a spun cell near white_bounds edge at spawn_s=4060");
    let (wr3, wl3) = corridor.white_bounds(track.wrap_s(4100.0));
    let a3_t = find_cell_with_spun(
        seed, 4100.0, wl3, -0.25, 40, true, until_dist, trajectory, corridor, &envelope, track,
    )
    .expect("TASK-3-1f Part 2: expected a spun cell near white_bounds edge at spawn_s=4100");
    let a2 = (4060.0, a2_t);
    let a3 = (4100.0, a3_t);

    // B group: TASK-3-1d が「3-1c spun × 3-1d spun」と分類した既知セル。
    let b1 = (4130.0_f64, 4.47_f64);

    // 対照: A2/A3 それぞれについて、クリーン帯側（中心寄り）への最も近い clean セル。
    let control_a2_t = find_cell_with_spun(
        seed,
        4060.0,
        a2_t + a2_t.signum() * -0.25,
        a2_t.signum() * -0.25,
        40,
        false,
        until_dist,
        trajectory,
        corridor,
        &envelope,
        track,
    )
    .expect("TASK-3-1f Part 2: expected a clean neighbour for A2");
    let control_a3_t = find_cell_with_spun(
        seed,
        4100.0,
        a3_t + a3_t.signum() * -0.25,
        a3_t.signum() * -0.25,
        40,
        false,
        until_dist,
        trajectory,
        corridor,
        &envelope,
        track,
    )
    .expect("TASK-3-1f Part 2: expected a clean neighbour for A3");
    let control_a2 = (4060.0, control_a2_t);
    let control_a3 = (4100.0, control_a3_t);

    println!(
        "\n# Selected cells: A1={a1:?} (mandatory) A2={a2:?} A3={a3:?} B1={b1:?} \
         control_A2={control_a2:?} control_A3={control_a3:?}"
    );
    let _ = (wl2, wr3);

    let cases: [(&str, f64, f64); 6] = [
        ("A1", a1.0, a1.1),
        ("A2", a2.0, a2.1),
        ("A3", a3.0, a3.1),
        ("B1", b1.0, b1.1),
        ("control_A2", control_a2.0, control_a2.1),
        ("control_A3", control_a3.0, control_a3.1),
    ];

    for (label, spawn_s, spawn_t) in cases {
        let rows = run_breach_trace(seed, spawn_s, spawn_t, until_dist, &envelope);
        let last = rows.last().unwrap();
        let spun = last.beta.abs() > SPIN_BETA_RAD;
        println!(
            "\n## {label}: spawn_s={spawn_s:.2} spawn_t={spawn_t:+.2} ticks={} \
             final_d={:.1} spun={spun} final|beta|={:.4}",
            rows.len(),
            last.d_from_spawn,
            last.beta.abs(),
        );

        // (a) 全 tick の表（契約が要求する全列）。
        println!(
            "{:>5} {:>7} {:>7} {:>6} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>6} {:>7} \
             {:>7} {:>7} {:>7} {:>8} {:>8} {:>8} {:>7} {:>8} {:>7} {:>7} {:>7} {:>6} {:>4} \
             {:>7} {:>7} {:>7} {:>4} {:>4} {:>6} {:>6} {:>7}",
            "tick",
            "s",
            "d",
            "v",
            "e",
            "he",
            "beta",
            "yaw",
            "r_err",
            "ktj",
            "kstb",
            "L_a",
            "aim_s",
            "alpha",
            "chord",
            "kcmd",
            "alat_c",
            "alat_a",
            "R",
            "d_pp",
            "d_ff",
            "d_cs",
            "d_hd",
            "gain",
            "gcl",
            "gear",
            "d_tgt",
            "s_raw",
            "s_out",
            "rla",
            "thr",
            "brk",
            "grip0",
            "out"
        );
        for r in &rows {
            println!(
                "{:>5} {:>7.1} {:>7.1} {:>6.1} {:>7.3} {:>7.4} {:>7.4} {:>7.3} {:>7.4} {:>7.4} \
                 {:>7.4} {:>6.2} {:>7.1} {:>7.4} {:>7.3} {:>7.4} {:>8.3} {:>8.3} {:>8.3} {:>7.4} \
                 {:>8.4} {:>7.4} {:>7.4} {:>7.3} {:>6} {:>4} {:>7.4} {:>7.3} {:>7.3} {:>4} \
                 {:>4.2} {:>6.2} {:>6.3} {:>7.3}",
                r.tick,
                r.s,
                r.d_from_spawn,
                r.v,
                r.e,
                r.he,
                r.beta,
                r.yaw_rate,
                r.r_err,
                r.kappa_traj,
                r.kappa_stab,
                r.l_a,
                r.aim_s,
                r.alpha,
                r.chord,
                r.kappa_cmd,
                r.a_lat_cmd,
                r.a_lat_avail,
                r.r_ratio,
                r.delta_pp,
                r.delta_ff,
                r.delta_cs,
                r.delta_hd,
                r.gain_scale,
                r.gain_clamped,
                r.gear,
                r.delta_target,
                r.steer_raw,
                r.steer_out,
                r.rate_limit_active,
                r.throttle,
                r.brake,
                r.grip_usage[0],
                r.outside,
            );
        }

        // (b) 破綻 2 秒前から破綻までの拡大表（既に (a) が全 tick を出しているので、
        //     ここでは該当区間の tick 範囲だけを明示する）。
        let window_ticks = (2.0 / SIM_DT).round() as usize;
        let start = rows.len().saturating_sub(window_ticks);
        println!(
            "# (b) last {window_ticks} ticks (approx. 2 s before end) = rows[{start}..{}] above",
            rows.len()
        );

        // (c) 各 delta_* 項の寄与の要約。
        let n = rows.len() as f64;
        let mean_abs =
            |f: fn(&BreachTraceRow) -> f64| rows.iter().map(f).map(f64::abs).sum::<f64>() / n;
        let max_abs = |f: fn(&BreachTraceRow) -> f64| {
            rows.iter().map(f).map(f64::abs).fold(0.0_f64, f64::max)
        };
        let contrib = |f: fn(&BreachTraceRow) -> f64| {
            rows.iter()
                .map(|r| {
                    if r.delta_target.abs() > 1e-6 {
                        f(r) / r.delta_target
                    } else {
                        0.0
                    }
                })
                .sum::<f64>()
                / n
        };
        println!(
            "# (c) |term| mean/max, mean signed contribution to delta_target:\n\
             #   d_pp: mean={:.4} max={:.4} contrib={:.3}\n\
             #   d_ff: mean={:.4} max={:.4} contrib={:.3}\n\
             #   d_cs: mean={:.4} max={:.4} contrib={:.3}\n\
             #   d_hd: mean={:.4} max={:.4} contrib={:.3}",
            mean_abs(|r| r.delta_pp),
            max_abs(|r| r.delta_pp),
            contrib(|r| r.delta_pp),
            mean_abs(|r| r.delta_ff),
            max_abs(|r| r.delta_ff),
            contrib(|r| r.delta_ff),
            mean_abs(|r| r.delta_cs),
            max_abs(|r| r.delta_cs),
            contrib(|r| r.delta_cs),
            mean_abs(|r| r.delta_hd),
            max_abs(|r| r.delta_hd),
            contrib(|r| r.delta_hd),
        );

        // (d) e / he / beta の符号反転回数（振動の有無）。
        let sign_flips = |f: fn(&BreachTraceRow) -> f64| {
            rows.windows(2)
                .filter(|w| f(&w[0]).signum() != f(&w[1]).signum() && f(&w[0]) != 0.0)
                .count()
        };
        println!(
            "# (d) sign flips: e={} he={} beta={}",
            sign_flips(|r| r.e),
            sign_flips(|r| r.he),
            sign_flips(|r| r.beta),
        );
    }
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

/// [`sweep_run`] の一般形（TASK-2-34: 20 周耐久テストと周回数の上限 tick 数を変えて
/// 共有するために括り出した。既存呼び出し（`sweep_run`）の挙動は無変更——`LAP_TARGET`/
/// `SWEEP_MAX_TICKS` をそのまま渡すだけの委譲）。
fn sweep_run_n_laps(
    seed: u64,
    model: DriverModel,
    corridor: &sim_line::Corridor,
    lap_target: u32,
    max_ticks: u64,
) -> SweepOutcome {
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

    for _ in 0..max_ticks {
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
            if laps >= lap_target {
                return out;
            }
        }
    }
    out
}

fn sweep_run(seed: u64, model: DriverModel, corridor: &sim_line::Corridor) -> SweepOutcome {
    sweep_run_n_laps(seed, model, corridor, LAP_TARGET, SWEEP_MAX_TICKS)
}

/// [`t_core_ai_11_robustness_sweep`] の 1 セル分の判定材料（TASK-2-33 Phase B・G-1/G-2/G-3 用）。
struct Task233GateCell {
    label: String,
    consistency: f64,
    error_rate: f64,
    spun: bool,
    max_excursion: f64,
    max_excursion_s: f64,
    laps_completed: u32,
    spin_s: f64,
}

#[test]
fn t_core_ai_11_robustness_sweep() {
    let cw = world_with_line();
    let corridor = cw.racing_line().unwrap().corridor();

    let mut cells: Vec<Task233GateCell> = Vec::new();
    let mut worst_lap_spread = (f64::INFINITY, f64::NEG_INFINITY);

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
                    cells.push(Task233GateCell {
                        label,
                        consistency,
                        error_rate,
                        spun: out.spun,
                        max_excursion: out.max_excursion,
                        max_excursion_s: out.max_excursion_s,
                        laps_completed: out.laps_completed,
                        spin_s: out.spin_s,
                    });
                }
            }
        }
    }
    // DriverModel::balanced() を明示的に含める（契約要件）。`consistency`/`error_rate` は
    // 0.5/0.5（`model.rs::balanced`）なので G-3 の母集団にも自然に加わる。
    for seed in 1..=3u64 {
        let m = DriverModel::balanced();
        let out = sweep_run(seed, m, corridor);
        for &lt in &out.lap_times {
            worst_lap_spread.0 = worst_lap_spread.0.min(lt);
            worst_lap_spread.1 = worst_lap_spread.1.max(lt);
        }
        cells.push(Task233GateCell {
            label: format!("balanced() seed={seed}"),
            consistency: m.consistency,
            error_rate: m.error_rate,
            spun: out.spun,
            max_excursion: out.max_excursion,
            max_excursion_s: out.max_excursion_s,
            laps_completed: out.laps_completed,
            spin_s: out.spin_s,
        });
    }

    let spin_count = cells.iter().filter(|c| c.spun).count();

    // TASK-2-33 Phase B（`TODO.md` `## TASK-2-33` §4.1）: 判定式を G-1/G-2/G-3 の
    // 3 条件へ置換。51 セルの組合せ・`sweep_run` 本体・`CONTAIN_TOL_M`/`SPIN_BETA_RAD`/
    // `LAP_TARGET` の値は上記のとおり無改変。セル固有の除外（`if level==0.9 && seed==1`
    // の類）は使わず、判定はすべてセル属性（`consistency`/`error_rate`/`spun`）に対する
    // 一般則で行う。
    let mut failures: Vec<String> = Vec::new();

    // G-1（外乱なし群の厳格条件）: consistency==1.0 かつ error_rate==0.0 のセルは
    // spun 0 件・breach/incomplete 0 件。
    for c in cells
        .iter()
        .filter(|c| c.consistency == 1.0 && c.error_rate == 0.0)
    {
        if c.spun || c.max_excursion > CONTAIN_TOL_M || c.laps_completed < LAP_TARGET {
            failures.push(format!(
                "G-1 違反 {}: max excursion {:.3} m at s={:.1}, laps_completed={}/{LAP_TARGET}, \
                 spun={} (at s={:.1})",
                c.label, c.max_excursion, c.max_excursion_s, c.laps_completed, c.spun, c.spin_s,
            ));
        }
    }

    // G-2（非スピン逸脱の禁止）: 全セルで、spun==false でありながら
    // max_excursion > CONTAIN_TOL_M または laps_completed < LAP_TARGET のセルは 0 件。
    for c in cells.iter().filter(|c| !c.spun) {
        if c.max_excursion > CONTAIN_TOL_M || c.laps_completed < LAP_TARGET {
            failures.push(format!(
                "G-2 違反 {}: max excursion {:.3} m at s={:.1}, laps_completed={}/{LAP_TARGET} \
                 （spun ではないのに静かに逸脱）",
                c.label, c.max_excursion, c.max_excursion_s, c.laps_completed,
            ));
        }
    }

    // G-3（最大外乱条件の許容率）: TASK-2-33 §1 の事前宣言（周回あたり 10% まで）と
    // §2.1 の実測率（DIST 群 9/96 = 9.38%、`TODO.md` TASK-2-33 Phase A 完了報告）に
    // 基づく。12 セル（本 sweep の consistency==0.5 && error_rate==0.5 母集団。
    // `DriverModel::balanced()` も同条件を満たすため実際の母集団は 15 セルだが、
    // 12 セル×10%=1.2 セル・15 セル×10%=1.5 セルのいずれも許容数は floor で 1 のため
    // 判定の帰結は変わらない）のうち spun は 1 件以下。2 件以上で FAIL。
    // 観測に合わせて選んだ閾値ではなく、事前宣言の 10% を換算した値である。
    let g3_cells: Vec<&Task233GateCell> = cells
        .iter()
        .filter(|c| c.consistency == 0.5 && c.error_rate == 0.5)
        .collect();
    let g3_spun = g3_cells.iter().filter(|c| c.spun).count();
    if g3_spun >= 2 {
        failures.push(format!(
            "G-3 違反: consistency=0.5 error_rate=0.5 の {} セル中 {g3_spun} 件が spun \
             （許容 1 件）",
            g3_cells.len(),
        ));
    }

    eprintln!(
        "T-CORE-AI-11: {} runs, {} spun (|beta|>{SPIN_BETA_RAD}), G-3 母集団={} 件中 {g3_spun} spun. \
         lap-time spread over all completed laps: {:.2}..{:.2} s",
        cells.len(),
        spin_count,
        g3_cells.len(),
        worst_lap_spread.0,
        worst_lap_spread.1,
    );
    assert!(
        failures.is_empty(),
        "{} sweep cell(s) failed G-1/G-2/G-3:\n{}",
        failures.len(),
        failures.join("\n"),
    );
}

// =============================================================================================
// T-CORE-AI-12 — 20 周耐久（TASK-2-34・PLAN.md Phase 2 受け入れ基準「20 周完走」）。
// =============================================================================================

/// 20 周耐久テストで要求する周回数。PLAN.md「## Phase 2」Acceptance の値そのもの。
const ENDURANCE_LAP_TARGET: u32 = 20;
/// 20 周ぶんの上限 Simulation Tick。`SWEEP_MAX_TICKS`（3 周に対し 21600 tick=360 s、
/// 実測ラップタイム 97.8〜101.7 s に対し約 20% の余裕）と同じ余裕率を 20 周へ引き伸ばした値。
const ENDURANCE_MAX_TICKS: u64 = 60 * 60 * 45;

/// T-CORE-AI-12 — 20 周耐久（**TASK-2-34 Architect 裁定・2026-09-19 で G-4/G-5 の
/// 2 条件へ確定**。`DriverModel::balanced()` は属性上 TASK-2-33 の DIST 群
/// （最大外乱条件）そのものであり、20 周・spun 0 件の単純な要求は
/// `CLAUDE.md` 原則 2/3（乱数は結果ではなく原因に作用する）に反する
/// ——外乱ドライバーが 20 周無事故であることを要求するのは外乱そのものを
/// 無効化する要求に等しい）。
///
/// - **G-4（決定論的耐久・ハード判定）**: 外乱なし（`consistency=1.0, error_rate=0.0`）
///   の 20 周は全 seed で spun 0・逸脱 0 を要求する。TASK-2-33 の CTRL 群
///   （96 run・288 周・逸脱ゼロ実測済み）の延長であり、PLAN.md「20 周完走で
///   コース逸脱なし」の受け入れ本体はここが担う。**FAIL したら閾値を緩めず
///   report して停止**（CTRL 群 0/96 と矛盾する新事実のため）。
/// - **G-5（最大外乱下の耐久・確率的上限）**: `DriverModel::balanced()` の
///   100 周（seed 5 本 × 20 周）で、事前宣言 10%/周を換算したスピン総数上限
///   `<= 10` を要求する。**粗い上限であり退行検出の主役ではない**
///   （TASK-2-33 の退行実験では欠陥版でも約 7%/周であり G-5 単独では
///   捕捉できない——鋭いゲートは G-4 と既存 G-1）。ただし spun しなかった
///   run は `max_excursion == 0.0` を厳格に要求する（スピンを伴わない
///   緩慢な逸脱はゼロ許容——ここが実質的な退行検出力）。
///
/// 壁時計時間が長いため `#[ignore]`。
/// 起動: `cargo test --release -p sim-core --test world_ai -- --ignored --nocapture t_core_ai_12_endurance_20_laps`
#[test]
#[ignore = "壁時計 120 s を超える長時間テスト（G-4: 20 周×3 seed + G-5: 20 周×5 seed）。\
            既定の cargo test には含めない。"]
fn t_core_ai_12_endurance_20_laps() {
    let cw = world_with_line();
    let corridor = cw.racing_line().unwrap().corridor();

    let mut failures: Vec<String> = Vec::new();

    // G-4: 外乱なし・20 周・全 seed で spun 0 かつ逸脱 0。
    for seed in 1..=3u64 {
        let m = DriverModel {
            consistency: 1.0,
            error_rate: 0.0,
            ..DriverModel::balanced()
        };
        let out = sweep_run_n_laps(seed, m, corridor, ENDURANCE_LAP_TARGET, ENDURANCE_MAX_TICKS);
        eprintln!(
            "T-CORE-AI-12 G-4: seed={seed} laps_completed={}/{ENDURANCE_LAP_TARGET} \
             max_excursion={:.3} m at s={:.1} spun={} (at s={:.1})",
            out.laps_completed, out.max_excursion, out.max_excursion_s, out.spun, out.spin_s,
        );
        if out.spun
            || out.max_excursion > CONTAIN_TOL_M
            || out.laps_completed < ENDURANCE_LAP_TARGET
        {
            failures.push(format!(
                "G-4 違反 seed={seed}: max excursion {:.3} m at s={:.1}, \
                 laps_completed={}/{ENDURANCE_LAP_TARGET}, spun={} (at s={:.1})",
                out.max_excursion, out.max_excursion_s, out.laps_completed, out.spun, out.spin_s,
            ));
        }
    }

    // G-5: 最大外乱条件（balanced()）・100 周（seed 5 本 × 20 周）・
    // スピン総数 <= 10（事前宣言 10%/周の換算）。spun しない run は逸脱ゼロを厳格に要求。
    let mut g5_spun = 0usize;
    for seed in 1..=5u64 {
        let m = DriverModel::balanced();
        let out = sweep_run_n_laps(seed, m, corridor, ENDURANCE_LAP_TARGET, ENDURANCE_MAX_TICKS);
        eprintln!(
            "T-CORE-AI-12 G-5: seed={seed} laps_completed={}/{ENDURANCE_LAP_TARGET} \
             max_excursion={:.3} m at s={:.1} spun={} (at s={:.1})",
            out.laps_completed, out.max_excursion, out.max_excursion_s, out.spun, out.spin_s,
        );
        if out.spun {
            g5_spun += 1;
        } else if out.max_excursion > CONTAIN_TOL_M || out.laps_completed < ENDURANCE_LAP_TARGET {
            failures.push(format!(
                "G-5 違反 seed={seed}: spun ではないのに max excursion {:.3} m at s={:.1}, \
                 laps_completed={}/{ENDURANCE_LAP_TARGET}",
                out.max_excursion, out.max_excursion_s, out.laps_completed,
            ));
        }
    }
    if g5_spun > 10 {
        failures.push(format!(
            "G-5 違反: balanced() 5 seed（100 周）中 {g5_spun} 周が spun（許容 10）",
        ));
    }
    eprintln!("T-CORE-AI-12 G-5: {g5_spun}/100 周 spun（許容 10）");

    assert!(
        failures.is_empty(),
        "{} endurance check(s) failed:\n{}",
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
            re += (x - mean) * ph.dcos();
            im += (x - mean) * ph.dsin();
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

/// T-AI-05R — 能力値の順序がラップタイムへ創発する（実物理）。**TASK-2-34**: K-7 は
/// TASK-2-33 で統計的に決着し `sweep_run` が `LAP_TARGET` 周を安定して完走するため、
/// 区間到達時間の代理指標（旧 `t_ai_05r_ability_ordering_emerges_in_section_time`）を
/// 実ラップタイムへ戻した。元 T-AI-05 の `0.5 s/lap` 分離をそのまま継承する。
#[test]
fn t_ai_05r_ability_ordering_emerges_in_laptime() {
    let cw = world_with_line();
    let corridor = cw.racing_line().unwrap().corridor();

    let mut medians = Vec::new();
    for &lvl in &[0.2_f64, 0.5, 0.9] {
        let mut m = driver_model(lvl);
        m.consistency = 1.0;
        m.error_rate = 0.0;
        let mut times = Vec::new();
        for seed in 1..=3u64 {
            let out = sweep_run(seed, m, corridor);
            assert!(
                !out.lap_times.is_empty(),
                "level {lvl} seed {seed}: no completed laps"
            );
            let mean_lap = out.lap_times.iter().sum::<f64>() / out.lap_times.len() as f64;
            times.push(mean_lap);
        }
        times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let med = times[times.len() / 2];
        eprintln!("T-AI-05R: level {lvl}: median lap time {med:.3} s (all: {times:?})");
        medians.push(med);
    }
    assert!(
        medians[0] > medians[1] && medians[1] > medians[2],
        "lap times not monotone: {medians:?}"
    );
    assert!(
        medians[0] - medians[2] >= 0.5,
        "fastest/slowest lap-time spread {:.3} s < 0.5",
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

    // TASK-2-14 Phase 0: 縦方向の定数（`controller.rs` から逐語追記。調整禁止）。
    pub const K_BRAKE: f64 = 1.4;
    pub const BRAKE_SCALE_MS: f64 = 8.0;
    /// 契約 §2.3 の逐語追記対象（デッドバンドは本診断の再現式では使わない参考値）。
    #[allow(dead_code)]
    pub const DEADBAND_MS: f64 = 0.3;
    pub const TRAIL_MIN: f64 = 0.35;
    pub const KAPPA_TRAIL: f64 = 0.03;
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
    let track_tan_yaw = (-frame.tangent.z).datan2(frame.tangent.x);
    let h = ctrl_consts::HEADING_DIFF_M;
    let dt_ds = (traj.t_at(s + h) - traj.t_at(s - h)) / (2.0 * h);
    let traj_heading = dt_ds.datan();
    let heading_error = sim_math::wrap_angle(st.yaw() - track_tan_yaw - traj_heading);
    let sideslip = if speed.abs() < 0.5 {
        0.0
    } else {
        let v_fwd = st.velocity.dot(st.forward());
        let v_right = st.velocity.dot(st.right());
        v_right.datan2(v_fwd.max(1e-3))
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
    let x_v = he_p.dcos() * lon + he_p.dsin() * lat;
    let y_v = -he_p.dsin() * lon + he_p.dcos() * lat;
    let alpha = y_v.datan2(x_v.max(1e-3));
    let d_pp = (2.0 * wheelbase * alpha.dsin()).datan2(plan.lookahead_m.max(1e-3));

    // delta_ff (preview kappa at perceived.s)
    let kappa_traj = traj.curvature_at(per.s);
    let a_lat_demand = per.speed * per.speed * kappa_traj;
    let d_ff = ((wheelbase * kappa_traj).datan() + ctrl_consts::K_UNDERSTEER * a_lat_demand)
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
    let alpha_peak = (std::f64::consts::FRAC_PI_2 / p.tyre.cy).dtan() / p.tyre.by;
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
                r * (1.0 - (lka / (2.0 * r)).dcos())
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
    let alpha_peak = (std::f64::consts::FRAC_PI_2 / p.tyre.cy).dtan() / p.tyre.by;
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
    let alpha_peak = (std::f64::consts::FRAC_PI_2 / p.tyre.cy).dtan() / p.tyre.by;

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
    (c.wheelbase * kappa).datan() + ctrl_consts::K_UNDERSTEER * v_cap * v_cap * kappa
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

// =============================================================================================
// TASK-2-14 Phase 0 — K-7 の縦方向権限とブレーキングポイントの計測（H-2-14）
// =============================================================================================

/// `planner.rs::plan_brake_decel` の逐語再現（`Planner::update` の `skill` / `A_BRAKE_FLOOR`
/// 適用込み。`planner.rs` は `pub(crate)` のため直接呼べない）。
fn plan_brake_decel_diag(
    env: &sim_line::PerformanceEnvelope,
    v_ref: f64,
    kappa: f64,
    braking_skill: f64,
) -> f64 {
    const A_BRAKE_FLOOR: f64 = 1.0;
    let v = v_ref.max(0.0);
    let a_lat = v * v * kappa.abs();
    let raw = env
        .tyre_brake_decel(v, 0.0, 1.0, a_lat)
        .min(env.max_brake_decel);
    let skill = lerp(0.80, 1.00, braking_skill.clamp(0.0, 1.0));
    (raw * skill).max(A_BRAKE_FLOOR)
}

/// `speed.rs::SpeedProfile::brake_decel`（private）の逐語再現。
fn profile_brake_decel_diag(
    env: &sim_line::PerformanceEnvelope,
    v: f64,
    bank: f64,
    grip: f64,
    kappa: f64,
) -> f64 {
    let a_lat = v * v * kappa.abs();
    let drag = 0.5 * sim_vehicle::AIR_DENSITY * v * v * env.cd_a;
    let tyre_limit = env.tyre_brake_decel(v, bank, grip, a_lat);
    env.max_brake_decel.min(tyre_limit) + drag / env.mass_kg
}

fn lerp(a: f64, b: f64, f: f64) -> f64 {
    a + (b - a) * f
}

fn saturate(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

/// 1 tick 分の生行（production の公開アクセサから直接読む。再現も微分も `a_long` のみ）。
#[derive(Clone, Copy)]
struct LongRow {
    s: f64,
    s_perc: f64,
    v: f64,
    v_perc: f64,
    v_cap: f64,
    v_tgt: f64,
    brake: f64,
    thr: f64,
    kappa_traj: f64,
    t_err: f64,
    beta: f64,
    v_over_cap: f64,
    e: f64,
    a_long: f64,
    trail: f64,
    br_uncut: f64,
    br_cut: f64,
    a_brk_plan: f64,
    a_brk_prof: f64,
}

/// [3150,3345]（ヘアピン）と [1440,1520]（T3・対照）を 1 セル 1 パスで計測する。
/// `v_prev` は tick 間で持ち越す唯一の微分量（`a_long`）の元。
fn run_task214_cell(
    label: &str,
    model: DriverModel,
    seed: u64,
    envelope: &sim_line::PerformanceEnvelope,
) -> (Vec<LongRow>, Vec<LongRow>) {
    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    let gt = line_t(&world, GRID_S);
    world
        .spawn_with_driver(params(), GRID_S, gt, model, rng)
        .unwrap();

    let braking_skill = model.braking_skill;
    let mut hairpin_rows = Vec::new();
    let mut t3_rows = Vec::new();
    let mut v_prev: Option<f64> = None;

    eprintln!("\n# TASK-2-14 Phase 0: per-tick trace — cell {label}");
    eprintln!(
        "{:>8} {:>8} {:>7} {:>7} {:>7} {:>7} {:>6} {:>6} {:>8} {:>7} {:>7} {:>7} {:>7} {:>7} {:>6} {:>7} {:>7} {:>8} {:>8}",
        "s", "s_perc", "v", "v_perc", "v_cap", "v_tgt", "brake", "thr", "kappa_tj", "t_err",
        "beta", "v/vcap", "e", "a_long", "trail", "br_unc", "br_cut", "abk_pln", "abk_prf"
    );

    for _ in 0..20_000u64 {
        world.step_sim_tick();
        let s = world.vehicles()[0].coord.s;
        let t = world.vehicles()[0].coord.t;
        let v = world.vehicles()[0].vehicle.state().forward_speed();
        let in_hairpin = (3150.0..=3345.0).contains(&s);
        let in_t3 = (1440.0..=1520.0).contains(&s);

        if world.sim_tick() > WARMUP_TICKS && (in_hairpin || in_t3) {
            let track = world.track();
            let traj = world.racing_line().unwrap().trajectory();
            let sp = world.racing_line().unwrap().speed_profile();
            let d = world.driver(VehicleId(0)).unwrap();
            let per = d.perceived();
            let plan = d.plan();
            let inp = d.last_input();
            let beta = reconstruct_truth(&world).sideslip;

            let v_cap = sp.v_at(s);
            let kappa_traj = traj.curvature_at(s);
            let t_err = t - traj.t_at(s);
            let e = plan.v_target - per.speed;
            let a_long = match v_prev {
                Some(vp) => (v - vp) / SIM_DT,
                None => 0.0,
            };

            // controller.rs が実際に使う kappa は perceived.s（予見経路の予見点）。
            // trail/br_uncut/br_cut の逐語再現はこれと一致させないと production の
            // `brake` との比較が意味を持たない（§2.3 の kappa_traj 列自体は真値 s、
            // ここだけ production と同じ予見量を使う。TASK-2-14 §2.3 は列の出所を
            // 指定しているが trail の再現式は「controller.rs の逐語再現」が要件 §1.2）。
            let kappa_ctrl = traj.curvature_at(per.s);
            let trail = lerp(
                1.0,
                ctrl_consts::TRAIL_MIN,
                saturate(kappa_ctrl.abs() / ctrl_consts::KAPPA_TRAIL),
            );
            let br_uncut = saturate(ctrl_consts::K_BRAKE * (-e) / ctrl_consts::BRAKE_SCALE_MS);
            let reduction = (1.0 - trail) * lerp(1.0, 0.6, braking_skill);
            let br_cut = br_uncut * (1.0 - reduction);

            let a_brk_plan = plan_brake_decel_diag(envelope, v_cap, kappa_traj, braking_skill);
            let bank = track.frame_at(s).banking;
            let grip = track
                .surface_at(sim_track::TrackCoord::new(s, traj.t_at(s)))
                .properties()
                .grip_multiplier;
            let a_brk_prof = profile_brake_decel_diag(envelope, v_cap, bank, grip, kappa_traj);

            let row = LongRow {
                s,
                s_perc: per.s,
                v,
                v_perc: per.speed,
                v_cap,
                v_tgt: plan.v_target,
                brake: inp.brake,
                thr: inp.throttle,
                kappa_traj,
                t_err,
                beta,
                v_over_cap: v / v_cap.max(1e-6),
                e,
                a_long,
                trail,
                br_uncut,
                br_cut,
                a_brk_plan,
                a_brk_prof,
            };
            eprintln!(
                "{:8.1} {:8.1} {:7.2} {:7.2} {:7.2} {:7.2} {:6.2} {:6.2} {:8.4} {:7.3} \
                 {:7.3} {:7.3} {:7.2} {:7.2} {:6.3} {:7.3} {:7.3} {:8.3} {:8.3}",
                row.s,
                row.s_perc,
                row.v,
                row.v_perc,
                row.v_cap,
                row.v_tgt,
                row.brake,
                row.thr,
                row.kappa_traj,
                row.t_err,
                row.beta,
                row.v_over_cap,
                row.e,
                row.a_long,
                row.trail,
                row.br_uncut,
                row.br_cut,
                row.a_brk_plan,
                row.a_brk_prof,
            );
            if in_hairpin {
                hairpin_rows.push(row);
            } else {
                t3_rows.push(row);
            }
        }
        v_prev = Some(v);
        if s >= 3350.0 {
            break;
        }
    }

    (hairpin_rows, t3_rows)
}

/// §2.4 の要約 8 項目を 1 窓分出力する。
fn summarise_task214_window(label: &str, rows: &[LongRow]) {
    if rows.is_empty() {
        eprintln!("\n## {label}: no rows captured (car did not reach / traverse this window)");
        return;
    }

    // 1. max(v/v_cap)
    let (peak, peak_row) =
        rows.iter()
            .map(|r| (r.v_over_cap, r))
            .fold((f64::MIN, rows[0]), |acc, x| {
                if x.0 > acc.0 {
                    (x.0, *x.1)
                } else {
                    acc
                }
            });
    eprintln!("\n## {label} summary:");
    eprintln!("1. max(v/v_cap) = {peak:.4} at s={:.1}", peak_row.s);

    // 2. first crossing of 1.00 / 1.05 / 1.10
    let first_cross = |thresh: f64| rows.iter().find(|r| r.v_over_cap > thresh).map(|r| r.s);
    let s_100 = first_cross(1.00);
    let s_105 = first_cross(1.05);
    let s_110 = first_cross(1.10);
    eprintln!(
        "2. first v/v_cap > 1.00 at s={} | > 1.05 at s={} | > 1.10 at s={}",
        s_100.map_or("(never)".to_string(), |s| format!("{s:.1}")),
        s_105.map_or("(never)".to_string(), |s| format!("{s:.1}")),
        s_110.map_or("(never)".to_string(), |s| format!("{s:.1}")),
    );

    // 3. v_tgt > v_cap tick count
    let over_plan = rows.iter().filter(|r| r.v_tgt > r.v_cap).count();
    eprintln!(
        "3. v_tgt > v_cap tick count = {over_plan}{}",
        if over_plan > 0 {
            " -- BLOCKER: T-AI-04 structural guarantee (0 <= v_target <= v_cap) is violated"
        } else {
            ""
        }
    );

    // 4. max(v_perc - v_tgt)
    let (max_track_err, mte_row) =
        rows.iter()
            .map(|r| (r.v_perc - r.v_tgt, r))
            .fold((f64::MIN, rows[0]), |acc, x| {
                if x.0 > acc.0 {
                    (x.0, *x.1)
                } else {
                    acc
                }
            });
    eprintln!(
        "4. max(v_perc - v_tgt) = {max_track_err:+.3} m/s at s={:.1}",
        mte_row.s
    );

    // 5. brake/br_uncut/br_cut/trail at that point
    eprintln!(
        "5. at s={:.1}: brake={:.3} br_uncut={:.3} br_cut={:.3} trail={:.3}",
        mte_row.s, mte_row.brake, mte_row.br_uncut, mte_row.br_cut, mte_row.trail
    );

    // 6. brake >= 0.99 tick count
    let saturated = rows.iter().filter(|r| r.brake >= 0.99).count();
    eprintln!("6. brake >= 0.99 tick count = {saturated} / {}", rows.len());

    // 7. first |t_err| > 0.30 / 1.00, and ordering vs #2 (s_105)
    let first_terr = |thresh: f64| rows.iter().find(|r| r.t_err.abs() > thresh).map(|r| r.s);
    let s_terr_030 = first_terr(0.30);
    let s_terr_100 = first_terr(1.00);
    eprintln!(
        "7. first |t_err| > 0.30 m at s={} | > 1.00 m at s={}",
        s_terr_030.map_or("(never)".to_string(), |s| format!("{s:.1}")),
        s_terr_100.map_or("(never)".to_string(), |s| format!("{s:.1}")),
    );
    let causal = match (s_105, s_terr_030) {
        (Some(over), Some(err)) if over < err => {
            format!("overspeed FIRST (s={over:.1} < s={err:.1}) -> lateral track_err is a CONSEQUENCE of longitudinal overspeed -> K-7 is longitudinal")
        }
        (Some(over), Some(err)) if err < over => {
            format!("track_err FIRST (s={err:.1} < s={over:.1}) -> overspeed (if any) is a CONSEQUENCE of lateral track_err, not the dominant factor")
        }
        (Some(over), Some(_err)) => {
            format!("overspeed and track_err cross at the same s ({over:.1}) -- ambiguous, do not force a direction")
        }
        (Some(over), None) => format!(
            "v/v_cap crossed 1.05 at s={over:.1} but |t_err| never exceeded 0.30 m in this window"
        ),
        (None, Some(err)) => format!(
            "|t_err| crossed 0.30 m at s={err:.1} but v/v_cap never exceeded 1.05 in this window"
        ),
        (None, None) => {
            "neither v/v_cap > 1.05 nor |t_err| > 0.30 m occurred in this window".to_string()
        }
    };
    eprintln!("   causal direction: {causal}");

    // 8. min(a_brk_plan) / min(a_brk_prof) and ratio
    let min_plan = rows.iter().map(|r| r.a_brk_plan).fold(f64::MAX, f64::min);
    let min_prof = rows.iter().map(|r| r.a_brk_prof).fold(f64::MAX, f64::min);
    eprintln!(
        "8. min(a_brk_plan) = {min_plan:.3} m/s^2, min(a_brk_prof) = {min_prof:.3} m/s^2, \
         ratio (plan/prof) = {:.4}",
        min_plan / min_prof
    );
}

/// 実行: `cargo test -p sim-core --release --test world_ai -- --ignored --nocapture t_core_ai_diag_task214_long_authority`
#[test]
#[ignore = "diagnostic: TASK-2-14 Phase 0 - K-7 longitudinal authority / braking point (H-2-14)"]
fn t_core_ai_diag_task214_long_authority() {
    let p = params();
    let envelope = sim_line::PerformanceEnvelope::from_params(&p);

    let mut clean = clean_reference_driver();
    clean.consistency = 1.0;
    clean.error_rate = 0.0;

    let mut failing = driver_model(0.9);
    failing.consistency = 0.5;
    failing.error_rate = 0.0;

    let mut f_hairpin: Option<(Vec<LongRow>, Vec<LongRow>)> = None;

    for (label, model) in [
        ("CLEAN (0.6/1.0/0.0)", clean),
        ("FAILING (0.9/0.5/0.0)", failing),
    ] {
        let (hairpin, t3) = run_task214_cell(label, model, 1, &envelope);
        summarise_task214_window(&format!("{label} / hairpin [3150,3345]"), &hairpin);
        summarise_task214_window(&format!("{label} / T3 [1440,1520] (control)"), &t3);
        if label.starts_with("CLEAN") {
            // §3 F-2-14（反証条件）: CLEAN セルのヘアピン窓全体で
            // max(v/v_cap) <= 1.05 かつ max(v_perc - v_tgt) <= 1.0 m/s。
            let max_ratio = hairpin
                .iter()
                .map(|r| r.v_over_cap)
                .fold(f64::MIN, f64::max);
            let max_track_err = hairpin
                .iter()
                .map(|r| r.v_perc - r.v_tgt)
                .fold(f64::MIN, f64::max);
            let f214_refuted = max_ratio <= 1.05 && max_track_err <= 1.0;
            eprintln!(
                "\n# §3 F-2-14 判定 (CLEAN/hairpin): max(v/v_cap)={max_ratio:.4} (<=1.05?), \
                 max(v_perc-v_tgt)={max_track_err:.3} (<=1.0?) -> H-2-14 {}",
                if f214_refuted {
                    "REFUTED (stop here; do not proceed to L1-L4)"
                } else {
                    "NOT refuted; proceed to L1-L4 branch judgment"
                }
            );
            if f214_refuted {
                eprintln!(
                    "\n# TASK-2-14 STOP: F-2-14 has been satisfied. Per contract §3/§6, branch \
                     judgment (L1-L4) and further analysis are skipped. Report this result to \
                     the Architect; the recommended next step is (A) -- unfreeze sim-driver's \
                     lateral control layer."
                );
                return;
            }
        }
        if label.starts_with("FAILING") {
            f_hairpin = Some((hairpin, t3));
        }
    }

    // §3 分岐判定 (L1)-(L4)。F-2-14 が不成立だった場合のみここへ到達する
    // （FAILING セルのヘアピン窓で機械的に判定する。CLEAN セルの結果は上の
    // summarise_task214_window 出力に残っており、Architect が併読できる）。
    let (hairpin, _t3) = f_hairpin.expect("FAILING cell was run");
    eprintln!("\n# §3 分岐判定 (L1)-(L4) — FAILING cell hairpin window");

    let l1_v_tgt_over_cap = hairpin.iter().any(|r| r.v_tgt > r.v_cap);
    let vcap_fall_start = hairpin
        .windows(2)
        .find(|w| w[1].v_cap < w[0].v_cap - 1e-6)
        .map(|w| w[0].s);
    let vtgt_fall_start = hairpin
        .windows(2)
        .find(|w| w[1].v_tgt < w[0].v_tgt - 1e-6)
        .map(|w| w[0].s);
    let l1_lag_20m = match (vcap_fall_start, vtgt_fall_start) {
        (Some(a), Some(b)) => b - a >= 20.0,
        _ => false,
    };
    let l1 = l1_v_tgt_over_cap || l1_lag_20m;
    eprintln!(
        "(L1) planning-side: v_tgt>v_cap ever={l1_v_tgt_over_cap}, v_cap fall starts s={:?}, \
         v_tgt fall starts s={:?}, lag>=20m={l1_lag_20m} -> {}",
        vcap_fall_start,
        vtgt_fall_start,
        if l1 { "(L1) 該当" } else { "(L1) 非該当" }
    );

    let max_track_err =
        hairpin
            .iter()
            .map(|r| (r.v_perc - r.v_tgt, r))
            .fold((f64::MIN, hairpin[0]), |acc, x| {
                if x.0 > acc.0 {
                    (x.0, *x.1)
                } else {
                    acc
                }
            });
    let l2 = !l1_v_tgt_over_cap && max_track_err.0 > 2.0 && max_track_err.1.brake < 0.99;
    eprintln!(
        "(L2) execution-side: v_tgt<=v_cap always={}, max(v_perc-v_tgt)={:.3} at s={:.1} \
         (brake there={:.3}) -> {}",
        !l1_v_tgt_over_cap,
        max_track_err.0,
        max_track_err.1.s,
        max_track_err.1.brake,
        if l2 { "(L2) 該当" } else { "(L2) 非該当" }
    );

    let min_plan = hairpin
        .iter()
        .map(|r| r.a_brk_plan)
        .fold(f64::MAX, f64::min);
    let min_prof = hairpin
        .iter()
        .map(|r| r.a_brk_prof)
        .fold(f64::MAX, f64::min);
    let l3 = (min_plan / min_prof) < 0.7;
    eprintln!(
        "(L3) model mismatch: min(a_brk_plan)={min_plan:.3}, min(a_brk_prof)={min_prof:.3}, \
         ratio={:.4} (<0.7?) -> {}",
        min_plan / min_prof,
        if l3 { "(L3) 該当" } else { "(L3) 非該当" }
    );

    let max_perc_lag = hairpin
        .iter()
        .map(|r| (r.s - r.s_perc).abs())
        .fold(f64::MIN, f64::max);
    let l4_lag = max_perc_lag > 5.0;
    // v_cap の下降勾配が最大の区間が 5.0 m グリッドを跨いでいるか: 隣接ステーション間の
    // v_cap 落差が最大の s 区間を探す（HORIZON_STEP_M と同一の粒度で近似）。
    let steepest = hairpin
        .windows(2)
        .map(|w| (w[0].v_cap - w[1].v_cap, w[0].s, w[1].s))
        .fold(
            (f64::MIN, 0.0, 0.0),
            |acc, x| if x.0 > acc.0 { x } else { acc },
        );
    let l4_grid = (steepest.2 - steepest.1) > 5.0;
    let l4 = l4_lag || l4_grid;
    eprintln!(
        "(L4) perception/scan-grid: max(s-s_perc)={max_perc_lag:.3} (>5.0?)={l4_lag}, \
         steepest v_cap drop spans s={:.1}->{:.1} ({:.2}m, >5.0?)={l4_grid} -> {}",
        steepest.1,
        steepest.2,
        steepest.2 - steepest.1,
        if l4 {
            "(L4) 該当（副次要因）"
        } else {
            "(L4) 非該当"
        }
    );

    // 因果の向き（必須・1 行で結論）は summarise_task214_window の "causal direction" 行
    // （FAILING/hairpin 窓）が既に出している。ここでは分岐の該当順位のみをまとめる。
    let mut hits = Vec::new();
    if l1 {
        hits.push("L1");
    }
    if l2 {
        hits.push("L2");
    }
    if l3 {
        hits.push("L3");
    }
    if l4 {
        hits.push("L4 (secondary)");
    }
    eprintln!(
        "\n# §3 結論: 該当した分岐 = {}",
        if hits.is_empty() {
            "(none — (L1)-(L4) のいずれにも該当せず。自己判断で解釈を作らず停止して報告)"
                .to_string()
        } else {
            hits.join(", ")
        }
    );
}

// =============================================================================================
// TASK-2-18（(M2) 是正・タイヤ限界ブレーキフィードフォワード）§3.3
// 閉ループでの下流影響の観測（TASK-2-17 監査 所見 I の消化）。合否判定はしない。
// 既存の閉ループハーネス（`run_solo_until` / `clean_reference_driver` / `reconstruct_truth`）
// を再利用する。新しい `World` 構築・spawn ロジックは書き起こさない。
// =============================================================================================

/// TASK-2-18 §3.3 の集計: K-7 ヘアピン窓（s∈[3260,3400]）での是正後の閉ループ挙動。
///
/// **「是正前」は本テストでは再現しない**（`tyre_brake_pedal_cap` を無効化する経路は
/// 契約に存在しない——追加の toggle は許可されていない）。代わりに、TASK-2-14/2-15/2-16 の
/// 既存診断が既に記録した「是正前」の事実（このドライバーはこの窓で `brake` がほぼ
/// フルに張り付き、表 B（TASK-2-15）で全セル投入直後に `slip_f=1.0` へ達する）を
/// 本テスト冒頭に転記し、その上で「是正後」の実測値を報告する。
///
/// **`run_solo_until` を再利用しない**（K-7 は未解決のため、このドライバー・seed はこの窓の
/// 先で依然スピンし得る——`run_solo_until` は到達しなければ panic するため、本テストの
/// 目的（合否判定なしで数値を残す）に合わない）。`run_solo_from_until` と同じ spawn/tick
/// 構成に**合わせて**、panic しない専用ループをここに置く（契約 §3.3 の「流用元が無い場合は
/// 既存診断の構成に合わせる」に従う）。
#[test]
#[ignore = "TASK-2-18 §3.3 の下流影響観測（合否判定なし・数値を残すのが目的）"]
fn t_core_ai_diag_task218_brake_cap_downstream() {
    eprintln!(
        "# 是正前（既存記録・本テストでは再現しない）: TASK-2-14 §3.1 はヘアピン進入で \
         brake がほぼフル飽和のまま v/v_cap が上昇し続ける区間を記録。TASK-2-15 表 B は \
         複合制動の全セルで brake=1.0 投入直後に slip_f=1.0（前輪即ロック）に達することを \
         記録している。"
    );

    const WIN_LO: f64 = 3150.0;
    const WIN_HI: f64 = 3400.0;
    const MAX_TICKS: u64 = 6000;

    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(1), VehicleId(0));
    let gt = line_t(&world, GRID_S);
    world
        .spawn_with_driver(params(), GRID_S, gt, clean_reference_driver(), rng)
        .unwrap();

    let p = params();
    let env = sim_line::PerformanceEnvelope::from_params(&p);

    let mut peak_slip_f = 0.0_f64;
    let mut peak_slip_f_s = 0.0_f64;
    let mut peak_abs_he = 0.0_f64;
    let mut peak_abs_he_s = 0.0_f64;
    let mut first_lockup_s: Option<f64> = None; // slip_f が初めて 0.95 を超えた s。
    let mut cap_active_ticks = 0u64;
    let mut window_ticks = 0u64;
    let mut window_enter_tick: Option<u64> = None;
    let mut window_exit_tick: Option<u64> = None;
    let mut spun = false;
    let mut final_s = 0.0_f64;

    for tick_counter in 1..=MAX_TICKS {
        world.step_sim_tick();
        let s = world.vehicles()[0].coord.s;
        final_s = s;
        if world.vehicles()[0].vehicle.state().recovered_steps != 0 {
            spun = true;
        }
        if world.sim_tick() <= WARMUP_TICKS || !(WIN_LO..=WIN_HI).contains(&s) {
            if s > WIN_HI {
                break; // 窓を通り過ぎた（スピンで巻き戻っていない限り以降は測るものがない）。
            }
            continue;
        }
        window_ticks += 1;
        if window_enter_tick.is_none() {
            window_enter_tick = Some(tick_counter);
        }
        window_exit_tick = Some(tick_counter);

        let truth = reconstruct_truth(&world);
        if truth.heading_error.abs() > peak_abs_he {
            peak_abs_he = truth.heading_error.abs();
            peak_abs_he_s = s;
        }

        let st = world.vehicles()[0].vehicle.state();
        let slip_f = 0.5 * (st.wheels[0].slip_ratio.abs() + st.wheels[1].slip_ratio.abs());
        if slip_f > peak_slip_f {
            peak_slip_f = slip_f;
            peak_slip_f_s = s;
        }
        if slip_f > 0.95 && first_lockup_s.is_none() {
            first_lockup_s = Some(s);
        }

        let d = world.driver(VehicleId(0)).unwrap();
        let inp = d.last_input();
        let traj = world.racing_line().unwrap().trajectory();
        let kappa_traj = traj.curvature_at(truth.s);
        let v = truth.speed.max(0.0);
        let a_lat = v * v * kappa_traj.abs();
        let a_tyre = env.tyre_brake_decel(v, 0.0, 1.0, a_lat);
        let a_full = env.max_brake_decel;
        let cap = if a_tyre < a_full && a_full > 1.0e-6 {
            (a_tyre / a_full).clamp(0.0, 1.0)
        } else {
            1.0
        };
        // キャップが実際に効いている（ブレーキ出力がキャップ近傍で頭打ち）かの粗い判定。
        if inp.brake > 0.01 && (inp.brake - cap).abs() < 0.02 && cap < 0.99 {
            cap_active_ticks += 1;
        }
    }

    let section_ticks = match (window_enter_tick, window_exit_tick) {
        (Some(a), Some(b)) => b.saturating_sub(a) + 1,
        _ => 0,
    };
    let section_time_s = section_ticks as f64 * SIM_DT;

    eprintln!(
        "\n# 是正後（本テストの実測）: window s=[{WIN_LO},{WIN_HI}] final_s={final_s:.1} \
         spun_in_run={spun} section_time={section_time_s:.3}s ({section_ticks} ticks / \
         {window_ticks} 観測 tick) peak|slip_f|={peak_slip_f:.4}@s={peak_slip_f_s:.1} \
         peak|he|={peak_abs_he:.4}rad@s={peak_abs_he_s:.1} first_lockup_s={first_lockup_s:?} \
         cap_active_ticks={cap_active_ticks}"
    );
    eprintln!(
        "# 解釈（報告のみ・合否判定はしない）: peak|slip_f| が 1.0 未満（ロック未発生）であれば \
         (M2) が解消されたことの直接の証拠。cap_active_ticks>0 はキャップが実際にこの窓で \
         作用したことを示す。first_lockup_s がブレーキング区間（進入・トレイル）の中か、\
         それとも既知の K-7 スピン発症域（s≈3306-3340 以降）かで、(M2) 自体の効果と \
         K-7（未解決・別機構）の残存を切り分ける材料になる。"
    );

    assert!(peak_slip_f.is_finite() && peak_abs_he.is_finite());
}

// ============================================================================================
// TASK-2-19 §4: 交絡のない制動区間での (M2) 再観測（所見 M の消化）
// ============================================================================================
//
// 契約: `TODO.md` `## TASK-2-19` §4。`t_core_ai_diag_task218_brake_cap_downstream`（直上）と
// 同じ panic しない専用ループ構成を再利用する。プロダクションコードは読むだけ（凍結）。

/// 窓選定の根拠: s∈[1440,1520]（T3 進入）は TASK-2-12 Phase A'
/// （`t_core_ai_diag_task212_line_differential_admissibility`）が対照区間として使い、
/// `dr_over_psi=0.4482`（ヘアピンの半分未満の 0.5*worst 判定基準に僅差で届かない値）と
/// 記録した区間そのもの——追従に構造的な余裕があることが既存診断で確認済み。
/// K-7（ヘアピン、未解決・別機構）を避けるためにこの窓を選ぶ。
#[test]
#[ignore = "TASK-2-19 §4 の計測ジョブ（合否判定は報告内で行う・数値を残すのが目的）"]
fn t_core_ai_diag_task219_brake_cap_healthy_zone() {
    eprintln!(
        "# 窓選定の根拠: s∈[1440,1520]（T3 進入）は TASK-2-12 Phase A' の対照区間であり、\
         dr_over_psi=0.4482（ヘアピンの半分未満）と記録済み = 追従に余裕がある健全な区間。\
         K-7（ヘアピン、未解決・別機構）を避けるために選んだ。"
    );

    const WIN_LO: f64 = 1440.0;
    const WIN_HI: f64 = 1520.0;
    const MAX_TICKS: u64 = 4000;

    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(1), VehicleId(0));
    let gt = line_t(&world, GRID_S);
    world
        .spawn_with_driver(params(), GRID_S, gt, clean_reference_driver(), rng)
        .unwrap();

    let p = params();
    let env = sim_line::PerformanceEnvelope::from_params(&p);
    // `kappa_peak_verbatim`（`envelope_vs_vehicle.rs`）と同一式。別クレートのテストなので再掲。
    let kappa_peak = (std::f64::consts::FRAC_PI_2 / p.tyre.cx).dtan() / p.tyre.bx;

    let mut peak_slip_f = 0.0_f64;
    let mut peak_slip_f_v = 0.0_f64;
    let mut peak_slip_f_s = 0.0_f64;
    let mut cap_active_slip_f_max = 0.0_f64;
    let mut cap_active_ticks = 0u64;
    let mut window_ticks = 0u64;
    let mut window_enter_tick: Option<u64> = None;
    let mut window_exit_tick: Option<u64> = None;
    let mut v_sum = 0.0_f64;
    let mut v_target_sum = 0.0_f64;
    let mut spun = false;
    let mut final_s = 0.0_f64;

    eprintln!(
        "\n{:>8} {:>8} {:>8} {:>9} {:>9} {:>6} {:>8} {:>8} {:>9} {:>9}",
        "s", "v", "v_tgt", "brake", "pedal_cap", "capd?", "slip_f", "slip_r", "he", "a_lat"
    );

    for tick_counter in 1..=MAX_TICKS {
        world.step_sim_tick();
        let s = world.vehicles()[0].coord.s;
        final_s = s;
        if world.vehicles()[0].vehicle.state().recovered_steps != 0 {
            spun = true;
        }
        if world.sim_tick() <= WARMUP_TICKS || !(WIN_LO..=WIN_HI).contains(&s) {
            if s > WIN_HI {
                break; // 窓を通り過ぎた（以降は測るものがない）。
            }
            continue;
        }
        window_ticks += 1;
        if window_enter_tick.is_none() {
            window_enter_tick = Some(tick_counter);
        }
        window_exit_tick = Some(tick_counter);

        let truth = reconstruct_truth(&world);
        let st = world.vehicles()[0].vehicle.state();
        let slip_f = 0.5 * (st.wheels[0].slip_ratio.abs() + st.wheels[1].slip_ratio.abs());
        let slip_r = 0.5 * (st.wheels[2].slip_ratio.abs() + st.wheels[3].slip_ratio.abs());
        let v = truth.speed.max(0.0);
        v_sum += v;

        let d = world.driver(VehicleId(0)).unwrap();
        let inp = d.last_input();
        let plan = d.plan();
        v_target_sum += plan.v_target;
        let traj = world.racing_line().unwrap().trajectory();
        let kappa_traj = traj.curvature_at(truth.s);
        let a_lat = v * v * kappa_traj.abs();
        let a_tyre = env.tyre_brake_decel(v, 0.0, 1.0, a_lat);
        let a_full = env.max_brake_decel;
        let cap = if a_tyre < a_full && a_full > 1.0e-6 {
            (a_tyre / a_full).clamp(0.0, 1.0)
        } else {
            1.0
        };
        // キャップが実際に効いている（ブレーキ出力がキャップ近傍で頭打ち）かの粗い判定
        // （`t_core_ai_diag_task218_brake_cap_downstream` と同一の判定式）。
        let cap_active = inp.brake > 0.01 && (inp.brake - cap).abs() < 0.02 && cap < 0.99;
        if cap_active {
            cap_active_ticks += 1;
            if slip_f > cap_active_slip_f_max {
                cap_active_slip_f_max = slip_f;
            }
        }
        if slip_f > peak_slip_f {
            peak_slip_f = slip_f;
            peak_slip_f_v = v;
            peak_slip_f_s = s;
        }

        eprintln!(
            "{s:8.1} {v:8.3} {:8.3} {:9.4} {cap:9.4} {:>6} {slip_f:8.4} {slip_r:8.4} \
             {:9.4} {a_lat:9.4}",
            plan.v_target,
            inp.brake,
            if cap_active { "yes" } else { "" },
            truth.heading_error
        );
    }

    let section_ticks = match (window_enter_tick, window_exit_tick) {
        (Some(a), Some(b)) => b.saturating_sub(a) + 1,
        _ => 0,
    };
    let section_time_s = section_ticks as f64 * SIM_DT;
    let avg_v = if window_ticks > 0 {
        v_sum / window_ticks as f64
    } else {
        f64::NAN
    };
    let avg_v_target = if window_ticks > 0 {
        v_target_sum / window_ticks as f64
    } else {
        f64::NAN
    };
    let window_len_m = WIN_HI - WIN_LO;
    let section_avg_v_from_len = if section_time_s > 1e-9 {
        window_len_m / section_time_s
    } else {
        f64::NAN
    };
    let cap_active_frac = if window_ticks > 0 {
        cap_active_ticks as f64 / window_ticks as f64
    } else {
        f64::NAN
    };

    eprintln!(
        "\n# 集計: window s=[{WIN_LO},{WIN_HI}] final_s={final_s:.1} spun_in_run={spun} \
         section_time={section_time_s:.3}s ({section_ticks} ticks / {window_ticks} 観測 tick) \
         avg_v(tick平均)={avg_v:.3} avg_v(区間長/時間)={section_avg_v_from_len:.3} \
         avg_v_target={avg_v_target:.3} peak|slip_f|={peak_slip_f:.4}@s={peak_slip_f_s:.1},v={peak_slip_f_v:.3} \
         cap_active_ticks={cap_active_ticks} ({:.1}% of window) \
         cap_active時のslip_f最大={cap_active_slip_f_max:.4} kappa_peak={kappa_peak:.4}",
        cap_active_frac * 100.0
    );

    let healthy = window_ticks > 0 && avg_v >= 0.70 * avg_v_target;
    if window_ticks == 0 {
        eprintln!(
            "\n⚠ 停止条件（契約 §6）該当: 窓 s∈[{WIN_LO},{WIN_HI}] を一度も通過しなかった。\
             Architect へ報告する。"
        );
    } else if !healthy {
        eprintln!(
            "\n⚠ 停止条件（契約 §6）該当: この窓の平均速度 {avg_v:.3} が計画速度 {avg_v_target:.3} の \
             70% を下回った（{:.1}%）。窓が健全でない——Architect へ報告する。",
            100.0 * avg_v / avg_v_target
        );
    } else {
        eprintln!(
            "\n窓は健全（平均速度が計画速度の {:.1}% ≧ 70%）。以下 F-2-19 判定に進む。",
            100.0 * avg_v / avg_v_target
        );
        if cap_active_ticks == 0 {
            eprintln!(
                "\n=== F-2-19: 判定不能（この窓ではキャップが一度も作用しなかった。\
                 cap_active_ticks=0） ==="
            );
        } else if cap_active_slip_f_max <= kappa_peak {
            eprintln!(
                "\n=== 結論: F-2-19 成立 -> 健全区間ではキャップ作用時の slip_f 最大 \
                 ({cap_active_slip_f_max:.4}) が kappa_peak ({kappa_peak:.4}) 以下。\
                 (M2) は健全区間で是正されている。K-7 での残存ロックは K-7 自体の追従破綻\
                 （別機構・未解決）の従属現象である。 ==="
            );
        } else {
            eprintln!(
                "\n=== 結論: F-2-19 不成立 -> キャップ作用時でも slip_f 最大 \
                 ({cap_active_slip_f_max:.4}) が kappa_peak ({kappa_peak:.4}) を超える。\
                 所見 L の余裕ゼロが閉ループでも実害として現れている証拠——\
                 §3 の f_safe がそのまま是正の材料になる。 ==="
            );
        }
    }

    assert!(peak_slip_f.is_finite());
}

// =============================================================================================
// TASK-2-24 — ミスパルスに対する横方向外乱抑圧余裕（K-7 残存スピン再分類 + 直線クラスタ双子比較）
// 契約: `TODO.md`「## TASK-2-24」。プロダクションコード（crates/**/src/**）差分ゼロ。
// `rng_mistake` は独立ストリームで `error_rate=0.0` では 1 draw も消費しない
// （`driver.rs::maybe_make_mistake` の `p_tick > 0.0 && ...` 短絡）ことを利用し、
// 同一 (level, consistency, seed) の error_rate∈{0.0,0.5} を「ミスの有無だけが違う双子」
// として比較する。
//
// 実行: cargo test -p sim-core --release --test world_ai -- --ignored --nocapture task224
// =============================================================================================

/// §2.0 Pre-step で記録する 1 tick 分の `last_input()`（ビット比較用）。
#[derive(Clone, Copy, PartialEq)]
struct Task224InputBits {
    steer: u64,
    throttle: u64,
    brake: u64,
}

/// `error_rate` を指定した以外は `driver_model(level)` に `consistency` を上書きしたモデルで
/// `seed` から `MAX_TICKS` tick 分の `last_input()` をビット列として記録する。
fn record_task224_input_bits(
    seed: u64,
    level: f64,
    consistency: f64,
    error_rate: f64,
    max_ticks: u64,
) -> Vec<Task224InputBits> {
    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    let gt = line_t(&world, GRID_S);
    let mut m = driver_model(level);
    m.consistency = consistency;
    m.error_rate = error_rate;
    world
        .spawn_with_driver(params(), GRID_S, gt, m, rng)
        .unwrap();

    let mut out = Vec::with_capacity(max_ticks as usize);
    for _ in 0..max_ticks {
        world.step_sim_tick();
        let inp = world.driver(VehicleId(0)).unwrap().last_input();
        out.push(Task224InputBits {
            steer: inp.steer.to_bits(),
            throttle: inp.throttle.to_bits(),
            brake: inp.brake.to_bits(),
        });
    }
    out
}

/// 契約 §2.0 Pre-step:「`error_rate` のみが異なる双子は、最初のミス発火まで
/// ビット同一である」ことを実測で確認する。不成立なら **H-2-24-A/B は測定不能**として
/// panic し、以降の Phase A/B を実行しない（契約の停止条件）。
///
/// セルは契約が指定した `level=0.3, consistency=0.5, seed=1` に固定。
/// ミス発生率 `error_rate=0.5` での期待発火間隔は `1/(0.5*0.30Hz) ≈ 6.7 s`
/// （`driver.rs::MISTAKE_RATE_HZ=0.30`）なので `4000` tick（≈66.7 s）は十分な予算。
fn verify_task224_prestep_twin_independence() {
    const MAX_TICKS: u64 = 4000;
    const LEVEL: f64 = 0.3;
    const CONSISTENCY: f64 = 0.5;
    const SEED: u64 = 1;

    let clean = record_task224_input_bits(SEED, LEVEL, CONSISTENCY, 0.0, MAX_TICKS);
    let dirty = record_task224_input_bits(SEED, LEVEL, CONSISTENCY, 0.5, MAX_TICKS);
    assert_eq!(clean.len(), dirty.len());

    let first_diff = clean.iter().zip(dirty.iter()).position(|(a, b)| a != b);

    match first_diff {
        Some(i) => {
            eprintln!(
                "TASK-2-24 §2.0 pre-step: OK — level={LEVEL} consistency={CONSISTENCY} seed={SEED} \
                 の error_rate=0.0/0.5 双子は tick 0..{i} でビット同一、tick {i}（≈{:.2}s）で \
                 初めて分岐した。rng_mistake の独立性の実測確認。",
                i as f64 * SIM_DT
            );
        }
        None => {
            panic!(
                "TASK-2-24 §2.0 pre-step FAILED: level={LEVEL} consistency={CONSISTENCY} seed={SEED} \
                 の error_rate=0.0/0.5 双子が {MAX_TICKS} tick（≈{:.1}s）全区間でビット同一のままだった \
                 — {MAX_TICKS} tick 内でミスが 1 度も発火しなかったか、rng_mistake 独立性の前提が \
                 誤っている。H-2-24-A/B は測定不能。契約 §2.0 の停止条件により Phase A/B を実行せず \
                 停止する。",
                MAX_TICKS as f64 * SIM_DT
            );
        }
    }
}

/// TASK-2-24 の窓内計測 1 tick 分。
#[derive(Clone, Copy)]
struct Task224Row {
    tick: u64,
    s: f64,
    t: f64,
    t_ref: f64,
    /// `min(t_left - t_ref, t_ref - t_right)`（負なら基準線自体がコリドー外＝異常）。
    margin_to_limit: f64,
    speed: f64,
    v_target: f64,
    v_cap: f64,
    brake: f64,
    throttle: f64,
    steer: f64,
    beta: f64,
}

/// 1 セル（`LAP_TARGET` 周・`SWEEP_MAX_TICKS` 上限）を走らせ、指定した `s` 窓群の中の
/// tick だけを `Task224Row` として記録しつつ、`t_core_ai_11` と同じ封じ込め／スピン判定を
/// 並行して行う。`corridor` は `t_core_ai_11_robustness_sweep` と同じパターンで
/// 呼び出し側が別 `World` から一度だけ取り出したものを使い回す。
fn run_task224_cell(
    seed: u64,
    model: DriverModel,
    corridor: &sim_line::Corridor,
    windows: &[(f64, f64)],
) -> (SweepOutcome, Vec<Task224Row>) {
    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    let gt = line_t(&world, GRID_S);
    world
        .spawn_with_driver(params(), GRID_S, gt, model, rng)
        .expect("spawn_with_driver should not fail for a TASK-2-24 cell");

    let mut out = SweepOutcome {
        laps_completed: 0,
        lap_times: Vec::new(),
        max_excursion: 0.0,
        max_excursion_s: 0.0,
        spun: false,
        spin_s: 0.0,
    };
    let mut rows = Vec::new();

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

            if windows.iter().any(|&(lo, hi)| s >= lo && s <= hi) {
                let traj = world.racing_line().unwrap().trajectory();
                let sp = world.racing_line().unwrap().speed_profile();
                let d = world.driver(VehicleId(0)).unwrap();
                let per = d.perceived();
                let plan = d.plan();
                let inp = d.last_input();
                let beta = reconstruct_truth(&world).sideslip;
                let t_ref = traj.t_at(s);
                rows.push(Task224Row {
                    tick: world.sim_tick(),
                    s,
                    t,
                    t_ref,
                    margin_to_limit: (t_left - t_ref).min(t_ref - t_right),
                    speed: per.speed,
                    v_target: plan.v_target,
                    v_cap: sp.v_at(s),
                    brake: inp.brake,
                    throttle: inp.throttle,
                    steer: inp.steer,
                    beta,
                });
            }
        }

        if laps >= LAP_TARGET {
            out.laps_completed = laps;
            break;
        }
    }

    (out, rows)
}

fn print_task224_rows(label: &str, rows: &[Task224Row]) {
    eprintln!(
        "\n# TASK-2-24 {label}\n{:>6} {:>8} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>6} {:>6} {:>7} {:>7}",
        "tick", "s", "t", "t_ref", "margin", "speed", "v_tgt", "v_cap", "brake", "thr", "steer", "beta"
    );
    for r in rows {
        eprintln!(
            "{:6} {:8.1} {:7.3} {:7.3} {:7.3} {:7.2} {:7.2} {:7.2} {:6.3} {:6.3} {:7.4} {:7.4}",
            r.tick,
            r.s,
            r.t,
            r.t_ref,
            r.margin_to_limit,
            r.speed,
            r.v_target,
            r.v_cap,
            r.brake,
            r.throttle,
            r.steer,
            r.beta,
        );
    }
}

#[test]
#[ignore = "diagnostic: TASK-2-24 Phase A - K-7 residual spin reclassification (H-2-24-A)"]
fn t_core_ai_diag_task224_k7_residual() {
    verify_task224_prestep_twin_independence();

    let cw = world_with_line();
    let corridor = cw.racing_line().unwrap().corridor();
    let window = [(3150.0_f64, 3400.0_f64)];

    // 契約 §2.2 が指定した残存スピン 3 セル（consistency=0.5, error_rate=0.5 が固定条件）。
    let cells: [(f64, u64); 3] = [(0.3, 2), (0.7, 3), (0.9, 1)];

    let mut summary = Vec::new();
    for (level, seed) in cells {
        for &error_rate in &[0.5_f64, 0.0_f64] {
            let mut m = driver_model(level);
            m.consistency = 0.5;
            m.error_rate = error_rate;
            let (outcome, rows) = run_task224_cell(seed, m, corridor, &window);
            let max_v_over_vcap = rows
                .iter()
                .fold(0.0_f64, |acc, r| acc.max(r.speed / r.v_cap.max(1e-6)));

            print_task224_rows(
                &format!("Phase A: level={level} seed={seed} error_rate={error_rate}"),
                &rows,
            );
            eprintln!(
                "TASK-2-24 Phase A summary: level={level} seed={seed} error_rate={error_rate}: \
                 max(speed/v_cap)={max_v_over_vcap:.4} spun={} spin_s={:.1} \
                 laps_completed={}/{LAP_TARGET} max_excursion={:.3}m@s={:.1} rows={}",
                outcome.spun,
                outcome.spin_s,
                outcome.laps_completed,
                outcome.max_excursion,
                outcome.max_excursion_s,
                rows.len()
            );
            summary.push((level, seed, error_rate, max_v_over_vcap, outcome.spun));
        }
    }

    eprintln!("\n# TASK-2-24 H-2-24-A 判定材料（機械的に §3 を当てはめること）");
    for (level, seed, error_rate, max_v_over_vcap, spun) in &summary {
        eprintln!(
            "  level={level} seed={seed} error_rate={error_rate}: max(v/v_cap)={max_v_over_vcap:.4} \
             (>1.02? {}) spun={spun}",
            *max_v_over_vcap > 1.02
        );
    }

    assert!(!summary.is_empty());
}

#[test]
#[ignore = "diagnostic: TASK-2-24 Phase B - straight-line excursion twins (H-2-24-B)"]
fn t_core_ai_diag_task224_straight_twins() {
    let cw = world_with_line();
    let corridor = cw.racing_line().unwrap().corridor();
    let windows = [(1150.0_f64, 1400.0_f64), (3450.0_f64, 3540.0_f64)];

    // 契約 §2.3 が指定した直線クラスタ 3 セル（いずれも完走・スピン非汚染の既存観測）。
    struct Cell {
        label: &'static str,
        level: f64,
        consistency: f64,
        seed: u64,
        balanced: bool,
    }
    let cells = [
        Cell {
            label: "balanced() seed=3",
            level: 0.0,
            consistency: 0.0,
            seed: 3,
            balanced: true,
        },
        Cell {
            label: "level=0.9 consistency=0.5 seed=2",
            level: 0.9,
            consistency: 0.5,
            seed: 2,
            balanced: false,
        },
        Cell {
            label: "level=0.3 consistency=0.5 seed=3",
            level: 0.3,
            consistency: 0.5,
            seed: 3,
            balanced: false,
        },
    ];

    let mut summary = Vec::new();
    for cell in &cells {
        for &error_rate in &[0.5_f64, 0.0_f64] {
            let m = if cell.balanced {
                let mut b = DriverModel::balanced();
                b.error_rate = error_rate;
                b
            } else {
                let mut m = driver_model(cell.level);
                m.consistency = cell.consistency;
                m.error_rate = error_rate;
                m
            };
            let (outcome, rows) = run_task224_cell(cell.seed, m, corridor, &windows);

            let w1: Vec<_> = rows.iter().filter(|r| r.s <= 1400.0).cloned().collect();
            let w2: Vec<_> = rows.iter().filter(|r| r.s > 1400.0).cloned().collect();
            print_task224_rows(
                &format!(
                    "Phase B W1[1150,1400]: {} error_rate={error_rate}",
                    cell.label
                ),
                &w1,
            );
            print_task224_rows(
                &format!(
                    "Phase B W2[3450,3540]: {} error_rate={error_rate}",
                    cell.label
                ),
                &w2,
            );

            let max_dev_w1 = w1
                .iter()
                .fold(0.0_f64, |acc, r| acc.max((r.t - r.t_ref).abs()));
            let max_dev_w2 = w2
                .iter()
                .fold(0.0_f64, |acc, r| acc.max((r.t - r.t_ref).abs()));
            let min_margin_w1 = w1
                .iter()
                .fold(f64::INFINITY, |acc, r| acc.min(r.margin_to_limit));
            let min_margin_w2 = w2
                .iter()
                .fold(f64::INFINITY, |acc, r| acc.min(r.margin_to_limit));

            eprintln!(
                "TASK-2-24 Phase B summary: {} error_rate={error_rate}: \
                 W1 max|t-t_ref|={max_dev_w1:.4} min_margin={min_margin_w1:.4} | \
                 W2 max|t-t_ref|={max_dev_w2:.4} min_margin={min_margin_w2:.4} | \
                 spun={} laps_completed={}/{LAP_TARGET} max_excursion={:.3}m@s={:.1}",
                cell.label,
                outcome.spun,
                outcome.laps_completed,
                outcome.max_excursion,
                outcome.max_excursion_s,
            );
            summary.push((
                cell.label,
                error_rate,
                max_dev_w1,
                min_margin_w1,
                max_dev_w2,
                min_margin_w2,
            ));
        }
    }

    eprintln!("\n# TASK-2-24 H-2-24-B 判定材料（機械的に §3 を当てはめること）");
    for (label, error_rate, max_dev_w1, min_margin_w1, max_dev_w2, min_margin_w2) in &summary {
        eprintln!(
            "  {label} error_rate={error_rate}: \
             W1 max|t-t_ref|={max_dev_w1:.4} vs 0.5*margin={:.4} (成立?{}) | \
             W2 max|t-t_ref|={max_dev_w2:.4} vs 0.5*margin={:.4} (成立?{})",
            0.5 * min_margin_w1,
            *max_dev_w1 < 0.5 * min_margin_w1,
            0.5 * min_margin_w2,
            *max_dev_w2 < 0.5 * min_margin_w2,
        );
    }

    assert!(!summary.is_empty());
}

// =============================================================================================
// TASK-2-25 — 直線クラスタの機構判別（遅れ vs 定常オフセット）+ K-7 横限界利用率の定量
// 契約: `TODO.md`「## TASK-2-25」。プロダクションコード（crates/**/src/**）差分ゼロ。
// TASK-2-24 Architect 裁定の計測器規約を適用: (1) 比・誤差は必ず同一フレーム（真値 vs
// 真値）で評価する（`Driver::perceived()` と混在させない）、(2) 窓 raw max を破綻の
// 順序統計量として使わない、(3) スピンした場合はスピン検出 tick で記録を打ち切る。
//
// 実行: cargo test -p sim-core --release --test world_ai -- --ignored --nocapture task225
// =============================================================================================

/// `planner.rs::TAU_T_TARGET` の逐語転記（診断用・調整禁止）。
const TASK225_TAU_T_TARGET: f64 = 0.25;
/// `speed.rs::SpeedProfile::A_LAT_SAFETY` の逐語転記（診断用・調整禁止）。
const TASK225_A_LAT_SAFETY: f64 = 0.95;

/// 真値 `(s, t, speed)` 1 点。`lookahead_m` は同 tick の `Plan::lookahead_m`
/// （production の実値・逐語転記なし）。
#[derive(Clone, Copy)]
struct TruthPoint {
    s: f64,
    t: f64,
    speed: f64,
    lookahead_m: f64,
}

/// 1 セルを走らせ、指定した `s` 窓群の中の真値 `(s, t, speed, lookahead_m)` を記録する。
/// スピンを検出したらその tick で記録を打ち切る（計測器規約 (3)）。
fn run_task225_truth(
    seed: u64,
    model: DriverModel,
    corridor: &sim_line::Corridor,
    windows: &[(f64, f64)],
) -> (SweepOutcome, Vec<TruthPoint>) {
    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    let gt = line_t(&world, GRID_S);
    world
        .spawn_with_driver(params(), GRID_S, gt, model, rng)
        .expect("spawn_with_driver should not fail for a TASK-2-25 cell");

    let mut out = SweepOutcome {
        laps_completed: 0,
        lap_times: Vec::new(),
        max_excursion: 0.0,
        max_excursion_s: 0.0,
        spun: false,
        spin_s: 0.0,
    };
    let mut rows = Vec::new();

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
            if out.spun {
                break;
            }
            if windows.iter().any(|&(lo, hi)| s >= lo && s <= hi) {
                let speed = e.vehicle.state().forward_speed();
                let lookahead_m = world.driver(VehicleId(0)).unwrap().plan().lookahead_m;
                rows.push(TruthPoint {
                    s,
                    t,
                    speed,
                    lookahead_m,
                });
            }
        }

        if laps >= LAP_TARGET {
            out.laps_completed = laps;
            break;
        }
    }

    (out, rows)
}

struct Task225StraightCell {
    label: &'static str,
    level: f64,
    consistency: f64,
    seed: u64,
    balanced: bool,
}

fn task225_straight_cells() -> [Task225StraightCell; 3] {
    [
        Task225StraightCell {
            label: "balanced() seed=3",
            level: 0.0,
            consistency: 0.0,
            seed: 3,
            balanced: true,
        },
        Task225StraightCell {
            label: "level=0.9 consistency=0.5 seed=2",
            level: 0.9,
            consistency: 0.5,
            seed: 2,
            balanced: false,
        },
        Task225StraightCell {
            label: "level=0.3 consistency=0.5 seed=3",
            level: 0.3,
            consistency: 0.5,
            seed: 3,
            balanced: false,
        },
    ]
}

#[test]
#[ignore = "diagnostic: TASK-2-25 Phase 0 - H-2-25-A straight-cluster lag-vs-offset discrimination"]
fn t_core_ai_diag_task225_lag_vs_offset() {
    let cw = world_with_line();
    let corridor = cw.racing_line().unwrap().corridor();
    let traj = cw.racing_line().unwrap().trajectory();

    let cells = task225_straight_cells();
    let windows_named: [(&str, f64, f64); 2] = [("W1", 1150.0, 1400.0), ("W2", 3450.0, 3540.0)];
    let windows: [(f64, f64); 2] = [
        (windows_named[0].1, windows_named[0].2),
        (windows_named[1].1, windows_named[1].2),
    ];

    let mut summary = Vec::new();
    for cell in &cells {
        let m = if cell.balanced {
            let mut b = DriverModel::balanced();
            b.error_rate = 0.0;
            b
        } else {
            let mut m = driver_model(cell.level);
            m.consistency = cell.consistency;
            m.error_rate = 0.0;
            m
        };
        let (outcome, rows) = run_task225_truth(cell.seed, m, corridor, &windows);
        eprintln!(
            "\nTASK-2-25 H-2-25-A: {} — spun={} laps_completed={}/{LAP_TARGET} \
             max_excursion={:.3}m@s={:.1}",
            cell.label,
            outcome.spun,
            outcome.laps_completed,
            outcome.max_excursion,
            outcome.max_excursion_s
        );

        for &(name, lo, hi) in &windows_named {
            let w: Vec<_> = rows
                .iter()
                .filter(|p| p.s >= lo && p.s <= hi)
                .cloned()
                .collect();
            if w.is_empty() {
                eprintln!("  {name}[{lo},{hi}]: 窓が空（スピン等でこの窓に到達しなかった）");
                continue;
            }
            let max_e = w
                .iter()
                .fold(0.0_f64, |acc, p| acc.max((p.t - traj.t_at(p.s)).abs()));

            // TASK-2-26 §2: 掃引を Δ∈[-60,+60] へ拡張。負の Δ は「先読み方向」
            // （t_ref(s-Δ) = t_ref(s+|Δ|)）に対応し、H-2-26（先行オフセット）を
            // 検出できる向き。
            let mut best_delta = 0.0_f64;
            let mut best_r = f64::INFINITY;
            for step in -60..=60i32 {
                let delta = step as f64;
                let r = w.iter().fold(0.0_f64, |acc, p| {
                    acc.max((p.t - traj.t_at(p.s - delta)).abs())
                });
                if r < best_r {
                    best_r = r;
                    best_delta = delta;
                }
            }

            let v_typ = w.iter().map(|p| p.speed).sum::<f64>() / w.len() as f64;
            let v_ref_delay = v_typ * (TASK225_TAU_T_TARGET + m.reaction_time);
            let l_d = w.iter().map(|p| p.lookahead_m).sum::<f64>() / w.len() as f64;
            let halved = best_r < 0.5 * max_e;
            // TASK-2-26 §2 ゲート条件。
            let gate_sign = best_delta < 0.0;
            let gate_magnitude = (best_delta - (-l_d)).abs() <= 0.5 * l_d;
            let gate_r = best_r <= 0.6 * max_e;
            let gate_pass = gate_sign && gate_magnitude && gate_r;

            eprintln!(
                "  {name}[{lo},{hi}]: max|e(s)|={max_e:.4} Δ*={best_delta:.0}m R(Δ*)={best_r:.4} \
                 R(Δ*)/max|e|={:.4} (半減?{halved}) v_typ={v_typ:.2} \
                 v_typ*(TAU_T_TARGET+reaction_time)={v_ref_delay:.2}m L_d(avg lookahead_m)={l_d:.2}m \
                 -L_d={:.2}m ゲート: sign={gate_sign} magnitude={gate_magnitude} r={gate_r} => {}",
                best_r / max_e.max(1e-9),
                -l_d,
                if gate_pass { "PASS" } else { "FAIL" }
            );
            summary.push((
                cell.label, name, max_e, best_delta, best_r, halved, l_d, gate_pass,
            ));
        }
    }

    eprintln!("\n# TASK-2-26 §2 Phase 0 ゲート判定材料（機械的に当てはめること）");
    let all_gate_pass = summary
        .iter()
        .all(|&(_, _, _, _, _, _, _, gate_pass)| gate_pass);
    for (label, name, max_e, best_delta, best_r, _halved, l_d, gate_pass) in &summary {
        eprintln!(
            "  {label} {name}: max|e|={max_e:.4} Δ*={best_delta:.0} R(Δ*)={best_r:.4} \
             L_d={l_d:.2} -L_d={:.2} gate={gate_pass}",
            -l_d
        );
    }
    eprintln!(
        "  => TASK-2-26 §2 ゲート {}（H-2-26 を{}）",
        if all_gate_pass { "成立" } else { "不成立" },
        if all_gate_pass {
            "支持する（Phase 1 は人間承認後に進めてよい）"
        } else {
            "支持しない（Phase 1 へ進まず停止・報告）"
        }
    );

    assert!(!summary.is_empty());
}

#[derive(Clone, Copy)]
struct Task225LatRow {
    s: f64,
    speed: f64,
    v_target: f64,
    v_cap: f64,
    kappa_traj: f64,
    a_lat_cap: f64,
    u: f64,
}

#[allow(clippy::too_many_arguments)]
fn run_task225_lat_cap(
    seed: u64,
    model: DriverModel,
    envelope: &sim_line::PerformanceEnvelope,
    corridor: &sim_line::Corridor,
    window: (f64, f64),
) -> (SweepOutcome, Vec<Task225LatRow>) {
    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    let gt = line_t(&world, GRID_S);
    world
        .spawn_with_driver(params(), GRID_S, gt, model, rng)
        .expect("spawn_with_driver should not fail for a TASK-2-25 cell");

    let mut out = SweepOutcome {
        laps_completed: 0,
        lap_times: Vec::new(),
        max_excursion: 0.0,
        max_excursion_s: 0.0,
        spun: false,
        spin_s: 0.0,
    };
    let mut rows = Vec::new();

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
            let truth = reconstruct_truth(&world);
            if !out.spun && truth.sideslip.abs() > SPIN_BETA_RAD {
                out.spun = true;
                out.spin_s = s;
            }
            if out.spun {
                break;
            }
            if s >= window.0 && s <= window.1 {
                let speed = truth.speed.max(0.0);
                let traj = world.racing_line().unwrap().trajectory();
                let sp = world.racing_line().unwrap().speed_profile();
                let plan = world.driver(VehicleId(0)).unwrap().plan();
                let kappa_traj = traj.curvature_at(s);
                let track = world.track();
                let bank = track.frame_at(s).banking;
                let grip = track
                    .surface_at(sim_track::TrackCoord::new(s, t))
                    .properties()
                    .grip_multiplier;
                let sign = kappa_traj.signum();
                let a_lat_cap =
                    envelope.max_lat_accel(speed, bank, grip, sign) * TASK225_A_LAT_SAFETY;
                let u = speed * speed * kappa_traj.abs() / a_lat_cap.max(1e-6);
                rows.push(Task225LatRow {
                    s,
                    speed,
                    v_target: plan.v_target,
                    v_cap: sp.v_at(s),
                    kappa_traj,
                    a_lat_cap,
                    u,
                });
            }
        }

        if laps >= LAP_TARGET {
            out.laps_completed = laps;
            break;
        }
    }

    (out, rows)
}

#[test]
#[ignore = "diagnostic: TASK-2-25 Phase 0 - H-2-25-B K-7 lateral-limit utilisation"]
fn t_core_ai_diag_task225_k7_lat_utilisation() {
    let cw = world_with_line();
    let corridor = cw.racing_line().unwrap().corridor();
    let p = params();
    let envelope = sim_line::PerformanceEnvelope::from_params(&p);
    let window = (3150.0_f64, 3400.0_f64);

    // 契約 §3.2 が指定した TASK-2-24 Phase A と同じ 3 セル（error_rate=0.0 固定）。
    let cells: [(f64, u64); 3] = [(0.3, 2), (0.7, 3), (0.9, 1)];

    let mut summary = Vec::new();
    for (level, seed) in cells {
        let mut m = driver_model(level);
        m.consistency = 0.5;
        m.error_rate = 0.0;
        let (outcome, rows) = run_task225_lat_cap(seed, m, &envelope, corridor, window);

        if rows.is_empty() {
            eprintln!(
                "TASK-2-25 H-2-25-B: level={level} seed={seed}: 窓が空（スピン等で到達しなかった）"
            );
            continue;
        }

        eprintln!(
            "\n# TASK-2-25 H-2-25-B per-tick: level={level} seed={seed}\n{:>8} {:>7} {:>7} {:>7} \
             {:>9} {:>9} {:>7}",
            "s", "speed", "v_tgt", "v_cap", "kappa_tj", "a_lat_cap", "u"
        );
        for r in &rows {
            eprintln!(
                "{:8.1} {:7.2} {:7.2} {:7.2} {:9.4} {:9.3} {:7.4}",
                r.s, r.speed, r.v_target, r.v_cap, r.kappa_traj, r.a_lat_cap, r.u
            );
        }

        let max_u = rows.iter().fold(0.0_f64, |acc, r| acc.max(r.u));
        let apex = rows
            .iter()
            .min_by(|a, b| a.v_cap.partial_cmp(&b.v_cap).unwrap())
            .unwrap();
        let max_over_target = rows
            .iter()
            .fold(f64::NEG_INFINITY, |acc, r| acc.max(r.speed - r.v_target));

        eprintln!(
            "TASK-2-25 H-2-25-B: level={level} seed={seed}: max_u={max_u:.4} \
             apex(v_cap_min={:.2}@s={:.1})_speed/v_cap={:.4} max(speed-v_target)={max_over_target:.3} \
             spun={} laps_completed={}/{LAP_TARGET} max_excursion={:.3}m@s={:.1} rows={}",
            apex.v_cap,
            apex.s,
            apex.speed / apex.v_cap.max(1e-6),
            outcome.spun,
            outcome.laps_completed,
            outcome.max_excursion,
            outcome.max_excursion_s,
            rows.len()
        );
        summary.push((level, seed, max_u));
    }

    eprintln!("\n# TASK-2-25 H-2-25-B 判定材料（機械的に §4 を当てはめること）");
    let all_within = summary.iter().all(|&(_, _, max_u)| max_u <= 1.0);
    for (level, seed, max_u) in &summary {
        eprintln!(
            "  level={level} seed={seed}: max_u={max_u:.4} (>1.0? {})",
            *max_u > 1.0
        );
    }
    eprintln!(
        "  => H-2-25-B {}",
        if all_within { "成立" } else { "不成立" }
    );

    assert!(!summary.is_empty());
}

// =============================================================================================
// TASK-2-27 Phase A — K-7 脱出での曲率権限二重供給の診断（H-2-27）
// 契約: `TODO.md`「### TASK-2-26 Phase 2 — Architect 裁定」節 Phase A。
// プロダクションコード（crates/**/src/**）差分ゼロ。`delta_pp`（新式・production と
// 同一）と `delta_pp_old`（旧式・独立再現）、`delta_ff` を診断側で独立に再構成する。
// `diag_tick_line`（既存・TASK-2-11 系列が依存）とは別関数——既存の計測履歴を
// 汚染しないため触らない。
//
// 実行: cargo test -p sim-core --release --test world_ai -- --ignored --nocapture task227
// =============================================================================================

#[derive(Clone, Copy)]
struct Task227Row {
    s: f64,
    v: f64,
    he: f64,
    e_lat: f64,
    kappa_traj: f64,
    theta_ref: f64,
    lookahead_m: f64,
    chord: f64,
    delta_pp: f64,
    delta_pp_old: f64,
    delta_ff: f64,
}

/// TASK-2-26 §3 の新式（production `controller.rs` §1 の逐語再現）で `delta_pp` を計算する。
fn task227_delta_pp_new(
    w: &World,
    per: &sim_driver::PerceivedSelf,
    plan: &sim_driver::Plan,
    wheelbase: f64,
) -> (f64, f64, f64) {
    let track = w.track();
    let traj = w.racing_line().unwrap().trajectory();
    let he = per.heading_error;
    let aim_s = track.wrap_s(plan.aim_s);

    let veh_frame = track.frame_at(per.s);
    let veh_pos = veh_frame.position + veh_frame.lateral * per.t;
    let track_tan_yaw = (-veh_frame.tangent.z).datan2(veh_frame.tangent.x);
    let traj_heading = traj.heading_offset_at(per.s);
    let veh_yaw = track_tan_yaw + traj_heading + he;
    let forward_v = sim_math::Vec3::new(veh_yaw.dcos(), 0.0, -veh_yaw.dsin());
    let left_v = sim_math::Vec3::new(-veh_yaw.dsin(), 0.0, -veh_yaw.dcos());

    let aim_world = traj.world_at(aim_s, track);
    let diff = aim_world - veh_pos;
    let x_v = diff.dot(forward_v);
    let y_v = diff.dot(left_v);
    let alpha = y_v.datan2(x_v.max(1e-3));
    let chord = (x_v * x_v + y_v * y_v).sqrt().max(1e-3);
    let delta_pp = (2.0 * wheelbase * alpha.dsin()).datan2(chord);
    (delta_pp, chord, traj_heading)
}

/// TASK-2-26 是正前の旧式（`controller.rs` §1 の旧実装の逐語再現）で `delta_pp` を計算する。
fn task227_delta_pp_old(
    w: &World,
    per: &sim_driver::PerceivedSelf,
    plan: &sim_driver::Plan,
    wheelbase: f64,
) -> f64 {
    let track = w.track();
    let traj = w.racing_line().unwrap().trajectory();
    let he = per.heading_error;
    let aim_s = track.wrap_s(plan.aim_s);
    let aim_t = traj.t_at(aim_s);
    let lon = plan.lookahead_m.max(1e-3);
    let lat = aim_t - per.t;
    let x_v = he.dcos() * lon + he.dsin() * lat;
    let y_v = -he.dsin() * lon + he.dcos() * lat;
    let alpha = y_v.datan2(x_v.max(1e-3));
    (2.0 * wheelbase * alpha.dsin()).datan2(plan.lookahead_m.max(1e-3))
}

#[test]
#[ignore = "diagnostic: TASK-2-27 Phase A - K-7 exit curvature-authority double-supply (H-2-27)"]
fn t_core_ai_diag_task227_curvature_authority() {
    let p = params();
    let wheelbase = p.dimensions.wheelbase;
    let max_steer = p.steering.max_steer_angle;

    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(1), VehicleId(0));
    let gt = line_t(&world, GRID_S);
    let mut m = driver_model(0.3);
    m.consistency = 0.5;
    m.error_rate = 0.0;
    world
        .spawn_with_driver(params(), GRID_S, gt, m, rng)
        .unwrap();

    let mut rows = Vec::new();
    eprintln!(
        "\n{:>8} {:>6} {:>7} {:>7} {:>8} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7}",
        "s",
        "v",
        "he",
        "e_lat",
        "kappa_tj",
        "theta_r",
        "lka_m",
        "chord",
        "d_pp",
        "d_pp_old",
        "d_ff"
    );
    for _ in 0..20_000u64 {
        world.step_sim_tick();
        let s = world.vehicles()[0].coord.s;
        if world.sim_tick() > WARMUP_TICKS && (3250.0..=3450.0).contains(&s) {
            let track = world.track();
            let traj = world.racing_line().unwrap().trajectory();
            let d = world.driver(VehicleId(0)).unwrap();
            let per = d.perceived();
            let plan = d.plan();

            let (delta_pp, chord, theta_ref) = task227_delta_pp_new(&world, per, plan, wheelbase);
            let delta_pp_old = task227_delta_pp_old(&world, per, plan, wheelbase);
            let kappa_traj = traj.curvature_at(per.s);
            let a_lat_demand = per.speed * per.speed * kappa_traj;
            let delta_ff = ((wheelbase * kappa_traj).datan()
                + ctrl_consts::K_UNDERSTEER * a_lat_demand)
                .clamp(-max_steer, max_steer);
            let e_lat = per.t - traj.t_at(per.s);

            let row = Task227Row {
                s: per.s,
                v: per.speed,
                he: per.heading_error,
                e_lat,
                kappa_traj,
                theta_ref,
                lookahead_m: plan.lookahead_m,
                chord,
                delta_pp,
                delta_pp_old,
                delta_ff,
            };
            eprintln!(
                "{:8.1} {:6.2} {:7.4} {:7.3} {:8.4} {:7.4} {:7.2} {:7.2} {:7.4} {:7.4} {:7.4}",
                row.s,
                row.v,
                row.he,
                row.e_lat,
                row.kappa_traj,
                row.theta_ref,
                row.lookahead_m,
                row.chord,
                row.delta_pp,
                row.delta_pp_old,
                row.delta_ff
            );
            rows.push(row);
            let _ = track; // 束縛のみ（frame_at は task227_delta_pp_* 内部で使用）。
        }
        if s > 3450.0 {
            break;
        }
    }

    assert!(!rows.is_empty(), "window s∈[3250,3450] was never reached");

    // P-A1: step 5（弦長分母）が不活性か。
    let max_denom_dev = rows.iter().fold(0.0_f64, |acc, r| {
        acc.max((r.lookahead_m / r.chord - 1.0).abs())
    });
    let p_a1 = max_denom_dev < 0.05;
    eprintln!(
        "\nP-A1 (chord denominator inert): max|lookahead_m/chord - 1| = {max_denom_dev:.4} => {}",
        if p_a1 { "成立" } else { "不成立" }
    );

    // P-A2: 曲率二重供給（s∈[3300,3360]）。
    let win2: Vec<_> = rows
        .iter()
        .filter(|r| (3300.0..=3360.0).contains(&r.s))
        .collect();
    let mean_abs = |f: fn(&Task227Row) -> f64, rs: &[&Task227Row]| -> f64 {
        rs.iter().map(|r| f(r).abs()).sum::<f64>() / rs.len().max(1) as f64
    };
    let mean_l_kappa = win2
        .iter()
        .map(|r| (wheelbase * r.kappa_traj).abs())
        .sum::<f64>()
        / win2.len().max(1) as f64;
    let mean_dev_new = win2
        .iter()
        .map(|r| (r.delta_pp - wheelbase * r.kappa_traj).abs())
        .sum::<f64>()
        / win2.len().max(1) as f64;
    let mean_abs_old = mean_abs(|r| r.delta_pp_old, &win2);
    let p_a2 = mean_dev_new < 0.3 * mean_l_kappa && mean_abs_old < 0.5 * mean_l_kappa;
    eprintln!(
        "P-A2 (curvature double-supply): mean|d_pp-L*kappa|={mean_dev_new:.4} (< {:.4}?) \
         mean|d_pp_old|={mean_abs_old:.4} (< {:.4}?) mean(L*kappa)={mean_l_kappa:.4} => {}",
        0.3 * mean_l_kappa,
        0.5 * mean_l_kappa,
        if p_a2 { "成立" } else { "不成立" }
    );

    // P-A3: 脱出での権限ステップ（s∈[3350,3370]）。
    let win3: Vec<_> = rows
        .iter()
        .filter(|r| (3350.0..=3370.0).contains(&r.s))
        .collect();
    let max_step = win3.iter().fold(0.0_f64, |acc, r| {
        acc.max((r.delta_pp - r.delta_pp_old).abs())
    });
    let p_a3 = max_step > 0.10;
    eprintln!(
        "P-A3 (exit authority step): max|d_pp-d_pp_old| in s∈[3350,3370] = {max_step:.4} rad => {}",
        if p_a3 { "成立" } else { "不成立" }
    );

    eprintln!(
        "\n=== TASK-2-27 Phase A 判定: P-A1={p_a1} P-A2={p_a2} P-A3={p_a3} => Phase B {} ===",
        if p_a2 && p_a3 {
            "実施可（P-A2∧P-A3 成立）"
        } else {
            "不可・Architect へ差し戻し"
        }
    );
}

// =============================================================================================
// TASK-2-28 — Phase 2 受け入れゲートの台帳復元 + K-7 残存スピンの機構同定
// 契約: `TODO.md`「## TASK-2-28」。プロダクションコード（crates/**/src/**）差分ゼロ。
// H-2-28: K-7 残存スピンは `mistake_brake_bias` が `tyre_brake_pedal_cap` の下流で
// 加算される合成順序に起因する（`controller.rs` §縦方向）。
// =============================================================================================

/// §2.2 の 1 tick 分の記録行（真値フレームのみ・知覚フレームとの混在を避ける）。
#[derive(Clone, Copy)]
struct Task228Row {
    tick: u64,
    s: f64,
    speed: f64,
    beta: f64,
    yaw_rate: f64,
    heading_error: f64,
    mistake_brake_bias: f64,
    mistake_steer_bias: f64,
    ticks_since_mistake: u64,
    brake: f64,
    throttle: f64,
    steer: f64,
    /// [FL, FR, RL, RR]（`sim_vehicle::state::WheelIndex` の並び）。
    slip_ratio: [f64; 4],
    grip_usage: [f64; 4],
    kappa_traj: f64,
}

/// `run_task224_cell` の窓/停止条件を「初回スピン tick で打ち切る」よう変更した派生。
/// 既存関数は改変しない（純加算）。
fn run_task228_cell(
    seed: u64,
    model: DriverModel,
    window: (f64, f64),
) -> (bool, f64, Vec<Task228Row>) {
    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    let gt = line_t(&world, GRID_S);
    world
        .spawn_with_driver(params(), GRID_S, gt, model, rng)
        .expect("spawn_with_driver should not fail for a TASK-2-28 cell");

    let mut rows = Vec::new();
    let mut spun = false;
    let mut spin_s = 0.0_f64;

    for _ in 0..SWEEP_MAX_TICKS {
        world.step_sim_tick();
        let e = &world.vehicles()[0];
        let (s, laps) = (e.coord.s, e.laps_completed);

        if world.sim_tick() > WARMUP_TICKS {
            let truth = reconstruct_truth(&world);
            let is_spin = truth.sideslip.abs() > SPIN_BETA_RAD;

            if s >= window.0 && s <= window.1 {
                let traj = world.racing_line().unwrap().trajectory();
                let d = world.driver(VehicleId(0)).unwrap();
                let ds = d.driver_state();
                let inp = d.last_input();
                let st = e.vehicle.state();
                let g = st.wheels;
                rows.push(Task228Row {
                    tick: world.sim_tick(),
                    s,
                    speed: truth.speed,
                    beta: truth.sideslip,
                    yaw_rate: truth.yaw_rate,
                    heading_error: truth.heading_error,
                    mistake_brake_bias: ds.mistake_brake_bias,
                    mistake_steer_bias: ds.mistake_steer_bias,
                    ticks_since_mistake: ds.ticks_since_mistake,
                    brake: inp.brake,
                    throttle: inp.throttle,
                    steer: inp.steer,
                    slip_ratio: [
                        g[0].slip_ratio,
                        g[1].slip_ratio,
                        g[2].slip_ratio,
                        g[3].slip_ratio,
                    ],
                    grip_usage: [
                        g[0].grip_usage,
                        g[1].grip_usage,
                        g[2].grip_usage,
                        g[3].grip_usage,
                    ],
                    kappa_traj: traj.curvature_at(s),
                });
            }

            if is_spin {
                spun = true;
                spin_s = s;
                break;
            }
        }

        if laps >= LAP_TARGET {
            break;
        }
    }

    (spun, spin_s, rows)
}

fn print_task228_rows(label: &str, rows: &[Task228Row]) {
    eprintln!(
        "\n# TASK-2-28 {label}\n{:>6} {:>8} {:>7} {:>7} {:>7} {:>8} {:>8} {:>5} {:>6} {:>6} {:>7} \
         {:>18} {:>18} {:>7} {:>7}",
        "tick",
        "s",
        "speed",
        "beta",
        "yaw_r",
        "mb_bias",
        "ms_bias",
        "tsm",
        "brake",
        "thr",
        "steer",
        "slip[FL/FR/RL/RR]",
        "grip[FL/FR/RL/RR]",
        "he",
        "kappa_tj",
    );
    for r in rows {
        eprintln!(
            "{:6} {:8.1} {:7.2} {:7.4} {:7.3} {:8.4} {:8.4} {:5} {:6.3} {:6.3} {:7.4} \
             {:5.2}/{:5.2}/{:5.2}/{:5.2} {:5.2}/{:5.2}/{:5.2}/{:5.2} {:7.4} {:7.4}",
            r.tick,
            r.s,
            r.speed,
            r.beta,
            r.yaw_rate,
            r.mistake_brake_bias,
            r.mistake_steer_bias,
            r.ticks_since_mistake.min(99999),
            r.brake,
            r.throttle,
            r.steer,
            r.slip_ratio[0],
            r.slip_ratio[1],
            r.slip_ratio[2],
            r.slip_ratio[3],
            r.grip_usage[0],
            r.grip_usage[1],
            r.grip_usage[2],
            r.grip_usage[3],
            r.heading_error,
            r.kappa_traj,
        );
    }
}

#[test]
#[ignore = "diagnostic: TASK-2-28 Phase 0 - K-7 residual spin mistake-bias mechanism (H-2-28)"]
fn t_core_ai_diag_task228_mistake_bias() {
    let max_steer_angle = params().steering.max_steer_angle;
    let window = (3250.0_f64, 3400.0_f64);

    // 契約 §2.2 が指定した残存スピン 3 セル（TASK-2-24 と同一・consistency=0.5, error_rate=0.5）。
    let cells: [(f64, u64); 3] = [(0.3, 2), (0.7, 3), (0.9, 1)];

    for (level, seed) in cells {
        let mut m = driver_model(level);
        m.consistency = 0.5;
        m.error_rate = 0.5;
        let (spun, spin_s, rows) = run_task228_cell(seed, m, window);

        let label = format!("level={level} seed={seed} consistency=0.5 error_rate=0.5");
        assert!(spun, "TASK-2-28 §2.2 対象セルはスピンする前提: {label}");
        assert!(!rows.is_empty(), "窓内に記録行が無い: {label}");

        // 全 tick（フル解像度）を eprintln に出す。docs への転記はここから逐語で行う。
        print_task228_rows(
            &format!("{label} (full resolution, spin_s={spin_s:.1})"),
            &rows,
        );

        // 2.0 s (=120 tick) 分を 0.1 s (=6 tick) 刻みに間引いた表。
        let last_2s: Vec<Task228Row> = rows.iter().rev().take(120).rev().copied().collect();
        let downsampled: Vec<Task228Row> = last_2s
            .iter()
            .enumerate()
            .filter(|(i, _)| i % 6 == 0)
            .map(|(_, r)| *r)
            .collect();
        print_task228_rows(&format!("{label} (last 2.0s, 0.1s steps)"), &downsampled);

        // 要約: スピン開始直前 1.0 s (=60 tick)。
        let last_1s: Vec<&Task228Row> = rows.iter().rev().take(60).collect();
        let max_mb_bias = last_1s
            .iter()
            .fold(f64::NEG_INFINITY, |acc, r| acc.max(r.mistake_brake_bias));
        let min_mb_bias = last_1s
            .iter()
            .fold(f64::INFINITY, |acc, r| acc.min(r.mistake_brake_bias));
        let max_brake = last_1s.iter().fold(0.0_f64, |acc, r| acc.max(r.brake));
        let max_ms_bias = last_1s
            .iter()
            .fold(0.0_f64, |acc, r| acc.max(r.mistake_steer_bias.abs()));
        let any_mb_positive = last_1s.iter().any(|r| r.mistake_brake_bias > 0.0);
        let any_brake_nonzero_last_half_s = rows.iter().rev().take(30).any(|r| r.brake > 0.0);

        // 軸飽和順序: `rows` 全体（窓内・記録全期間）から grip_usage が 1.0 に達した最初の tick。
        let front_sat = rows
            .iter()
            .find(|r| r.grip_usage[0] >= 0.999 || r.grip_usage[1] >= 0.999);
        let rear_sat = rows
            .iter()
            .find(|r| r.grip_usage[2] >= 0.999 || r.grip_usage[3] >= 0.999);

        eprintln!(
            "\nTASK-2-28 summary [{label}]: spin_s={spin_s:.1} rows={} \
             | 直前1.0s: max(mb_bias)={max_mb_bias:.5} min(mb_bias)={min_mb_bias:.5} \
             max(brake)={max_brake:.4} ratio(mb/brake)={:.4} max|ms_bias|={max_ms_bias:.5} \
             ratio(ms/max_steer)={:.4} \
             | F-2-28-a(mb_bias>0 不在?)={} F-2-28-b(比<0.10?)={} \
             F-2-28-c(直前0.5s brake全ゼロ?)={}",
            rows.len(),
            if max_brake > 1e-9 {
                max_mb_bias / max_brake
            } else {
                f64::NAN
            },
            if max_steer_angle > 1e-9 {
                max_ms_bias / max_steer_angle
            } else {
                f64::NAN
            },
            !any_mb_positive,
            (max_mb_bias / max_brake.max(1e-9)) < 0.10,
            !any_brake_nonzero_last_half_s,
        );

        match (front_sat, rear_sat) {
            (Some(f), Some(r)) => {
                let (first_axle, first, other_axle, other) = if f.tick <= r.tick {
                    ("front", f, "rear", r)
                } else {
                    ("rear", r, "front", f)
                };
                eprintln!(
                    "  軸飽和順序: {first_axle}が先(tick={} s={:.1} slip=[FL{:.3}/FR{:.3}/RL{:.3}/RR{:.3}]) \
                     {other_axle}はtick={} s={:.1}（差={:.3}s） | spin tickとの差={:.3}s",
                    first.tick,
                    first.s,
                    first.slip_ratio[0],
                    first.slip_ratio[1],
                    first.slip_ratio[2],
                    first.slip_ratio[3],
                    other.tick,
                    other.s,
                    (other.tick as i64 - first.tick as i64) as f64 / 60.0,
                    (rows.last().unwrap().tick as i64 - first.tick as i64) as f64 / 60.0,
                );
            }
            (Some(f), None) => eprintln!(
                "  軸飽和順序: 前軸のみ grip_usage>=0.999 に到達（tick={} s={:.1}）。後軸は未飽和。",
                f.tick, f.s
            ),
            (None, Some(r)) => eprintln!(
                "  軸飽和順序: 後軸のみ grip_usage>=0.999 に到達（tick={} s={:.1}）。前軸は未飽和。",
                r.tick, r.s
            ),
            (None, None) => eprintln!("  軸飽和順序: 前後軸とも grip_usage>=0.999 に未到達。"),
        }
    }
}

// =============================================================================================
// TASK-2-29 — K-7 残存 3 スピンの発散起点の上流同定
// 契約: `TODO.md`「## TASK-2-29」。プロダクションコード（crates/**/src/**）差分ゼロ。
// H-2-29: 発散起点は K-7（s∈[3250,3400]）の外（上流）にある。
// TASK-2-28 監査所見の計測器規約を適用: (1) 周回スコープ厳守（ラップ跨ぎでバッファをクリア）、
// (2) 厳密な ==0.0/>0.0 を使わない、(3) 分母がゼロに近づく比を指標にしない、
// (4) s を単調と仮定しない（|excursion|>20m 以降は位置指標として使わない旨を明記する）。
// =============================================================================================

/// §2 の 1 tick 分の記録行（真値フレームのみ）。
#[derive(Clone, Copy)]
struct Task229Row {
    tick: u64,
    s: f64,
    speed: f64,
    beta: f64,
    yaw_rate: f64,
    heading_error: f64,
    /// `Corridor::limit_bounds` 由来の逸脱距離 [m]（`run_task224_cell`/sweep と同一式）。
    excursion: f64,
    steer: f64,
    brake: f64,
    throttle: f64,
    /// `|steer| / max_steer_angle`。
    steer_ratio: f64,
    kappa_traj: f64,
}

/// スピン周回のみを記録する（ラップ跨ぎでバッファをクリア）。
/// 戻り値: (spun, spin_s, スピン周回の粗記録[10 tick 毎], スピン周回の細記録[s∈[3000,3400] 全 tick])。
fn run_task229_cell(
    seed: u64,
    model: DriverModel,
    max_steer_angle: f64,
) -> (bool, f64, Vec<Task229Row>, Vec<Task229Row>) {
    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    let gt = line_t(&world, GRID_S);
    world
        .spawn_with_driver(params(), GRID_S, gt, model, rng)
        .expect("spawn_with_driver should not fail for a TASK-2-29 cell");

    let mut coarse = Vec::new();
    let mut fine = Vec::new();
    let mut last_laps = 0u32;
    let mut spun = false;
    let mut spin_s = 0.0_f64;

    for _ in 0..SWEEP_MAX_TICKS {
        world.step_sim_tick();
        let e = &world.vehicles()[0];
        let (s, t, laps) = (e.coord.s, e.coord.t, e.laps_completed);

        if laps != last_laps {
            // 新しい周回に入った: 前周回のデータは「スピン周回」ではない。破棄する。
            coarse.clear();
            fine.clear();
            last_laps = laps;
        }

        if world.sim_tick() > WARMUP_TICKS {
            let truth = reconstruct_truth(&world);
            let (t_right, t_left) = world.racing_line().unwrap().corridor().limit_bounds(s);
            let excursion = (t_right - t).max(t - t_left).max(0.0);
            let d = world.driver(VehicleId(0)).unwrap();
            let inp = d.last_input();
            let traj = world.racing_line().unwrap().trajectory();

            let row = Task229Row {
                tick: world.sim_tick(),
                s,
                speed: truth.speed,
                beta: truth.sideslip,
                yaw_rate: truth.yaw_rate,
                heading_error: truth.heading_error,
                excursion,
                steer: inp.steer,
                brake: inp.brake,
                throttle: inp.throttle,
                steer_ratio: inp.steer.abs() / max_steer_angle,
                kappa_traj: traj.curvature_at(s),
            };

            if world.sim_tick() % 10 == 0 {
                coarse.push(row);
            }
            if (3000.0..=3400.0).contains(&s) {
                fine.push(row);
            }

            if truth.sideslip.abs() > SPIN_BETA_RAD {
                spun = true;
                spin_s = s;
                // スピン tick 自体は記録に含めてから打ち切る。
                if world.sim_tick() % 10 != 0 {
                    coarse.push(row);
                }
                break;
            }
        }

        if laps >= LAP_TARGET {
            break;
        }
    }

    (spun, spin_s, coarse, fine)
}

/// `rows`（tick 昇順・スピン周回内）から、`pred` を最初に満たした行を探す。
/// `|excursion| > 20.0` 以降は `s` を位置指標として信頼しない契約 §2.0-(5) のため、
/// 呼び出し側でその旨を別途報告する（この関数自体は素直に最初の一致を返す）。
fn first_onset(rows: &[Task229Row], pred: impl Fn(&Task229Row) -> bool) -> Option<Task229Row> {
    rows.iter().copied().find(pred)
}

fn print_task229_rows(label: &str, rows: &[Task229Row]) {
    eprintln!(
        "\n# TASK-2-29 {label}\n{:>6} {:>8} {:>7} {:>7} {:>7} {:>9} {:>7} {:>6} {:>6} {:>6} {:>7} {:>8}",
        "tick", "s", "speed", "beta", "yaw_r", "excursion", "steer", "s_rat", "brake", "thr", "he", "kappa_tj"
    );
    for r in rows {
        eprintln!(
            "{:6} {:8.1} {:7.2} {:7.4} {:7.3} {:9.3} {:7.4} {:6.3} {:6.3} {:6.3} {:7.4} {:8.4}",
            r.tick,
            r.s,
            r.speed,
            r.beta,
            r.yaw_rate,
            r.excursion,
            r.steer,
            r.steer_ratio,
            r.brake,
            r.throttle,
            r.heading_error,
            r.kappa_traj,
        );
    }
}

#[test]
#[ignore = "diagnostic: TASK-2-29 Phase 0 - K-7 residual spin upstream onset (H-2-29)"]
fn t_core_ai_diag_task229_onset() {
    let max_steer_angle = params().steering.max_steer_angle;

    // 契約 §2.1 が指定した残存スピン 3 セル（TASK-2-24/2-28 と同一）。
    let cells: [(f64, u64); 3] = [(0.3, 2), (0.7, 3), (0.9, 1)];

    let mut f_2_29_b_any = false;
    let mut all_nominal_at_3250 = true;

    for (level, seed) in cells {
        let mut m = driver_model(level);
        m.consistency = 0.5;
        m.error_rate = 0.5;
        let (spun, spin_s, coarse, fine) = run_task229_cell(seed, m, max_steer_angle);

        let label = format!("level={level} seed={seed} consistency=0.5 error_rate=0.5");
        assert!(spun, "TASK-2-29 §2.1 対象セルはスピンする前提: {label}");
        assert!(!coarse.is_empty(), "スピン周回の粗記録が空: {label}");

        print_task229_rows(&format!("{label} (spin lap, coarse 10-tick)"), &coarse);
        print_task229_rows(&format!("{label} (spin lap, fine s∈[3000,3400])"), &fine);

        // §2.2-1: s=3250 通過時点の状態ベクトル（fine から厳密に拾う。無ければ coarse で代替）。
        let at_3250 = fine
            .iter()
            .find(|r| r.s >= 3250.0)
            .or_else(|| coarse.iter().find(|r| r.s >= 3250.0));
        match at_3250 {
            Some(r) => {
                let nominal =
                    r.excursion.abs() < 1.0 && r.steer_ratio < 0.60 && r.beta.abs() < 0.10;
                all_nominal_at_3250 &= nominal;
                eprintln!(
                    "\nTASK-2-29 [{label}] s=3250通過時点(tick={}): excursion={:.3}m \
                     steer_ratio={:.3} beta={:.4} speed={:.2} yaw_rate={:.3} he={:.4} => 公称?{}",
                    r.tick,
                    r.excursion,
                    r.steer_ratio,
                    r.beta,
                    r.speed,
                    r.yaw_rate,
                    r.heading_error,
                    nominal
                );
            }
            None => {
                all_nominal_at_3250 = false;
                eprintln!(
                    "\nTASK-2-29 [{label}] s=3250 通過記録なし（N/A・スピン周回が 3250 に到達しなかった可能性）"
                );
            }
        }

        // §2.2-2/3: オンセット一覧（coarse=周回全域を走査。tick 昇順なので最初の一致が最先発）。
        type OnsetPred = (&'static str, Box<dyn Fn(&Task229Row) -> bool>);
        let onsets: [OnsetPred; 7] = [
            (
                "|excursion|>=1.0m",
                Box::new(|r: &Task229Row| r.excursion.abs() >= 1.0),
            ),
            (
                "|excursion|>=5.0m",
                Box::new(|r: &Task229Row| r.excursion.abs() >= 5.0),
            ),
            (
                "|excursion|>=20.0m",
                Box::new(|r: &Task229Row| r.excursion.abs() >= 20.0),
            ),
            (
                "steer_ratio>=0.60",
                Box::new(|r: &Task229Row| r.steer_ratio >= 0.60),
            ),
            (
                "steer_ratio>=0.95",
                Box::new(|r: &Task229Row| r.steer_ratio >= 0.95),
            ),
            (
                "|beta|>=0.10",
                Box::new(|r: &Task229Row| r.beta.abs() >= 0.10),
            ),
            (
                "|beta|>=0.30",
                Box::new(|r: &Task229Row| r.beta.abs() >= 0.30),
            ),
        ];

        eprintln!("TASK-2-29 [{label}] オンセット一覧（スピン周回内・N/A=周回内に不在）:");
        let mut exc_1m_s: Option<f64> = None;
        for (name, pred) in &onsets {
            match first_onset(&coarse, pred) {
                Some(r) => {
                    eprintln!("  {name}: tick={} s={:.1}", r.tick, r.s);
                    if *name == "|excursion|>=1.0m" {
                        exc_1m_s = Some(r.s);
                    }
                }
                None => eprintln!("  {name}: N/A"),
            }
        }
        eprintln!(
            "  |beta|>=0.50(スピン): tick={} s={spin_s:.1}",
            coarse.last().map(|r| r.tick).unwrap_or(0)
        );

        if let Some(s) = exc_1m_s {
            let in_k7 = (3250.0..=3400.0).contains(&s);
            eprintln!(
                "  F-2-29-b 判定材料: |excursion|>=1.0m の初回到達 s={s:.1} は K-7 窓[3250,3400]の内側?={in_k7}"
            );
            f_2_29_b_any |= in_k7;
        }
    }

    eprintln!(
        "\n=== TASK-2-29 §3 判定材料: F-2-29-a(3セル全数が s=3250 で公称)={all_nominal_at_3250} \
         F-2-29-b(いずれかのセルで |excursion|>=1.0m 初回到達が K-7 窓内)={f_2_29_b_any} ==="
    );
}

// =============================================================================================
// TASK-2-30 §2.3 — 実走行との突き合わせ（参照のみ・1 セル）
// 契約: `TODO.md`「## TASK-2-30」§2.3。プロダクションコード（crates/**/src/**）差分ゼロ。
// `run_task229_cell` は改変せず逐語再利用する。§2.1/§2.2（純関数評価）は
// crates/sim-line/tests/line.rs::t_line_diag_task230_k7_curvature が別途担当する
// （sim-line は sim-core に依存できないため、クレート境界により分割している）。
// =============================================================================================

#[test]
#[ignore = "diagnostic: TASK-2-30 Phase 0 - actual speed vs SpeedProfile::v_at match (§2.3)"]
fn t_core_ai_diag_task230_speed_match() {
    let max_steer_angle = params().steering.max_steer_angle;

    // v_plan(s) を読むためだけの参照インスタンス（`run_task229_cell` 内部の `world_with_line()`
    // と同一の Track/VehicleParams から決定的に生成されるため、数値は一致する）。
    let reference = world_with_line();
    let speed_profile = reference.racing_line().unwrap().speed_profile();

    let mut m = driver_model(0.9);
    m.consistency = 0.5;
    m.error_rate = 0.5;
    let (spun, spin_s, _coarse, fine) = run_task229_cell(1, m, max_steer_angle);
    assert!(
        spun,
        "TASK-2-30 §2.3 対象セル level=0.9 seed=1 はスピンする前提"
    );

    eprintln!(
        "\n# TASK-2-30 §2.3 level=0.9 seed=1 consistency=0.5 error_rate=0.5: \
         実速度 vs v_plan(s)（s∈[3250,3340]・spin_s={spin_s:.1}）"
    );
    eprintln!(
        "{:>8} {:>7} {:>7} {:>10}",
        "s", "actual", "v_plan", "actual-plan"
    );
    for r in fine.iter().filter(|r| (3250.0..=3340.0).contains(&r.s)) {
        let v_plan = speed_profile.v_at(r.s);
        eprintln!(
            "{:8.1} {:7.2} {:7.2} {:10.3}",
            r.s,
            r.speed,
            v_plan,
            r.speed - v_plan
        );
    }
}

// =============================================================================================
// TASK-2-31 — K-7 制動区間における減速度 25% ギャップの出所同定
// 契約: `TODO.md`「## TASK-2-31」。プロダクションコード（crates/**/src/**）差分ゼロ。
// `crates/sim-driver/**` と `crates/sim-line/src/speed.rs` は凍結（読むのは可・変更は禁止）。
// H-2-31: 制動区間 s∈[3240,3310] で a_long_actual が SpeedProfile 前提の a_plan_cap を
// 系統的に下回る。(A) 制御側の未要求 / (B) 能力側の不足のどちらが支配的かを切り分ける。
//
// §2.0-(1) 点検（本テストが読む量の同一フレーム性）:
//   - a_long_actual: 真値速度（reconstruct_truth 由来の Task229Row.speed）の差分 / SIM_DT。
//     真値のみから導出。
//   - a_plan_cap: PerformanceEnvelope::tyre_brake_decel/max_brake_decel は s の純関数で、
//     入力は同じ tick の真値 speed/kappa_traj/bank/grip（すべて Task229Row 由来 or track の
//     s の純関数）。知覚値は登場しない。
//   - ratio = a_long_actual / a_plan_cap: 両者とも真値フレームなので同一フレーム則を満たす。
// §2.0-(7) 点検: 集計はすべて全行走査の fold で行う（先頭/末尾のみを見て傾向を語らない）。
// =============================================================================================

/// `speed.rs::brake_decel`（非公開の自由関数）の逐語再現。
/// `env.max_brake_decel.min(tyre_limit) + drag/mass`。`drag = 0.5*AIR_DENSITY*v^2*cd_a`。
fn task231_plan_brake_cap(
    env: &sim_line::PerformanceEnvelope,
    v: f64,
    bank: f64,
    grip: f64,
    a_lat: f64,
) -> f64 {
    let drag = 0.5 * sim_vehicle::AIR_DENSITY * v * v * env.cd_a;
    let tyre_limit = env.tyre_brake_decel(v, bank, grip, a_lat);
    env.max_brake_decel.min(tyre_limit) + drag / env.mass_kg
}

#[test]
#[ignore = "diagnostic: TASK-2-31 Phase 0 - K-7 braking capability gap A/B split (H-2-31)"]
fn t_core_ai_diag_task231_brake_capability() {
    let params = params();
    let max_steer_angle = params.steering.max_steer_angle;
    let track = track();
    let envelope = sim_line::PerformanceEnvelope::from_params(&params);

    // `world_with_line()` 経路と同一の構築（RacingLine::generate と同じ入力）なので
    // trajectory の値は本文中で使う world 側と一致する。ここでは trajectory.t_at(s) のみ
    // grip 取得のために必要。
    let reference = world_with_line();
    let trajectory = reference.racing_line().unwrap().trajectory();

    let mut m = driver_model(0.9);
    m.consistency = 0.5;
    m.error_rate = 0.5;
    let (spun, _spin_s, _coarse, fine) = run_task229_cell(1, m, max_steer_angle);
    assert!(spun, "TASK-2-31 対象セル level=0.9 seed=1 はスピンする前提");

    // §2.1: s∈[3240,3310]・破綻前 tick 限定・tick 連続対のみ。
    struct Row231 {
        s: f64,
        brake: f64,
        throttle: f64,
        a_long_actual: f64,
        a_plan_cap: f64,
        ratio: f64,
    }
    let window: Vec<&Task229Row> = fine
        .iter()
        .filter(|r| (3240.0..=3310.0).contains(&r.s))
        .collect();

    let mut rows = Vec::new();
    let mut skipped_noncontig = 0u32;
    for w in window.windows(2) {
        let (a, b) = (w[0], w[1]);
        if b.tick != a.tick + 1 {
            skipped_noncontig += 1;
            continue;
        }
        let a_long_actual = (a.speed - b.speed) / SIM_DT; // 正 = 減速
        let t_ref = trajectory.t_at(a.s);
        let frame = track.frame_at(a.s);
        let grip = track
            .surface_at(sim_track::TrackCoord::new(a.s, t_ref))
            .properties()
            .grip_multiplier;
        let a_lat_actual = a.speed * a.speed * a.kappa_traj.abs();
        let a_plan_cap =
            task231_plan_brake_cap(&envelope, a.speed, frame.banking, grip, a_lat_actual);
        let ratio = a_long_actual / a_plan_cap.max(1e-6);
        rows.push(Row231 {
            s: a.s,
            brake: a.brake,
            throttle: a.throttle,
            a_long_actual,
            a_plan_cap,
            ratio,
        });
    }

    assert!(!rows.is_empty(), "TASK-2-31 §2.1 窓内に記録行が無い");
    eprintln!(
        "\nTASK-2-31 §2.1: window rows={} (tick 非連続で除外={skipped_noncontig})",
        rows.len()
    );

    eprintln!(
        "\n# TASK-2-31 s∈[3240,3310] full resolution\n{:>8} {:>6} {:>6} {:>10} {:>10} {:>8}",
        "s", "brake", "thr", "a_long", "a_cap", "ratio"
    );
    for r in &rows {
        eprintln!(
            "{:8.1} {:6.3} {:6.3} {:10.3} {:10.3} {:8.4}",
            r.s, r.brake, r.throttle, r.a_long_actual, r.a_plan_cap, r.ratio
        );
    }

    // 機械集計（全行走査の fold のみ。両端の目視は使わない）。
    fn stats(vals: &[(f64, f64)]) -> (f64, f64, f64, f64, f64, f64) {
        // vals: (value, s) のペア。戻り値: (mean, min, min_s, max, max_s, _unused)
        let n = vals.len() as f64;
        let sum: f64 = vals.iter().map(|(v, _)| v).sum();
        let (min_v, min_s) =
            vals.iter().fold(
                (f64::INFINITY, 0.0),
                |acc, &(v, s)| if v < acc.0 { (v, s) } else { acc },
            );
        let (max_v, max_s) = vals.iter().fold((f64::NEG_INFINITY, 0.0), |acc, &(v, s)| {
            if v > acc.0 {
                (v, s)
            } else {
                acc
            }
        });
        (sum / n, min_v, min_s, max_v, max_s, 0.0)
    }

    let a_long_vals: Vec<(f64, f64)> = rows.iter().map(|r| (r.a_long_actual, r.s)).collect();
    let a_cap_vals: Vec<(f64, f64)> = rows.iter().map(|r| (r.a_plan_cap, r.s)).collect();
    let ratio_vals: Vec<(f64, f64)> = rows.iter().map(|r| (r.ratio, r.s)).collect();

    let (al_mean, al_min, al_min_s, al_max, al_max_s, _) = stats(&a_long_vals);
    let (ac_mean, ac_min, ac_min_s, ac_max, ac_max_s, _) = stats(&a_cap_vals);
    let (rt_mean, rt_min, rt_min_s, rt_max, rt_max_s, _) = stats(&ratio_vals);

    eprintln!(
        "\nTASK-2-31 機械集計（全 {} 行）:\n\
         a_long_actual: mean={al_mean:.3} min={al_min:.3}@s={al_min_s:.1} max={al_max:.3}@s={al_max_s:.1}\n\
         a_plan_cap:    mean={ac_mean:.3} min={ac_min:.3}@s={ac_min_s:.1} max={ac_max:.3}@s={ac_max_s:.1}\n\
         ratio:         mean={rt_mean:.4} min={rt_min:.4}@s={rt_min_s:.1} max={rt_max:.4}@s={rt_max_s:.1}",
        rows.len()
    );

    let full_brake: Vec<&Row231> = rows.iter().filter(|r| r.brake >= 0.98).collect();
    let partial_brake: Vec<&Row231> = rows.iter().filter(|r| r.brake < 0.98).collect();
    let full_frac = full_brake.len() as f64 / rows.len() as f64;
    let partial_frac = partial_brake.len() as f64 / rows.len() as f64;

    let full_ratio_stats = if full_brake.is_empty() {
        None
    } else {
        let vals: Vec<(f64, f64)> = full_brake.iter().map(|r| (r.ratio, r.s)).collect();
        Some(stats(&vals))
    };
    let partial_brake_mean = if partial_brake.is_empty() {
        f64::NAN
    } else {
        partial_brake.iter().map(|r| r.brake).sum::<f64>() / partial_brake.len() as f64
    };
    let partial_s_range = if partial_brake.is_empty() {
        (f64::NAN, f64::NAN)
    } else {
        (
            partial_brake.iter().fold(f64::INFINITY, |a, r| a.min(r.s)),
            partial_brake
                .iter()
                .fold(f64::NEG_INFINITY, |a, r| a.max(r.s)),
        )
    };
    let throttle_present = rows.iter().find(|r| r.throttle > 0.02);

    eprintln!(
        "\nTASK-2-31 brake>=0.98: frac={full_frac:.3} ({} ticks)",
        full_brake.len()
    );
    if let Some((m, mn, mns, mx, mxs, _)) = full_ratio_stats {
        eprintln!("  ratio (brake>=0.98 部分集合): mean={m:.4} min={mn:.4}@s={mns:.1} max={mx:.4}@s={mxs:.1}");
    } else {
        eprintln!("  ratio (brake>=0.98 部分集合): N/A（該当 tick 無し）");
    }
    eprintln!(
        "TASK-2-31 brake<0.98: frac={partial_frac:.3} ({} ticks) s範囲=[{:.1},{:.1}] brake平均={partial_brake_mean:.4}",
        partial_brake.len(),
        partial_s_range.0,
        partial_s_range.1
    );
    match throttle_present {
        Some(r) => eprintln!(
            "TASK-2-31 throttle>0.02: 存在する（s={:.1} throttle={:.3}）",
            r.s, r.throttle
        ),
        None => eprintln!("TASK-2-31 throttle>0.02: 窓内に存在しない"),
    }

    // §3 反証条件の機械判定。
    let f_2_31_a = full_ratio_stats.map(|(m, ..)| m >= 0.85).unwrap_or(false);
    let h_2_31_a =
        partial_frac >= 0.30 && full_ratio_stats.map(|(m, ..)| m >= 0.85).unwrap_or(false);
    let h_2_31_b = full_frac >= 0.70 && full_ratio_stats.map(|(m, ..)| m < 0.85).unwrap_or(false);

    eprintln!(
        "\n=== TASK-2-31 §3 判定材料: F-2-31-a(brake>=0.98でratio mean>=0.85)={f_2_31_a} \
         H-2-31-A(制御側未要求: brake<0.98が30%以上 かつ brake>=0.98でratio>=0.85)={h_2_31_a} \
         H-2-31-B(能力側不足: brake>=0.98が70%以上 かつ その ratio<0.85)={h_2_31_b} ==="
    );
}

// =============================================================================================
// TASK-2-32 Phase A — Planner/Controller 制動天井の分解計測
// 契約: `TODO.md`「## TASK-2-32」§2。プロダクションコード（crates/**/src/**）差分ゼロ。
// `crates/sim-driver/**` は凍結（読むのは可・変更は禁止）。private 定数は
// controller.rs の該当行を指すコメント付きでテスト内に literal として複製する。
//
// H-2-32: 25% ギャップは `planner.rs::plan_brake_decel` が Controller の実ペダル権限
// （A_BRAKE_UTIL キャップ + トレイル derate）を織り込んでいない自己整合性欠陥に起因する。
//
// §2.0-(1) 点検: c_p/c_t/c_r/a_pred は s の純関数（真値 speed・真値 kappa_traj・
// 定数のみ）から導出。a_long_actual は真値速度の tick 間差分。brake_actual/v_target は
// 真値フレームの Driver 出力（last_input/plan）。知覚値は登場しない。
// §2.0-(7) 点検: 集計は全行走査の fold のみで行う。
// =============================================================================================

/// `controller.rs` の private 定数の逐語複製（読み取りのみ許可・凍結）。
mod task232_ctrl_consts {
    /// `controller.rs:73`。
    pub const K_BRAKE: f64 = 1.4;
    /// `controller.rs:75`。
    pub const BRAKE_SCALE_MS: f64 = 8.0;
    /// `controller.rs:88`。
    pub const A_BRAKE_UTIL: f64 = 0.95;
    /// `controller.rs:90`。
    pub const TRAIL_MIN: f64 = 0.35;
    /// `controller.rs:92`。
    pub const KAPPA_TRAIL: f64 = 0.03;
}

fn task232_saturate(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

fn task232_lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

#[derive(Clone, Copy)]
struct Task232Row {
    tick: u64,
    s: f64,
    speed: f64,
    v_target: f64,
    kappa_traj: f64,
    brake_actual: f64,
}

/// `run_task229_cell` と同型の周回スコープ・打ち切り規約を持つ独立実装
/// （既存関数は改変しない・純加算）。`v_target`（`Driver::plan().v_target`）を
/// 追加で記録する点のみが異なる。
fn run_task232_cell(seed: u64, model: DriverModel, window: (f64, f64)) -> (bool, Vec<Task232Row>) {
    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    let gt = line_t(&world, GRID_S);
    world
        .spawn_with_driver(params(), GRID_S, gt, model, rng)
        .expect("spawn_with_driver should not fail for a TASK-2-32 cell");

    let mut rows = Vec::new();
    let mut last_laps = 0u32;
    let mut spun = false;

    for _ in 0..SWEEP_MAX_TICKS {
        world.step_sim_tick();
        let e = &world.vehicles()[0];
        let (s, laps) = (e.coord.s, e.laps_completed);

        if laps != last_laps {
            rows.clear();
            last_laps = laps;
        }

        if world.sim_tick() > WARMUP_TICKS {
            let truth = reconstruct_truth(&world);
            let is_spin = truth.sideslip.abs() > SPIN_BETA_RAD;

            if s >= window.0 && s <= window.1 {
                let d = world.driver(VehicleId(0)).unwrap();
                let inp = d.last_input();
                let plan = d.plan();
                let traj = world.racing_line().unwrap().trajectory();
                rows.push(Task232Row {
                    tick: world.sim_tick(),
                    s,
                    speed: truth.speed,
                    v_target: plan.v_target,
                    kappa_traj: traj.curvature_at(s),
                    brake_actual: inp.brake,
                });
            }

            if is_spin {
                spun = true;
                break;
            }
        }

        if laps >= LAP_TARGET {
            break;
        }
    }

    (spun, rows)
}

#[test]
#[ignore = "diagnostic: TASK-2-32 Phase A - Planner/Controller braking ceiling decomposition (H-2-32)"]
fn t_core_ai_diag_task232_ceiling_split() {
    use task232_ctrl_consts::{A_BRAKE_UTIL, BRAKE_SCALE_MS, KAPPA_TRAIL, K_BRAKE, TRAIL_MIN};

    let params = params();
    let envelope = sim_line::PerformanceEnvelope::from_params(&params);
    const BRAKING_SKILL: f64 = 0.9; // driver_model(0.9) の braking_skill と同値（下記で確認）。

    let mut m = driver_model(0.9);
    m.consistency = 0.5;
    m.error_rate = 0.5;
    assert!(
        (m.braking_skill - BRAKING_SKILL).abs() < 1e-9,
        "BRAKING_SKILL 定数と driver_model(0.9).braking_skill が食い違う: {}",
        m.braking_skill
    );

    let (spun, rows) = run_task232_cell(1, m, (3240.0, 3310.0));
    assert!(spun, "TASK-2-32 対象セル level=0.9 seed=1 はスピンする前提");
    assert!(!rows.is_empty(), "TASK-2-32 §2 窓内に記録行が無い");

    struct Derived {
        s: f64,
        c_p: f64,
        c_t: f64,
        c_r: f64,
        binding: &'static str,
        brake_pred: f64,
        brake_actual: f64,
        a_pred: f64,
        a_long_actual: f64,
    }

    let mut derived = Vec::new();
    let mut skipped_noncontig = 0u32;
    for w in rows.windows(2) {
        let (a, b) = (w[0], w[1]);
        if b.tick != a.tick + 1 {
            skipped_noncontig += 1;
            continue;
        }
        let v = a.speed;
        let kappa = a.kappa_traj;
        let a_lat = v * v * kappa.abs();

        // c_p: P 項天井（controller.rs の delta/brake_raw の比例項の構造を再現）。
        let overspeed = (v - a.v_target).max(0.0);
        let c_p = task232_saturate(K_BRAKE * overspeed / BRAKE_SCALE_MS);

        // c_t: タイヤペダルキャップ（tyre_brake_pedal_cap の逐語構造）。
        let a_tyre = envelope.tyre_brake_decel(v, 0.0, 1.0, a_lat);
        let a_full = envelope.max_brake_decel;
        let c_t = task232_saturate(A_BRAKE_UTIL * a_tyre / a_full);

        // c_r: トレイルブレーキ乗数。
        let trail = task232_lerp(1.0, TRAIL_MIN, task232_saturate(kappa.abs() / KAPPA_TRAIL));
        let reduction = (1.0 - trail) * task232_lerp(1.0, 0.6, BRAKING_SKILL);
        let c_r = 1.0 - reduction;

        let (min_ceiling, binding) = if c_p <= c_t {
            (c_p, "P")
        } else {
            (c_t, "TYRE")
        };
        let brake_pred = min_ceiling * c_r;

        let drag = 0.5 * sim_vehicle::AIR_DENSITY * v * v * envelope.cd_a;
        let a_pred = A_BRAKE_UTIL * a_tyre.min(a_full) * c_r + drag / envelope.mass_kg;
        let a_long_actual = (a.speed - b.speed) / SIM_DT;

        derived.push(Derived {
            s: a.s,
            c_p,
            c_t,
            c_r,
            binding,
            brake_pred,
            brake_actual: a.brake_actual,
            a_pred,
            a_long_actual,
        });
    }

    assert!(!derived.is_empty(), "TASK-2-32 §2 tick 連続対がゼロ");
    eprintln!(
        "\nTASK-2-32 §2: rows={} derived={} (非連続除外={skipped_noncontig})",
        rows.len(),
        derived.len()
    );

    eprintln!(
        "\n# TASK-2-32 s∈[3240,3310] full resolution\n{:>8} {:>7} {:>7} {:>7} {:>6} {:>8} {:>8} {:>9} {:>9}",
        "s", "c_p", "c_t", "c_r", "bind", "brk_prd", "brk_act", "a_pred", "a_long"
    );
    for r in &derived {
        eprintln!(
            "{:8.1} {:7.4} {:7.4} {:7.4} {:>6} {:8.4} {:8.4} {:9.3} {:9.3}",
            r.s,
            r.c_p,
            r.c_t,
            r.c_r,
            r.binding,
            r.brake_pred,
            r.brake_actual,
            r.a_pred,
            r.a_long_actual
        );
    }

    // 機械集計（全行走査の fold のみ）。
    fn stats5(vals: &[(f64, f64)]) -> (f64, f64, f64, f64, f64) {
        let n = vals.len() as f64;
        let sum: f64 = vals.iter().map(|(v, _)| v).sum();
        let (min_v, min_s) =
            vals.iter().fold(
                (f64::INFINITY, 0.0),
                |acc, &(v, s)| if v < acc.0 { (v, s) } else { acc },
            );
        let (max_v, max_s) = vals.iter().fold((f64::NEG_INFINITY, 0.0), |acc, &(v, s)| {
            if v > acc.0 {
                (v, s)
            } else {
                acc
            }
        });
        (sum / n, min_v, min_s, max_v, max_s)
    }

    let p_count = derived.iter().filter(|r| r.binding == "P").count();
    let tyre_count = derived.iter().filter(|r| r.binding == "TYRE").count();
    let p_s: Vec<f64> = derived
        .iter()
        .filter(|r| r.binding == "P")
        .map(|r| r.s)
        .collect();
    let tyre_s: Vec<f64> = derived
        .iter()
        .filter(|r| r.binding == "TYRE")
        .map(|r| r.s)
        .collect();
    eprintln!(
        "\nTASK-2-32 binding: P={p_count}/{} (s範囲={:?}..{:?}) TYRE={tyre_count}/{} (s範囲={:?}..{:?})",
        derived.len(),
        p_s.first(),
        p_s.last(),
        derived.len(),
        tyre_s.first(),
        tyre_s.last(),
    );

    let c_r_vals: Vec<(f64, f64)> = derived.iter().map(|r| (r.c_r, r.s)).collect();
    let (cr_mean, cr_min, cr_min_s, cr_max, cr_max_s) = stats5(&c_r_vals);
    eprintln!("TASK-2-32 c_r: mean={cr_mean:.4} min={cr_min:.4}@s={cr_min_s:.1} max={cr_max:.4}@s={cr_max_s:.1}");

    let pred_err_vals: Vec<(f64, f64)> = derived
        .iter()
        .map(|r| (r.brake_pred - r.brake_actual, r.s))
        .collect();
    let (pe_mean, pe_min, pe_min_s, pe_max, pe_max_s) = stats5(&pred_err_vals);
    eprintln!(
        "TASK-2-32 brake_pred-brake_actual: mean={pe_mean:.4} min={pe_min:.4}@s={pe_min_s:.1} \
         max={pe_max:.4}@s={pe_max_s:.1}"
    );

    let healthy: Vec<&Derived> = derived.iter().filter(|r| r.s <= 3300.0).collect();
    let tail: Vec<&Derived> = derived.iter().filter(|r| r.s > 3300.0).collect();
    let ratio_vals_healthy: Vec<(f64, f64)> = healthy
        .iter()
        .map(|r| (r.a_pred / r.a_long_actual.max(1e-6), r.s))
        .collect();
    let ratio_vals_tail: Vec<(f64, f64)> = tail
        .iter()
        .map(|r| (r.a_pred / r.a_long_actual.max(1e-6), r.s))
        .collect();

    let healthy_stats = if ratio_vals_healthy.is_empty() {
        None
    } else {
        Some(stats5(&ratio_vals_healthy))
    };
    let tail_stats = if ratio_vals_tail.is_empty() {
        None
    } else {
        Some(stats5(&ratio_vals_tail))
    };

    match healthy_stats {
        Some((m, mn, mns, mx, mxs)) => eprintln!(
            "TASK-2-32 a_pred/a_long_actual [健全区間 s<=3300・{}行]: mean={m:.4} min={mn:.4}@s={mns:.1} \
             max={mx:.4}@s={mxs:.1}",
            healthy.len()
        ),
        None => eprintln!("TASK-2-32 a_pred/a_long_actual [健全区間]: N/A（行なし）"),
    }
    match tail_stats {
        Some((m, mn, mns, mx, mxs)) => eprintln!(
            "TASK-2-32 a_pred/a_long_actual [s>3300・摩擦円崩壊域・{}行]: mean={m:.4} min={mn:.4}@s={mns:.1} \
             max={mx:.4}@s={mxs:.1}（TASK-2-31 の分母崩壊と同一現象・健全区間と混同しないこと）",
            tail.len()
        ),
        None => eprintln!("TASK-2-32 a_pred/a_long_actual [s>3300]: N/A（行なし）"),
    }

    // §2 反証条件の機械判定（健全区間のみ）。
    let f_2_32_a = healthy_stats
        .map(|(m, ..)| !(0.88..=1.12).contains(&m))
        .unwrap_or(true);
    eprintln!(
        "\n=== TASK-2-32 §2 判定材料: F-2-32-a(健全区間の a_pred/a_long_actual mean が [0.88,1.12] の外)={f_2_32_a} \
         (mean={:?}) ===",
        healthy_stats.map(|(m, ..)| m)
    );
}

// =============================================================================================
// TASK-2-33 — K-7 残存スピンの統計的決着 + Phase 2 受け入れゲート判定式の確定
// 契約: `TODO.md` `## TASK-2-33`。Phase A はプロダクションコード（`crates/**/src/**`）
// 差分ゼロの計測タスク。`sweep_run` / `run_task232_cell` は改変せず、独立実装を
// 純加算する（`run_task232_cell` が `run_task229_cell` に対して取った方式と同型）。
// `crates/sim-driver/**` は凍結（読むだけ）。
// =============================================================================================

// -----------------------------------------------------------------------------------------
// §2.1 — スピン率の推定（主指標）
// -----------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Task233SpinRow {
    group: &'static str,
    level: f64,
    seed: u64,
    spun: bool,
    spin_s: f64,
    max_excursion: f64,
    max_excursion_s: f64,
    laps_completed: u32,
}

/// K-7 = `s ∈ [3250, 3400]`（`TODO.md` TASK-2-33 §2.1 の定義）。
fn task233_is_k7(s: f64) -> bool {
    (3250.0..=3400.0).contains(&s)
}

#[test]
#[ignore = "diagnostic: TASK-2-33 §2.1 - spin-rate estimation over DIST/CTRL groups (H-2-33 a/b/c)"]
fn t_core_ai_diag_task233_spin_rate() {
    let cw = world_with_line();
    let corridor = cw.racing_line().unwrap().corridor();

    // §2 契約: seed 1..=24（計 192 run）。事前計測（`t_core_ai_11_robustness_sweep`
    // 51 run = 47.41 s）から 192 run の見込みは 51 run 比 3.76 倍 ≈ 179 s であり、
    // 契約の「20 分超過時のみ 12 本へ縮小可」の縮小条件には該当しない。縮小なし。
    const SEED_MAX: u64 = 24;
    let levels = [0.3_f64, 0.5, 0.7, 0.9];
    // (group_name, consistency, error_rate)
    let groups: [(&str, f64, f64); 2] = [("DIST", 0.5, 0.5), ("CTRL", 1.0, 0.0)];

    let mut rows: Vec<Task233SpinRow> = Vec::new();
    let mut group_elapsed_s: Vec<(&'static str, f64)> = Vec::new();

    for &(group, consistency, error_rate) in &groups {
        let t0 = std::time::Instant::now();
        for &level in &levels {
            for seed in 1..=SEED_MAX {
                // driver_model(level) の生成手順は t_core_ai_11_robustness_sweep
                // (world_ai.rs:590-599 相当) と逐語同一。
                let mut m = driver_model(level);
                m.consistency = consistency;
                m.error_rate = error_rate;
                let out = sweep_run(seed, m, corridor);
                rows.push(Task233SpinRow {
                    group,
                    level,
                    seed,
                    spun: out.spun,
                    spin_s: out.spin_s,
                    max_excursion: out.max_excursion,
                    max_excursion_s: out.max_excursion_s,
                    laps_completed: out.laps_completed,
                });
            }
        }
        group_elapsed_s.push((group, t0.elapsed().as_secs_f64()));
    }

    eprintln!("\n# TASK-2-33 §2.1: 群別実測所要時間");
    for &(group, secs) in &group_elapsed_s {
        eprintln!(
            "  {group}: {secs:.2} s ({} run)",
            levels.len() as u64 * SEED_MAX
        );
    }

    // 群別・level 別のスピン件数/実行数/率、および群全体の率。
    eprintln!("\n# TASK-2-33 §2.1: 群別 x level 別スピン率（全行走査）");
    eprintln!(
        "{:>6} {:>5} {:>6} {:>6} {:>8}",
        "group", "level", "spun", "total", "rate"
    );
    for &(group, _, _) in &groups {
        let mut group_spun = 0u64;
        let mut group_total = 0u64;
        for &level in &levels {
            let cell: Vec<&Task233SpinRow> = rows
                .iter()
                .filter(|r| r.group == group && (r.level - level).abs() < 1e-9)
                .collect();
            let n = cell.len() as u64;
            let s = cell.iter().filter(|r| r.spun).count() as u64;
            group_spun += s;
            group_total += n;
            eprintln!(
                "{:>6} {:>5.1} {:>6} {:>6} {:>7.1}%",
                group,
                level,
                s,
                n,
                100.0 * s as f64 / n as f64
            );
        }
        eprintln!(
            "{:>6} {:>5} {:>6} {:>6} {:>7.1}%  <- 群全体",
            group,
            "ALL",
            group_spun,
            group_total,
            100.0 * group_spun as f64 / group_total as f64
        );
    }

    // 192 run 全件の逐語一覧（docs/phase-2-disturbance-rejection.md 転記用）。
    eprintln!("\n# TASK-2-33 §2.1: 全 {} run 逐語一覧", rows.len());
    eprintln!(
        "{:>6} {:>5} {:>5} {:>6} {:>8} {:>10} {:>13} {:>5}",
        "group", "level", "seed", "spun", "spin_s", "max_exc", "max_exc_s", "laps"
    );
    for r in &rows {
        eprintln!(
            "{:>6} {:>5.1} {:>5} {:>6} {:>8.1} {:>10.3} {:>13.1} {:>5}",
            r.group,
            r.level,
            r.seed,
            r.spun,
            r.spin_s,
            r.max_excursion,
            r.max_excursion_s,
            r.laps_completed
        );
    }

    // スピンした全 run の逐語行。
    eprintln!("\n# TASK-2-33 §2.1: スピンした全 run（逐語）");
    eprintln!(
        "{:>6} {:>5} {:>5} {:>8} {:>10} {:>13} {:>5}",
        "group", "level", "seed", "spin_s", "max_exc", "max_exc_s", "laps"
    );
    let spun_rows: Vec<&Task233SpinRow> = rows.iter().filter(|r| r.spun).collect();
    for r in &spun_rows {
        eprintln!(
            "{:>6} {:>5.1} {:>5} {:>8.1} {:>10.3} {:>13.1} {:>5}",
            r.group,
            r.level,
            r.seed,
            r.spin_s,
            r.max_excursion,
            r.max_excursion_s,
            r.laps_completed
        );
    }
    if spun_rows.is_empty() {
        eprintln!("(スピンした run はゼロ)");
    }

    // spin_s のコーナー単位分類（K-7 / それ以外は実 s を個別列挙）。
    let k7_spins: Vec<&Task233SpinRow> = spun_rows
        .iter()
        .copied()
        .filter(|r| task233_is_k7(r.spin_s))
        .collect();
    let other_spins: Vec<&Task233SpinRow> = spun_rows
        .iter()
        .copied()
        .filter(|r| !task233_is_k7(r.spin_s))
        .collect();
    eprintln!(
        "\n# TASK-2-33 §2.1: spin_s のコーナー分類: K-7(s∈[3250,3400])={} / それ以外={}",
        k7_spins.len(),
        other_spins.len()
    );
    for r in &other_spins {
        eprintln!(
            "  それ以外: group={} level={} seed={} spin_s={:.1}",
            r.group, r.level, r.seed, r.spin_s
        );
    }

    // 群別 max_excursion の mean/max とその level・seed（全行走査）。
    eprintln!("\n# TASK-2-33 §2.1: 群別 max_excursion 統計（全行走査）");
    for &(group, _, _) in &groups {
        let cell: Vec<&Task233SpinRow> = rows.iter().filter(|r| r.group == group).collect();
        let n = cell.len() as f64;
        let mean = cell.iter().map(|r| r.max_excursion).sum::<f64>() / n;
        let (max_v, max_level, max_seed, max_s) =
            cell.iter()
                .fold((f64::NEG_INFINITY, 0.0, 0u64, 0.0), |acc, r| {
                    if r.max_excursion > acc.0 {
                        (r.max_excursion, r.level, r.seed, r.max_excursion_s)
                    } else {
                        acc
                    }
                });
        eprintln!(
            "  {group}: mean={mean:.4} m  max={max_v:.4} m @ level={max_level} seed={max_seed} s={max_s:.1}"
        );
    }

    // §3 反証条件の機械判定。
    let ctrl_spun_count = rows.iter().filter(|r| r.group == "CTRL" && r.spun).count();
    let f_2_33_a = ctrl_spun_count >= 1;

    let dist_total = rows.iter().filter(|r| r.group == "DIST").count() as f64;
    let dist_spun = rows.iter().filter(|r| r.group == "DIST" && r.spun).count() as f64;
    let dist_rate = dist_spun / dist_total;
    let f_2_33_b = dist_rate > 0.10;

    let f_2_33_c = other_spins.len() >= 2;

    eprintln!(
        "\n=== TASK-2-33 §2.1 判定材料: F-2-33-a(CTRL群にspunあり)={f_2_33_a}(spun={ctrl_spun_count}) \
         F-2-33-b(DIST群スピン率>10%)={f_2_33_b}(rate={:.2}%) \
         F-2-33-c(K-7以外に2件以上)={f_2_33_c}(件数={}) ===",
        dist_rate * 100.0,
        other_spins.len()
    );
}

// -----------------------------------------------------------------------------------------
// §2.2 — 残存セルの現行コードでの記録（3 仮説の同時清算・記録目的・走行 1 本）
// -----------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Task233ResidualRow {
    tick: u64,
    s: f64,
    speed: f64,
    beta: f64,
    yaw_rate: f64,
    heading_error: f64,
    mistake_brake_bias: f64,
    mistake_steer_bias: f64,
    ticks_since_mistake: u64,
    steer: f64,
    brake: f64,
    #[allow(dead_code)]
    throttle: f64,
    steer_sat: bool,
    gain_scale: f64,
    gain_clamped: bool,
    kappa_traj: f64,
    r_des: f64,
    r_err: f64,
    a_lat_req: f64,
    a_lat_max: f64,
}

/// `run_task232_cell` と同型の周回スコープ・打ち切り規約を持つ独立実装（既存関数は
/// 改変しない・純加算）。窓を `s∈[3280,3345]` に絞り、初回スピン tick で記録込みで
/// 打ち切る点が `run_task232_cell`（スピン検出で打ち切るが記録済み行は既に窓外含む）
/// と異なる。`gain_scale` は `ctrl_consts::loop_gain_scale`（既存・TASK-2-4 由来の
/// 逐語再現）を再利用する。
fn run_task233_residual_cell(
    seed: u64,
    model: DriverModel,
    wheelbase: f64,
    window: (f64, f64),
) -> Vec<Task233ResidualRow> {
    let mut world = world_with_line();
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    let gt = line_t(&world, GRID_S);
    world
        .spawn_with_driver(params(), GRID_S, gt, model, rng)
        .expect("spawn_with_driver should not fail for a TASK-2-33 cell");

    let mut rows = Vec::new();
    let mut last_laps = 0u32;

    for _ in 0..SWEEP_MAX_TICKS {
        world.step_sim_tick();
        let e = &world.vehicles()[0];
        let (s, laps) = (e.coord.s, e.laps_completed);

        if laps != last_laps {
            rows.clear();
            last_laps = laps;
        }

        if world.sim_tick() > WARMUP_TICKS {
            let truth = reconstruct_truth(&world);
            let is_spin = truth.sideslip.abs() > SPIN_BETA_RAD;

            if s >= window.0 && s <= window.1 {
                let d = world.driver(VehicleId(0)).unwrap();
                let inp = d.last_input();
                let ds = d.driver_state();
                let traj = world.racing_line().unwrap().trajectory();
                let speed_profile = world.racing_line().unwrap().speed_profile();
                let track = world.track();

                let kappa_traj = traj.curvature_at(s);
                let gain_scale = ctrl_consts::loop_gain_scale(truth.speed, wheelbase);
                let r_des = truth.speed * kappa_traj;

                // a_lat_req/a_lat_max: TASK-2-30 §2.2 と逐語同一の導出
                // （v_plan(s)^2*|kappa_traj(s)| / PerformanceEnvelope::max_lat_accel(v_plan(s),
                // bank(s), grip(s), sign(kappa_traj(s))) — 実速度ではなく計画速度 v_plan(s)
                // の関数として評価する。実走行 tick の s に沿って参照するだけで、指標自体は
                // s の純関数のまま）。
                let v_plan = speed_profile.v_at(s);
                let bank_s = track.frame_at(s).banking;
                let t_traj = traj.t_at(s);
                let grip_s = track
                    .surface_at(sim_track::TrackCoord::new(s, t_traj))
                    .properties()
                    .grip_multiplier;
                let sign_s = kappa_traj.signum();
                let envelope = sim_line::PerformanceEnvelope::from_params(&params());
                let a_lat_req = v_plan * v_plan * kappa_traj.abs();
                let a_lat_max = envelope.max_lat_accel(v_plan, bank_s, grip_s, sign_s);

                rows.push(Task233ResidualRow {
                    tick: world.sim_tick(),
                    s,
                    speed: truth.speed,
                    beta: truth.sideslip,
                    yaw_rate: truth.yaw_rate,
                    heading_error: truth.heading_error,
                    mistake_brake_bias: ds.mistake_brake_bias,
                    mistake_steer_bias: ds.mistake_steer_bias,
                    ticks_since_mistake: ds.ticks_since_mistake,
                    steer: inp.steer,
                    brake: inp.brake,
                    throttle: inp.throttle,
                    steer_sat: inp.steer.abs() >= 0.999,
                    gain_scale,
                    gain_clamped: gain_scale >= ctrl_consts::GAIN_SCHED_SCALE_MAX - 1e-9,
                    kappa_traj,
                    r_des,
                    r_err: truth.yaw_rate - r_des,
                    a_lat_req,
                    a_lat_max,
                });
            }

            if is_spin {
                break;
            }
        }

        if laps >= LAP_TARGET {
            break;
        }
    }

    rows
}

#[test]
#[ignore = "diagnostic: TASK-2-33 §2.2 - residual cell (level=0.9 seed=1) full tick record (record-only, F-2-33-d exception)"]
fn t_core_ai_diag_task233_residual_cell() {
    let wheelbase = params().dimensions.wheelbase;
    let mut m = driver_model(0.9);
    m.consistency = 0.5;
    m.error_rate = 0.5;

    let rows = run_task233_residual_cell(1, m, wheelbase, (3280.0, 3345.0));
    assert!(!rows.is_empty(), "TASK-2-33 §2.2 窓内に記録行が無い");

    eprintln!(
        "\n# TASK-2-33 §2.2: level=0.9 seed=1 consistency=0.5 error_rate=0.5 s∈[3280,3345] 全 tick（{}行）",
        rows.len()
    );
    eprintln!(
        "{:>8} {:>7} {:>8} {:>8} {:>8} {:>9} {:>9} {:>6} {:>7} {:>7} {:>6} {:>7} {:>6} {:>9} {:>9} {:>9} {:>9}",
        "s", "speed", "beta", "yaw", "he", "mist_brk", "mist_str", "t_s_m", "steer", "brake", "s_sat",
        "gain", "g_clmp", "kappa", "r_des", "r_err", "alat_r/m"
    );
    for r in &rows {
        eprintln!(
            "{:8.1} {:7.2} {:8.4} {:8.4} {:8.4} {:9.4} {:9.4} {:6} {:7.3} {:7.3} {:6} {:7.3} {:6} {:9.5} {:9.4} {:9.4} {:9.3}",
            r.s,
            r.speed,
            r.beta,
            r.yaw_rate,
            r.heading_error,
            r.mistake_brake_bias,
            r.mistake_steer_bias,
            r.ticks_since_mistake,
            r.steer,
            r.brake,
            r.steer_sat,
            r.gain_scale,
            r.gain_clamped,
            r.kappa_traj,
            r.r_des,
            r.r_err,
            r.a_lat_req / r.a_lat_max.max(1e-6),
        );
    }

    // スピン直前 1.0 s（60 tick @ 60 Hz）の窓。
    let last_tick = rows.last().unwrap().tick;
    let pre_spin: Vec<&Task233ResidualRow> =
        rows.iter().filter(|r| r.tick + 60 >= last_tick).collect();
    let max_brake_in_window = pre_spin.iter().map(|r| r.brake).fold(0.0_f64, f64::max);
    let max_steer_angle = params().steering.max_steer_angle;

    let mist_brake_max = pre_spin
        .iter()
        .map(|r| r.mistake_brake_bias)
        .fold(f64::NEG_INFINITY, f64::max);
    let mist_brake_min = pre_spin
        .iter()
        .map(|r| r.mistake_brake_bias)
        .fold(f64::INFINITY, f64::min);
    let mist_steer_abs_max = pre_spin
        .iter()
        .map(|r| r.mistake_steer_bias.abs())
        .fold(0.0_f64, f64::max);
    let ticks_since_mistake_min = pre_spin
        .iter()
        .map(|r| r.ticks_since_mistake)
        .min()
        .unwrap_or(0);

    eprintln!(
        "\n# TASK-2-33 §2.2 集計（スピン直前 1.0 s・{} tick）",
        pre_spin.len()
    );
    eprintln!(
        "  mistake_brake_bias: max={mist_brake_max:.4} min={mist_brake_min:.4} (max(brake)_同区間={max_brake_in_window:.4} \
         比={:.4})",
        mist_brake_max.abs().max(mist_brake_min.abs()) / max_brake_in_window.max(1e-6)
    );
    eprintln!(
        "  |mistake_steer_bias| max={mist_steer_abs_max:.4} (max_steer_angle={max_steer_angle:.4} \
         比={:.4})",
        mist_steer_abs_max / max_steer_angle
    );
    eprintln!("  ticks_since_mistake min={ticks_since_mistake_min}");

    let clamped_count = rows.iter().filter(|r| r.gain_clamped).count();
    let clamped_rows: Vec<&Task233ResidualRow> = rows.iter().filter(|r| r.gain_clamped).collect();
    let clamped_pct = 100.0 * clamped_count as f64 / rows.len() as f64;
    if clamped_rows.is_empty() {
        eprintln!("  gain_clamped: 0/{} (0.0%) — 該当 tick なし", rows.len());
    } else {
        let s_min = clamped_rows
            .iter()
            .map(|r| r.s)
            .fold(f64::INFINITY, f64::min);
        let s_max = clamped_rows
            .iter()
            .map(|r| r.s)
            .fold(f64::NEG_INFINITY, f64::max);
        let v_min = clamped_rows
            .iter()
            .map(|r| r.speed)
            .fold(f64::INFINITY, f64::min);
        let v_max = clamped_rows
            .iter()
            .map(|r| r.speed)
            .fold(f64::NEG_INFINITY, f64::max);
        eprintln!(
            "  gain_clamped: {clamped_count}/{} ({clamped_pct:.1}%) s範囲=[{s_min:.1},{s_max:.1}] \
             speed範囲=[{v_min:.2},{v_max:.2}]",
            rows.len()
        );
    }

    let sat_count = rows.iter().filter(|r| r.steer_sat).count();
    let sat_first_s = rows.iter().find(|r| r.steer_sat).map(|r| r.s);
    eprintln!(
        "  steer_sat: {sat_count}/{} ({:.1}%) 最初の s={:?}",
        rows.len(),
        100.0 * sat_count as f64 / rows.len() as f64,
        sat_first_s
    );

    fn ratio_stats(rows: &[&Task233ResidualRow]) -> Option<(f64, f64, f64)> {
        if rows.is_empty() {
            return None;
        }
        let vals: Vec<f64> = rows
            .iter()
            .map(|r| r.a_lat_req / r.a_lat_max.max(1e-6))
            .collect();
        let mean = vals.iter().sum::<f64>() / vals.len() as f64;
        let (max_v, max_s) =
            rows.iter()
                .zip(vals.iter())
                .fold((f64::NEG_INFINITY, 0.0), |acc, (r, &v)| {
                    if v > acc.0 {
                        (v, r.s)
                    } else {
                        acc
                    }
                });
        Some((mean, max_v, max_s))
    }
    let head: Vec<&Task233ResidualRow> = rows.iter().filter(|r| r.s <= 3330.0).collect();
    let tail: Vec<&Task233ResidualRow> = rows.iter().filter(|r| r.s > 3330.0).collect();
    eprintln!(
        "  a_lat_req/a_lat_max [s<=3330]: {:?}  [s>3330]: {:?}",
        ratio_stats(&head),
        ratio_stats(&tail)
    );

    let (r_err_max, r_err_max_s, r_err_max_yaw, r_err_max_rdes) =
        rows.iter()
            .fold((f64::NEG_INFINITY, 0.0, 0.0, 0.0), |acc, r| {
                if r.r_err.abs() > acc.0 {
                    (r.r_err.abs(), r.s, r.yaw_rate, r.r_des)
                } else {
                    acc
                }
            });
    eprintln!(
        "  |r_err| max={r_err_max:.4} @ s={r_err_max_s:.1} (|yaw_rate|={:.4} |r_des|={:.4})",
        r_err_max_yaw.abs(),
        r_err_max_rdes.abs()
    );

    // F-2-33-d（唯一 H-2-33 の成否判定に使う §2.2 の値）。
    let f_2_33_d = clamped_pct > 50.0;
    eprintln!(
        "\n=== TASK-2-33 §2.2 判定材料: F-2-33-d(窓内 gain_clamped tick が50%超)={f_2_33_d} (割合={clamped_pct:.1}%) ==="
    );
}

// -----------------------------------------------------------------------------------------
// §2.3 — TASK-2-32 §2 副題の履行（HORIZON_STEP_M 5.0 vs 1.0 のエイリアシング確認）
// -----------------------------------------------------------------------------------------

/// `planner.rs:58/60/64` の逐語複製（読み取りのみ許可・凍結）。
mod task233_planner_consts {
    /// `planner.rs:58`。
    pub const LOOKAHEAD_MARGIN_M: f64 = 20.0;
    /// `planner.rs:60`。
    pub const H_MAX: f64 = 400.0;
    /// `planner.rs:64`。
    pub const A_BRAKE_FLOOR: f64 = 1.0;
}

/// `controller.rs::deliverable_brake_decel`（`pub(crate)`）の逐語再現。
/// `task232_ctrl_consts` の定数（TASK-2-32 で複製済み）を再利用する。
fn task233_deliverable_brake_decel(
    env: &sim_line::PerformanceEnvelope,
    v: f64,
    kappa_traj: f64,
    braking_skill: f64,
) -> f64 {
    use task232_ctrl_consts::{A_BRAKE_UTIL, KAPPA_TRAIL, TRAIL_MIN};
    let v = v.max(0.0);
    let a_lat = v * v * kappa_traj.abs();
    let a_tyre = env
        .tyre_brake_decel(v, 0.0, 1.0, a_lat)
        .min(env.max_brake_decel);
    let drag = 0.5 * sim_vehicle::AIR_DENSITY * v * v * env.cd_a;
    let trail = task232_lerp(
        1.0,
        TRAIL_MIN,
        task232_saturate(kappa_traj.abs() / KAPPA_TRAIL),
    );
    let reduction = (1.0 - trail) * task232_lerp(1.0, 0.6, braking_skill.clamp(0.0, 1.0));
    let trail_factor = 1.0 - reduction;
    A_BRAKE_UTIL * a_tyre * trail_factor + drag / env.mass_kg
}

/// `planner.rs:154-200`（horizon 走査部分）の逐語再現。プロダクションコードは変更しない。
/// `v`（先読み起点の速度）は `speed_profile.v_at(s)`（= `v_cap`）を渡す
/// （本診断は s の純関数としての走査アルゴリズム自体の刻み感度を見るためのもので、
/// 特定の走行ログの瞬時速度には依存させない）。
fn task233_horizon_scan(
    world: &World,
    envelope: &sim_line::PerformanceEnvelope,
    s: f64,
    v: f64,
    step_m: f64,
    braking_skill: f64,
) -> f64 {
    use task233_planner_consts::{A_BRAKE_FLOOR, H_MAX, LOOKAHEAD_MARGIN_M};
    let track = world.track();
    let traj = world.racing_line().unwrap().trajectory();
    let speed_profile = world.racing_line().unwrap().speed_profile();

    let v_cap = speed_profile.v_at(s);
    let skill = task232_lerp(0.80, 1.00, braking_skill.clamp(0.0, 1.0));
    let a_ref = (task233_deliverable_brake_decel(envelope, v, 0.0, braking_skill) * skill)
        .max(A_BRAKE_FLOOR);
    let horizon = (v * v / (2.0 * a_ref) + LOOKAHEAD_MARGIN_M).clamp(step_m, H_MAX);

    let mut v_horizon = v_cap;
    let mut a_min = a_ref;
    let mut d = step_m;
    while d <= horizon {
        let s_i = track.wrap_s(s + d);
        let ds_i = track.signed_delta_s(s, s_i).abs().max(d);
        let v_i = speed_profile.v_at(s_i);
        let a_i =
            (task233_deliverable_brake_decel(envelope, v_i, traj.curvature_at(s_i), braking_skill)
                * skill)
                .max(A_BRAKE_FLOOR);
        if a_i < a_min {
            a_min = a_i;
        }
        let reachable = (v_i * v_i + 2.0 * a_min * ds_i).sqrt();
        if reachable < v_horizon {
            v_horizon = reachable;
        }
        d += step_m;
    }
    v_horizon
}

#[test]
#[ignore = "diagnostic: TASK-2-33 §2.3 - HORIZON_STEP_M 5.0 vs 1.0 aliasing check (TASK-2-32 §2 debt)"]
fn t_core_ai_diag_task233_horizon_step_aliasing() {
    let world = world_with_line();
    let envelope = sim_line::PerformanceEnvelope::from_params(&params());
    let speed_profile = world.racing_line().unwrap().speed_profile();
    const BRAKING_SKILL: f64 = 0.9; // driver_model(0.9).braking_skill と同値。

    let sample_points = [3230.0_f64, 3237.5, 3245.0, 3252.5, 3260.0];
    eprintln!(
        "\n# TASK-2-33 §2.3: HORIZON_STEP_M 5.0 vs 1.0 の v_horizon 比較（s∈[3230,3260] 5 点）"
    );
    eprintln!(
        "{:>8} {:>7} {:>12} {:>12} {:>10}",
        "s", "v_cap", "vh(step=5)", "vh(step=1)", "diff"
    );

    let mut max_diff = 0.0_f64;
    let mut max_diff_s = 0.0_f64;
    for &s in &sample_points {
        let v = speed_profile.v_at(s);
        let vh5 = task233_horizon_scan(&world, &envelope, s, v, 5.0, BRAKING_SKILL);
        let vh1 = task233_horizon_scan(&world, &envelope, s, v, 1.0, BRAKING_SKILL);
        let diff = (vh5 - vh1).abs();
        if diff > max_diff {
            max_diff = diff;
            max_diff_s = s;
        }
        eprintln!("{s:8.1} {v:7.2} {vh5:12.4} {vh1:12.4} {diff:10.4}");
    }

    eprintln!(
        "\n=== TASK-2-33 §2.3: 差の最大 = {max_diff:.4} m/s @ s={max_diff_s:.1} \
         （閾値 0.5 m/s 未満なら二次項として棄却）==="
    );
}

/// TASK-4-2 §2 の遷移長下限の数値例に使う入力データ（新規の機構診断ではない・
/// K-1 調査チェーンの再開ではない）。静止発進から 78 m（TASK-3-1b 裁定 §5 の
/// グリッド最前列〜コーナー入口間隔）走った時点の実測到達速度と、その速度での
/// `PerformanceEnvelope::max_lat_accel` を 1 回だけ記録する。
#[test]
#[ignore = "diagnostic: TASK-4-2 §2 の遷移長数値例 — 78m launch speed"]
fn t_core_ai_diag_task4_2_launch_speed_at_78m() {
    let envelope = sim_line::PerformanceEnvelope::from_params(&params());
    const LAUNCH_DISTANCE_M: f64 = 78.0;

    let mut max_speed = 0.0_f64;
    run_solo_from_until(
        1,
        Some(0.0), // 実グリッド位置（t=0）からの静止発進。
        GRID_S + LAUNCH_DISTANCE_M,
        |w| {
            max_speed = max_speed.max(w.vehicles()[0].vehicle.state().forward_speed());
        },
    );

    let a_lat = envelope.max_lat_accel(max_speed, 0.0, 1.0, 1.0);
    eprintln!(
        "\n=== TASK-4-2 §2: 静止発進から 78 m 時点の到達速度 = {max_speed:.2} m/s・\
         その速度での a_lat_avail = {a_lat:.3} m/s² ==="
    );
}

/// TASK-4-4 P4/P5 の評価ケース（符号ごとの窓）。
///
/// **窓選定の経緯**:
/// 1. 当初 `W_S=[400,600]`・`W_C=[1500,1550]` を spawn 直後から指令 → spawn〜窓の経路上
///    （`s≈100〜130`・`t_ref=+5.52`）で `t_ref+3.0` が `limit_bounds`（±8.50）を超過し
///    スピン（テストの不備・Sonnet 訂正 2026-09-24）。
/// 2. Sonnet 改訂 `W_S=[2300,2450]`（指令 2180）・`W_C=[2000,2050]`（指令 1940）は、契約の
///    「遷移は窓の手前で完了していること」を満たしていなかった（実測: W_C は遷移終端
///    `s=2021.1` が窓内、W_S は窓開始の 25 m 手前で完了し整定尾部が窓に入る）。また W_C は
///    窓内で `κ_traj` が +0.0147→-0.0122 と符号反転する S 字で「定常部」でもなかった。
/// 3. **Architect 第 2 回裁定（2026-09-24）**: 基準線は直線部で `t_ref=±6.02`（limit まで
///    2.48 m）に張り付くため、`t_ref±3.0` を**両符号共通の**窓・十分な助走で満たす区間は
///    このコースに存在しない（`t_core_ai_diag_task4_4_p4_window_scan` で全周確認）。
///    よって窓は**符号ごと**に、走行前に幾何だけから次の基準で選ぶ（結果を見て変えない）:
///    - 指令開始 `activation_s` は窓開始の `2·l_trans` 手前（遷移 `l_trans` + 整定 `l_trans`）。
///      実走の `l_trans` で「遷移終端 + `l_trans` ≤ 窓開始」を前提条件として assert する。
///    - `t_ref+Δt(s)`（quintic 遷移込み）が指令開始〜窓開始で `limit_bounds` の内側 0.5 m 以上、
///      窓内で 0.5 m 以上（契約どおり）。
///    - W_S: `|κ_traj| ≤ 0.003`・150 m。W_C: 窓平均 `v_profile` 25〜45 m/s・`κ_traj` 同符号・
///      `min|κ| ≥ 0.6·max|κ|`（定常部）・50 m・K-7 除外。
///    - **W_C `target=-3.0` は条件を満たす窓がコース上に存在しない**（K-7 以外で定常部基準を
///      満たす中速コーナーは `[1490,1550]` 付近のみで、その 300 m 超の助走は `t_ref=-6.02`、
///      `-3.0` で limit を 0.53 m 超過する）→ 評価不能として P4/P5 の対象から外す（N/A）。
struct P4Window {
    name: &'static str,
    /// このケースの目標オフセット [m]（`0.0` の基準走行は同じ窓で別途走らせる）。
    target: f64,
    /// `target` を指令し始める弧長。
    activation_s: f64,
    s_start: f64,
    s_end: f64,
}
/// P4/P5 の評価ケース（窓は走行前にスキャンの幾何だけから選定）。
const P4_CASES: [P4Window; 3] = [
    // W_S・+3.0: 直線 `[2450,2600]`・指令 2164（助走余裕 3.75 m・窓内余裕 5.47 m）。
    P4Window {
        name: "W_S",
        target: 3.0,
        activation_s: 2164.0,
        s_start: 2450.0,
        s_end: 2600.0,
    },
    // W_S・-3.0: 直線 `[2200,2350]`・指令 1977（助走余裕 4.64 m・窓内余裕 3.30 m）。
    P4Window {
        name: "W_S",
        target: -3.0,
        activation_s: 1977.0,
        s_start: 2200.0,
        s_end: 2350.0,
    },
    // W_C・+3.0: 中速左コーナー定常部 `[1500,1550]`（v_mean 36.8・κ 0.0081〜0.0113）・
    // 指令 1174（助走余裕 2.01 m・窓内余裕 0.53 m）。当初宣言の W_C と同じ窓。
    P4Window {
        name: "W_C",
        target: 3.0,
        activation_s: 1174.0,
        s_start: 1500.0,
        s_end: 1550.0,
    },
];

struct P4Row {
    s: f64,
    e: f64,
    kappa_traj: f64,
    speed: f64,
    yaw_rate: f64,
    spun: bool,
    outside: f64,
}

/// `collect_p4_run` の結果。`transition` は実走で確定した `(遷移終端 s, l_trans)`。
struct P4Run {
    rows: Vec<P4Row>,
    transition: Option<(f64, f64)>,
}

/// `w.activation_s` に達してから `target` を指令し、`w` を通過するまで走らせて
/// 各 tick の `(s, e=t_actual-(t_ref(s)+target_now), kappa_traj, speed, yaw_rate,
/// spun, outside)` を集める（`outside`/`spun` は指令後の全区間で判定に使う）。
/// `target=0.0` なら基準走行（`activation_s` は無関係）。
fn collect_p4_run(seed: u64, target: f64, w: &P4Window) -> P4Run {
    let mut world = world_with_line();
    let t0 = line_t(&world, GRID_S);
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(seed), VehicleId(0));
    let id = world
        .spawn_with_driver(params(), GRID_S, t0, clean_reference_driver(), rng)
        .unwrap();

    let mut rows = Vec::new();
    let mut transition = None;
    let mut commanded = target == 0.0;
    let until_s = w.s_end + 20.0;
    let max_ticks = 30_000u64;
    for _ in 0..max_ticks {
        let s_now = world.vehicles()[0].coord.s;
        if !commanded && s_now >= w.activation_s {
            world.set_lateral_offset_target(id, target);
            commanded = true;
        }
        world.step_sim_tick();
        if target != 0.0 && transition.is_none() {
            if let Some(off) = world.driver(id).unwrap().plan().offset {
                transition = Some((off.path.start_s + off.path.l_trans, off.path.l_trans));
            }
        }
        let trajectory = world.racing_line().unwrap().trajectory();
        let corridor = world.racing_line().unwrap().corridor();
        let e = &world.vehicles()[0];
        let s = e.coord.s;
        let truth = reconstruct_truth(&world);
        let t_ref = trajectory.t_at(s);
        let kappa_traj = trajectory.curvature_at(s);
        let (r, l) = corridor.limit_bounds(s);
        let outside = (r - e.coord.t).max(e.coord.t - l).max(0.0);
        let target_now = if commanded { target } else { 0.0 };
        if commanded || target == 0.0 {
            rows.push(P4Row {
                s,
                e: e.coord.t - (t_ref + target_now),
                kappa_traj,
                speed: truth.speed,
                yaw_rate: truth.yaw_rate,
                spun: truth.sideslip.abs() > SPIN_BETA_RAD,
                outside,
            });
        }
        if s >= until_s {
            break;
        }
    }
    P4Run { rows, transition }
}

fn window_rows<'a>(rows: &'a [P4Row], w: &P4Window) -> Vec<&'a P4Row> {
    rows.iter()
        .filter(|r| r.s >= w.s_start && r.s <= w.s_end)
        .collect()
}

fn p95_abs(vals: &[f64]) -> f64 {
    let mut v: Vec<f64> = vals.iter().map(|x| x.abs()).collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    if v.is_empty() {
        return 0.0;
    }
    let idx = ((v.len() as f64) * 0.95) as usize;
    v[idx.min(v.len() - 1)]
}

fn mean(vals: &[f64]) -> f64 {
    vals.iter().sum::<f64>() / vals.len() as f64
}

/// TASK-4-4 P4（K-14）・P5（K-13）。しきい値（`0.10 m`・`0.5 m/s²`）は契約どおり不変。
///
/// ケース・窓・前提条件は `P4Window` の doc（Architect 第 2 回裁定 2026-09-24）を参照。
/// 前提条件（遷移終端 + `l_trans` ≤ 窓開始）は述語ではなく**測定の成立条件**として
/// 先に assert する（満たさない窓で測った追従誤差は遷移・整定の過渡を含み P4 の
/// 「定常」追従を測っていない）。スピン・逸脱は窓内だけでなく指令後の全区間で判定する。
/// W_C `target=-3.0` はコース幾何上評価不能（N/A）。P5 は W_C `+3.0` のみで評価する。
#[test]
fn t_core_task4_4_p4_p5_offset_tracking_and_lateral_usage() {
    const SEED: u64 = 4045;
    let mut fails: Vec<String> = Vec::new();

    for w in &P4_CASES {
        let target = w.target;
        let baseline = collect_p4_run(SEED, 0.0, w);
        let offset_run = collect_p4_run(SEED, target, w);

        // --- 測定の成立条件（述語ではない）---
        let (t_end, l_trans) = offset_run
            .transition
            .expect("offset transition must start after activation");
        assert!(
            t_end + l_trans <= w.s_start,
            "P4 precondition {} target={target:+.1}: transition end {t_end:.1} + l_trans \
             {l_trans:.1} > window start {:.1} (re-select the window, not the predicate)",
            w.name,
            w.s_start
        );

        let base_w = window_rows(&baseline.rows, w);
        let off_w = window_rows(&offset_run.rows, w);
        assert!(
            !base_w.is_empty() && !off_w.is_empty(),
            "{}: empty window",
            w.name
        );

        let e_ref: Vec<f64> = base_w.iter().map(|r| r.e).collect();
        let e_path: Vec<f64> = off_w.iter().map(|r| r.e).collect();
        let p95_ref = p95_abs(&e_ref);
        let p95_path = p95_abs(&e_path);
        let mean_ref = mean(&e_ref).abs();
        let mean_path = mean(&e_path).abs();
        // 基準走行の定常横誤差は横加速度要求 `v²κ` にほぼ比例する（同一 `v_profile` で走るため
        // 要求比は曲率比）。平行オフセット経路の曲率比 `ρ = max 1/(1-κ_traj·target)`
        // （P5 の `κ_est` と同じ式）で基準誤差を拡大してから 0.10 m を足す（Architect 第 2 回裁定）。
        // 直線（W_S）では `ρ ≈ 1` で従来どおり。K-14（オフセット無視）なら誤差は指令オーダー
        // （~3 m）なので分離は保たれる。
        let rho = off_w.iter().fold(1.0_f64, |a, r| {
            a.max(1.0 / (1.0 - r.kappa_traj * target).max(0.5))
        });
        let p95_allow = rho * p95_ref + 0.10;
        let mean_allow = rho * mean_ref + 0.10;

        eprintln!(
            "P4 {} target={target:+.1} [{:.0},{:.0}] (transition end {t_end:.1}, l_trans \
             {l_trans:.1}, rho={rho:.4}): p95|e_path|={p95_path:.4} (rho*p95|e_ref|+0.10=\
             {p95_allow:.4}) |mean e_path|={mean_path:.4} (rho*|mean e_ref|+0.10={mean_allow:.4})",
            w.name, w.s_start, w.s_end,
        );

        if p95_path > p95_allow {
            fails.push(format!(
                "P4 FAIL {} target={target}: p95|e_path|={p95_path:.4} > {p95_allow:.4}",
                w.name
            ));
        }
        if mean_path > mean_allow {
            fails.push(format!(
                "P4 FAIL {} target={target}: |mean e_path|={mean_path:.4} > {mean_allow:.4}",
                w.name
            ));
        }
        if offset_run.rows.iter().any(|r| r.spun) {
            fails.push(format!(
                "P4 FAIL {} target={target}: spin after activation",
                w.name
            ));
        }
        let max_out = offset_run
            .rows
            .iter()
            .fold(0.0_f64, |a, r| a.max(r.outside));
        if max_out > 0.0 {
            fails.push(format!(
                "P4 FAIL {} target={target}: corridor deviation after activation {max_out:.3} m",
                w.name
            ));
        }

        if w.name == "W_C" {
            // --- P5（K-13）---
            let e_ref: Vec<f64> = base_w
                .iter()
                .map(|r| {
                    (r.speed * r.speed * r.kappa_traj.abs() - (r.speed * r.yaw_rate).abs()).abs()
                })
                .collect();
            let e_offset: Vec<f64> = off_w
                .iter()
                .map(|r| {
                    let denom: f64 = (1.0 - r.kappa_traj * target).max(0.5);
                    let kappa_est = r.kappa_traj / denom;
                    (r.speed * r.speed * kappa_est.abs() - (r.speed * r.yaw_rate).abs()).abs()
                })
                .collect();
            let e_offset_naive: Vec<f64> = off_w
                .iter()
                .map(|r| {
                    (r.speed * r.speed * r.kappa_traj.abs() - (r.speed * r.yaw_rate).abs()).abs()
                })
                .collect();
            let e_ref_mean = mean(&e_ref);
            let e_offset_mean = mean(&e_offset);
            let e_offset_naive_mean = mean(&e_offset_naive);
            eprintln!(
                "P5 target={target:+.1}: E_ref={e_ref_mean:.4} E_offset={e_offset_mean:.4} (<= E_ref+0.5={:.4}) E_offset(naive kappa_traj)={e_offset_naive_mean:.4}",
                e_ref_mean + 0.5
            );
            if e_offset_mean > e_ref_mean + 0.5 {
                fails.push(format!(
                    "P5 FAIL target={target}: E_offset={e_offset_mean:.4} > E_ref+0.5={:.4}",
                    e_ref_mean + 0.5
                ));
            }
        }
    }
    assert!(
        fails.is_empty(),
        "P4/P5 FAIL:
{}",
        fails.join(
            "
"
        )
    );
}

/// TASK-4-4 P4 窓選定スキャン（診断・Architect 第 2 回裁定 2026-09-24）。契約の前提条件
/// （窓平均速度・W_C は同符号の定常曲率・`t_ref±3` が指令開始〜窓終端で `limit_bounds`
/// の内側 0.5 m 以上・指令開始は窓の `2·l_trans` 手前）を満たす候補窓を列挙する。
#[test]
#[ignore = "diagnostic: TASK-4-4 P4 window scan"]
fn t_core_ai_diag_task4_4_p4_window_scan() {
    let world = world_with_line();
    let traj = world.racing_line().unwrap().trajectory();
    let corr = world.racing_line().unwrap().corridor();
    let sp = world.racing_line().unwrap().speed_profile();
    let len = traj.length();
    // `compute_l_trans` の拘束 (iii) と同じ形（既定 reaction_time=0.25 の近似・保守側）。
    let l_est = |v0: f64| {
        let mut l = 30.0_f64;
        for _ in 0..5 {
            let v_pk = (v0 * v0 + 2.0 * 9.81 * l).sqrt();
            l = l.max(2.5 * (3.0 + 0.70 * v_pk));
        }
        l
    };
    for sign in [1.0_f64, -1.0] {
        for (name, wlen) in [("W_S", 150.0_f64), ("W_C", 50.0)] {
            let mut s0 = 300.0;
            while s0 + wlen < len - 50.0 {
                let n = (wlen / 2.0) as usize;
                let pts: Vec<f64> = (0..=n).map(|i| s0 + i as f64 * 2.0).collect();
                let v_mean = pts.iter().map(|&s| sp.v_at(s)).sum::<f64>() / pts.len() as f64;
                let ks: Vec<f64> = pts.iter().map(|&s| traj.curvature_at(s)).collect();
                let kmax = ks.iter().fold(0.0_f64, |a, k| a.max(k.abs()));
                let kmin = ks.iter().fold(f64::MAX, |a, k| a.min(k.abs()));
                let same_sign = ks.iter().all(|k| k.signum() == ks[0].signum());
                let shape_ok = if name == "W_S" {
                    kmax <= 0.003
                } else {
                    (25.0..=45.0).contains(&v_mean) && same_sign && kmin >= 0.6 * kmax
                };
                let k7 = s0 + wlen > 3230.0 && s0 < 3400.0;
                if shape_ok && !k7 {
                    // 指令開始 = 窓開始の 2·l_trans 手前（遷移 l_trans + 整定 l_trans）。
                    let l_tr = l_est(sp.v_at(s0 - 200.0));
                    let act = s0 - 2.0 * l_tr;
                    let margin_at = |s: f64| {
                        let (r, l) = corr.limit_bounds(s);
                        let u = ((s - act) / l_tr).clamp(0.0, 1.0);
                        let dt =
                            sign * 3.0 * (10.0 * u.powi(3) - 15.0 * u.powi(4) + 6.0 * u.powi(5));
                        let t = traj.t_at(s) + dt;
                        (l - t).min(t - r)
                    };
                    let (mut m_lead, mut m_win) = (f64::MAX, f64::MAX);
                    let mut s = act;
                    while s <= s0 + wlen {
                        if s < s0 {
                            m_lead = m_lead.min(margin_at(s));
                        } else {
                            m_win = m_win.min(margin_at(s));
                        }
                        s += 2.0;
                    }
                    if m_win >= 0.5 && m_lead >= 0.5 && act > GRID_S + 100.0 {
                        eprintln!(
                            "sign={sign:+.0} {name} [{s0:.0},{:.0}] act={act:.0} l_tr={l_tr:.0} v_mean={v_mean:.1} kmin={kmin:.4} kmax={kmax:.4} m_lead={m_lead:.2} m_win={m_win:.2}",
                            s0 + wlen
                        );
                    }
                }
                s0 += 10.0;
            }
        }
    }
}

/// TASK-4-4 P0 — `l_trans(|A|, v0=0)` を実 envelope で報告する（着手前チェック）。
/// `A-2`（是正済みの式）どおり `Planner` が実際に確定する `l_trans` を、静止状態から
/// `World::set_lateral_offset_target` で目標オフセットを与えて 1 tick 進め、
/// `Driver::plan().offset` から読み出す（式を再実装しない・実装済みの経路をそのまま使う）。
#[test]
#[ignore = "diagnostic: TASK-4-4 P0 — l_trans(|A|, v0=0) の着手前チェック"]
fn t_core_ai_diag_task4_4_p0_l_trans_report() {
    for &a in &[2.5_f64, 4.6, 5.5, 6.0] {
        let mut world = world_with_line();
        let t0 = line_t(&world, GRID_S);
        let rng = sim_core::rng::driver_rng(&Rng::from_seed(1), VehicleId(0));
        let id = world
            .spawn_with_driver(params(), GRID_S, t0, clean_reference_driver(), rng)
            .unwrap();
        world.set_lateral_offset_target(id, a);
        world.step_sim_tick();
        let l_trans = world
            .driver(id)
            .unwrap()
            .plan()
            .offset
            .expect("target_offset != 0.0 must start a transition")
            .path
            .l_trans;
        eprintln!("=== TASK-4-4 P0: |A|={a:.2} m -> l_trans={l_trans:.2} m ===");
        if a == 5.5 {
            assert!(
                l_trans <= 78.0,
                "P0 gate: L(5.5) = {l_trans:.2} m must be <= 78 m or return to Architect"
            );
        }
    }
}

/// TASK-4-4 P2（K-1-A）— TASK-3-1c と同じ driver/seed/until_dist/スピン判定で、
/// `GRID_S` に `e0 ∈ [-5.5, +0.7]` を 0.5 m 刻み（両端含む）で spawn する
/// （TASK-4-2 ゲート裁定 是正 1・white 内・`|e0| <= 5.5`）。
/// **事前宣言した PASS 条件（結果を見てから変えない）**: 全セルで
/// `spun`（`max|β| > SPIN_BETA_RAD`）が 0 件・`limit_bounds` 逸脱が 0.000 m。
///
/// **経緯**: Sonnet 実装（commit `f7c8757`）では `e0 ∈ {-4.0, -3.5, -3.0}` の 3 セルが
/// 完全スピンで不成立だった。Architect 裁定（`TODO.md`「TASK-4-4 P2 Architect 裁定」・
/// 2026-09-24）で `planner.rs` の遷移長に拘束 (iii)（予見追従・`N_PREVIEW`）を追加し、
/// 全 14 セル PASS。本テストの範囲・判定は一切変えていない。
#[test]
fn t_core_task4_4_p2_offset_path_band_map_zero_spin_zero_deviation() {
    let line_world = world_with_line();
    let trajectory = line_world.racing_line().unwrap().trajectory();
    let corridor = line_world.racing_line().unwrap().corridor();
    let envelope = sim_line::PerformanceEnvelope::from_params(&params());
    let track = line_world.track();

    let seed = 1;
    let until_dist = 1200.0;
    let t_ref = trajectory.t_at(track.wrap_s(GRID_S));

    let mut cells: Vec<f64> = Vec::new();
    let mut e0 = -5.5_f64;
    while e0 <= 0.5 + 1e-9 {
        cells.push(e0);
        e0 += 0.5;
    }
    cells.push(0.7);

    println!(
        "{:>7} {:>8} {:>6} {:>9} {:>10}",
        "e0", "spawn_t", "spun", "max|beta|", "worst_out"
    );

    let mut fail_rows: Vec<String> = Vec::new();
    for &e0 in &cells {
        let spawn_t = t_ref + e0;
        let rows = collect_straight_spawn_transient(seed, GRID_S, spawn_t, until_dist);
        let summary =
            summarize_grid_spawn_transient("p2", &rows, trajectory, corridor, &envelope, track);
        let spun = summary.max_abs_sideslip > SPIN_BETA_RAD;
        println!(
            "{e0:+7.2} {spawn_t:+8.3} {:>6} {:>9.4} {:>10.4}",
            spun, summary.max_abs_sideslip, summary.worst_outside
        );
        if spun || summary.worst_outside > 0.0 {
            fail_rows.push(format!(
                "e0={e0:+.2} spawn_t={spawn_t:+.3} spun={spun} \
                 max|beta|={:.4} worst_out={:.4} at s={:.1}",
                summary.max_abs_sideslip, summary.worst_outside, summary.worst_outside_s,
            ));
        }
    }

    assert!(
        fail_rows.is_empty(),
        "TASK-4-4 P2 FAIL ({} cell(s)):\n{}",
        fail_rows.len(),
        fail_rows.join("\n")
    );
}
