//! TASK-4-4 P0/P1 — オフセット経路（TASK-4-4）のオンライン不活性の証明。
//!
//! `Δt ≡ 0`（オフセット経路が一度も有効にならない）の走行で、全車の
//! `ControlInput` と `VehicleState`（position/velocity）が変更前の src と
//! ビット単位で一致することを FNV-1a ハッシュで確認する。TASK-4-2 Architect
//! ゲート裁定 是正 6（構造的な `Option` 分岐に置き換え、`P1` をハッシュ一致へ
//! 強化する）に対応する。
//!
//! ハッシュ定数は `commit f5d8673`〜`4f60079`（TASK-4-4 着手直前の pristine src）
//! に対して記録した（`git stash` で一時的に本タスクの src 変更を退避し、
//! 本ファイルだけを残して実測した。手順は `docs/phase-4-lateral-authority.md`
//! §10「TASK-4-4 実装結果」に記録する）。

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

/// P0/P1（TASK-4-4）。`docs/phase-4-lateral-authority.md` §10 に記録した
/// pristine src（TASK-4-4 着手直前）の実測値と一致すること。**崩れたら commit
/// せず Architect へ返す**（TASK-4-2 ゲート裁定 是正 6）。
#[test]
fn t_core_task4_4_p1_offline_inactivity_matches_pristine_hash() {
    // TASK-4-7c 着地（Cβ + F-1）で再基準化した値。`controller.rs` の Cβ（操舵レート
    // 制限器の状態フィードバック修正）が全車の操舵計算に効くため、単独走行の (a)(c)
    // も含め 3 つとも旧 pristine 値（`docs/phase-4-lateral-authority.md` §10・
    // commit 4f60079）から乖離した。全文は `TODO.md`「## TASK-4-7c Step 2 完了報告」・
    // 「## TASK-4-7c 着地」参照。旧値は git 履歴（本 commit の直前）で確認できる。
    //
    // 前輪 lock release（`docs/phase-4-lock-release.md`）で再々基準化。単独走行でも
    // ブレーキ中の前輪スリップが 0.15 を超える区間があり 3 つとも変化した。旧値:
    // (a) 0x459a_5faa_115b_f64b, (b) 0xe9d3_4454_6a0a_d982, (c) 0x9c9c_44cb_a26c_d220。
    // Phase 5 Amendment 7 item 3 (world_to_track Newton fallback, docs/phase-5-amendment-7-results.md):
    // wheel contact points of the lone cars in the hairpin that the fixed-point loop left unconverged
    // are now refined, so (a), (b) and (c) all changed. Previous values: (a) 0xd408_984b_7cde_2fdd,
    // (b) 0x02ad_8ad8_e3a7_dab0 (item 2), (c) 0xd79f_cabe_4fed_3c1c.
    const EXPECTED_A: u64 = 0xd59d_9b90_e232_1ca2; // re-frozen 2026-12-13: 30d5fb3a sideslip catch (bisect: 777d603a ok -> 30d5fb3a fails with this value -> HEAD same); was 0x0a03_3ecd_3426_9a4c; re-frozen 2026-12-09: the ground bank is smoothed (Track::ground_frame_at; the step in the bank at s 2370 and 2437 launched the cars; with the smoothing off the previous value returns bitwise); was 0xe5ce_a8a0_af9b_1587; re-frozen 2026-11-22: overtaking v3 A2 corner mistakes on by default (docs/overtaking-v3-step5.md section 9; with them off the previous value returns); was 0x747a_103b_4beb_5334; // lateral redesign Amendment 2; previous 0x95f2_3024_7865_c568 // re-frozen 2026-11-13: plan B libm (+B4); was 0x2bbc_031c_4c3b_08aa
                                                   //
                                                   // Phase 5 Amendment 1 (docs/phase-5-p5-1b-results.md): (b) is a 24-car grid whose
                                                   // followers now reach Setup and close up; (a) and (c) are single cars and did not
                                                   // change. The previous (b) was 0x50b1_c5b9_37b3_dc83. Re-frozen for Phase 5
                                                   // Amendment 2 (docs/phase-5-p5-1c-results.md); the P5-1b value was 0x46b5_9889_4750_55ed.
                                                   // Re-frozen for Phase 5 Amendment 3 (docs/phase-5-p5-1d-results.md); the P5-1c value was
                                                   // 0x68af_0b5a_1dd0_1ccf. Re-frozen for Phase 5 Amendment 4
                                                   // (docs/phase-5-p5-1e-results.md); the P5-1d value was 0x535e_e14f_69de_ef7b.
                                                   // Re-frozen for Phase 5 Amendment 5 (docs/phase-5-p5-1f-results.md); the P5-1e value was
                                                   // 0xee04_ed74_250d_4ee4. Re-frozen for Phase 5 Amendment 6
                                                   // (docs/phase-5-p5-1g-results.md); the P5-1f value was 0x7077_a7d7_44c6_411d.
                                                   // Re-frozen for Phase 5 Amendment 7 (docs/phase-5-amendment-7-results.md); the P5-1g value
                                                   // was 0xe454_5237_898e_5bf5. Re-frozen for Phase 5 P5-2 (docs/phase-5-p5-2a-results.md);
                                                   // the Amendment 7 value was 0x8607_2814_de76_7b47. Re-frozen for Phase 5 P5-2 Amendment 1
                                                   // (docs/phase-5-p5-2b-results.md); the P5-2 value was 0xc03b_b4d3_7507_8d5c.
                                                   // Re-frozen for ADR-0012 PB-1 (predictive safety bound; (a) and (c) are single cars and did
                                                   // not change); the previous (b) was 0x3c46_d9c4_98c4_547e.
                                                   // Re-frozen for ADR-0012 Amendment 1 (anticipation window); the previous (b) was 0xdf72_906a_8747_4b67.
                                                   // Re-frozen for Phase 5 Amendment 5 (admission, side clearance look-ahead, limit bound and
                                                   // re-target); the previous (b) was 0xed8c_1b6f_fa7f_66aa.
                                                   // Re-frozen for Phase 5 A+B (docs/phase-5-overtaking-ab.md, B2: the defender's room obligation
                                                   // acts in the 24-car grid; isolated by disabling B2: the old value returns; A1 and the tow run
                                                   // do not change this run); the previous (b) was 0xe011_8805_ca6b_d53a.
                                                   // Re-frozen for Phase 5 A+B Amendment R1 (risk appetite: the engagement-pair margins scale with
                                                   // r = 0.6 risk_tolerance + 0.4 aggression; isolated by forcing r = 0: the A+B value
                                                   // 0xffc5_56e1_ad3f_7bed returns bitwise); the previous (b) was 0xffc5_56e1_ad3f_7bed.
                                                   // Re-frozen for the Phase 5 GT-style design (docs/phase-5-overtaking-gt.md, G2: the risk-scaled pair
                                                   // gap law h_pair behind the engagement opponent; isolated by disabling G2: the previous value
                                                   // returns bitwise, and disabling G1 (the mirror braking model) alone changes nothing in this run);
                                                   // the previous (b) was 0x06bb_792b_7188_4e2c.
                                                   // Re-frozen for Phase 6C strategy section 17 (the in-path predictor compares
                                                   // both cars at the meeting station; (a) and (c) are single cars and did not
                                                   // change); the previous (b) was 0xde6b_ff3a_5d18_662b.
                                                   // Re-frozen for section 17.1 (the current overlap counts only for a car
                                                   // about to be reached); the previous (b) was 0x66be_1f5a_316f_12de.
                                                   // Re-frozen for section 18 (a lead seen braking is
                                                   // expected to keep braking for 1 s); the previous (b)
                                                   // was 0xc6ef_99e0_8761_2a21.
    const EXPECTED_B: u64 = 0x330c_e783_938a_f5db; // re-frozen 2026-12-13: (b) flipped twice since 2026-12-09 — at 30d5fb3a sideslip catch (0x22e45f9e08765434 -> 0xf55925758e015ed4; bisect 777d603a ok -> 30d5fb3a) and at 6d490fb2 side-clearance retarget (-> this value; bisect 2c56da7b still 0xf559... -> 6d490fb2); was 0x22e4_5f9e_0876_5434; re-frozen 2026-12-09: ground bank smoothing (Track::ground_frame_at); was 0xabba_6a6c_270f_5bed; re-frozen 2026-11-22: overtaking v3 A2 corner mistakes on by default (docs/overtaking-v3-step5.md section 9; with them off the previous value returns); was 0xeee9_7e5b_4fdb_7716; // re-frozen 2026-11-19: overtaking v3 step 1 Pressure hold on by default (docs/overtaking-v3-step1.md 5.8; with the hold off (b) was still 0x6e78_0c10_41b7_40cd); was 0x6e78_0c10_41b7_40cd, re-frozen 2026-11-13: overtaking v2 ruling A (physical overlap always bounds, docs/overtaking-v2.md section 2); was 0xc808_380d_a419_7d9f (plan B libm (+B4)); was 0xfcb6_734f_1c37_b17f
    const EXPECTED_C: u64 = 0x1ddf_afee_1011_8483; // re-frozen 2026-12-13: 30d5fb3a sideslip catch (bisect 777d603a ok -> 30d5fb3a fails with this value -> HEAD same); was 0x7453_e8cd_1714_eafd; re-frozen 2026-12-09: ground bank smoothing (Track::ground_frame_at); was 0x67c5_956f_53a2_fe40; re-frozen 2026-11-22: overtaking v3 A2 corner mistakes on by default (docs/overtaking-v3-step5.md section 9; with them off the previous value returns); was 0x1d4d_a78c_8fc4_3459; // lateral redesign Amendment 2; previous 0x584b_9010_c234_f1be // re-frozen 2026-11-13: plan B libm (+B4); was 0xeabd_f31e_7fc4_6e82

    let a = scenario_a_hash();
    let b = scenario_b_hash();
    let c = scenario_c_hash();

    eprintln!("\n=== TASK-4-4 P1 hash: (a)={a:#018x} (b)={b:#018x} (c)={c:#018x} ===");

    assert_eq!(a, EXPECTED_A, "scenario (a) diverged from pristine src");
    assert_eq!(b, EXPECTED_B, "scenario (b) diverged from pristine src");
    assert_eq!(c, EXPECTED_C, "scenario (c) diverged from pristine src");
}
