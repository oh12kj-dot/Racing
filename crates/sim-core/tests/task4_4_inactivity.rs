//! TASK-4-4 P0/P1 — オフセット経路（TASK-4-4）の `Δt ≡ 0` 走行の回帰ダイジェスト。
//!
//! `Δt ≡ 0`（オフセット経路が一度も有効にならない）の走行で、全車の
//! `ControlInput` と `VehicleState`（position/velocity）の FNV-1a ハッシュを凍結値と比べる。
//! TASK-4-2 Architect ゲート裁定 是正 6（構造的な `Option` 分岐に置き換え、`P1` をハッシュ
//! 一致へ強化する）に対応する。
//!
//! 作成時のハッシュ定数は `commit f5d8673`〜`4f60079`（TASK-4-4 着手直前の pristine src）に
//! 対して記録した（手順は `docs/phase-4-lateral-authority.md` §10「TASK-4-4 実装結果」）。
//! **その後、挙動を変える意図した変更のたびに再凍結しているので、今の凍結値は pristine src
//! ではなく直前の再凍結時点の値**であり、この試験はオフセット経路の不活性の証明ではなく
//! 回帰ダイジェストとして働く（監査 A3-3c-19）。不一致は「意図した変更か」を確かめてから
//! 再凍結する。

use std::path::PathBuf;

use sim_core::{DriverModel, RacingLine, Track, VehicleId, World};
use sim_math::Rng;
use sim_race::{build_grid, GridSpec};
use sim_track::load_track;
use sim_vehicle::VehicleParams;

const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");

/// グリッドを置く S/F ストレート上の弧長 [m]（`world_ai.rs`/`grid_spawn.rs` と同じ値）。
const GRID_S: f64 = 40.0;
/// TASK-3-1d §2 の `e_crit(v)` 最小値。Phase 3 の恒久制約（`grid_spawn.rs` と同じ）。
const D_LAT_M: f64 = 2.117;
const N_CARS: usize = 24;

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv1a_u64(hash: u64, x: u64) -> u64 {
    let mut h = hash;
    for b in x.to_le_bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}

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

/// 1 sim tick 進め、全車の `ControlInput` + `VehicleState`（position/velocity）を
/// ハッシュへ畳み込む。`VehicleId` 昇順（決定性の要）。
fn step_and_fold(world: &mut World, hash: u64) -> u64 {
    world.step_sim_tick();
    let mut h = hash;
    for (i, entry) in world.vehicles().iter().enumerate() {
        let input = world
            .driver(VehicleId(i))
            .map(|d| d.last_input())
            .unwrap_or_default();
        h = fnv1a_u64(h, input.steer.to_bits());
        h = fnv1a_u64(h, input.throttle.to_bits());
        h = fnv1a_u64(h, input.brake.to_bits());
        h = fnv1a_u64(h, input.clutch.to_bits());
        h = fnv1a_u64(h, input.gear as i64 as u64);
        h = fnv1a_u64(h, u64::from(input.drs));
        let st = entry.vehicle.state();
        h = fnv1a_u64(h, st.position.x.to_bits());
        h = fnv1a_u64(h, st.position.y.to_bits());
        h = fnv1a_u64(h, st.position.z.to_bits());
        h = fnv1a_u64(h, st.velocity.x.to_bits());
        h = fnv1a_u64(h, st.velocity.y.to_bits());
        h = fnv1a_u64(h, st.velocity.z.to_bits());
    }
    h
}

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
    .expect("24-car grid fits the real S/F straight under d_lat=2.117m")
}

/// (a) 単独・ライン上 spawn（`e0 ≈ 0`）・2 周ぶん走らせてハッシュを畳み込む。
fn scenario_a_hash() -> u64 {
    const TICKS: u64 = 20_000;
    let mut world = world_with_line();
    let t0 = world
        .racing_line()
        .unwrap()
        .trajectory()
        .t_at(world.track().wrap_s(GRID_S));
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(1), VehicleId(0));
    world
        .spawn_with_driver(params(), GRID_S, t0, DriverModel::balanced(), rng)
        .unwrap();

    let mut h = FNV_OFFSET;
    for _ in 0..TICKS {
        h = step_and_fold(&mut world, h);
    }
    assert!(
        world.vehicles()[0].laps_completed >= 2,
        "scenario (a) must cover at least 2 laps (got {})",
        world.vehicles()[0].laps_completed
    );
    h
}

/// (b) 24 台グリッド（B2 構成と同じ手続き・単一の `balanced` モデル）・1 周ぶん。
///
/// TASK-4-6（空力ウェイク）は本番経路で常に非中立になる設計（`docs/
/// phase-4-aero-wake.md` §5・TASK-4-2 とは異なる契約）なので、24 台シナリオは
/// ウェイクを明示的に無効化する——本テストが検証したいのは
/// `sim-driver`（オフセット経路）の不活性だけで、`sim-vehicle` の空力ウェイクは
/// 別の独立した機能であり、ここでの不活性判定の対象ではない。
fn scenario_b_hash() -> u64 {
    const TICKS: u64 = 12_000;
    let mut world = world_with_line();
    world.set_aero_wake_enabled(false);
    world.set_traffic_avoidance_enabled(false);
    let coords = build_real_grid(&world, N_CARS);
    let race = Rng::from_seed(7);
    for (i, coord) in coords.iter().enumerate() {
        let id = VehicleId(i);
        let rng = sim_core::rng::driver_rng(&race, id);
        let got = world
            .spawn_with_driver(params(), coord.s, coord.t, DriverModel::balanced(), rng)
            .unwrap();
        assert_eq!(got, id);
    }

    let mut h = FNV_OFFSET;
    for _ in 0..TICKS {
        h = step_and_fold(&mut world, h);
    }
    h
}

/// (c) 単独・`e0 = -2.0 m` spawn（`E_CAPTURE_MIN_M = 2.5` 未満・閾値未満なので
/// オフセット経路は起動しないはず）・1 周ぶん。
fn scenario_c_hash() -> u64 {
    const TICKS: u64 = 12_000;
    let mut world = world_with_line();
    let t_ref = world
        .racing_line()
        .unwrap()
        .trajectory()
        .t_at(world.track().wrap_s(GRID_S));
    let rng = sim_core::rng::driver_rng(&Rng::from_seed(1), VehicleId(0));
    world
        .spawn_with_driver(params(), GRID_S, t_ref - 2.0, DriverModel::balanced(), rng)
        .unwrap();

    let mut h = FNV_OFFSET;
    for _ in 0..TICKS {
        h = step_and_fold(&mut world, h);
    }
    h
}

/// P0/P1（TASK-4-4）。凍結した回帰ダイジェストと一致すること（作成時は
/// `docs/phase-4-lateral-authority.md` §10 の pristine src の実測値、今は直前の再凍結の値）。
/// **崩れたら、意図した挙動の変更でない限り commit せず Architect へ返す**（TASK-4-2 ゲート
/// 裁定 是正 6）。
#[test]
fn t_core_task4_4_p1_offline_inactivity_matches_pristine_hash() {
    // Regression digests, re-frozen on every intended behaviour change since TASK-4-4 (about 30
    // times for (b), the 24-car grid). Each re-freeze's previous value, reason and bisect is in
    // the git history of these lines (`git log -L` on them; up to commit abd3c6a0 the history
    // was kept here as comments). Latest: 2026-12-13, the 30d5fb3a sideslip catch for all three
    // and the 6d490fb2 side-clearance retarget for (b).
    const EXPECTED_A: u64 = 0xd59d_9b90_e232_1ca2;
    const EXPECTED_B: u64 = 0x330c_e783_938a_f5db;
    const EXPECTED_C: u64 = 0x1ddf_afee_1011_8483;

    let a = scenario_a_hash();
    let b = scenario_b_hash();
    let c = scenario_c_hash();

    eprintln!("\n=== TASK-4-4 P1 hash: (a)={a:#018x} (b)={b:#018x} (c)={c:#018x} ===");

    assert_eq!(a, EXPECTED_A, "scenario (a) differs from the frozen regression digest (re-freeze only for an intended behaviour change)");
    assert_eq!(b, EXPECTED_B, "scenario (b) differs from the frozen regression digest (re-freeze only for an intended behaviour change)");
    assert_eq!(c, EXPECTED_C, "scenario (c) differs from the frozen regression digest (re-freeze only for an intended behaviour change)");
}
