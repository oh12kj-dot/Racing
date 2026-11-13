//! S-02（TASK-4-6）— ダーティエアで距離が詰まりきらないことの事前登録述語。
//!
//! `TODO.md`「## TASK-4-6」契約の S-02 節をそのまま実装する。**シナリオの
//! パラメータは初回実行前に確定してテストに固定し、結果を見て変えない**
//! （契約どおり）。実行時間が長いため `#[ignore]`。
//!
//! 実行: `cargo test --release -p sim-core --test task4_6_aero_wake_s02 -- \
//! --ignored --nocapture`

use sim_math::DetMath;
use std::path::PathBuf;

use sim_core::{DriverModel, RacingLine, Track, VehicleEntry, VehicleId, World};
use sim_math::{Rng, Vec2, Vec3};
use sim_track::{load_track, CrossSection, TrackDefinition};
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
const CIRCLE_RADIUS_M: f64 = 60.0;
const CIRCLE_POINTS: usize = 24;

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

/// S-02 再設計の固定した一定曲率フィクスチャ。実アセットを置き換えず、既存の
/// Track/RacingLine 生成経路だけを通す。
fn circle_world_with_line() -> World {
    let centerline = (0..CIRCLE_POINTS)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / CIRCLE_POINTS as f64;
            Vec3::new(CIRCLE_RADIUS_M * a.dcos(), 0.0, CIRCLE_RADIUS_M * a.dsin())
        })
        .collect();
    let track = Track::build(&TrackDefinition {
        name: "s02-constant-curvature".to_string(),
        centerline,
        sections: vec![CrossSection::default(); CIRCLE_POINTS],
        closed: true,
        sector_splits: vec![1.0 / 3.0, 2.0 / 3.0],
        start_finish: 0.0,
    })
    .expect("S-02 circle builds");
    let mut world = World::new(track);
    let line = RacingLine::generate(world.track(), &params(), RacingLine::DEFAULT_STEP_M);
    world.attach_racing_line(line);
    world
}

fn close_following_driver() -> DriverModel {
    DriverModel {
        pace: 0.6,
        braking_skill: 1.0,
        cornering_skill: 1.0,
        racecraft: 1.0,
        aggression: 1.0,
        consistency: 1.0,
        overtaking_skill: 0.5,
        defending_skill: 0.5,
        wet_skill: 0.5,
        tyre_management: 0.5,
        risk_tolerance: 1.0,
        reaction_time: 0.20,
        spatial_awareness: 1.0,
        error_rate: 0.0,
    }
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

fn run_circle_scenario(seed: u64, wake_enabled: bool) -> RunResult {
    // Same runner semantics as the legacy scenario, but a frozen 12 m start and
    // deterministic close-following model.  It intentionally uses no override.
    let mut world = circle_world_with_line();
    world.set_aero_wake_enabled(wake_enabled);
    let race = Rng::from_seed(seed);
    let follower_s = 40.0;
    let leader_s = follower_s + 12.0;
    let line = world.racing_line().unwrap();
    let follower_t = line.trajectory().t_at(follower_s);
    let leader_t = line.trajectory().t_at(leader_s);
    let leader_id = world
        .spawn_with_driver(
            params(),
            leader_s,
            leader_t,
            close_following_driver(),
            sim_core::rng::driver_rng(&race, VehicleId(0)),
        )
        .unwrap();
    let follower_id = world
        .spawn_with_driver(
            params(),
            follower_s,
            follower_t,
            close_following_driver(),
            sim_core::rng::driver_rng(&race, VehicleId(1)),
        )
        .unwrap();
    let mut gap_s = Vec::new();
    let mut gap_t = Vec::new();
    let mut cd_mult = Vec::new();
    let mut cl_rear_mult = Vec::new();
    let mut contact = false;
    let mut follower_laps = 0;
    let mut leader_laps = 0;
    let mut follower_time = 0;
    let mut leader_time = 0;
    for tick in 0..MAX_TICKS {
        world.step_sim_tick_observed(|_, track, entries, wakes| {
            let follower = &entries[follower_id.0];
            let leader = &entries[leader_id.0];
            if (WINDOW_START_LAP..FOLLOWER_LAPS).contains(&follower.laps_completed) {
                gap_s.push(track.signed_delta_s(follower.coord.s, leader.coord.s));
                gap_t.push(leader.coord.t - follower.coord.t);
                let w = wakes[follower_id.0];
                cd_mult.push(w.cd_mult);
                cl_rear_mult.push(w.cl_rear_mult);
                if sat_depth(
                    &ContactObb::from_entry(follower),
                    &ContactObb::from_entry(leader),
                )
                .is_some()
                {
                    contact = true;
                }
            }
        });
        let follower = &world.vehicles()[follower_id.0];
        let leader = &world.vehicles()[leader_id.0];
        for (id, entry) in [(follower_id, follower), (leader_id, leader)] {
            let state = entry.vehicle.state();
            let frame = world.track().frame_at(entry.coord.s);
            assert!(
                [
                    entry.coord.s,
                    entry.coord.t,
                    state.position.x,
                    state.position.y,
                    state.position.z,
                    state.velocity.x,
                    state.velocity.y,
                    state.velocity.z,
                    state.angular_velocity.x,
                    state.angular_velocity.y,
                    state.angular_velocity.z,
                    state.engine_rpm,
                    state.aero_downforce,
                    state.forward_speed()
                ]
                .iter()
                .all(|x| x.is_finite()),
                "non-finite state: car={id:?}, tick={tick}"
            );
            assert_eq!(
                state.recovered_steps, 0,
                "recovered physics: car={id:?}, tick={tick}"
            );
            assert!(
                entry.coord.t >= -frame.width_right && entry.coord.t <= frame.width_left,
                "off course: car={id:?}, tick={tick}, t={}",
                entry.coord.t
            );
        }
        if follower.laps_completed != follower_laps {
            if follower_laps == 0 {
                follower_time = tick;
            }
            follower_laps = follower.laps_completed;
        }
        if leader.laps_completed != leader_laps {
            if leader_laps == 0 {
                leader_time = tick;
            }
            leader_laps = leader.laps_completed;
        }
        if follower_laps >= FOLLOWER_LAPS {
            break;
        }
    }
    assert!(
        follower_laps >= FOLLOWER_LAPS,
        "circle follower did not complete {FOLLOWER_LAPS} laps"
    );
    assert!(!gap_s.is_empty(), "circle collected no evaluation ticks");
    assert!(
        leader_laps >= FOLLOWER_LAPS,
        "circle leader did not complete {FOLLOWER_LAPS} laps (got {leader_laps})"
    );
    RunResult {
        gap_s,
        gap_t,
        cd_mult,
        cl_rear_mult,
        clean_contact_episode: contact,
        follower_lap_time_ticks: follower_time,
        leader_lap_time_ticks: leader_time,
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
fn t_core_task4_6_s02_circle_static_feasibility() {
    let world = circle_world_with_line();
    let line = world.racing_line().unwrap();
    let mut max_speed = 0.0_f64;
    let mut min_t = f64::INFINITY;
    let mut max_t = f64::NEG_INFINITY;
    for i in 0..720 {
        let s = world.track().length() * i as f64 / 720.0;
        let k = line.trajectory().curvature_at(s);
        let t = line.trajectory().t_at(s);
        let v = line.speed_profile().v_at(s);
        assert!(
            k.is_finite() && t.is_finite() && v.is_finite(),
            "non-finite circle line at {s}"
        );
        assert!(
            (k.abs() - 1.0 / CIRCLE_RADIUS_M).abs() < 0.01,
            "circle curvature drift at {s}: {k}"
        );
        min_t = min_t.min(t);
        max_t = max_t.max(t);
        max_speed = max_speed.max(v);
    }
    eprintln!("S-02 circle static: t=[{min_t:.4}, {max_t:.4}], vmax={max_speed:.3}");
    assert!(
        max_t - min_t < 0.25,
        "circle lateral-position variation too large: [{min_t}, {max_t}]"
    );
    assert!(
        max_speed <= 47.5,
        "circle speed {max_speed:.3} m/s exceeds close-band feasibility bound"
    );
}

#[test]
fn t_core_task4_6_observer_preserves_normal_ai_steps() {
    for enabled in [false, true] {
        let setup = || {
            let mut world = circle_world_with_line();
            world.set_aero_wake_enabled(enabled);
            for (i, s) in [52.0, 40.0].into_iter().enumerate() {
                let t = world.racing_line().unwrap().trajectory().t_at(s);
                world
                    .spawn_with_driver(
                        params(),
                        s,
                        t,
                        close_following_driver(),
                        sim_core::rng::driver_rng(&Rng::from_seed(402), VehicleId(i)),
                    )
                    .unwrap();
            }
            world
        };
        let mut ordinary = setup();
        let mut observed = setup();
        for _ in 0..120 {
            let initial: Vec<_> = ordinary.vehicles().iter().map(|e| e.coord).collect();
            let mut calls = 0;
            let first_tick = observed.tick();
            observed.step_sim_tick_observed(|tick, _, cars, wakes| {
                assert_eq!(tick, first_tick + calls);
                assert_eq!(cars.len(), wakes.len());
                if calls == 0 {
                    assert_eq!(cars.iter().map(|e| e.coord).collect::<Vec<_>>(), initial);
                }
                if !enabled {
                    for w in wakes {
                        assert_eq!(w.cd_mult.to_bits(), 1.0_f64.to_bits());
                        assert_eq!(w.cl_front_mult.to_bits(), 1.0_f64.to_bits());
                        assert_eq!(w.cl_rear_mult.to_bits(), 1.0_f64.to_bits());
                    }
                }
                calls += 1;
            });
            assert_eq!(calls, 4);
            ordinary.step_sim_tick();
            assert_eq!(ordinary.tick(), observed.tick());
            assert_eq!(ordinary.sim_tick(), observed.sim_tick());
            for i in 0..2 {
                assert_eq!(
                    ordinary.vehicles()[i].vehicle.state(),
                    observed.vehicles()[i].vehicle.state()
                );
                assert_eq!(ordinary.vehicles()[i].coord, observed.vehicles()[i].coord);
                assert_eq!(
                    ordinary.vehicles()[i].laps_completed,
                    observed.vehicles()[i].laps_completed
                );
                assert_eq!(
                    ordinary.aero_wake(VehicleId(i)),
                    observed.aero_wake(VehicleId(i))
                );
            }
        }
    }
}

#[test]
#[ignore = "S-02 circle baseline: run wake-off before wake-on and record result."]
fn t_diag_task4_6_s02_circle_wake_off_baseline() {
    let off = run_circle_scenario(402, false);
    let min_gap = off.gap_s.iter().copied().fold(f64::INFINITY, f64::min);
    let close = off
        .gap_s
        .iter()
        .zip(&off.gap_t)
        .filter(|(s, t)| **s >= 5.0 && **s <= 25.0 && t.abs() <= 1.2)
        .count();
    let share = close as f64 / off.gap_s.len() as f64;
    assert!(
        min_gap >= FOLLOW_MIN_GAP_M,
        "INVALID_BASELINE: min gap={min_gap:.3}"
    );
    assert!(!off.clean_contact_episode, "INVALID_BASELINE: contact");
    assert!(
        share >= 0.20,
        "INVALID_BASELINE: close share={:.1}%",
        share * 100.0
    );
    assert!(off.cd_mult.iter().all(|x| x.to_bits() == 1.0_f64.to_bits()));
    assert!(off
        .cl_rear_mult
        .iter()
        .all(|x| x.to_bits() == 1.0_f64.to_bits()));
}

#[test]
fn t_core_task4_6_s02_circle_measurements_are_bitwise_repeatable() {
    for enabled in [false, true] {
        let first = run_circle_scenario(402, enabled);
        let second = run_circle_scenario(402, enabled);
        for (a, b) in [
            (&first.gap_s, &second.gap_s),
            (&first.gap_t, &second.gap_t),
            (&first.cd_mult, &second.cd_mult),
            (&first.cl_rear_mult, &second.cl_rear_mult),
        ] {
            assert_eq!(a.len(), b.len());
            for (index, (a, b)) in a.iter().zip(b).enumerate() {
                assert_eq!(a.to_bits(), b.to_bits(), "wake={enabled}, sample={index}");
            }
        }
        assert_eq!(first.clean_contact_episode, second.clean_contact_episode);
        assert_eq!(
            first.follower_lap_time_ticks,
            second.follower_lap_time_ticks
        );
        assert_eq!(first.leader_lap_time_ticks, second.leader_lap_time_ticks);
    }
}

#[test]
#[ignore = "S-02 circle acceptance: run after the recorded wake-off baseline."]
fn t_core_task4_6_s02_circle_wake_on_is_safe_and_observed() {
    let on = run_circle_scenario(402, true);
    let min_gap = on.gap_s.iter().copied().fold(f64::INFINITY, f64::min);
    let mut close = 0usize;
    let mut waked = 0usize;
    for i in 0..on.gap_s.len() {
        if (5.0..=25.0).contains(&on.gap_s[i]) && on.gap_t[i].abs() <= 1.2 {
            close += 1;
            if on.cd_mult[i] < 1.0 && on.cl_rear_mult[i] < 1.0 {
                waked += 1;
            }
        }
    }
    let share = close as f64 / on.gap_s.len() as f64;
    assert!(min_gap >= FOLLOW_MIN_GAP_M, "S-02(a): min gap={min_gap:.3}");
    assert!(!on.clean_contact_episode, "S-02(c): contact");
    assert!(share >= 0.20, "S-02(b): close share={:.1}%", share * 100.0);
    assert!(
        waked as f64 / close as f64 >= 0.99,
        "S-02(b): wake coverage={:.1}%",
        waked as f64 / close as f64 * 100.0
    );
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
