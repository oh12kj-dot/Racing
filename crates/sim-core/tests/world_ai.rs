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

// =============================================================================================
// TASK-3-1d 診断 — 横方向収束の実現可能性上限の同定（診断のみ・`crates/**/src` 凍結）
//
// TASK-3-1c の FAIL を受けた Architect 再裁定（`TODO.md`「### TASK-3-1c Architect 裁定」）
// により、「Pure Pursuit の指令横加速度が実現可能な横グリップを超えることが K-1-A の
// 単一 trigger である」という仮説（導出であり実測ではない）を反証可能な定量述語で
// 判定する。**本節は述語を評価するだけで、採否・設計判断はしない。**
// =============================================================================================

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
    pub const HEADING_DIFF_M: f64 = 1.0; // driver.rs
    /// 契約 §2.3 の逐語追記対象（デッドバンドは本診断の再現式では使わない参考値）。
    #[allow(dead_code)]
    pub const DEADBAND_MS: f64 = 0.3;
}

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

// t_core_ai_diag_util_calibration は TASK-2-7 で削除した。測定対象の `v_allow` /
// `UTIL_SPEED_*` / `KAPPA_UTIL_*` は TASK-2-5 Round 1 で planner.rs から削除済みであり、
// もはや何も測っていなかった（`TODO.md`「## TASK-2-7」Required Tests「診断テストの始末」）。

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

// =============================================================================================
// TASK-2-11 Phase A — H-2-11（横方向インナーループの DC 権限）の判定
// =============================================================================================

// =============================================================================================
// TASK-2-12 Phase A' — 基準線の**微分レベル**実行可能性（H-2-12 の判定）
//
// `crates/sim-driver/**` は凍結（読むだけ・1 行も変えない）。`crates/sim-line/**` も
// Phase A' では読むだけ（`trajectory.rs` を含む）。ここは純関数の診断であり、
// 閉ループ・Driver 一切不使用。
// =============================================================================================

// =============================================================================================
// TASK-2-13 Phase A'' — 基準線の曲率リップルの起源判別（(C1)/(C2)/(C3) の 3 分岐）
//
// `crates/sim-driver/**` は凍結（読むだけ）。`crates/sim-line/**` も Phase A'' では読むだけ
// （1 行も変えない）。純関数の静的診断であり、閉ループ・Driver は一切使用しない。
// `Stations` は sim-line 内部限定（非公開）のため、公開ドキュメント済みの構築式
// （`count = ceil(length/step_m).max(4)`・`step = length/count`）をここで再現する
// （`crates/sim-line/src/lib.rs::Stations::new` の逐語コピー・sim-line は変更していない）。
// =============================================================================================

// =============================================================================================
// TASK-2-14 Phase 0 — K-7 の縦方向権限とブレーキングポイントの計測（H-2-14）
// =============================================================================================

// =============================================================================================
// TASK-2-18（(M2) 是正・タイヤ限界ブレーキフィードフォワード）§3.3
// 閉ループでの下流影響の観測（TASK-2-17 監査 所見 I の消化）。合否判定はしない。
// 既存の閉ループハーネス（`run_solo_until` / `clean_reference_driver` / `reconstruct_truth`）
// を再利用する。新しい `World` 構築・spawn ロジックは書き起こさない。
// =============================================================================================

// ============================================================================================
// TASK-2-19 §4: 交絡のない制動区間での (M2) 再観測（所見 M の消化）
// ============================================================================================
//
// 契約: `TODO.md` `## TASK-2-19` §4。`t_core_ai_diag_task218_brake_cap_downstream`（直上）と
// 同じ panic しない専用ループ構成を再利用する。プロダクションコードは読むだけ（凍結）。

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

// =============================================================================================
// TASK-2-25 — 直線クラスタの機構判別（遅れ vs 定常オフセット）+ K-7 横限界利用率の定量
// 契約: `TODO.md`「## TASK-2-25」。プロダクションコード（crates/**/src/**）差分ゼロ。
// TASK-2-24 Architect 裁定の計測器規約を適用: (1) 比・誤差は必ず同一フレーム（真値 vs
// 真値）で評価する（`Driver::perceived()` と混在させない）、(2) 窓 raw max を破綻の
// 順序統計量として使わない、(3) スピンした場合はスピン検出 tick で記録を打ち切る。
//
// 実行: cargo test -p sim-core --release --test world_ai -- --ignored --nocapture task225
// =============================================================================================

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

// =============================================================================================
// TASK-2-28 — Phase 2 受け入れゲートの台帳復元 + K-7 残存スピンの機構同定
// 契約: `TODO.md`「## TASK-2-28」。プロダクションコード（crates/**/src/**）差分ゼロ。
// H-2-28: K-7 残存スピンは `mistake_brake_bias` が `tyre_brake_pedal_cap` の下流で
// 加算される合成順序に起因する（`controller.rs` §縦方向）。
// =============================================================================================

// =============================================================================================
// TASK-2-29 — K-7 残存 3 スピンの発散起点の上流同定
// 契約: `TODO.md`「## TASK-2-29」。プロダクションコード（crates/**/src/**）差分ゼロ。
// H-2-29: 発散起点は K-7（s∈[3250,3400]）の外（上流）にある。
// TASK-2-28 監査所見の計測器規約を適用: (1) 周回スコープ厳守（ラップ跨ぎでバッファをクリア）、
// (2) 厳密な ==0.0/>0.0 を使わない、(3) 分母がゼロに近づく比を指標にしない、
// (4) s を単調と仮定しない（|excursion|>20m 以降は位置指標として使わない旨を明記する）。
// =============================================================================================

// =============================================================================================
// TASK-2-30 §2.3 — 実走行との突き合わせ（参照のみ・1 セル）
// 契約: `TODO.md`「## TASK-2-30」§2.3。プロダクションコード（crates/**/src/**）差分ゼロ。
// `run_task229_cell` は改変せず逐語再利用する。§2.1/§2.2（純関数評価）は
// crates/sim-line/tests/line.rs::t_line_diag_task230_k7_curvature が別途担当する
// （sim-line は sim-core に依存できないため、クレート境界により分割している）。
// =============================================================================================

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

// -----------------------------------------------------------------------------------------
// §2.2 — 残存セルの現行コードでの記録（3 仮説の同時清算・記録目的・走行 1 本）
// -----------------------------------------------------------------------------------------

// -----------------------------------------------------------------------------------------
// §2.3 — TASK-2-32 §2 副題の履行（HORIZON_STEP_M 5.0 vs 1.0 のエイリアシング確認）
// -----------------------------------------------------------------------------------------

/// `planner.rs:58/60/64` の逐語複製（読み取りのみ許可・凍結）。
mod task233_planner_consts {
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
