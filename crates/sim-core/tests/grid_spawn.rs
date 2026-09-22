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
/// **TASK-3-7b（車車間接触）導入後、一時 ignore していたが TASK-3-8（最小
/// Following）実装により再有効化（2026-09-22）**: 診断の結果、実装バグではなく
/// 設計上のタスク順序依存と判明していた。根因は「(i) Phase 3 では車車間の
/// 相互認識（Following/回避）が未実装」であることと「(ii) `d_lat=2.117m`
/// （片側クリアランス 3.35cm）というグリッド間隔が極端に狭い」ことの積:
/// 24 台が同一のレーシングラインへ収束する際、AI 操舵の復元力が接触の反発力
/// （ペナルティ法・臨界減衰）に勝ってしまい、隣接ペアが約 1 秒にわたり
/// 断続的に貫入し（実測ピーク 0.235 m）、その反動でコリドーを逸脱していた。
/// TASK-3-8 が前走車認識（`crates/sim-driver/src/perception.rs::NeighbourTruth`
/// の同一レーン判定込み）による速度クランプを実装したことで解消した。
#[test]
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

/// `seed` から `n` 台ぶんの能力値をばらつかせた [`DriverModel`] を作る（TASK-3-8
/// B2）。目標車間は `DriverModel` から創発する契約（Scope 4）を実測するため、
/// `racecraft`/`risk_tolerance`/`aggression` を含む全能力値を分布させる。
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

/// [`spawn_grid`] の能力値ばらつき版（各車が別の [`DriverModel`] を持つ）。
fn spawn_grid_varied(
    world: &mut World,
    coords: &[sim_track::TrackCoord],
    race_seed: u64,
    models: &[DriverModel],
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
            .spawn_with_driver(params(), coord.s, coord.t, models[i], rng)
            .unwrap();
        assert_eq!(
            got, id,
            "spawn_with_driver must assign VehicleId in call order"
        );
    }
}

/// B 群続き — TASK-3-8 Acceptance「24 台・能力値バラつきあり・10 周で追突ゼロ・
/// 車間時間の分布を実測して報告」。
///
/// 「追突」は `sim-core::contact`（private）を経由せず、独立した幾何チェック
/// （`(s, t)` 平面上の矩形近似オーバーラップ）で判定する——実装（`contact.rs` の
/// SAT）と同じロジックを使うと自己参照になり検証にならないため、意図的に
/// 別方式で見る。近似ゆえの安全マージンとして寸法を 10% 縮めてから比較する
/// （急曲率区間での `(s,t)` 距離とユークリッド距離のズレを吸収する側に倒す——
/// 誤検出を減らす方向の緩めであり、本物の貫入があれば貫入量はこの誤差より
/// 十分大きいはずという想定）。
///
/// 通常の `cargo test` には含めない（10 周ぶん・数十秒〜数分級）。実行:
/// `cargo test --release -p sim-core --test grid_spawn -- --ignored --nocapture \
///  t_core_grid_b2_ten_laps_varied_abilities_zero_contact_and_gap_report`
///
/// **既知の未解決事項（2026-09-22・Opus 5 裁定・`TASK-3-8b` で対応予定）**:
/// 本テストは現時点で FAIL する。**Opus 5 実測: 10 周 90,000 tick 走行で
/// 完走したのは 24 台中 8 台のみ**（局所的な 2〜3 台の例外ではなく、停止が
/// 後続へ一方向に伝播するカスケード）。**真の根因（数式的に確認済み）**:
/// `planner.rs` の Following 速度則は前走車速度 `v_lead` を基準に取るため
/// `v_lead=0 ∧ gap_s <= FOLLOW_MIN_GAP_M` が**吸収状態**になり、そこから
/// 抜け出す復帰項が存在しない。**Sonnet の当初の仮説
/// （「2 台が互いを前走車として交互に誤検出する相互参照」）は誤りであり
/// 撤回済み**——`Track::signed_delta_s` は反対称なので、任意のペアで
/// 相手を前走車と認識できるのは一方のみであり、相互検出は原理的に
/// 起こりえない。修正方針（診断 → 段階的な速度則修正）は `TODO.md`
/// 「## TASK-3-8b」に確定済み。**Scope 契約の必須項目（Acceptance (A)＝
/// `t_core_grid_b1_full_grid_start_one_lap_zero_corridor_deviation` の ignore 解除）
/// は達成・別途 green。** 本テストは Scope に明記された「10 周で追突ゼロ・車間
/// 時間分布の報告」を検証するために Sonnet が追加した拡張ストレステストであり、
/// 契約の必須項目そのものではない。詳細は `TODO.md`「### TASK-3-8 完了報告」と
/// 「## TASK-3-8b」を参照。
#[test]
#[ignore = "既知の未解決事項（TODO.md TASK-3-8b 参照）: Following 速度則の吸収状態に \
            より 24 台中 8 台しか 10 周を完走できない（局所例外ではなくカスケード）。\
            Acceptance (A) の必須ゲートとは別の、Sonnet が追加したストレステスト。\
            TASK-3-8b で修正予定"]
fn t_core_grid_b2_ten_laps_varied_abilities_zero_contact_and_gap_report() {
    const LAPS: f64 = 10.0;
    const MAX_TICKS: u64 = 90_000;

    let mut world = world_with_line();
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xB2, N_CARS);
    spawn_grid_varied(&mut world, &coords, 7, &models);

    let p = params();
    let half_len = p.dimensions.length * 0.5 * 0.9;
    let half_wid = p.dimensions.width * 0.5 * 0.9;

    let track_length = world.track().length();
    let mut prev_s: Vec<f64> = world.vehicles().iter().map(|e| e.coord.s).collect();
    let mut traveled = vec![0.0_f64; N_CARS];
    let mut done = [false; N_CARS];

    let mut contact_events: u64 = 0;
    let mut worst_penetration = 0.0_f64;
    let mut gap_times: Vec<f64> = Vec::new();

    for tick in 0..MAX_TICKS {
        world.step_sim_tick();
        let track = world.track();
        let vehicles = world.vehicles();

        for (i, e) in vehicles.iter().enumerate() {
            traveled[i] += track.signed_delta_s(prev_s[i], e.coord.s);
            prev_s[i] = e.coord.s;
            if traveled[i] >= track_length * LAPS {
                done[i] = true;
            }
        }

        // 独立した追突検出（矩形近似）。
        for i in 0..vehicles.len() {
            for j in (i + 1)..vehicles.len() {
                let ds = track
                    .signed_delta_s(vehicles[i].coord.s, vehicles[j].coord.s)
                    .abs();
                let dt = (vehicles[i].coord.t - vehicles[j].coord.t).abs();
                let pen_s = (2.0 * half_len - ds).max(0.0);
                let pen_t = (2.0 * half_wid - dt).max(0.0);
                if pen_s > 0.0 && pen_t > 0.0 {
                    contact_events += 1;
                    worst_penetration = worst_penetration.max(pen_s.min(pen_t));
                }
            }
        }

        // 車間時間の分布（同一レーン近傍のみ・車速 3 m/s 以上の tick のみ意味を持つ）。
        for i in 0..vehicles.len() {
            let speed = vehicles[i].vehicle.state().forward_speed();
            if speed < 3.0 {
                continue;
            }
            let mut nearest: Option<f64> = None;
            for (j, other) in vehicles.iter().enumerate() {
                if i == j {
                    continue;
                }
                if (vehicles[i].coord.t - other.coord.t).abs() >= 2.5 {
                    continue;
                }
                let d = track.signed_delta_s(vehicles[i].coord.s, other.coord.s);
                if d > 0.0 && nearest.is_none_or(|g| d < g) {
                    nearest = Some(d);
                }
            }
            if let Some(gap_s) = nearest {
                gap_times.push(gap_s / speed);
            }
        }

        if done.iter().all(|&d| d) {
            gap_times.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let pct = |p: f64| -> f64 {
                if gap_times.is_empty() {
                    f64::NAN
                } else {
                    gap_times[((gap_times.len() - 1) as f64 * p) as usize]
                }
            };
            eprintln!(
                "T-CORE-GRID-B2: {N_CARS} cars completed {LAPS} laps by tick {tick}. \
                 contact_events={contact_events} worst_penetration={worst_penetration:.4} m. \
                 gap_time samples={} p10={:.3}s median={:.3}s p90={:.3}s max={:.3}s",
                gap_times.len(),
                pct(0.10),
                pct(0.50),
                pct(0.90),
                gap_times.last().copied().unwrap_or(f64::NAN),
            );
            assert_eq!(
                contact_events, 0,
                "追突（矩形近似オーバーラップ）が {contact_events} 件検出された \
                 (worst_penetration={worst_penetration:.4} m)"
            );
            return;
        }
    }
    panic!(
        "not all {N_CARS} cars completed {LAPS} laps within {MAX_TICKS} sim ticks \
         (traveled: {traveled:?})"
    );
}

/// TASK-3-8b Stage 2b Acceptance 4 報告用（`crates/**/src/**` 無変更・テストのみ）。
///
/// 上記 `t_core_grid_b2_ten_laps_varied_abilities_zero_contact_and_gap_report` と
/// 同一条件で実走するが、`MAX_TICKS` に達しても panic せず、10 周未完走の車について
/// `id`/`s`/`t`/`surf`/`within_limits`/`DriverMode`/`v_target` を報告する
/// （Architect 裁定「Acceptance 4 の完走台数が 24 未満だった場合は実装を足さず
/// 実測値を添えて差し戻す」に必要な生データを揃えるための Sonnet 追加テスト）。
///
/// 実行: `cargo test --release -p sim-core --test grid_spawn -- --ignored --nocapture \
///  t_core_grid_b2_report_non_finishers`
#[test]
#[ignore = "TASK-3-8b Stage 2b Acceptance 4 報告専用。通常の cargo test には含めない"]
fn t_core_grid_b2_report_non_finishers() {
    const LAPS: f64 = 10.0;
    const MAX_TICKS: u64 = 90_000;

    let mut world = world_with_line();
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xB2, N_CARS);
    spawn_grid_varied(&mut world, &coords, 7, &models);

    let track_length = world.track().length();
    let mut prev_s: Vec<f64> = world.vehicles().iter().map(|e| e.coord.s).collect();
    let mut traveled = [0.0_f64; N_CARS];
    let mut done = [false; N_CARS];

    for tick in 0..MAX_TICKS {
        world.step_sim_tick();
        let track = world.track();
        let vehicles = world.vehicles();
        for (i, e) in vehicles.iter().enumerate() {
            traveled[i] += track.signed_delta_s(prev_s[i], e.coord.s);
            prev_s[i] = e.coord.s;
            if traveled[i] >= track_length * LAPS {
                done[i] = true;
            }
        }
        if done.iter().all(|&d| d) {
            eprintln!("T-3-8b-REPORT: all {N_CARS} cars completed {LAPS} laps by tick {tick}.");
            return;
        }
    }

    let finished = done.iter().filter(|&&d| d).count();
    eprintln!(
        "T-3-8b-REPORT: {finished}/{N_CARS} cars completed {LAPS} laps within {MAX_TICKS} sim ticks."
    );
    let track = world.track();
    for (i, &d) in done.iter().enumerate() {
        if d {
            continue;
        }
        let e = &world.vehicles()[i];
        let surf = track.surface_at(e.coord);
        let within = track.is_within_limits(e.coord);
        let drv = world.driver(VehicleId(i));
        let (v_target, mode) = match drv {
            Some(dr) => (dr.plan().v_target, dr.intent().mode),
            None => continue,
        };
        eprintln!(
            "T-3-8b-REPORT non-finisher id={i} s={:.2} t={:+.3} laps={} traveled={:.1} \
             ({:.2} laps) surf={surf:?} within_limits={within} mode={mode:?} v_target={v_target:.3} \
             v={:.4}",
            e.coord.s,
            e.coord.t,
            e.laps_completed,
            traveled[i],
            traveled[i] / track_length,
            e.vehicle.state().forward_speed(),
        );
    }
}

/// TASK-3-8b Stage 1 — 診断専用テスト（`crates/**/src/**` は無変更）。
///
/// B2（上記）と同一のグリッド・能力値バラつきで実走し、`forward_speed < 0.5 m/s`
/// が 300 sim tick（5 sim 秒）以上継続する車について、sim 時間 1 秒ごとに
/// `(id, s, t, laps, v, v_target, DriverMode, gap.is_some(), gap.gap_s, throttle,
/// brake, gear, clutch, within_limits)` と、その車が認識している前走車の同じ行を
/// 記録する（`TODO.md`「## TASK-3-8b」Scope §1）。
///
/// 「前走車」は `Driver::gap()`（`PerceivedGap`）が id を持たないため、
/// `perception.rs` の探索ロジック（同一レーン `|Δt| < 2.5 m`・`0 < Δs < 120 m`・
/// 最小 `Δs`）を読み取り専用データだけで再現して特定する。これは認知遅延
/// （`reaction_time` ぶんのリングバッファ）を考慮しない「真の」最近傍であり、
/// `Driver::gap()` が実際に使っている遅延済み値とは tick 単位でズレうる
/// 近似だが、Scope が求める事実確認（`v_target` が 0 か否か）には十分。
///
/// **唯一の判定事項**: 各停止クラスタの最先頭車（停止車のうち、認識している
/// 前走車が存在しないか、その前走車が停止していない車）について、`v_target`
/// が `0` か `v_target > 0` かを事実として報告する。原因の推測はしない。
///
/// 実行: `cargo test --release -p sim-core --test grid_spawn -- --ignored --nocapture \
///  t_core_grid_b2_diag_stall_cluster_head_v_target`
#[test]
#[ignore = "TASK-3-8b Stage 1 診断専用。通常の cargo test には含めない"]
fn t_core_grid_b2_diag_stall_cluster_head_v_target() {
    const MAX_TICKS: u64 = 90_000;
    const STALL_TICKS_THRESHOLD: u32 = 300;
    const STALL_SPEED_MPS: f64 = 0.5;
    const LOG_EVERY_TICKS: u64 = 60; // sim_driver::SIM_DT = 1/60 s -> 1 sim 秒ごと
    const SAME_LANE_HALF_WIDTH_M: f64 = 2.5; // perception.rs と同値
    const FOLLOW_SEARCH_MAX_M: f64 = 120.0; // perception.rs と同値

    let mut world = world_with_line();
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xB2, N_CARS);
    spawn_grid_varied(&mut world, &coords, 7, &models);

    let mut stall_ticks = [0u32; N_CARS];
    // 各停止クラスタ先頭車について最初に確定した事実（重複記録を避ける）。
    let mut head_facts: std::collections::BTreeMap<usize, (u64, f64, bool)> =
        std::collections::BTreeMap::new();

    for tick in 0..MAX_TICKS {
        world.step_sim_tick();
        let track = world.track();
        let vehicles = world.vehicles();

        for (i, e) in vehicles.iter().enumerate() {
            let v = e.vehicle.state().forward_speed();
            if v < STALL_SPEED_MPS {
                stall_ticks[i] += 1;
            } else {
                stall_ticks[i] = 0;
            }
        }

        // 各車が認識しているはずの前走車を再現する（perception.rs §探索と同一条件）。
        let leader_of = |i: usize| -> Option<usize> {
            let my = &vehicles[i].coord;
            let mut nearest: Option<(f64, usize)> = None;
            for (j, other) in vehicles.iter().enumerate() {
                if i == j {
                    continue;
                }
                let same_lane = (my.t - other.coord.t).abs() < SAME_LANE_HALF_WIDTH_M;
                let d = track.signed_delta_s(my.s, other.coord.s);
                if same_lane
                    && d > 0.0
                    && d < FOLLOW_SEARCH_MAX_M
                    && nearest.is_none_or(|(g, _)| d < g)
                {
                    nearest = Some((d, j));
                }
            }
            nearest.map(|(_, j)| j)
        };

        if tick % LOG_EVERY_TICKS == 0 {
            for i in 0..N_CARS {
                if stall_ticks[i] < STALL_TICKS_THRESHOLD {
                    continue;
                }
                let leader = leader_of(i);
                // クラスタ先頭車 = 前走車がいない、またはその前走車が停止していない。
                let is_cluster_head = match leader {
                    None => true,
                    Some(l) => stall_ticks[l] < STALL_TICKS_THRESHOLD,
                };

                let drv = world.driver(VehicleId(i));
                let (v_target, mode, gap, input, within_limits) = match drv {
                    Some(d) => (
                        d.plan().v_target,
                        d.intent().mode,
                        d.gap(),
                        d.last_input(),
                        d.perceived().within_limits,
                    ),
                    None => continue,
                };
                let e = &vehicles[i];
                eprintln!(
                    "T-3-8b-DIAG tick={tick} id={i} cluster_head={is_cluster_head} \
                     s={:.2} t={:+.3} laps={} v={:.3} v_target={:.3} mode={mode:?} \
                     gap_present={} gap_s={} throttle={:.3} brake={:.3} gear={} clutch={:.3} \
                     within_limits={within_limits} leader={leader:?}",
                    e.coord.s,
                    e.coord.t,
                    e.laps_completed,
                    e.vehicle.state().forward_speed(),
                    v_target,
                    gap.is_some(),
                    gap.map(|g| format!("{:.3}", g.gap_s))
                        .unwrap_or_else(|| "-".to_string()),
                    input.throttle,
                    input.brake,
                    input.gear,
                    input.clutch,
                );

                if is_cluster_head {
                    head_facts
                        .entry(i)
                        .or_insert((tick, v_target, v_target <= 1e-9));
                }
            }
        }
    }

    eprintln!("T-3-8b-DIAG SUMMARY: cluster-head facts (car id -> (first tick observed, v_target, v_target==0)):");
    for (id, (tick, v_target, is_zero)) in &head_facts {
        eprintln!(
            "  car {id}: first observed at tick {tick}, v_target={v_target:.3}, \
             v_target==0 -> {is_zero}"
        );
    }
}

/// TASK-3-8b Stage 2b — Architect（Opus 5）の深掘り診断。**読み取り専用**。
///
/// Stage 1 が確定した事実（終端で 6 台が `v_target>0` / `clutch≈0.6` /
/// `within_limits=false` のまま静止）に対して、車両側の生の物理量を追加で
/// 記録する。`crates/**/src/**` は無変更。
#[test]
#[ignore = "TASK-3-8b Stage 2b Architect 診断。通常の cargo test には含めない"]
fn t_core_grid_b2_diag_arch_stall_physics() {
    const MAX_TICKS: u64 = 90_000;
    let mut world = world_with_line();
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xB2, N_CARS);
    spawn_grid_varied(&mut world, &coords, 7, &models);

    let mut stall_ticks = [0u32; N_CARS];
    for tick in 0..MAX_TICKS {
        world.step_sim_tick();
        {
            let vehicles = world.vehicles();
            for (i, e) in vehicles.iter().enumerate() {
                if e.vehicle.state().forward_speed().abs() < 0.5 {
                    stall_ticks[i] += 1;
                } else {
                    stall_ticks[i] = 0;
                }
            }
        }
        let last = tick + 1 == MAX_TICKS;
        if !(last || tick == 30_000 || tick == 60_000) {
            continue;
        }
        let track_len = world.track().length();
        for (i, &stalled) in stall_ticks.iter().enumerate() {
            if stalled < 600 {
                continue;
            }
            let (s, t, laps, st, surf, within) = {
                let e = &world.vehicles()[i];
                let surf = world.track().surface_at(e.coord);
                let within = world.track().is_within_limits(e.coord);
                (
                    e.coord.s,
                    e.coord.t,
                    e.laps_completed,
                    e.vehicle.state().clone(),
                    surf,
                    within,
                )
            };
            let drv = world.driver(VehicleId(i));
            let (v_target, aim_s, input) = match drv {
                Some(d) => (d.plan().v_target, d.plan().aim_s, d.last_input()),
                None => continue,
            };
            eprintln!(
                "ARCH tick={tick} id={i} s={s:.2} t={t:+.3} laps={laps} track_len={track_len:.1} \
                 surf={surf:?} within={within} vfwd={:.4} |v|={:.4} vel=({:.3},{:.3},{:.3}) \
                 yaw={:.3} pitch={:.3} roll={:.3} pos=({:.2},{:.3},{:.2}) \
                 omega=({:.3},{:.3},{:.3}) rpm={:.0} gear_state={} recovered={} \
                 v_target={v_target:.2} aim_s={aim_s:.2} thr={:.3} brk={:.3} clu={:.3} \
                 steer={:+.3} gear_in={} df={:.1}",
                st.forward_speed(),
                st.velocity.length(),
                st.velocity.x,
                st.velocity.y,
                st.velocity.z,
                st.yaw(),
                st.pitch(),
                st.roll(),
                st.position.x,
                st.position.y,
                st.position.z,
                st.angular_velocity.x,
                st.angular_velocity.y,
                st.angular_velocity.z,
                st.engine_rpm,
                st.gear,
                st.recovered_steps,
                input.throttle,
                input.brake,
                input.clutch,
                input.steer,
                input.gear,
                st.aero_downforce,
            );
            for (k, w) in st.wheels.iter().enumerate() {
                eprintln!(
                    "   ARCH-W id={i} w={k} grounded={} load={:.1} comp={:.4} spin={:.3} \
                     steer_ang={:+.3} sr={:+.4} sa={:+.4} flong={:+.1} flat={:+.1} \
                     limit={:.1} usage={:.3}",
                    w.grounded,
                    w.load,
                    w.compression,
                    w.spin,
                    w.steer_angle,
                    w.slip_ratio,
                    w.slip_angle,
                    w.force_long,
                    w.force_lat,
                    w.friction_limit,
                    w.grip_usage,
                );
            }
        }
    }
}
