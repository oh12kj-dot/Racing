//! TASK-4-6 G3 — ウェイクが「コースアウト / スピン」をどう増やすかの機構診断
//! （診断のみ・Architect 第 2 回裁定 2026-09-24）。ヘルパーは `task4_6_g3_causation_check.rs`
//! と同一（B2 と同じ構成）。
//!
//! `grid_spawn.rs::t_core_grid_b2_ten_laps_varied_abilities_zero_contact_and_gap_report`
//! と同一の構成（seed 7・`varied_models(0xB2,24)`・`d_lat<=2.117m`）を、
//! `World::set_aero_wake_enabled(false)` だけ変えて再実行し、B2-1（600 tick 以上
//! の恒久停止）の発生有無を比較する。`crates/**/src/**` は無変更・
//! `docs/phase-4-aero-wake.md` §1 の定数・`sim-driver` は一切触らない
//! （`TODO.md`「TASK-4-6 G3 不成立の報告」の切り分け診断）。

use std::path::PathBuf;

use sim_core::{DriverModel, RacingLine, Track, VehicleId, World};
use sim_math::Rng;
use sim_race::{build_grid, GridSpec};
use sim_track::load_track;
use sim_vehicle::VehicleParams;

const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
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
        assert_eq!(got, id);
    }
}

const SETTLE_TICKS: u64 = 1_200;
const LOOKBACK: usize = 180; // 3 s @ 60 Hz
const SPIN_BETA: f64 = 0.35; // rad（~20°）: 明確な姿勢破綻

fn sideslip(st: &sim_vehicle::VehicleState) -> (f64, f64) {
    let v = st.velocity;
    let fwd = st.forward();
    let right = st.right();
    let vf = v.dot(fwd);
    let vl = v.dot(right);
    let speed = (vf * vf + vl * vl).sqrt();
    if speed < 5.0 {
        (0.0, speed)
    } else {
        (vl.atan2(vf), speed)
    }
}

#[derive(Clone, Copy, Default)]
struct Sample {
    within: bool,
    speed: f64,
    cd: f64,
    clr: f64,
}

/// 各車について「オンコースでの事象」（`within` のまま `|β|>SPIN_BETA` になる = スピン開始、
/// または `within → !within` の遷移 = コースアウト）を検出し、直前 3 s のウェイク文脈
/// （最小 `cl_rear_mult`・最小 `cd_mult`）と速度を出力する。`G3_WAKE=0` で無効。
#[test]
#[ignore = "diagnostic: TASK-4-6 G3 departure/spin wake context (Architect 2026-09-24)"]
fn t_core_task4_6_g3_departure_wake_context() {
    const MAX_TICKS: u64 = 90_000;
    let wake = std::env::var("G3_WAKE").map(|v| v != "0").unwrap_or(true);
    let seed: u64 = std::env::var("G3_SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(7);
    let mut world = world_with_line();
    world.set_aero_wake_enabled(wake);
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xB2, N_CARS);
    spawn_grid_varied(&mut world, &coords, seed, &models);

    let mut hist: Vec<std::collections::VecDeque<Sample>> = vec![Default::default(); N_CARS];
    let mut in_spin = [false; N_CARS];
    let mut ever_off = [false; N_CARS];
    // 露出の基準率: オンコース・速度 > 20 m/s の tick のうち cl_rear_mult < 0.99 の割合。
    let (mut exposed, mut oncourse_fast) = (0u64, 0u64);
    let mut n_events = 0u32;
    let mut n_events_dirty = 0u32;
    for tick in 0..MAX_TICKS {
        world.step_sim_tick();
        let track = world.track();
        for i in 0..N_CARS {
            let e = &world.vehicles()[i];
            let st = e.vehicle.state();
            let (beta, speed) = sideslip(st);
            let wk = world.aero_wake(VehicleId(i)).unwrap();
            let within = track.is_within_limits(e.coord);
            let x = Sample {
                within,
                speed,
                cd: wk.cd_mult,
                clr: wk.cl_rear_mult,
            };
            let prev = hist[i].back().copied();
            hist[i].push_back(x);
            if hist[i].len() > LOOKBACK {
                hist[i].pop_front();
            }
            if tick < SETTLE_TICKS || ever_off[i] {
                if !within {
                    ever_off[i] = true;
                }
                continue;
            }
            if within && speed > 20.0 {
                oncourse_fast += 1;
                if wk.cl_rear_mult < 0.99 {
                    exposed += 1;
                }
            }
            let spin_start = within && beta.abs() > SPIN_BETA && !in_spin[i];
            in_spin[i] = beta.abs() > SPIN_BETA;
            let departure = prev.is_some_and(|p| p.within) && !within;
            if spin_start || departure {
                let min_clr = hist[i].iter().map(|h| h.clr).fold(1.0_f64, f64::min);
                let min_cd = hist[i].iter().map(|h| h.cd).fold(1.0_f64, f64::min);
                let max_speed = hist[i].iter().map(|h| h.speed).fold(0.0_f64, f64::max);
                n_events += 1;
                if min_clr < 0.99 {
                    n_events_dirty += 1;
                }
                eprintln!(
                    "EVENT seed={seed} wake={wake} tick={tick} car={i} kind={} s={:.1} t={:+.2} \
                     speed={speed:.1} max_speed_3s={max_speed:.1} beta={:+.2} \
                     min_cl_rear_3s={min_clr:.3} min_cd_3s={min_cd:.3}",
                    if departure { "OFF" } else { "SPIN" },
                    e.coord.s,
                    e.coord.t,
                    beta
                );
            }
            if !within {
                ever_off[i] = true;
            }
        }
    }
    eprintln!(
        "SUMMARY seed={seed} wake={wake}: first on-course events={n_events} \
         (with dirty air in prior 3 s: {n_events_dirty}); base exposure rate \
         (on-course, >20 m/s, cl_rear<0.99) = {:.3}",
        exposed as f64 / oncourse_fast.max(1) as f64
    );
}
