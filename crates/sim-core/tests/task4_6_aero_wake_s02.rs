//! S-02（TASK-4-6）— ダーティエアで距離が詰まりきらないことの事前登録述語。
//!
//! `TODO.md`「## TASK-4-6」契約の S-02 節をそのまま実装する。**シナリオの
//! パラメータは初回実行前に確定してテストに固定し、結果を見て変えない**
//! （契約どおり）。実行時間が長いため `#[ignore]`。
//!
//! 実行: `cargo test --release -p sim-core --test task4_6_aero_wake_s02 -- \
//! --ignored --nocapture`

use std::path::PathBuf;

use sim_core::{DriverModel, RacingLine, Track, VehicleEntry, VehicleId, World};
use sim_math::{Rng, Vec2, Vec3};
use sim_track::load_track;
use sim_vehicle::VehicleParams;

const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");

/// グリッドを置く S/F ストレート上の弧長 [m]（他の統合テストと同じ値）。
const GRID_S: f64 = 40.0;
/// リーダーとフォロワーの初期弧長差 [m]（同一 `DriverModel` の定常追従で
/// 詰まりすぎない・離れすぎない現実的な車間として選んだ固定値）。
const INITIAL_GAP_M: f64 = 20.0;
/// フォロワーが走る周回数。
const FOLLOWER_LAPS: u32 = 6;
/// 評価窓の開始（フォロワー 1 周目完了）。
const WINDOW_START_LAP: u32 = 1;
const MAX_TICKS: u64 = 200_000;

const FOLLOW_MIN_GAP_M: f64 = 6.0; // `sim-driver::planner::FOLLOW_MIN_GAP_M` と同値。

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

/// `sim-core::contact::Obb`/`sat_overlap` と同一定義（貫入深度のみ）。
/// `grid_spawn.rs` の `ContactObb`/`sat_depth` と同型——片方を変えたらもう片方も変えること。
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

struct RunResult {
    /// 評価窓内・全 tick の `gap_s`（真値・中心間）。
    gap_s: Vec<f64>,
    gap_t: Vec<f64>,
    cd_mult: Vec<f64>,
    cl_rear_mult: Vec<f64>,
    /// 評価窓内でクリーン接触（実 SAT 貫入 > 0）が 1 度でも発生したか。
    clean_contact_episode: bool,
    follower_lap_time_ticks: u64,
    leader_lap_time_ticks: u64,
}

fn run_scenario(seed: u64, wake_enabled: bool) -> RunResult {
    let mut world = world_with_line();
    world.set_aero_wake_enabled(wake_enabled);

    let race = Rng::from_seed(seed);
    let t0 = world
        .racing_line()
        .unwrap()
        .trajectory()
        .t_at(world.track().wrap_s(GRID_S));

    let leader_rng = sim_core::rng::driver_rng(&race, VehicleId(0));
    let leader_id = world
        .spawn_with_driver(
            params(),
            GRID_S + INITIAL_GAP_M,
            t0,
            DriverModel::balanced(),
            leader_rng,
        )
        .unwrap();
    let follower_rng = sim_core::rng::driver_rng(&race, VehicleId(1));
    let follower_id = world
        .spawn_with_driver(params(), GRID_S, t0, DriverModel::balanced(), follower_rng)
        .unwrap();

    let mut gap_s = Vec::new();
    let mut gap_t = Vec::new();
    let mut cd_mult = Vec::new();
    let mut cl_rear_mult = Vec::new();
    let mut clean_contact_episode = false;
    let mut window_start_tick = None;
    let mut follower_lap_time_ticks = 0u64;
    let mut leader_lap_time_ticks = 0u64;
    let mut prev_follower_laps = 0u32;
    let mut prev_leader_laps = 0u32;

    for tick in 0..MAX_TICKS {
        world.step_sim_tick();
        let follower = &world.vehicles()[follower_id.0];
        let leader = &world.vehicles()[leader_id.0];

        if follower.laps_completed != prev_follower_laps {
            if prev_follower_laps == 0 {
                follower_lap_time_ticks = tick;
            }
            prev_follower_laps = follower.laps_completed;
            if follower.laps_completed == WINDOW_START_LAP && window_start_tick.is_none() {
                window_start_tick = Some(tick);
            }
        }
        if leader.laps_completed != prev_leader_laps {
            if prev_leader_laps == 0 {
                leader_lap_time_ticks = tick;
            }
            prev_leader_laps = leader.laps_completed;
        }

        if let Some(start) = window_start_tick {
            let _ = start;
            let track = world.track();
            let gs = track.signed_delta_s(follower.coord.s, leader.coord.s);
            let gt = leader.coord.t - follower.coord.t;
            gap_s.push(gs);
            gap_t.push(gt);
            if let Some(w) = world.aero_wake(follower_id) {
                cd_mult.push(w.cd_mult);
                cl_rear_mult.push(w.cl_rear_mult);
            }

            let a = ContactObb::from_entry(follower);
            let b = ContactObb::from_entry(leader);
            if let Some(depth) = sat_depth(&a, &b) {
                if depth > 0.0 {
                    clean_contact_episode = true;
                }
            }
        }

        if follower.laps_completed >= FOLLOWER_LAPS {
            break;
        }
    }

    assert!(
        prev_follower_laps >= FOLLOWER_LAPS,
        "follower did not complete {FOLLOWER_LAPS} laps within {MAX_TICKS} ticks (got {prev_follower_laps})"
    );
    assert!(!gap_s.is_empty(), "evaluation window collected no ticks");

    RunResult {
        gap_s,
        gap_t,
        cd_mult,
        cl_rear_mult,
        clean_contact_episode,
        follower_lap_time_ticks,
        leader_lap_time_ticks,
    }
}

/// W8 — `set_aero_wake_enabled(false)` で全車 `NEUTRAL`（TASK-4-6 契約「テスト」節）。
/// 軽量（数 tick）なので通常のテストスイートで毎回実行する。
#[test]
fn t_core_task4_6_w8_disabled_wake_is_neutral_for_all_cars() {
    let mut world = world_with_line();
    world.set_aero_wake_enabled(false);
    let t0 = world
        .racing_line()
        .unwrap()
        .trajectory()
        .t_at(world.track().wrap_s(GRID_S));
    let race = Rng::from_seed(1);
    let mut ids = Vec::new();
    for i in 0..3 {
        let rng = sim_core::rng::driver_rng(&race, VehicleId(i));
        let id = world
            .spawn_with_driver(
                params(),
                GRID_S + i as f64 * 8.0,
                t0,
                DriverModel::balanced(),
                rng,
            )
            .unwrap();
        ids.push(id);
    }
    for _ in 0..30 {
        world.step_sim_tick();
        for &id in &ids {
            let w = world.aero_wake(id).expect("wake recorded after first tick");
            assert_eq!(w.cd_mult.to_bits(), 1.0_f64.to_bits());
            assert_eq!(w.cl_front_mult.to_bits(), 1.0_f64.to_bits());
            assert_eq!(w.cl_rear_mult.to_bits(), 1.0_f64.to_bits());
        }
    }
}

#[test]
#[ignore = "S-02: long-running (2 x 6-lap 2-car runs). Run explicitly and record results."]
fn t_core_task4_6_s02_dirty_air_does_not_fully_close_gap() {
    const SEED: u64 = 402;

    let on = run_scenario(SEED, true);
    let off = run_scenario(SEED, false);

    // --- (a) 下限（hard）: 有効時、評価窓の全 tick で gap_s >= FOLLOW_MIN_GAP_M ---
    let min_gap_on = on.gap_s.iter().cloned().fold(f64::INFINITY, f64::min);
    assert!(
        min_gap_on >= FOLLOW_MIN_GAP_M,
        "S-02(a) FAIL: min gap_s (wake on) = {min_gap_on:.3} m < {FOLLOW_MIN_GAP_M} m"
    );

    // --- (c) 接触ゼロ（hard）: 両ケースともクリーン接触エピソード 0 件 ---
    assert!(
        !on.clean_contact_episode,
        "S-02(c) FAIL: clean contact episode occurred with wake ON"
    );
    assert!(
        !off.clean_contact_episode,
        "S-02(c) FAIL: clean contact episode occurred with wake OFF"
    );

    // --- 無効時: 評価窓の全 tick で aero_wake(*) == NEUTRAL ---
    for &m in &off.cd_mult {
        assert_eq!(
            m.to_bits(),
            1.0_f64.to_bits(),
            "wake OFF: cd_mult must be NEUTRAL"
        );
    }
    for &m in &off.cl_rear_mult {
        assert_eq!(
            m.to_bits(),
            1.0_f64.to_bits(),
            "wake OFF: cl_rear_mult must be NEUTRAL"
        );
    }

    // --- (b) 非空虚性（hard）: 有効時、gap_s in [5,25] かつ |gap_t| <= 1.2 の tick が
    //     >= 20%。かつその tick の >= 99% で cd_mult < 1.0 かつ cl_rear_mult < 1.0 ---
    let n = on.gap_s.len();
    let mut close_ticks = 0usize;
    let mut close_and_waked = 0usize;
    for i in 0..n {
        let close = on.gap_s[i] >= 5.0 && on.gap_s[i] <= 25.0 && on.gap_t[i].abs() <= 1.2;
        if close {
            close_ticks += 1;
            if on.cd_mult[i] < 1.0 && on.cl_rear_mult[i] < 1.0 {
                close_and_waked += 1;
            }
        }
    }
    let close_fraction = close_ticks as f64 / n as f64;
    assert!(
        close_fraction >= 0.20,
        "S-02(b) FAIL: non-vacuity — only {:.1}% of ticks are in the close/aligned band \
         (need >= 20%)",
        close_fraction * 100.0
    );
    let waked_fraction = close_and_waked as f64 / close_ticks as f64;
    assert!(
        waked_fraction >= 0.99,
        "S-02(b) FAIL: only {:.1}% of close-band ticks show cd_mult<1.0 && cl_rear_mult<1.0 \
         (need >= 99%)",
        waked_fraction * 100.0
    );

    // --- 報告のみ ---
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let min = |v: &[f64]| v.iter().cloned().fold(f64::INFINITY, f64::min);
    let mut sorted_on = on.gap_s.clone();
    sorted_on.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p10_on = sorted_on[(sorted_on.len() as f64 * 0.10) as usize];
    let mut sorted_off = off.gap_s.clone();
    sorted_off.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p10_off = sorted_off[(sorted_off.len() as f64 * 0.10) as usize];

    eprintln!(
        "\n=== S-02 report (SEED={SEED}) ===\n\
         gap_s: on mean={:.3} min={:.3} p10={:.3} | off mean={:.3} min={:.3} p10={:.3}\n\
         cd_mult mean (on) = {:.4}, cl_rear_mult mean (on) = {:.4}\n\
         close-band fraction = {:.1}% (waked within it: {:.1}%)\n\
         lap time (ticks): leader on-run={} follower on-run={} | \
         leader off-run={} follower off-run={}",
        mean(&on.gap_s),
        min(&on.gap_s),
        p10_on,
        mean(&off.gap_s),
        min(&off.gap_s),
        p10_off,
        mean(&on.cd_mult),
        mean(&on.cl_rear_mult),
        close_fraction * 100.0,
        waked_fraction * 100.0,
        on.leader_lap_time_ticks,
        on.follower_lap_time_ticks,
        off.leader_lap_time_ticks,
        off.follower_lap_time_ticks,
    );
}
