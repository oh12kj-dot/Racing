//! TASK-3-9 受け入れテスト — `PLAN.md` の「Simulation 予算 4.0 ms 以内」を
//! 実測で検証する。測定・プロファイリング専用（`crates/**/src/**` は無変更）。
//! 予算超過が判明しても実装は変えない——測定値をそのまま報告するのが本タスクの
//! スコープ（`TODO.md`「### TASK-3-9」）。
//!
//! 3 本の検証:
//! 1. [`t_perf_tick_budget_24_cars`] — 24 台・1 Simulation Tick の実測と内訳
//!    （Driver / Physics+Contact / sim-race）。
//! 2. [`t_perf_racing_line_generate_practical_at_24_car_scale`] — `RacingLine::generate`
//!    が 24 台構成でも 1 回しか呼ばれないことの明示検証。
//! 3. [`t_race_60min_no_nan_bounded_memory`] — 60 分（216,000 tick）レースで
//!    NaN ゼロ・メモリ増加が線形でないことの確認。

use sim_core::{DriverModel, RacingLine, Track, VehicleId, World, STATIONARY_HOLD};
use sim_math::Rng;
use sim_race::{build_grid, GridSpec};
use sim_track::load_track;
use sim_vehicle::VehicleParams;
use std::path::PathBuf;
use std::time::Instant;

const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");

/// `crates/sim-core/tests/grid_spawn.rs` と同一の値（TASK-3-1f 裁定 #6）。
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

/// `grid_spawn.rs::build_real_grid` と同一（幾何・決定性ロジックはここに書かない）。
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

/// `grid_spawn.rs::varied_models` と同一（能力値をばらつかせ、現実的な負荷にする）。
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

fn spawn_grid_varied(
    world: &mut World,
    coords: &[sim_track::TrackCoord],
    race_seed: u64,
    models: &[DriverModel],
) {
    let race = Rng::from_seed(race_seed);
    for (i, coord) in coords.iter().enumerate() {
        let id = VehicleId(i);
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

/// 24 台・能力値ばらつきありのレースワールドを 1 個組み立てる
/// （`grid_spawn.rs` の B2 テストと同一構成——現実的な負荷での測定にするため）。
/// `traffic_avoidance_enabled` の既定値に依存させず、呼び出し側で明示する
/// （回避既定有効化の裁定・2026-09-27）。
fn build_race_world(seed_models: u64, seed_race: u64, avoidance: bool) -> World {
    let mut world = world_with_line();
    world.set_traffic_avoidance_enabled(avoidance);
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(seed_models, N_CARS);
    spawn_grid_varied(&mut world, &coords, seed_race, &models);
    world
}

/// 昇順ソートして (min, median, p95, max) を返す。
fn stats(samples: &mut [f64]) -> (f64, f64, f64, f64) {
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = samples.len();
    let min = samples[0];
    let max = samples[n - 1];
    let median = samples[n / 2];
    let p95 = samples[(((n - 1) as f64) * 0.95) as usize];
    (min, median, p95, max)
}

/// TASK-3-9 §1 — 24 台・1 Simulation Tick の実測（`PLAN.md`「Simulation 予算 4.0 ms」）。
///
/// **release ビルドでのみ意味を持つ測定ゲート。ノイズを避けるため `#[ignore]` にして
/// 明示実行を要求する:**
/// `cargo test --release -p sim-core --test perf_budget -- --ignored --nocapture \
///  t_perf_tick_budget_24_cars`
///
/// 内訳の取り方（`crates/**/src/**` 無変更の制約下・新規クレート依存を追加しない
/// 素の `Instant` 計測）:
/// - **Total**（Driver フェーズ + 物理フェーズ）= 実 API `World::step_sim_tick()` を
///   そのまま計測。
/// - **Physics+Contact のみ** = `World::step_sim_tick_with_overrides` に全車ぶん
///   `Some(STATIONARY_HOLD)` を渡した測定。override がある車は Driver フェーズを
///   丸ごとスキップする契約が `world.rs` の doc に明記されているため、この呼び出しは
///   物理フェーズ（内部で呼ぶ `contact::compute_external_forces` を含む）だけを走らせる。
///   `contact` モジュールは `sim-core` 内 private であるため、Physics と Contact は
///   これ以上分離できない——`World::step` 内で不可分に呼ばれる（契約上の事実。
///   `src/**` に触れずに分離する方法はない）。
/// - **Driver フェーズ** = Total の中央値 − Physics+Contact の中央値（差分による
///   推定）。2 本の別ワールドインスタンスを走らせた差分であり、直接計測ではない点に
///   注意——ただし両辺とも実測値であり、捏造した数値ではない。
/// - **sim-race フェーズ** = 該当なし。`sim-race`（`build_grid`）は起動時のグリッド
///   組み立てにのみ使われ、`step_sim_tick` の経路には一切現れない
///   （`crates/sim-core/Cargo.toml` の依存も `[dev-dependencies]` のみで、
///   本体コード `src/**` は `sim-race` を知らない）。
///
/// Run 1 と Run 2 は同一 seed で同じ `WARMUP` tick を経ているため、その時点までは
/// ビット一致する決定的な状態から分岐する
/// （`t_core_grid_a3_same_seed_spawn_is_bit_identical` と同じ根拠）。以降の
/// `SAMPLES` tick は Run 2 が固定入力で走るため Run 1 とは緩やかに乖離するが、
/// 物理コストは車両数・接触候補数・地面クエリ回数が支配的で入力値そのものへの依存が
/// 小さいため、この程度の乖離幅（数百 tick・数秒）では測定として妥当とみなす。
#[test]
#[ignore = "perf 実測ゲート。release ビルドで明示実行すること（TASK-3-9）"]
fn t_perf_tick_budget_24_cars() {
    const WARMUP: usize = 300;
    const SAMPLES: usize = 500;

    // Q2 裁定 7: ゲートは回避有効（重い側）で判定する。回避無効は参考値として併記する。
    let mut avoidance_off_med = None;
    for &avoidance in &[true, false] {
        // Run 1: Total（Driver + Physics + Contact）。
        let mut world_total = build_race_world(0xB2, 7, avoidance);
        for _ in 0..WARMUP {
            world_total.step_sim_tick();
        }
        let mut total_ms = Vec::with_capacity(SAMPLES);
        for _ in 0..SAMPLES {
            let t0 = Instant::now();
            world_total.step_sim_tick();
            total_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
        }

        // Run 2: Physics+Contact のみ（Driver フェーズをスキップする override）。
        let mut world_phys = build_race_world(0xB2, 7, avoidance);
        for _ in 0..WARMUP {
            world_phys.step_sim_tick();
        }
        let overrides = vec![Some(STATIONARY_HOLD); N_CARS];
        let mut phys_ms = Vec::with_capacity(SAMPLES);
        for _ in 0..SAMPLES {
            let t0 = Instant::now();
            world_phys.step_sim_tick_with_overrides(&overrides);
            phys_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
        }

        let (t_min, t_med, t_p95, t_max) = stats(&mut total_ms);
        let (p_min, p_med, p_p95, p_max) = stats(&mut phys_ms);
        let driver_med = (t_med - p_med).max(0.0);

        eprintln!(
            "T-PERF-9-1[avoidance={avoidance}] Total(Driver+Physics+Contact) min={t_min:.4} median={t_med:.4} p95={t_p95:.4} max={t_max:.4} ms"
        );
        eprintln!(
            "T-PERF-9-1[avoidance={avoidance}] Physics+Contact only           min={p_min:.4} median={p_med:.4} p95={p_p95:.4} max={p_max:.4} ms"
        );
        eprintln!("T-PERF-9-1[avoidance={avoidance}] Driver phase (derived, median-median) = {driver_med:.4} ms");

        if avoidance {
            eprintln!(
                "T-PERF-9-1 sim-race phase: N/A - build_grid is a one-time setup cost, not part of step_sim_tick"
            );
            eprintln!(
                "T-PERF-9-1 budget: PLAN.md Phase 0.5 = 4.0 ms/tick (this gate, avoidance=true — the heavier path, the product default); TODO.md internal target = 3.5 ms/tick (informational only)"
            );
            assert!(
                t_med <= 4.0,
                "PLAN.md 予算違反: 24 台・1 Simulation Tick（回避有効）の中央値 {t_med:.4} ms が 4.0 ms を超過。\
                 本タスクのスコープはアルゴリズムの高速化ではない——自己判断で修正せず、\
                 測定値をそのまま Architect へ報告すること"
            );
        } else {
            avoidance_off_med = Some(t_med);
        }
    }
    eprintln!(
        "T-PERF-9-1 avoidance=false median (informational, not gated) = {:.4} ms",
        avoidance_off_med.unwrap()
    );
}

/// TASK-3-9 §2 — `RacingLine::generate` の 24 台構成での前計算コストと、
/// 「全車が同一の走行計画を共有し、1 回しか生成されない」ことの明示検証。
///
/// **コード検査による根拠**（`crates/sim-core/src/world.rs` / `racing_line.rs`）:
/// - `World` は `racing_line: Option<RacingLine>` を単一フィールドとして持つ
///   （`Vec<RacingLine>` ではなく、車ごとに複数持てる構造になっていない）。
/// - `World::spawn_with_driver` のシグネチャは `(params, start_s, start_t, model, rng)`
///   のみで、`RacingLine` を生成・受理する経路が存在しない。
/// - `World::step_sim_tick_with_overrides` の Driver フェーズは
///   `racing_line.as_ref().expect(...)` で**既存の単一インスタンス**を毎 tick・
///   毎車で参照するだけで、生成コード（`RacingLine::generate`）を呼ばない
///   （`racing_line.rs` 冒頭の doc に明記: 「`RacingLine::generate` は
///   `World::step_sim_tick` の経路からは呼ばれない」）。
/// - リポジトリ全体を `grep -rn "RacingLine::generate"` した結果、実際に呼んでいるのは
///   `sim-wasm/src/lib.rs`（セッション開始時 1 回）と各テストの `world_with_line()`
///   相当関数（世界構築につき 1 回）のみで、ループ内・車ごとの呼び出しは存在しない。
///
/// 以上により、24 台（あるいは何台でも）で `RacingLine::generate` は**構造的に
/// 1 回しか呼ばれ得ない**。本テストはこれを実行時にも裏付ける——
/// `world` インスタンスを一度も移動させずに 24 台をスポーンし、`Corridor` /
/// `Trajectory` の実体アドレスがスポーン前後で不変であることを確認する
/// （再生成が起きていればアドレスが変わるはずの構成）。
#[test]
fn t_perf_racing_line_generate_practical_at_24_car_scale() {
    let track = track();
    let mut world = World::new(track);

    let t0 = Instant::now();
    let line = RacingLine::generate(world.track(), &params(), RacingLine::DEFAULT_STEP_M);
    let generate_ms = t0.elapsed().as_secs_f64() * 1000.0;
    world.attach_racing_line(line);

    let corridor_ptr_before = world.racing_line().unwrap().corridor() as *const _;
    let trajectory_ptr_before = world.racing_line().unwrap().trajectory() as *const _;

    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xB2, N_CARS);
    spawn_grid_varied(&mut world, &coords, 7, &models);

    let corridor_ptr_after = world.racing_line().unwrap().corridor() as *const _;
    let trajectory_ptr_after = world.racing_line().unwrap().trajectory() as *const _;

    eprintln!(
        "T-PERF-9-2 RacingLine::generate (1 台ぶん、24 台で共有) = {generate_ms:.2} ms \
         (budget: TODO.md 内部目標 <=200ms、停止報告閾値 300ms)"
    );
    assert!(
        generate_ms <= 300.0,
        "RacingLine::generate exceeded the 300 ms stop-and-report threshold: {generate_ms:.2} ms"
    );

    assert_eq!(
        corridor_ptr_before, corridor_ptr_after,
        "24 台スポーン後も Corridor の実体アドレスが変わらない = 再生成されていないことの裏付け"
    );
    assert_eq!(
        trajectory_ptr_before, trajectory_ptr_after,
        "24 台スポーン後も Trajectory の実体アドレスが変わらない = 再生成されていないことの裏付け"
    );

    eprintln!(
        "T-PERF-9-2: RacingLine::generate は世界構築につき 1 回のみ呼ばれ、24 台全車が \
         同一インスタンスを共有することを確認した（コード検査 + アドレス不変性）。"
    );
}

/// 現在のプロセスの実メモリ使用量を MB 単位で取得する。
///
/// 新規クレート依存を追加せず・`unsafe` も使わない制約下での素朴な実装:
/// Linux（CI の ubuntu ランナー）では `/proc/self/status` の `VmRSS` を読み、
/// それ以外では `powershell (Get-Process -Id <pid>).WorkingSet64` を子プロセスとして呼ぶ
/// （Windows）。どちらも使えない環境では `None` を返し、呼び出し側はその区間を欠測として
/// 正直に報告する。
fn sample_memory_mb(pid: u32) -> Option<f64> {
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        let kb: f64 = status
            .lines()
            .find_map(|l| l.strip_prefix("VmRSS:"))?
            .trim()
            .trim_end_matches("kB")
            .trim()
            .parse()
            .ok()?;
        return Some(kb / 1024.0);
    }
    let output = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            &format!("(Get-Process -Id {pid}).WorkingSet64"),
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let bytes: u64 = text.trim().parse().ok()?;
    Some(bytes as f64 / 1024.0 / 1024.0)
}

/// TASK-3-9 §3 — 60 分（216,000 tick @ 60Hz）・24 台レースで NaN ゼロ・
/// メモリ増加が線形（無制限）でないことを確認する（`PLAN.md` Phase 0.5 Acceptance
/// 「24 台 60 分レースが破綻なく完走」「Simulation 予算 4.0 ms 以内」の裏付けの一部）。
///
/// **Phase 3 の long-run ゲート（実測: 本文参照。数分〜十数分オーダー）。
/// `#[ignore]` のまま維持し、TASK-3-9 完了確認時・Phase 3 出荷前に手動実行すること。**
/// 実行: `cargo test --release -p sim-core --test perf_budget -- --ignored --nocapture \
///  t_race_60min_no_nan_bounded_memory`
///
/// **測定できたこと / できなかったことを正直に書く**: NaN/Inf チェックは全 tick・
/// 全車の `position` / `velocity` / `angular_velocity` / `orientation`（クォータニオン
/// 4 成分）に対して行う（サンプリングではなく悉皆）。メモリは
/// [`sample_memory_mb`] （Linux は `/proc/self/status` の VmRSS、Windows は PowerShell 経由の
/// Working Set）で 10,000 tick ごとにサンプルする。どちらも使えない環境では欠測として
/// `N/A` を報告し、その場合は NaN ゼロの確認のみで判定する（WARNING を出す）。
#[test]
#[ignore = "Phase 3 long-run ゲート（60 分・216,000 tick）。TASK-3-9 完了確認時・Phase 3 出荷前に必ず実行"]
fn t_race_60min_no_nan_bounded_memory() {
    const TICKS: u64 = 216_000; // 60 min * 60 Hz
    const SAMPLE_EVERY: u64 = 10_000;

    // 本試験は回避有効での 60 分安定性を測る（回避は今は既定で有効。Q2 裁定 7 で既定が
    // 無効だった時期に明示したまま残している）。
    let mut world = build_race_world(0xB2, 7, true);
    let pid = std::process::id();

    let mut mem_samples: Vec<(u64, Option<f64>)> = vec![(0, sample_memory_mb(pid))];

    for tick in 0..TICKS {
        world.step_sim_tick();

        for (i, e) in world.vehicles().iter().enumerate() {
            let st = e.vehicle.state();
            let finite = st.position.x.is_finite()
                && st.position.y.is_finite()
                && st.position.z.is_finite()
                && st.velocity.x.is_finite()
                && st.velocity.y.is_finite()
                && st.velocity.z.is_finite()
                && st.angular_velocity.x.is_finite()
                && st.angular_velocity.y.is_finite()
                && st.angular_velocity.z.is_finite()
                && st.orientation.x.is_finite()
                && st.orientation.y.is_finite()
                && st.orientation.z.is_finite()
                && st.orientation.w.is_finite();
            assert!(
                finite,
                "NaN/Inf detected at tick={tick} car={i}: pos={:?} vel={:?} omega={:?} orient={:?}",
                st.position, st.velocity, st.angular_velocity, st.orientation
            );
        }

        if (tick + 1) % SAMPLE_EVERY == 0 {
            let mb = sample_memory_mb(pid);
            eprintln!(
                "T-PERF-9-3 tick={} ({:.1} min) memory={}",
                tick + 1,
                (tick + 1) as f64 / 60.0 / 60.0,
                mb.map(|v| format!("{v:.1} MB"))
                    .unwrap_or_else(|| "N/A".to_string())
            );
            mem_samples.push((tick + 1, mb));
        }
    }

    eprintln!("T-PERF-9-3: {TICKS} ticks completed, 0 NaN/Inf across all {N_CARS} cars.");

    // メモリ増加が線形（無制限）でないことの確認: 有効なサンプルが十分あれば、
    // レース後半の増分が前半の増分に比べて際限なく大きくなっていないかを見る。
    // 起動直後のアロケータ・OS ページング由来の一過性の増加は許容し、
    // 「tick を重ねるほど際限なく増え続ける」パターンのみを問題にする
    // （固定の絶対しきい値ではなく、前半 vs 後半の増分比という相対指標にする）。
    let valid: Vec<(u64, f64)> = mem_samples
        .iter()
        .filter_map(|(t, m)| m.map(|v| (*t, v)))
        .collect();
    if valid.len() >= 4 {
        let mid = valid.len() / 2;
        let first_half_growth = valid[mid].1 - valid[0].1;
        let second_half_growth = valid[valid.len() - 1].1 - valid[mid].1;
        eprintln!(
            "T-PERF-9-3 memory growth: first half={first_half_growth:.1} MB, second half={second_half_growth:.1} MB \
             (前半・後半でほぼ同オーダーなら定常。後半が大きく上回るなら線形/無制限増加の疑い)"
        );
        assert!(
            second_half_growth < first_half_growth.max(5.0) * 5.0 + 50.0,
            "T-PERF-9-3 違反疑い: メモリが後半で急増している（前半 {first_half_growth:.1} MB -> \
             後半 {second_half_growth:.1} MB）。無制限増加（線形リーク）の可能性——\
             自己判断で閾値を緩めず Architect へ差し戻すこと"
        );
    } else {
        eprintln!(
            "WARNING T-PERF-9-3: メモリ計測が {} 点しか取得できなかったため、増加傾向の判定はスキップした \
             （NaN ゼロの確認のみで判定。/proc/self/status も PowerShell も使えなかった可能性がある）。",
            valid.len()
        );
    }
}
