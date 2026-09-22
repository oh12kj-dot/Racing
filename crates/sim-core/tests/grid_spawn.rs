//! TASK-3-4 受け入れテスト — `sim-race::build_grid` を実トラック
//! （Aoyama Ring・実 `RacingLine`）に配線し、24 台の静止グリッド spawn を検証する。
//!
//! A 群（K-1-A に依存しない・幾何と決定性）とB 群（`d_lat <= 2.117 m` 制約下での
//! 静止発進 1 周・コリドー逸脱ゼロ。本タスクの本体ゲート）を両方ここに置く
//! （`TODO.md`「### TASK-3-4 改訂」「TASK-3-1f Architect 裁定 #6」）。
//!
//! `crates/sim-race/**` は変更しない。ここは配線とアセット依存の検証のみ。

use sim_core::{DriverModel, RacingLine, Track, VehicleId, World};
use sim_math::Rng;
use sim_race::{build_grid, GridSpec};
use sim_track::load_track;
use sim_vehicle::VehicleParams;
use std::path::PathBuf;

const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");

/// TASK-3-1d §2 の `e_crit(v)` 最小値（`v=40` で 2.117 m）。TASK-3-1f Architect 裁定
/// #6（K-1 調査打ち切り・人間裁可「案 A」）により Phase 3 の恒久制約として固定する。
/// `docs/phase-3-grid-spawn.md` §2 の生値を転記。
const D_LAT_M: f64 = 2.117;

const N_CARS: usize = 24;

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

/// 実 `RacingLine`（`Corridor::white_bounds` / `Trajectory::t_at`）を使って
/// `N_CARS` 台ぶんのグリッド枠を作る。`crates/sim-race/**` の API をそのまま使うだけで、
/// 幾何・決定性ロジックは一切ここに書かない。
fn build_real_grid(world: &World, n: usize) -> Vec<sim_track::TrackCoord> {
    let track = world.track();
    let line = world.racing_line().expect("racing line attached");
    let corridor = line.corridor();
    let trajectory = line.trajectory();
    let p = params();
    let spec = GridSpec {
        n,
        car_length: p.dimensions.length,
        car_width: p.dimensions.width,
        d_lat: D_LAT_M,
        start_finish_s: track.start_finish_s(),
    };
    build_grid(
        track,
        spec,
        |s| trajectory.t_at(s),
        |s| corridor.white_bounds(s),
    )
    .expect("24-car grid fits the real S/F straight under d_lat=2.117m (TASK-3-1d e_crit)")
}

/// `coords` を `VehicleId` 昇順（＝配列順）で `spawn_with_driver` する。
/// N4: 各スロットが S/F の厳密に手前にあることを、`Grid::build` の debug_assert
/// とは独立にもう一度ここで確認する（配線側の契約検証）。
fn spawn_grid(
    world: &mut World,
    coords: &[sim_track::TrackCoord],
    race_seed: u64,
    model: DriverModel,
) {
    let race = Rng::from_seed(race_seed);
    let sf = world.track().start_finish_s();
    for (i, coord) in coords.iter().enumerate() {
        let id = VehicleId(i);
        assert!(
            world.track().signed_delta_s(sf, coord.s) < 0.0,
            "N4: slot {i} at s={} is not strictly behind start_finish_s={sf}",
            coord.s
        );
        let rng = sim_core::rng::driver_rng(&race, id);
        let got = world
            .spawn_with_driver(params(), coord.s, coord.t, model, rng)
            .unwrap();
        assert_eq!(
            got, id,
            "spawn_with_driver must assign VehicleId in call order"
        );
    }
}

fn diagonal(p: &VehicleParams) -> f64 {
    let d = &p.dimensions;
    (d.length * d.length + d.width * d.width).sqrt()
}

/// A 群 — 24 台の全枠が `white_bounds` の内側（車半幅込み）に収まる。
/// `build_real_grid` が `Err` なく戻ること自体が `Grid::build` 内部の
/// `InsufficientWidth` 不発生の証明（sim-race 側 unit test と二重化だが、
/// 実アセットに対してという点で独立した検証）。
#[test]
fn t_core_grid_a1_all_slots_fit_white_bounds_on_real_track() {
    let world = world_with_line();
    let coords = build_real_grid(&world, N_CARS);
    assert_eq!(coords.len(), N_CARS);
}

/// A 群 — spawn 後、全車が `limit_bounds` 内・相互に重ならない
/// （中心間距離 > 車体対角長）。
#[test]
fn t_core_grid_a2_spawned_cars_within_limit_bounds_and_do_not_overlap() {
    let mut world = world_with_line();
    let coords = build_real_grid(&world, N_CARS);
    spawn_grid(&mut world, &coords, 1, DriverModel::balanced());

    let line = world.racing_line().unwrap();
    let corridor = line.corridor();
    for (i, e) in world.vehicles().iter().enumerate() {
        let (right, left) = corridor.limit_bounds(e.coord.s);
        assert!(
            e.coord.t >= right && e.coord.t <= left,
            "car {i} at s={:.2} t={:+.3} outside limit_bounds [{right:+.3}, {left:+.3}]",
            e.coord.s,
            e.coord.t
        );
    }

    let diag = diagonal(&params());
    let vehicles = world.vehicles();
    for i in 0..vehicles.len() {
        for j in (i + 1)..vehicles.len() {
            let pi = vehicles[i].vehicle.state().position;
            let pj = vehicles[j].vehicle.state().position;
            let dist = (pi - pj).length();
            assert!(
                dist > diag,
                "cars {i} and {j} overlap: center distance {dist:.3} <= diagonal {diag:.3}"
            );
        }
    }
}

/// A 群 — 同一 seed 列 → ビット一致（`t_core_ai_08_determinism` を 24 台へ拡張）。
#[test]
fn t_core_grid_a3_same_seed_spawn_is_bit_identical() {
    fn run() -> Vec<(f64, f64, f64)> {
        let mut world = world_with_line();
        let coords = build_real_grid(&world, N_CARS);
        spawn_grid(&mut world, &coords, 99, DriverModel::balanced());
        for _ in 0..300 {
            world.step_sim_tick();
        }
        world
            .vehicles()
            .iter()
            .map(|e| {
                let p = e.vehicle.state().position;
                (p.x, p.y, p.z)
            })
            .collect()
    }
    let a = run();
    let b = run();
    assert_eq!(a.len(), b.len());
    for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() {
        assert_eq!(
            x.0.to_bits(),
            y.0.to_bits(),
            "car {i} pos.x not deterministic"
        );
        assert_eq!(
            x.1.to_bits(),
            y.1.to_bits(),
            "car {i} pos.y not deterministic"
        );
        assert_eq!(
            x.2.to_bits(),
            y.2.to_bits(),
            "car {i} pos.z not deterministic"
        );
    }
}

/// A 群 — `driver_rng` の派生順序は他個体の派生有無に依存しない
/// （`t_core_ai_08_determinism` (b) を N=24 へ拡張）。Grid 経由で 24 台ぶんの
/// rng を派生させる実際の配線コードで確認する。
#[test]
fn t_core_grid_a4_driver_rng_derive_order_independent_at_scale() {
    let race = Rng::from_seed(2024);

    // 昇順で 24 本すべて派生させたときの VehicleId(0) の状態。
    let sequential: Vec<u64> = (0..N_CARS)
        .map(|i| sim_core::rng::driver_rng(&race, VehicleId(i)).state_hash())
        .collect();

    // 降順で派生させても、各 VehicleId の状態は同じでなければならない
    // （`Rng::derive` はラベル固定・親状態を変えないため）。
    let reverse: Vec<u64> = (0..N_CARS)
        .rev()
        .map(|i| {
            (
                i,
                sim_core::rng::driver_rng(&race, VehicleId(i)).state_hash(),
            )
        })
        .fold(vec![0u64; N_CARS], |mut acc, (i, h)| {
            acc[i] = h;
            acc
        });

    assert_eq!(
        sequential, reverse,
        "driver_rng(VehicleId(i)) state depends on the order other ids were derived in"
    );
}

/// B 群（本タスクの本体ゲート）— 24 台を静止グリッドから発進させ、1 周（各車の
/// spawn 点から弧長でトラック全長ぶん進むまで）走らせ、全車のコリドー逸脱が
/// 0.000 m であることを検証する。`d_lat=2.117m` 制約下（TASK-3-1f 裁定 #6・案 A）。
///
/// **TASK-3-7b（車車間接触）導入後、既知の理由で ignore（Architect 裁定
/// 2026-09-22）**: 診断の結果、実装バグではなく設計上のタスク順序依存と判明した。
/// `crates/sim-core/src/contact.rs` の SAT・sweep-and-prune は正しく、
/// ブロードフェーズ取りこぼしも `invariants_hold` スナップショット復元の関与も
/// 実測で否定済み。根因は「(i) Phase 3 では車車間の相互認識（Following/回避）が
/// 未実装（TASK-3-8）である」ことと「(ii) `d_lat=2.117m`（片側クリアランス
/// 3.35cm）というグリッド間隔が極端に狭い」ことの積: 24 台が同一のレーシング
/// ラインへ収束する際、AI 操舵の復元力が接触の反発力（ペナルティ法・臨界減衰）に
/// 勝ってしまい、隣接ペアが約 1 秒にわたり断続的に貫入し（実測ピーク 0.235 m）、
/// その反動でコリドーを逸脱する。TASK-3-8（最小 Following）の Acceptance に
/// このテストの ignore 解除を必須項目として追加済み（`TODO.md`）。
#[test]
#[ignore = "TASK-3-8 (minimum Following) 未実装のため、24台が同一ラインへ収束する際に \
            AI 復元力が接触反発力に勝ち貫入が蓄積する。TASK-3-8 実装後に再有効化すること。\
            詳細は TODO.md TASK-3-8 参照"]
fn t_core_grid_b1_full_grid_start_one_lap_zero_corridor_deviation() {
    const CONTAIN_TOL_M: f64 = 0.0;
    const MAX_TICKS: u64 = 20_000;

    let mut world = world_with_line();
    let coords = build_real_grid(&world, N_CARS);
    // clean_reference_driver 相当（TASK-2-3 の PDC-6 込みの基準ドライバー・低 error_rate）。
    let model = DriverModel {
        pace: 0.6,
        braking_skill: 0.6,
        cornering_skill: 0.6,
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
    };
    spawn_grid(&mut world, &coords, 1, model);

    let track_length = world.track().length();
    let mut prev_s: Vec<f64> = world.vehicles().iter().map(|e| e.coord.s).collect();
    let mut traveled = vec![0.0_f64; N_CARS];
    let mut done = [false; N_CARS];
    let mut worst_outside = 0.0_f64;
    let mut worst_car = 0usize;
    let mut worst_s = 0.0_f64;

    for tick in 0..MAX_TICKS {
        world.step_sim_tick();
        let line = world.racing_line().unwrap();
        let corridor = line.corridor();
        for (i, e) in world.vehicles().iter().enumerate() {
            let track = world.track();
            traveled[i] += track.signed_delta_s(prev_s[i], e.coord.s);
            prev_s[i] = e.coord.s;
            if traveled[i] >= track_length {
                done[i] = true;
            }

            let (t_right, t_left) = corridor.limit_bounds(e.coord.s);
            let outside = (t_right - e.coord.t).max(e.coord.t - t_left).max(0.0);
            if outside > worst_outside {
                worst_outside = outside;
                worst_car = i;
                worst_s = e.coord.s;
            }
            assert!(
                outside <= CONTAIN_TOL_M,
                "car {i} corridor breach at tick={tick} s={:.1}: t={:+.3} not in \
                 [{:+.3}, {:+.3}] (outside by {:.3} m)",
                e.coord.s,
                e.coord.t,
                t_right,
                t_left,
                outside,
            );
        }
        if done.iter().all(|&d| d) {
            eprintln!(
                "T-CORE-GRID-B1: all {N_CARS} cars completed one lap by tick {tick}. \
                 worst corridor outside = {worst_outside:.4} m (car {worst_car}, s={worst_s:.1})"
            );
            return;
        }
    }
    panic!(
        "not all {N_CARS} cars completed one lap within {MAX_TICKS} sim ticks \
         (traveled: {traveled:?})"
    );
}
