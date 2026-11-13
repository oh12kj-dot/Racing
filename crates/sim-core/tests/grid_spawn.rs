//! TASK-3-4 受け入れテスト — `sim-race::build_grid` を実トラック
//! （Aoyama Ring・実 `RacingLine`）に配線し、24 台の静止グリッド spawn を検証する。
//!
//! A 群（K-1-A に依存しない・幾何と決定性）とB 群（`d_lat <= 2.117 m` 制約下での
//! 静止発進 1 周・コリドー逸脱ゼロ。本タスクの本体ゲート）を両方ここに置く
//! （`TODO.md`「### TASK-3-4 改訂」「TASK-3-1f Architect 裁定 #6」）。
//!
//! `crates/sim-race/**` は変更しない。ここは配線とアセット依存の検証のみ。

use sim_math::DetMath;
use sim_core::{DriverMode, DriverModel, RacingLine, Track, VehicleEntry, VehicleId, World};
use sim_math::{Rng, Vec2, Vec3};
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

/// 水平面（XZ）上の OBB。`crates/sim-core/src/contact.rs` の `Obb` と同一定義。
/// 片方を変えたらもう片方も変えること。
struct ContactObb {
    c: Vec2,
    f: Vec2,
    r: Vec2,
    hl: f64,
    hw: f64,
}

impl ContactObb {
    fn from_entry(e: &VehicleEntry) -> Self {
        let st = e.vehicle.state();
        let f = (st.orientation * Vec3::X)
            .xz()
            .try_normalize()
            .unwrap_or(Vec2::X);
        let d = e.vehicle.params().dimensions;
        ContactObb {
            c: st.position.xz(),
            f,
            r: f.perp(),
            hl: d.length * 0.5,
            hw: d.width * 0.5,
        }
    }

    fn radius(&self, axis: Vec2) -> f64 {
        self.f.dot(axis).abs() * self.hl + self.r.dot(axis).abs() * self.hw
    }
}

/// `sim-core::contact::sat_overlap` と同一定義（貫入深度のみ・法線/接触点は不要）。
/// 片方を変えたらもう片方も変えること。
fn sat_depth(a: &ContactObb, b: &ContactObb) -> Option<f64> {
    let delta = b.c - a.c;
    let mut min_overlap = f64::INFINITY;
    for axis in [a.f, a.r, b.f, b.r] {
        let overlap = a.radius(axis) + b.radius(axis) - delta.dot(axis).abs();
        if overlap <= 0.0 {
            return None;
        }
        if overlap < min_overlap {
            min_overlap = overlap;
        }
    }
    Some(min_overlap)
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

/// B 群続き — TASK-3-8b Stage 3 裁定（Opus 5・2026-09-22）で合否基準を
/// B2-1〜B2-5 へ差し替えた最終版（`TODO.md`「### TASK-3-8b Stage 3 裁定」§3）。
/// 旧基準「24 台全車が 10 周完走」は撤回した——実測（`t_core_grid_b2_diag_arch_
/// offtrack_recovery`）で「完走できなかった車は例外なくトラックリミットを
/// 外れていた」ことが確定し、この基準はバリア／コース外レースコントロール
/// （= Phase 4）があって初めて意味を持つものだったと判明したため。本命ゲートを
/// 「一度もリミットを外れなかった車は全車完走する」へ差し替えた。
///
/// - **B2-1**（Stage 2b 固定点の退行ガード）: tick 1,200 以降、`within_limits == true` の
///   まま `|forward_speed| < 0.5 m/s` が 600 tick 以上連続する車が無いこと（リミット外の
///   停止は数えない・TASK-4-6 G3 Architect 第 2 回裁定 2026-09-24）。
/// - **B2-2**（本命ゲート）: tick 1,200 以降に一度も `within_limits == false`
///   にならなかった車は、全車が `MAX_TICKS` 以内に 10 周完走すること。
/// - **B2-3**（Following 吸収状態の退行ガード・Stage 2a を発火させない裁定の
///   retainer）: tick 1,200 以降、`within_limits == true` かつ
///   `mode == Following` の車が `v_target < 1.0 m/s` を 300 tick 以上
///   連続しないこと。
/// - **B2-4**: 追突をペアごとの連続重なりエピソードとして数え、両車とも
///   `within_limits == true` のエピソードが 0 件であること。片方でも
///   リミット外の車が絡むエピソードは件数・最大貫入量・継続時間を報告するだけ
///   （数百 m 先の砂利で止まった車どうしの接触は情報を持たないためゲートにしない）。
/// - **B2-5**（報告のみ・しきい値なし）: 完走台数・車間時間分布・コースアウト
///   した車の `first_off` tick／リミット外 tick 数／最大 `|t|` を報告する。
///
/// 「追突」は `sim-core::contact`（private）を経由せず、独立した幾何チェック
/// （`(s, t)` 平面上の矩形近似オーバーラップ）で判定する（`contact.rs` の SAT
/// との自己参照を避けるため意図的に別方式）。寸法は 10% 縮めてから比較する
/// （急曲率区間での `(s,t)` 距離とユークリッド距離のズレを誤検出が減る側へ
/// 吸収する安全マージン）。
///
/// **Phase 3 の long-run ゲート（約 190〜225 秒）。`#[ignore]` のまま維持する
/// ——TASK-3-9 の完了前と Phase 3 出荷前に必ず実行すること。**
/// **役割（回避既定有効化の裁定・2026-09-27）: 回避無効の回帰のゲート（旧正典）。
/// 製品の既定は回避有効へ切り替わったため、製品既定のゲートは
/// `t_core_grid_b2_ten_laps_avoidance_enabled` が担う。**
/// 実行: `cargo test --release -p sim-core --test grid_spawn -- --ignored --nocapture \
///  t_core_grid_b2_ten_laps_varied_abilities_zero_contact_and_gap_report`
#[test]
#[ignore = "Phase 3 の long-run ゲート（約190〜225秒）。TASK-3-9 完了前・Phase 3 出荷前に必ず実行"]
fn t_core_grid_b2_ten_laps_varied_abilities_zero_contact_and_gap_report() {
    run_b2_scenario(7, false, false);
}

/// Q2 裁定 7（(iii)の実施）: 回避有効の B2。
/// TASK-4-7c で F-4-7-12 を是正（Cβ＋F-1）した後は **緑（B2-4 = 0）**。
/// 是正前は既知の FAILED（B2-4 = 7・単一の連鎖ではなく密集事故現場での繰り返し崩壊）
/// だった。閾値・定義は不変（緩めていない）。回避有効時の長時間ゲートなので
/// 既定のセットには含めない（`#[ignore]` のまま）。
/// **役割（回避既定有効化の裁定・2026-09-27）: 製品の既定（回避有効）のゲート。**
#[test]
#[ignore = "long-running gate (avoidance=on B2, ~190-225s). TASK-4-7c で F-4-7-12 是正済み・B2-4=0で緑。"]
fn t_core_grid_b2_ten_laps_avoidance_enabled() {
    run_b2_scenario(7, true, false);
}

/// D-1（TASK-4-7c Step 0′）で `run_b2_scenario` から抜き出す数値。ゲートの assert は
/// このタプル抽出のためだけに書き換える必要はない——`run_b2_scenario` は元の assert 群を
/// そのまま保持し、D-1 のハーネス側が `std::panic::catch_unwind` で結果を拾う。
struct B2D1Metrics {
    b2_4: usize,
    spin_episodes: u64,
    offtrack_onsets: u64,
    lap_time_median_s: f64,
    lap_time_mean_s: f64,
    /// D-5（Step 1′ 裁定 2 所見 2）: 落ち着き窓後の全接触数（クリーン＋インシデント）。
    total_contacts: usize,
    /// D-5: `incident_involved_r4` が立った台数。
    incident_involved_count: usize,
    /// D-5: 10 周完走した台数。
    finished_count: usize,
    /// D-5: B2-1（恒久停止ゼロ）の合否。
    b2_1_ok: bool,
    /// D-5: B2-2（オンコース車の完走）の合否。
    b2_2_ok: bool,
    /// D-5: B2-3（Following 吸収の退行）の合否。
    b2_3_ok: bool,
    /// TASK-4-7c A-1（Step 1‴ 裁定・P-1）: クリーン接触のうち K-7（s∈[3200,3350]）の件数。
    /// `d3_rows`（既存の D-3 分類、動作は変えない）の `s` から集計するだけの追加集計。
    k7_clean_contacts: usize,
    /// TASK-4-7c A-1（P-3・診断用）: クリーン接触のうち M-B 群（s∈[1040,1160]）の件数。
    mb_zone_clean_contacts: usize,
}

/// D-3（TASK-4-7c Step 1′ 裁定 2）: 各車の直近 tick の履歴サンプル。
#[derive(Clone, Copy)]
struct D3Sample {
    tick: u64,
    mode: DriverMode,
    speed: f64,
    v_target: f64,
    throttle: f64,
    brake: f64,
    t: f64,
    beta: f64,
    s: f64,
    /// D-7（Step 1′ 裁定 3）。
    steer: f64,
}
const D3_HIST_LEN: usize = 200;

/// D-7: 前の周の基準を引くための、粗い履歴（tick,s,speed,laps）。
#[derive(Clone, Copy)]
struct D7LapSample {
    tick: u64,
    s: f64,
    speed: f64,
    laps: u32,
}
const D7_LAPHIST_LEN: usize = 8_000;

/// D-7: 分類 1 件ぶんの結果。
struct D7Row {
    rear: usize,
    front: usize,
    start_tick: u64,
    class: &'static str,
    location_group: &'static str,
    d_at_tfb: f64,
    vc_at_tfb: f64,
    d_over_vr: f64,
}

/// D-3: B2-4 クリーン接触 1 件ぶんの分類結果。
struct D3Row {
    rear: usize,
    front: usize,
    start_tick: u64,
    s: f64,
    delta_t_at_start: f64,
    class: &'static str,
}

/// D-3: 事前登録の分類（量化子は Step 1′ 裁定 2 のとおり）。判断はしない——
/// 数値どおりに G-lat/G-plan/G-track/G-other へ振り分けるだけ。
fn classify_d3(
    i: usize,
    j: usize,
    start_tick: u64,
    hist: &[std::collections::VecDeque<D3Sample>],
) -> Option<D3Row> {
    let find_at = |car: usize, tick: u64| -> Option<D3Sample> {
        hist[car].iter().find(|s| s.tick == tick).copied()
    };
    let si = find_at(i, start_tick)?;
    let sj = find_at(j, start_tick)?;
    // 前の車 = s が大きいほう（同一トラック上の短い間隔なので符号付き差は使わない）。
    let (front, rear) = if si.s >= sj.s { (i, j) } else { (j, i) };
    let delta_t_at_start = (si.t - sj.t).abs();

    let class = if delta_t_at_start >= 1.0 {
        "G-lat"
    } else {
        // 後ろの車の [start-30, start) を調べる。
        let window: Vec<D3Sample> = hist[rear]
            .iter()
            .filter(|s| s.tick < start_tick && s.tick + 30 >= start_tick)
            .copied()
            .collect();
        let g_plan = !window.is_empty() && window.iter().all(|s| s.v_target >= s.speed - 0.5);
        if g_plan {
            "G-plan"
        } else {
            let slow_count = window.iter().filter(|s| s.v_target < s.speed - 1.0).count();
            let low_brake_count = window.iter().filter(|s| s.brake < 0.3).count();
            if slow_count >= 20 && low_brake_count >= 10 {
                "G-track"
            } else {
                "G-other"
            }
        }
    };

    Some(D3Row {
        rear,
        front,
        start_tick,
        s: si.s,
        delta_t_at_start,
        class,
    })
}

/// D-7（TASK-4-7c Step 1′ 裁定 3）: 縦の十分性による分類。事前登録の量化子どおり。
/// 判断・手当ての試作はしない。`track` は `signed_delta_s` にだけ使う。
#[allow(clippy::too_many_arguments)]
fn classify_d7(
    rear: usize,
    front: usize,
    start_tick: u64,
    track: &Track,
    hist: &[std::collections::VecDeque<D3Sample>],
    lap_hist: &[std::collections::VecDeque<D7LapSample>],
) -> Option<D7Row> {
    let samples_in = |car: usize, from: u64, to_excl: u64| -> Vec<D3Sample> {
        hist[car]
            .iter()
            .filter(|s| s.tick >= from && s.tick < to_excl)
            .copied()
            .collect()
    };
    let at = |car: usize, tick: u64| -> Option<D3Sample> {
        hist[car].iter().find(|s| s.tick == tick).copied()
    };
    let t0 = start_tick;
    let w_from = t0.saturating_sub(90);

    // 生ログ（[t0-180, t0] 全 tick・両車・全項目）。省かない。
    for &(car, label) in &[(rear, "R"), (front, "F")] {
        for s in hist[car]
            .iter()
            .filter(|s| s.tick >= t0.saturating_sub(180) && s.tick <= t0)
        {
            eprintln!(
                "D7-RAW pair=(rear={rear},front={front}) start_tick={t0} car={car}({label}) \
                 tick={} mode={:?} speed={:.3} v_target={:.3} throttle={:.3} brake={:.3} \
                 steer={:.3} t={:.3} beta={:.3} s={:.2}",
                s.tick, s.mode, s.speed, s.v_target, s.throttle, s.brake, s.steer, s.t, s.beta, s.s
            );
        }
    }
    // d/v_c の毎 tick（[t0-180,t0]）。
    for tick in t0.saturating_sub(180)..=t0 {
        if let (Some(sr), Some(sf)) = (at(rear, tick), at(front, tick)) {
            let d = track.signed_delta_s(sr.s, sf.s);
            let vc = sr.speed - sf.speed;
            eprintln!(
                "D7-RAW pair=(rear={rear},front={front}) start_tick={t0} tick={tick} d={d:.3} v_c={vc:.3}"
            );
        }
    }

    // 前の周の基準 v_F,prev: F の 1 つ前の周の同じ s（最小 |signed_delta_s|）での速度。
    let sf0 = at(front, t0)?;
    let cur_laps = lap_hist[front]
        .iter()
        .find(|s| s.tick == t0)
        .map(|s| s.laps)?;
    let v_f_prev = lap_hist[front]
        .iter()
        .filter(|s| s.laps + 1 == cur_laps)
        .min_by(|a, b| {
            track
                .signed_delta_s(a.s, sf0.s)
                .abs()
                .partial_cmp(&track.signed_delta_s(b.s, sf0.s).abs())
                .unwrap()
        })
        .map(|s| s.speed);

    // L-front（この順で最初に判定）。
    let w_f: Vec<D3Sample> = samples_in(front, w_from, t0);
    let v_f_at_t0m1 = at(front, t0.saturating_sub(1)).map(|s| s.speed);
    let l_front = v_f_prev
        .zip(v_f_at_t0m1)
        .is_some_and(|(prev, now)| now <= prev - 3.0)
        || w_f.iter().any(|s| s.beta.abs() > 0.3);
    // 第3の車との接触は判定材料に含めない（D3_HIST_LENの範囲でSAT接触の全ペア情報を
    // 保持していないため。簡略化——報告で自己申告する）。
    if l_front {
        return Some(D7Row {
            rear,
            front,
            start_tick,
            class: "L-front",
            location_group: location_group_of(sf0.s),
            d_at_tfb: f64::NAN,
            vc_at_tfb: f64::NAN,
            d_over_vr: f64::NAN,
        });
    }

    // t_Fb: W の中で a_F <= -3.0 になる最初の tick。
    let w_f_sorted: Vec<D3Sample> = {
        let mut v = w_f.clone();
        v.sort_by_key(|s| s.tick);
        v
    };
    let mut t_fb: Option<u64> = None;
    for pair in w_f_sorted.windows(2) {
        let a_f = (pair[1].speed - pair[0].speed) / sim_core::SIM_DT;
        if a_f <= -3.0 {
            t_fb = Some(pair[1].tick);
            break;
        }
    }
    let Some(t_fb) = t_fb else {
        return Some(D7Row {
            rear,
            front,
            start_tick,
            class: "L-noFB",
            location_group: location_group_of(sf0.s),
            d_at_tfb: f64::NAN,
            vc_at_tfb: f64::NAN,
            d_over_vr: f64::NAN,
        });
    };

    let seg_r: Vec<D3Sample> = samples_in(rear, t_fb, t0);
    let seg_f: Vec<D3Sample> = samples_in(front, t_fb, t0);
    let mean_a = |seg: &[D3Sample]| -> f64 {
        let mut accs = Vec::new();
        for w in seg.windows(2) {
            accs.push((w[1].speed - w[0].speed) / sim_core::SIM_DT);
        }
        if accs.is_empty() {
            0.0
        } else {
            accs.iter().sum::<f64>() / accs.len() as f64
        }
    };
    let d_r = -mean_a(&seg_r);
    let d_f = -mean_a(&seg_f);

    let at_tfb_r = at(rear, t_fb);
    let at_tfb_f = at(front, t_fb);
    let (d_at_tfb, vc_at_tfb, d_over_vr) = match (at_tfb_r, at_tfb_f) {
        (Some(sr), Some(sf)) => {
            let d = track.signed_delta_s(sr.s, sf.s);
            let vc = sr.speed - sf.speed;
            (
                d,
                vc,
                if sr.speed > 0.1 {
                    d / sr.speed
                } else {
                    f64::NAN
                },
            )
        }
        _ => (f64::NAN, f64::NAN, f64::NAN),
    };

    let class = if d_r >= d_f - 0.5 {
        "L-gap"
    } else {
        let n = seg_r.len().max(1);
        let brake_full_count = seg_r.iter().filter(|s| s.brake >= 0.9).count();
        if brake_full_count * 2 >= n {
            "L-grip"
        } else {
            let plan_ok_count = seg_r.iter().filter(|s| s.v_target >= s.speed - 0.5).count();
            if plan_ok_count * 2 >= n {
                "L-plan"
            } else {
                "L-track"
            }
        }
    };

    Some(D7Row {
        rear,
        front,
        start_tick,
        class,
        location_group: location_group_of(sf0.s),
        d_at_tfb,
        vc_at_tfb,
        d_over_vr,
    })
}

fn location_group_of(s: f64) -> &'static str {
    if (3200.0..=3350.0).contains(&s) {
        "K-7"
    } else if (1100.0..=1200.0).contains(&s) {
        "s1100-1200"
    } else {
        "other"
    }
}

fn run_b2_scenario(seed: u64, avoidance: bool, wake_enabled: bool) -> B2D1Metrics {
    const LAPS: f64 = 10.0;
    const MAX_TICKS: u64 = 90_000;
    const SETTLE_TICKS: u64 = 1_200;
    const STALL_TICKS_GATE: u32 = 600;
    const FOLLOWING_STALL_TICKS_GATE: u32 = 300;
    // Q3 裁定 4: スピン起点の除外規則（回避を解いてから 120 tick 以内は起点にしない）。
    const Q0B_EPISODE_TICKS: u64 = 120;

    let mut world = world_with_line();
    // 回避とウェイクの両方を明示し、World の既定値に依存しない。
    world.set_traffic_avoidance_enabled(avoidance);
    world.set_aero_wake_enabled(wake_enabled);
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xB2, N_CARS);
    spawn_grid_varied(&mut world, &coords, seed, &models);

    // D-1（TASK-4-7c Step 0′）: (ii)接触の無いスピン episode・(iii)コース外の立ち上がり・
    // (iv)ラップタイムの追跡用状態。既存の B2-1〜B2-4c のロジックには触れない。
    let mut d1_within_streak = [0u64; N_CARS];
    let mut d1_offtrack_onsets: u64 = 0;
    let mut d1_last_contact_tick: [Option<u64>; N_CARS] = [None; N_CARS];
    let mut d1_last_spin_episode_tick: [Option<u64>; N_CARS] = [None; N_CARS];
    let mut d1_spin_episodes: u64 = 0;
    // D-5 較正: Step 0 (b) の元の数え方（不応期・速度下限なし）を並行して数える。
    let mut d1_raw_was_spinning: [bool; N_CARS] = [false; N_CARS];
    let mut d1_raw_spin_onsets: u64 = 0;
    let mut d1_prev_laps: Vec<u32> = world.vehicles().iter().map(|e| e.laps_completed).collect();
    let mut d1_last_lap_tick: [u64; N_CARS] = [0; N_CARS];
    let mut d1_lap_times_s: Vec<f64> = Vec::new();

    // D-3（TASK-4-7c Step 1′ 裁定 2）: 各車の直近 200 tick の履歴（B2-4 クリーン接触の
    // 判別に使う）。`[start-180, start]` を確実にカバーする長さ。
    let mut d3_history: Vec<std::collections::VecDeque<D3Sample>> = (0..N_CARS)
        .map(|_| std::collections::VecDeque::with_capacity(D3_HIST_LEN))
        .collect();
    let mut d3_rows: Vec<D3Row> = Vec::new();
    // D-7（Step 1′ 裁定 3）。
    let mut d7_lap_history: Vec<std::collections::VecDeque<D7LapSample>> = (0..N_CARS)
        .map(|_| std::collections::VecDeque::with_capacity(D7_LAPHIST_LEN))
        .collect();
    let mut d7_rows: Vec<D7Row> = Vec::new();

    let track_length = world.track().length();
    let mut prev_s: Vec<f64> = world.vehicles().iter().map(|e| e.coord.s).collect();
    let mut traveled = [0.0_f64; N_CARS];
    let mut done = [false; N_CARS];

    let mut stall_ticks = [0u32; N_CARS];
    let mut stalled_600 = [false; N_CARS];
    let mut ever_off = [false; N_CARS];
    let mut first_off_tick: [Option<u64>; N_CARS] = [None; N_CARS];
    let mut off_limit_ticks = [0u64; N_CARS];
    let mut max_abs_t = [0.0_f64; N_CARS];
    let mut following_low_vtarget_ticks = [0u32; N_CARS];
    let mut following_stalled_300 = [false; N_CARS];
    // B2-4 精密化（Q3 裁定 3）: 「インシデントに巻き込まれた」sticky フラグ。
    // off-limits／ever_off／既に incident_involved な相手と接触した車に立てる
    // （伝播する。`ever_off` と同じ「一度立ったら戻らない」規律）。
    // 裁定 3 の定義（伝播のみ）と裁定 4 の定義（伝播 + スピン起点）を別々の配列で
    // 並行して追跡する。ゲートに使うのは裁定 4（`incident_involved_r4`）。
    let mut incident_involved_r3 = [false; N_CARS];
    let mut incident_involved_r4 = [false; N_CARS];
    // Q3 裁定 4: スピン起点の除外規則に使う（回避中／解除後 120 tick 以内は起点にしない）。
    let mut last_avoiding_tick: [Option<u64>; N_CARS] = [None; N_CARS];
    // 直前 120 tick の `mode` 集合（報告専用）。
    let mut mode_history: Vec<std::collections::VecDeque<DriverMode>> = (0..N_CARS)
        .map(|_| std::collections::VecDeque::new())
        .collect();
    // 報告専用: スピン起点として立った車 (tick, car, s, |beta|, 直前120tickのmode集合)。
    let mut spin_origin_log: Vec<(u64, usize, f64, f64, Vec<DriverMode>)> = Vec::new();
    // 報告専用: 除外規則でスピン起点にならなかった件数と一覧。
    let mut spin_origin_excluded: Vec<(u64, usize, f64, u64)> = Vec::new();

    let mut gap_times: Vec<f64> = Vec::new();

    // F-4-7-16 報告（回避既定有効化の裁定・裁定 6・2026-09-28）: `Avoiding` エピソードの
    // 記録（試験側のみ・src 不変・報告専用・ゲートではない）。読むのは `Driver::intent()`
    // の `mode` と `avoidance.lateral_target` だけ。
    struct AvoidEpisode {
        ego: usize,
        start_tick: u64,
        start_s: f64,
        lap_at_start: u32,
        duration_ticks: u64,
        lateral_some_ticks: u64,
    }
    let mut avoid_open: [Option<(u64, f64, u32, u64)>; N_CARS] = [None; N_CARS];
    let mut avoid_episodes: Vec<AvoidEpisode> = Vec::new();

    /// 接触エピソード（`sat_depth(..) == Some(d)`（`d > 0`）が連続する tick 区間）。
    struct Episode {
        start_tick: u64,
        end_tick: u64,
        max_depth: f64,
        max_closing: f64,
        /// 旧定義（`within && !ever_off`）でクリーンだった tick 数。報告専用（Q3 裁定 3）。
        clean_ticks: u64,
        /// 裁定 3 の定義（旧定義 && !incident_involved_r3・伝播のみ）でクリーンだった
        /// tick 数。報告専用（Q3 裁定 4 でゲートは裁定 4 の定義に切り替わった）。
        clean_ticks_r3: u64,
        /// 裁定 4 の定義（旧定義 && !incident_involved_r4・伝播 + スピン起点）でクリーン
        /// だった tick 数。**ゲートはこちらを使う**（Q3 裁定 4・最終）。
        clean_ticks_r4: u64,
        ever_off_at_worst: [bool; 2],
        within_at_worst: [bool; 2],
    }
    /// TASK-3-8b Stage 4 裁定 §3 の 3 分類（B2-4/B2-4b/B2-4c）に振り分ける。
    /// `clean_ticks_r4`（Q3 裁定 4・最終の定義）でゲートを判定する。
    fn classify_episode(
        key: (usize, usize),
        ep: Episode,
        settle_ticks: u64,
        clean: &mut Vec<(usize, usize, Episode)>,
        incident: &mut Vec<(usize, usize, Episode)>,
        grid_start: &mut Vec<(usize, usize, Episode)>,
    ) {
        if ep.start_tick < settle_ticks {
            grid_start.push((key.0, key.1, ep));
        } else if ep.clean_ticks_r4 > 0 {
            clean.push((key.0, key.1, ep));
        } else {
            incident.push((key.0, key.1, ep));
        }
    }
    let mut active: std::collections::HashMap<(usize, usize), Episode> =
        std::collections::HashMap::new();
    // B2-4（ゲート）: 落ち着き窓後・クリーン接触（両車 within かつ ever_off でない）。
    let mut clean_episodes: Vec<(usize, usize, Episode)> = Vec::new();
    // B2-4b（報告のみ）: 落ち着き窓後・インシデント接触（片方でも ever_off/!within）。
    let mut incident_episodes: Vec<(usize, usize, Episode)> = Vec::new();
    // B2-4c（グリッド発進窓のトリップワイヤ）: start_tick < SETTLE_TICKS。
    let mut grid_start_episodes: Vec<(usize, usize, Episode)> = Vec::new();

    for tick in 0..MAX_TICKS {
        world.step_sim_tick();
        let track = world.track();
        let vehicles = world.vehicles();
        let within: Vec<bool> = vehicles
            .iter()
            .map(|e| track.is_within_limits(e.coord))
            .collect();

        for (i, e) in vehicles.iter().enumerate() {
            traveled[i] += track.signed_delta_s(prev_s[i], e.coord.s);
            prev_s[i] = e.coord.s;
            if traveled[i] >= track_length * LAPS {
                done[i] = true;
            }

            // `last_avoiding_tick` / `mode_history` は毎 tick 更新する（Q3 裁定 4・
            // SETTLE_TICKS 前も含む。除外規則がスピン起点判定の時点で正しく効くため）。
            if let Some(drv) = world.driver(VehicleId(i)) {
                let intent = *drv.intent();
                let mode = intent.mode;
                if mode == DriverMode::Avoiding {
                    last_avoiding_tick[i] = Some(tick);
                }
                mode_history[i].push_back(mode);
                if mode_history[i].len() > Q0B_EPISODE_TICKS as usize {
                    mode_history[i].pop_front();
                }
                // F-4-7-16 報告: `Avoiding` の連続区間ごとに開始 tick/s/lap と
                // `lateral_target` が `Some` だった tick 数を数える。
                if mode == DriverMode::Avoiding {
                    let lateral_some = intent.avoidance.and_then(|a| a.lateral_target).is_some();
                    match &mut avoid_open[i] {
                        Some((_, _, _, count)) => {
                            if lateral_some {
                                *count += 1;
                            }
                        }
                        None => {
                            avoid_open[i] = Some((
                                tick,
                                e.coord.s,
                                e.laps_completed,
                                if lateral_some { 1 } else { 0 },
                            ));
                        }
                    }
                } else if let Some((start_tick, start_s, lap_at_start, lateral_some_ticks)) =
                    avoid_open[i].take()
                {
                    avoid_episodes.push(AvoidEpisode {
                        ego: i,
                        start_tick,
                        start_s,
                        lap_at_start,
                        duration_ticks: tick - start_tick,
                        lateral_some_ticks,
                    });
                }
            }

            // D-1 (iv)（D-5 是正）: ラップタイムは tick 0 から毎 tick 追跡する
            // （SETTLE_TICKS の continue より前）。2〜10 周目だけを対象にする。
            if e.laps_completed > d1_prev_laps[i] {
                let lap_ticks = tick - d1_last_lap_tick[i];
                if (2..=10).contains(&e.laps_completed) {
                    d1_lap_times_s.push(lap_ticks as f64 * sim_core::SIM_DT);
                }
                d1_last_lap_tick[i] = tick;
                d1_prev_laps[i] = e.laps_completed;
            }

            // D-3: 履歴を tick 0 から毎 tick 積む（SETTLE_TICKS の continue より前）。
            {
                let st = e.vehicle.state();
                let sp = st.forward_speed();
                let beta_now = if sp.abs() < 0.5 {
                    0.0
                } else {
                    let v = st.velocity;
                    let v_fwd = v.dot(st.forward());
                    let v_right = v.dot(st.right());
                    v_right.datan2(v_fwd.max(1e-3))
                };
                let mode_now = world
                    .driver(VehicleId(i))
                    .map(|d| d.intent().mode)
                    .unwrap_or(DriverMode::FreeAir);
                let v_target_now = world
                    .driver(VehicleId(i))
                    .map(|d| d.plan().v_target)
                    .unwrap_or(0.0);
                let throttle_now = world
                    .driver(VehicleId(i))
                    .map(|d| d.last_input().throttle)
                    .unwrap_or(0.0);
                let brake_now = world
                    .driver(VehicleId(i))
                    .map(|d| d.last_input().brake)
                    .unwrap_or(0.0);
                let steer_now = world
                    .driver(VehicleId(i))
                    .map(|d| d.last_input().steer)
                    .unwrap_or(0.0);
                let hq = &mut d3_history[i];
                if hq.len() == D3_HIST_LEN {
                    hq.pop_front();
                }
                hq.push_back(D3Sample {
                    tick,
                    mode: mode_now,
                    speed: sp,
                    v_target: v_target_now,
                    throttle: throttle_now,
                    brake: brake_now,
                    t: e.coord.t,
                    beta: beta_now,
                    s: e.coord.s,
                    steer: steer_now,
                });
                // D-7: 前の周の基準用の粗い履歴（8000 tick）。
                let lq = &mut d7_lap_history[i];
                if lq.len() == D7_LAPHIST_LEN {
                    lq.pop_front();
                }
                lq.push_back(D7LapSample {
                    tick,
                    s: e.coord.s,
                    speed: sp,
                    laps: e.laps_completed,
                });
            }

            if tick < SETTLE_TICKS {
                continue;
            }

            // B2-1 はオンコース（`within_limits`）の停止だけを数える（TASK-4-6 G3 Architect
            // 第 2 回裁定 2026-09-24: B2-2/B2-3/B2-4 と同じスコープ。リミット外の砂利・芝での
            // 停止はバリア／レースコントロール（Phase 4）の領分で、Stage 2b 固定点ではない）。
            let speed = e.vehicle.state().forward_speed();
            if within[i] && speed.abs() < 0.5 {
                stall_ticks[i] += 1;
            } else {
                stall_ticks[i] = 0;
            }
            if stall_ticks[i] >= STALL_TICKS_GATE {
                stalled_600[i] = true;
            }

            if !within[i] {
                ever_off[i] = true;
                off_limit_ticks[i] += 1;
                if first_off_tick[i].is_none() {
                    first_off_tick[i] = Some(tick);
                }
            }
            max_abs_t[i] = max_abs_t[i].max(e.coord.t.abs());

            // D-1 (iii): リミット内を 300 tick 以上続けた後の、最初のリミット外。
            if within[i] {
                d1_within_streak[i] += 1;
            } else {
                if d1_within_streak[i] >= 300 {
                    d1_offtrack_onsets += 1;
                }
                d1_within_streak[i] = 0;
            }
            if let Some(drv) = world.driver(VehicleId(i)) {
                if within[i]
                    && drv.intent().mode == DriverMode::Following
                    && drv.plan().v_target < 1.0
                {
                    following_low_vtarget_ticks[i] += 1;
                } else {
                    following_low_vtarget_ticks[i] = 0;
                }
                if following_low_vtarget_ticks[i] >= FOLLOWING_STALL_TICKS_GATE {
                    following_stalled_300[i] = true;
                }
            }

            // B2-4 精密化・裁定 4（最終）: incident_involved の起点にスピン
            // （`|beta| > 0.5`）を加える。回避中、または回避を解いてから
            // Q0B_EPISODE_TICKS 以内にスピンした車は起点にしない（回避が誘発した
            // スピンはゲート対象のまま残す）。「スタック」は起点にしない
            // （4-1 の対象そのもので、既存の伝播で扱う）。
            let v = e.vehicle.state().velocity;
            let speed = e.vehicle.state().forward_speed();
            let beta = if speed.abs() < 0.5 {
                0.0
            } else {
                let v_fwd = v.dot(e.vehicle.state().forward());
                let v_right = v.dot(e.vehicle.state().right());
                v_right.datan2(v_fwd.max(1e-3))
            };
            if within[i] && beta.abs() > 0.5 {
                let recently_avoiding = last_avoiding_tick[i]
                    .is_some_and(|t| tick.saturating_sub(t) <= Q0B_EPISODE_TICKS);
                if !recently_avoiding {
                    if !incident_involved_r4[i] {
                        let modes: Vec<DriverMode> = {
                            let mut seen = Vec::new();
                            for &m in &mode_history[i] {
                                if !seen.contains(&m) {
                                    seen.push(m);
                                }
                            }
                            seen
                        };
                        spin_origin_log.push((tick, i, e.coord.s, beta.abs(), modes));
                    }
                    incident_involved_r4[i] = true;
                } else {
                    spin_origin_excluded.push((
                        tick,
                        i,
                        beta.abs(),
                        last_avoiding_tick[i].map_or(u64::MAX, |t| tick.saturating_sub(t)),
                    ));
                }
            }
        }

        // 追突検出（実 OBB/SAT・ペアごとの連続重なりエピソード単位）。
        let obbs: Vec<ContactObb> = vehicles.iter().map(ContactObb::from_entry).collect();
        let mut overlapping_now: std::collections::HashSet<(usize, usize)> =
            std::collections::HashSet::new();
        for i in 0..vehicles.len() {
            for j in (i + 1)..vehicles.len() {
                let Some(depth) = sat_depth(&obbs[i], &obbs[j]) else {
                    continue;
                };
                let key = (i, j);
                overlapping_now.insert(key);
                let closing = (vehicles[i].vehicle.state().velocity
                    - vehicles[j].vehicle.state().velocity)
                    .xz()
                    .length();
                let clean_now = within[i] && within[j] && !ever_off[i] && !ever_off[j];
                // 裁定 3 の定義: 旧定義に加えて、どちらの車も incident_involved_r3 で
                // ないこと（伝播のみ。off-limits/ever_off/既に involved な相手）。
                let clean_now_r3 =
                    clean_now && !incident_involved_r3[i] && !incident_involved_r3[j];
                // 裁定 4 の定義（最終・ゲートが使う）: 裁定 3 に加えて、スピン起点の
                // 伝播も含む incident_involved_r4 を使う。
                let clean_now_r4 =
                    clean_now && !incident_involved_r4[i] && !incident_involved_r4[j];
                active
                    .entry(key)
                    .and_modify(|ep| {
                        ep.end_tick = tick;
                        if depth > ep.max_depth {
                            ep.max_depth = depth;
                            ep.within_at_worst = [within[i], within[j]];
                            ep.ever_off_at_worst = [ever_off[i], ever_off[j]];
                        }
                        ep.max_closing = ep.max_closing.max(closing);
                        if clean_now {
                            ep.clean_ticks += 1;
                        }
                        if clean_now_r3 {
                            ep.clean_ticks_r3 += 1;
                        }
                        if clean_now_r4 {
                            ep.clean_ticks_r4 += 1;
                        }
                    })
                    .or_insert(Episode {
                        start_tick: tick,
                        end_tick: tick,
                        max_depth: depth,
                        max_closing: closing,
                        clean_ticks: u64::from(clean_now),
                        clean_ticks_r3: u64::from(clean_now_r3),
                        clean_ticks_r4: u64::from(clean_now_r4),
                        ever_off_at_worst: [ever_off[i], ever_off[j]],
                        within_at_worst: [within[i], within[j]],
                    });
                // 伝播: このペアの接触がそれぞれの定義で「クリーンでない」なら、
                // 両車ともそれぞれの incident_involved を立てる。
                if !clean_now_r3 {
                    incident_involved_r3[i] = true;
                    incident_involved_r3[j] = true;
                }
                if !clean_now_r4 {
                    incident_involved_r4[i] = true;
                    incident_involved_r4[j] = true;
                }
            }
        }
        let ended: Vec<(usize, usize)> = active
            .keys()
            .filter(|k| !overlapping_now.contains(*k))
            .copied()
            .collect();
        for key in ended {
            let ep = active.remove(&key).unwrap();
            let start_tick = ep.start_tick;
            let n_clean_before = clean_episodes.len();
            classify_episode(
                key,
                ep,
                SETTLE_TICKS,
                &mut clean_episodes,
                &mut incident_episodes,
                &mut grid_start_episodes,
            );
            if clean_episodes.len() > n_clean_before {
                if let Some(row) = classify_d3(key.0, key.1, start_tick, &d3_history) {
                    if let Some(row7) = classify_d7(
                        row.rear,
                        row.front,
                        start_tick,
                        track,
                        &d3_history,
                        &d7_lap_history,
                    ) {
                        d7_rows.push(row7);
                    }
                    d3_rows.push(row);
                }
            }
        }

        // D-1 (ii): 接触の無いスピンの episode（車ごとの直前接触・600 tick 不応期）。
        for (i, last_contact) in d1_last_contact_tick.iter_mut().enumerate() {
            if overlapping_now.iter().any(|&(a, b)| a == i || b == i) {
                *last_contact = Some(tick);
            }
        }
        if tick >= SETTLE_TICKS {
            for i in 0..N_CARS {
                let e = &vehicles[i];
                let speed = e.vehicle.state().forward_speed();
                let v = e.vehicle.state().velocity;
                let beta = if speed.abs() < 0.5 {
                    0.0
                } else {
                    let v_fwd = v.dot(e.vehicle.state().forward());
                    let v_right = v.dot(e.vehicle.state().right());
                    v_right.datan2(v_fwd.max(1e-3))
                };
                let no_recent_contact = d1_last_contact_tick[i].is_none_or(|t| tick - t > 60);
                if within[i] && speed.abs() >= 5.0 && beta.abs() > 0.5 && no_recent_contact {
                    let refractory_ok = d1_last_spin_episode_tick[i].is_none_or(|t| tick - t > 600);
                    if refractory_ok {
                        d1_spin_episodes += 1;
                    }
                    d1_last_spin_episode_tick[i] = Some(tick);
                }
                // D-5 較正: Step 0 (b) と同一の rising-edge 定義（速度下限・不応期なし）。
                let is_spinning_raw = within[i] && beta.abs() > 0.5;
                if is_spinning_raw && !d1_raw_was_spinning[i] && no_recent_contact {
                    d1_raw_spin_onsets += 1;
                }
                d1_raw_was_spinning[i] = is_spinning_raw;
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
    }

    // F-4-7-16 報告: ループ終端でまだ `Avoiding` のままの車のエピソードを確定する。
    for (i, slot) in avoid_open.iter_mut().enumerate() {
        if let Some((start_tick, start_s, lap_at_start, lateral_some_ticks)) = slot.take() {
            avoid_episodes.push(AvoidEpisode {
                ego: i,
                start_tick,
                start_s,
                lap_at_start,
                duration_ticks: MAX_TICKS - start_tick,
                lateral_some_ticks,
            });
        }
    }

    // ループ終端でまだ重なったままのエピソードを確定する。
    for (key, ep) in active.drain() {
        let start_tick = ep.start_tick;
        let n_clean_before = clean_episodes.len();
        classify_episode(
            key,
            ep,
            SETTLE_TICKS,
            &mut clean_episodes,
            &mut incident_episodes,
            &mut grid_start_episodes,
        );
        if clean_episodes.len() > n_clean_before {
            if let Some(row) = classify_d3(key.0, key.1, start_tick, &d3_history) {
                if let Some(row7) = classify_d7(
                    row.rear,
                    row.front,
                    start_tick,
                    world.track(),
                    &d3_history,
                    &d7_lap_history,
                ) {
                    d7_rows.push(row7);
                }
                d3_rows.push(row);
            }
        }
    }

    let finished = done.iter().filter(|&&d| d).count();
    gap_times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let pct = |p: f64| -> f64 {
        if gap_times.is_empty() {
            f64::NAN
        } else {
            gap_times[((gap_times.len() - 1) as f64 * p) as usize]
        }
    };

    let worst_depth = |eps: &[(usize, usize, Episode)]| -> f64 {
        eps.iter()
            .map(|(_, _, ep)| ep.max_depth)
            .fold(0.0, f64::max)
    };
    let grid_start_worst_depth = worst_depth(&grid_start_episodes);
    let incident_worst_depth = worst_depth(&incident_episodes);
    let incident_worst_closing = incident_episodes
        .iter()
        .map(|(_, _, ep)| ep.max_closing)
        .fold(0.0, f64::max);

    // 旧定義／裁定 3／裁定 4 それぞれのクリーン件数を、裁定 4 で分類した 2 バケツ
    // （clean_episodes/incident_episodes、どちらも落ち着き窓後）を横断して数え直す
    // （継続性のための報告専用・Q3 裁定 3/4）。
    let old_clean_count = clean_episodes
        .iter()
        .chain(incident_episodes.iter())
        .filter(|(_, _, ep)| ep.clean_ticks > 0)
        .count();
    let r3_clean_count = clean_episodes
        .iter()
        .chain(incident_episodes.iter())
        .filter(|(_, _, ep)| ep.clean_ticks_r3 > 0)
        .count();
    let incident_involved_r3_ids: Vec<usize> =
        (0..N_CARS).filter(|&i| incident_involved_r3[i]).collect();
    let incident_involved_r4_ids: Vec<usize> =
        (0..N_CARS).filter(|&i| incident_involved_r4[i]).collect();

    // B2-5: 報告のみ（しきい値なし）。
    eprintln!(
        "T-CORE-GRID-B2: {finished}/{N_CARS} cars completed {LAPS} laps within {MAX_TICKS} ticks. \
         clean_episodes={} (old definition={old_clean_count}, ruling-3={r3_clean_count}) \
         grid_start_episodes={} grid_start_worst_depth={grid_start_worst_depth:.4} m \
         incident_episodes={} incident_worst_depth={incident_worst_depth:.4} m \
         incident_worst_closing={incident_worst_closing:.1} m/s \
         incident_involved_r3_cars={incident_involved_r3_ids:?} \
         incident_involved_r4_cars={incident_involved_r4_ids:?}. \
         gap_time samples={} p10={:.3}s median={:.3}s p90={:.3}s max={:.3}s",
        clean_episodes.len(),
        grid_start_episodes.len(),
        incident_episodes.len(),
        gap_times.len(),
        pct(0.10),
        pct(0.50),
        pct(0.90),
        gap_times.last().copied().unwrap_or(f64::NAN),
    );
    for i in 0..N_CARS {
        if ever_off[i] {
            eprintln!(
                "T-CORE-GRID-B2 offtrack car {i}: first_off={:?} off_limit_ticks={} \
                 max_abs_t={:.1} m finished={}",
                first_off_tick[i], off_limit_ticks[i], max_abs_t[i], done[i]
            );
        }
    }
    // Q3 裁定 4: スピン起点として立った車（tick・s・|beta|・直前 120 tick の mode 集合）。
    for (tick, i, s, beta_abs, modes) in &spin_origin_log {
        eprintln!(
            "T-CORE-GRID-B2 spin_origin car={i} tick={tick} s={s:.1} |beta|={beta_abs:.3} \
             recent_modes={modes:?}"
        );
    }
    // Q3 裁定 4: 除外規則でスピン起点にならなかった件数と一覧（先頭 20 件）。
    eprintln!(
        "T-CORE-GRID-B2 spin_origin_excluded count={}",
        spin_origin_excluded.len()
    );
    for (tick, i, beta_abs, ticks_since_avoiding) in spin_origin_excluded.iter().take(20) {
        eprintln!(
            "T-CORE-GRID-B2 spin_origin_excluded car={i} tick={tick} |beta|={beta_abs:.3} \
             ticks_since_avoiding={ticks_since_avoiding}"
        );
    }
    // B2-4（ゲート）の内訳: クリーン接触 1 件 1 行（ゲートが落ちたときの診断用）。
    for (i, j, ep) in &clean_episodes {
        eprintln!(
            "T-CORE-GRID-B2 clean pair=({i},{j}) start_tick={} dur_ticks={} clean_ticks_r4={} \
             clean_ticks_r3={} clean_ticks_old={} max_depth={:.4} m max_closing={:.1} m/s",
            ep.start_tick,
            ep.end_tick - ep.start_tick,
            ep.clean_ticks_r4,
            ep.clean_ticks_r3,
            ep.clean_ticks,
            ep.max_depth,
            ep.max_closing,
        );
    }
    // B2-4b（報告のみ・しきい値なし）: インシデント接触 1 件 1 行。
    for (i, j, ep) in &incident_episodes {
        eprintln!(
            "T-CORE-GRID-B2 incident pair=({i},{j}) start_tick={} dur_ticks={} max_depth={:.4} m \
             max_closing={:.1} m/s ever_off=({},{}) within=({},{})",
            ep.start_tick,
            ep.end_tick - ep.start_tick,
            ep.max_depth,
            ep.max_closing,
            ep.ever_off_at_worst[0],
            ep.ever_off_at_worst[1],
            ep.within_at_worst[0],
            ep.within_at_worst[1],
        );
    }

    // D-1 (iv): ラップタイムの中央値・平均値。ここで先に確定して出力する
    // （B2-1〜B2-4c の assert が panic しても D-1 の指標が失われないように）。
    let mut lap_sorted = d1_lap_times_s.clone();
    lap_sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let lap_time_median_s = if lap_sorted.is_empty() {
        f64::NAN
    } else {
        lap_sorted[lap_sorted.len() / 2]
    };
    let lap_time_mean_s = if d1_lap_times_s.is_empty() {
        f64::NAN
    } else {
        d1_lap_times_s.iter().sum::<f64>() / d1_lap_times_s.len() as f64
    };
    eprintln!(
        "T-CORE-GRID-B2 D1[seed={seed} avoidance={avoidance}]: b2_4={} spin_episodes={d1_spin_episodes} \
         offtrack_onsets={d1_offtrack_onsets} lap_median_s={lap_time_median_s:.3} \
         lap_mean_s={lap_time_mean_s:.3} lap_n={}",
        clean_episodes.len(),
        d1_lap_times_s.len(),
    );
    // B2-1〜B2-3 の判定用 ID を先に計算する（D-5: metrics に合否を含めるため）。
    let stalled_ids: Vec<usize> = (0..N_CARS).filter(|&i| stalled_600[i]).collect();
    let oncourse_not_finished: Vec<usize> =
        (0..N_CARS).filter(|&i| !ever_off[i] && !done[i]).collect();
    let following_stalled_ids: Vec<usize> =
        (0..N_CARS).filter(|&i| following_stalled_300[i]).collect();

    // TASK-4-7c A-1（Step 1‴ 裁定・P-1/P-3）: 既存の D-3 分類（`d3_rows`、動作は変えない）
    // から場所別の件数を集計するだけ。判定・手当てはしない。
    let k7_clean_contacts = d3_rows
        .iter()
        .filter(|r| (3200.0..=3350.0).contains(&r.s))
        .count();
    let mb_zone_clean_contacts = d3_rows
        .iter()
        .filter(|r| (1040.0..=1160.0).contains(&r.s))
        .count();

    // F-4-7-16 報告（回避既定有効化の裁定・裁定 6・2026-09-28・着地後の報告。ゲートでは
    // ない）: 回避有効の B2 について、開始時の ego の s が [1880, 1960] にある
    // `Avoiding` エピソード（対象車は s≈1946 にいて、自車はその後方 60m 以内から
    // 起動する）を分けて集計する。
    if avoidance {
        const BAND_S_LO: f64 = 1880.0;
        const BAND_S_HI: f64 = 1960.0;
        let band_episodes: Vec<&AvoidEpisode> = avoid_episodes
            .iter()
            .filter(|e| (BAND_S_LO..=BAND_S_HI).contains(&e.start_s))
            .collect();
        // 「10 周のうち 5 周以上で、当該帯の lateral_target が Some になる」の判定用に、
        // lateral_some_ticks > 0 だった帯エピソードの起動 lap（0-indexed）を集める。
        let laps_with_band_lateral_some: std::collections::HashSet<u32> = band_episodes
            .iter()
            .filter(|e| e.lateral_some_ticks > 0)
            .map(|e| e.lap_at_start)
            .collect();
        eprintln!(
            "T-CORE-GRID-B2 F-4-7-16[seed={seed}]: avoiding_episodes={} band[{BAND_S_LO},{BAND_S_HI}]_episodes={} \
             band_laps_with_lateral_some={}/10",
            avoid_episodes.len(),
            band_episodes.len(),
            laps_with_band_lateral_some.len(),
        );
        for e in &avoid_episodes {
            eprintln!(
                "T-CORE-GRID-B2 F-4-7-16 episode ego={} start_tick={} start_s={:.1} lap_at_start={} \
                 dur_ticks={} lateral_some_ticks={}",
                e.ego, e.start_tick, e.start_s, e.lap_at_start, e.duration_ticks, e.lateral_some_ticks,
            );
        }
        // 裁定 6: 4-2 の `t_dot_line` 単独かどうかの分類は `task4_7_q3_diag_b2_trace.rs` の
        // `reconstruct_candidate` を流用できる場合に限って加える、とされている。本ハーネスに
        // は同等の分類器が無く、安全に流用する経路もないため、この報告には含めない
        // （「できなければその旨を報告する」に従う）。接触/lap 損失との相関は、既存ゲート
        // （B2-4 クリーン接触件数・完走台数）が両方とも問題なしであれば、当該帯の起動が
        // 接触や lap 損失につながっていないことの代替評価とする。
        eprintln!(
            "T-CORE-GRID-B2 F-4-7-16 note: t_dot_line 単独判定は本ハーネスに分類器が無く報告不能。\
             接触/lap損失の相関は既存ゲート（clean_episodes={} incident_episodes={} finished={}/{N_CARS}）\
             で代替評価する。",
            clean_episodes.len(),
            incident_episodes.len(),
            finished,
        );
    }

    let metrics = B2D1Metrics {
        b2_4: clean_episodes.len(),
        spin_episodes: d1_spin_episodes,
        offtrack_onsets: d1_offtrack_onsets,
        lap_time_median_s,
        lap_time_mean_s,
        total_contacts: clean_episodes.len() + incident_episodes.len(),
        incident_involved_count: incident_involved_r4_ids.len(),
        finished_count: finished,
        b2_1_ok: stalled_ids.is_empty(),
        b2_2_ok: oncourse_not_finished.is_empty(),
        b2_3_ok: following_stalled_ids.is_empty(),
        k7_clean_contacts,
        mb_zone_clean_contacts,
    };
    eprintln!(
        "T-CORE-GRID-B2 D5[seed={seed} avoidance={avoidance}]: total_contacts={} \
         incident_involved={} finished={}/{N_CARS} b2_1_ok={} b2_2_ok={} b2_3_ok={} \
         raw_spin_onsets(step0b定義)={d1_raw_spin_onsets}",
        metrics.total_contacts,
        metrics.incident_involved_count,
        metrics.finished_count,
        metrics.b2_1_ok,
        metrics.b2_2_ok,
        metrics.b2_3_ok,
    );
    eprintln!(
        "T-CORE-GRID-B2 A1[seed={seed} avoidance={avoidance}]: k7_clean_contacts={} \
         mb_zone_clean_contacts={} (P-1/P-3 集計・d3_rows={})",
        metrics.k7_clean_contacts,
        metrics.mb_zone_clean_contacts,
        d3_rows.len(),
    );
    // D-3: クリーン接触の分類（判断はしない・数値のみ）。
    for row in &d3_rows {
        eprintln!(
            "T-CORE-GRID-B2 D3[seed={seed} avoidance={avoidance}] pair=(rear={},front={}) \
             start_tick={} s={:.1} delta_t_at_start={:.3} class={}",
            row.rear, row.front, row.start_tick, row.s, row.delta_t_at_start, row.class
        );
    }
    // D-7: 縦の十分性による分類（生ログは classify_d7 内で毎 tick 出力済み）。
    for row in &d7_rows {
        eprintln!(
            "T-CORE-GRID-B2 D7[seed={seed} avoidance={avoidance}] pair=(rear={},front={}) \
             start_tick={} class={} location_group={} d_at_tfb={:.3} vc_at_tfb={:.3} \
             d_over_vr={:.4}",
            row.rear,
            row.front,
            row.start_tick,
            row.class,
            row.location_group,
            row.d_at_tfb,
            row.vc_at_tfb,
            row.d_over_vr,
        );
    }

    // B2-1: 恒久停止ゼロ（Stage 2b 固定点の退行ガード）。
    assert!(
        stalled_ids.is_empty(),
        "B2-1 違反: 600 tick 以上恒久停止した車 {stalled_ids:?}"
    );

    // B2-2: 一度もコースアウトしていない車は全車完走（本命ゲート）。
    assert!(
        oncourse_not_finished.is_empty(),
        "B2-2 違反: 一度もコースアウトしていないのに完走しなかった車 \
         {oncourse_not_finished:?}（TASK-3-8b Stage 3 裁定の前提が崩れている——\
         自己判断で緩めず Architect へ差し戻すこと）"
    );

    // B2-3: Following 吸収状態の退行ガード。
    assert!(
        following_stalled_ids.is_empty(),
        "B2-3 違反: オンコースで Following のまま v_target<1.0 が 300 tick 以上 \
         続いた車 {following_stalled_ids:?}"
    );

    // B2-4: クリーン接触ゼロ（正常に走っている車どうしは接触しない、という
    // TASK-3-8（Following）が証明すべき命題そのもの。自己判断で緩めないこと）。
    // 精密化後（Q3 裁定 4・最終）: 両車が within・!ever_off・!incident_involved_r4
    // （伝播 + 回避無関係のスピン起点）のときだけ「クリーン」。しきい値 0 件は不変
    // ——このゲートが落ちたら定義をさらに変えず、起点つきで停止して報告すること
    // （これ以上のゲート定義の変更は認められていない）。
    let clean_pairs: Vec<(usize, usize)> =
        clean_episodes.iter().map(|(i, j, _)| (*i, *j)).collect();
    assert!(
        clean_episodes.is_empty(),
        "B2-4 違反: 落ち着き窓後・両車 within・!ever_off・!incident_involved_r4 の \
         クリーン接触エピソード（Q3 裁定 4・最終定義）が {} 件（旧定義では {old_clean_count} 件・\
         裁定 3 では {r3_clean_count} 件・worst_depth={:.4} m・該当ペア {clean_pairs:?}・\
         incident_involved_r4_cars={incident_involved_r4_ids:?}）",
        clean_episodes.len(),
        worst_depth(&clean_episodes),
    );

    // B2-4c: グリッド発進窓（tick < SETTLE_TICKS）の実貫入は接触ソルバの退行検出専用
    // マージン 0.20 m 以下（K-1-A「案 A」で受理済みの合流過渡そのものであり、
    // 「この程度なら許す」という品質目標ではない）。
    assert!(
        grid_start_worst_depth <= 0.20,
        "B2-4c 違反: グリッド発進窓の実 OBB/SAT 貫入が {grid_start_worst_depth:.4} m \
         （閾値 0.20 m 超過）。接触ソルバの退行の可能性——自己判断で閾値を動かさず \
         Architect へ差し戻すこと"
    );

    metrics
}

/// TASK-4-7c Step 0′ D-1（`## TASK-4-7c Step 1 裁定 1`）: 正典 B2 を 4 grid seed
/// （7・11・23・42）＋新規4 seed（5・13・37・211、H′）× 回避有効/無効で走らせ、
/// B2-4・接触の無いスピン episode・コース外の立ち上がり・ラップタイムを表にする。
/// `controller.rs`（Cβ）・`planner.rs`（F-1）の効果を、他ビルド（C0）の結果と
/// 突き合わせて判定する診断ハーネス。着地後は master 自身（Cβ＋F-1）の回帰追跡用。
/// B2-1〜B2-4c の assert は元のまま保持し、`catch_unwind` で拾う
/// （回避有効の構成は seed によって B2-4 が非ゼロになりうるので、意図して panic する）。
#[test]
#[ignore = "diagnostic: TASK-4-7c Step 0' D-1 counterfactual harness / A-1 attribution check"]
fn t_diag_4_7c_d1_harness() {
    const SEEDS: [u64; 8] = [7, 11, 23, 42, 3, 17, 29, 101];
    for &seed in &SEEDS {
        for &avoidance in &[true, false] {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run_b2_scenario(seed, avoidance, false)
            }));
            match result {
                Ok(m) => {
                    eprintln!(
                        "D1-HARNESS seed={seed} avoidance={avoidance} status=ok b2_4={} \
                         spin_episodes={} offtrack_onsets={} lap_median_s={:.3} lap_mean_s={:.3}",
                        m.b2_4,
                        m.spin_episodes,
                        m.offtrack_onsets,
                        m.lap_time_median_s,
                        m.lap_time_mean_s
                    );
                }
                Err(_) => {
                    eprintln!(
                        "D1-HARNESS seed={seed} avoidance={avoidance} status=panicked \
                         (see preceding 'T-CORE-GRID-B2 D1[...]' line for the metrics; \
                         an assert failed as expected for non-C0/avoidance=on configs)"
                    );
                }
            }
        }
    }
}

/// TASK-4-7c H′（Step 1‴ 裁定 5）: 新規 4 seed（5・13・37・211）× 回避有効/無効。
/// 既存 8 seed は `t_diag_4_7c_d1_harness` が担う（A-1 と兼用）。master 自身
/// （Cβ+F-1）の同じ 4 seed の値を、着地前の C0（無改造）ベースラインと突き合わせて
/// H′ を判定した診断ハーネス（`TODO.md`「## TASK-4-7c Step 2 完了報告」参照）。
#[test]
#[ignore = "diagnostic: TASK-4-7c H' new-seed harness"]
fn t_diag_4_7c_h_prime_new_seeds() {
    const SEEDS: [u64; 4] = [5, 13, 37, 211];
    for &seed in &SEEDS {
        for &avoidance in &[true, false] {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run_b2_scenario(seed, avoidance, false)
            }));
            match result {
                Ok(m) => {
                    eprintln!(
                        "HPRIME-HARNESS seed={seed} avoidance={avoidance} status=ok b2_4={} \
                         spin_episodes={} offtrack_onsets={} lap_median_s={:.3} lap_mean_s={:.3}",
                        m.b2_4,
                        m.spin_episodes,
                        m.offtrack_onsets,
                        m.lap_time_median_s,
                        m.lap_time_mean_s
                    );
                }
                Err(_) => {
                    eprintln!(
                        "HPRIME-HARNESS seed={seed} avoidance={avoidance} status=panicked \
                         (see preceding 'T-CORE-GRID-B2 D1[...]' line for the metrics)"
                    );
                }
            }
        }
    }
}

/// TASK-4-6b Step 0: current-HEAD wake-on baseline.  This is intentionally
/// diagnostic: the pre-awareness wake-on B2 result is evidence, not a gate.
/// Keep B2's assertions intact and record each configuration via catch_unwind.
#[test]
#[ignore = "diagnostic: TASK-4-6b wake-on baseline (seeds 7/8/9 x avoidance on/off)"]
fn t_diag_4_6b_wake_on_baseline() {
    for &seed in &[7_u64, 8, 9] {
        for &avoidance in &[true, false] {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run_b2_scenario(seed, avoidance, true)
            }));
            match result {
                Ok(m) => eprintln!(
                    "WAKE-BASELINE seed={seed} avoidance={avoidance} status=ok b2_4={} \
                     spin_episodes={} offtrack_onsets={} lap_median_s={:.3} lap_mean_s={:.3}",
                    m.b2_4,
                    m.spin_episodes,
                    m.offtrack_onsets,
                    m.lap_time_median_s,
                    m.lap_time_mean_s,
                ),
                Err(_) => eprintln!(
                    "WAKE-BASELINE seed={seed} avoidance={avoidance} status=panicked \
                     (see preceding T-CORE-GRID-B2 output for metrics)"
                ),
            }
        }
    }
}

/// TASK-4-6b: wake awareness の最初の受け入れ再現（seed 7 / 製品回避有効）。
#[test]
#[ignore = "diagnostic: TASK-4-6b wake-aware seed-7 acceptance probe"]
fn t_diag_4_6b_wake_aware_seed7_avoidance_on() {
    run_b2_scenario(7, true, true);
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

/// TASK-3-8b Stage 3 — Architect 診断専用（読み取り専用・`crates/**/src/**` 無変更）。
///
/// Stage 2b 後に残った「非完走 11 台」の機構を確定するために、各車について
/// (a) 走行中に一度でもトラックリミット外へ出たか（出た最初の tick・最大 `|t|`・
/// リミット外で過ごした tick 数・路面別 tick 数）、(b) 終端での駆動系の状態
/// （スロットル・`v_target`・後輪の `slip_ratio` / `force_long` / `friction_limit`）
/// を記録する。**仮説検証の唯一の判定事項**は次の 2 点:
///
/// 1. 非完走車は全車「一度はリミット外へ出た車」か（= コースアウト由来か）。
/// 2. リミット外の低速車の後輪は、スリップ比が飽和して `force_long` が
///    `friction_limit` を大きく下回っている（= ホイールスピン）か。
///
/// 実行: `cargo test --release -p sim-core --test grid_spawn -- --ignored --nocapture \
///  t_core_grid_b2_diag_arch_offtrack_recovery`
#[test]
#[ignore = "TASK-3-8b Stage 3 Architect 診断専用。通常の cargo test には含めない"]
fn t_core_grid_b2_diag_arch_offtrack_recovery() {
    const LAPS: f64 = 10.0;
    const MAX_TICKS: u64 = 90_000;
    /// グリッド発進の過渡を除外する落ち着き tick。
    const SETTLE_TICKS: u64 = 1_200;

    let mut world = world_with_line();
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xB2, N_CARS);
    spawn_grid_varied(&mut world, &coords, 7, &models);

    let track_length = world.track().length();
    let mut prev_s: Vec<f64> = world.vehicles().iter().map(|e| e.coord.s).collect();
    let mut traveled = [0.0_f64; N_CARS];
    let mut done = [false; N_CARS];
    let mut finish_tick = [u64::MAX; N_CARS];

    let mut ever_off = [false; N_CARS];
    let mut first_off = [u64::MAX; N_CARS];
    let mut off_ticks = [0u64; N_CARS];
    let mut max_abs_t = [0.0_f64; N_CARS];
    // Asphalt / Kerb / Grass / Gravel / PitLane
    let mut surf_ticks = [[0u64; 5]; N_CARS];

    for tick in 0..MAX_TICKS {
        world.step_sim_tick();
        let track = world.track();
        let vehicles = world.vehicles();
        for (i, e) in vehicles.iter().enumerate() {
            traveled[i] += track.signed_delta_s(prev_s[i], e.coord.s);
            prev_s[i] = e.coord.s;
            if !done[i] && traveled[i] >= track_length * LAPS {
                done[i] = true;
                finish_tick[i] = tick;
            }
            let within = track.is_within_limits(e.coord);
            if !within && tick >= SETTLE_TICKS {
                if !ever_off[i] {
                    ever_off[i] = true;
                    first_off[i] = tick;
                }
                off_ticks[i] += 1;
            }
            if e.coord.t.abs() > max_abs_t[i] {
                max_abs_t[i] = e.coord.t.abs();
            }
            let k = match track.surface_at(e.coord) {
                sim_track::SurfaceKind::Asphalt => 0,
                sim_track::SurfaceKind::Kerb => 1,
                sim_track::SurfaceKind::Grass => 2,
                sim_track::SurfaceKind::Gravel => 3,
                sim_track::SurfaceKind::PitLane => 4,
            };
            surf_ticks[i][k] += 1;
        }
    }

    let finished = done.iter().filter(|&&d| d).count();
    eprintln!("ARCH-S3: {finished}/{N_CARS} finished {LAPS} laps within {MAX_TICKS} ticks.");
    let track = world.track();
    for i in 0..N_CARS {
        let e = &world.vehicles()[i];
        let surf = track.surface_at(e.coord);
        let within = track.is_within_limits(e.coord);
        let st = e.vehicle.state().clone();
        let (v_target, thr, steer) = match world.driver(VehicleId(i)) {
            Some(d) => (
                d.plan().v_target,
                d.last_input().throttle,
                d.last_input().steer,
            ),
            None => continue,
        };
        eprintln!(
            "ARCH-S3 id={i:<2} finished={} fin_tick={} laps={:.2} ever_off={} first_off={} \
             off_ticks={} max|t|={:.1} surf_ticks=[asf={} kerb={} grass={} grav={} pit={}] \
             | end: s={:.1} t={:+.1} surf={surf:?} within={within} v={:.3} v_target={v_target:.2} \
             thr={thr:.3} steer={steer:+.3}",
            done[i],
            if finish_tick[i] == u64::MAX {
                -1i64
            } else {
                finish_tick[i] as i64
            },
            traveled[i] / track_length,
            ever_off[i],
            if first_off[i] == u64::MAX {
                -1i64
            } else {
                first_off[i] as i64
            },
            off_ticks[i],
            max_abs_t[i],
            surf_ticks[i][0],
            surf_ticks[i][1],
            surf_ticks[i][2],
            surf_ticks[i][3],
            surf_ticks[i][4],
            e.coord.s,
            e.coord.t,
            st.forward_speed(),
        );
        if done[i] {
            continue;
        }
        for (k, w) in st.wheels.iter().enumerate() {
            eprintln!(
                "   ARCH-S3-W id={i} w={k} load={:.0} spin={:.2} sr={:+.4} sa={:+.4} \
                 flong={:+.0} flat={:+.0} limit={:.0} usage={:.3}",
                w.load,
                w.spin,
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
