//! TASK-4-6 G3 — 車 6 の恒久停止の機構トレース（診断のみ・Architect 第 2 回裁定 2026-09-24）。
//!
//! 以下のヘルパーは `task4_6_g3_causation_check.rs` と同一（B2 と同じ構成）。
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

#[derive(Clone, Default)]
struct Snap {
    tick: u64,
    s: f64,
    t: f64,
    within: bool,
    surface: String,
    v: f64,
    yaw_deg: f64,
    thr: f64,
    brk: f64,
    gear: i8,
    steer: f64,
    mode: String,
    v_target: f64,
    wake: (f64, f64, f64),
    loads: [f64; 4],
    slips: [f64; 4],
    spins: [f64; 4],
    near: String,
}

fn snap(world: &World, i: usize, tick: u64) -> Snap {
    let e = &world.vehicles()[i];
    let st = e.vehicle.state();
    let track = world.track();
    let drv = world.driver(VehicleId(i)).unwrap();
    let wk = world.aero_wake(VehicleId(i)).unwrap();
    let mut near: Vec<(f64, usize, f64, f64, f64)> = world
        .vehicles()
        .iter()
        .enumerate()
        .filter(|(j, _)| *j != i)
        .map(|(j, o)| {
            let d = (o.vehicle.state().position - st.position).length();
            (
                d,
                j,
                track.signed_delta_s(e.coord.s, o.coord.s),
                o.coord.t - e.coord.t,
                o.vehicle.state().forward_speed(),
            )
        })
        .collect();
    near.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let near = near
        .iter()
        .take(2)
        .map(|(d, j, ds, dt, v)| format!("#{j} d={d:.1} ds={ds:+.1} dt={dt:+.1} v={v:.1}"))
        .collect::<Vec<_>>()
        .join(" | ");
    Snap {
        tick,
        s: e.coord.s,
        t: e.coord.t,
        within: track.is_within_limits(e.coord),
        surface: format!("{:?}", track.surface_at(e.coord)),
        v: st.forward_speed(),
        yaw_deg: st.yaw().to_degrees(),
        thr: st.last_input.throttle,
        brk: st.last_input.brake,
        gear: st.last_input.gear,
        steer: st.last_input.steer,
        mode: format!("{:?}", drv.intent().mode),
        v_target: drv.plan().v_target,
        wake: (wk.cd_mult, wk.cl_front_mult, wk.cl_rear_mult),
        loads: std::array::from_fn(|k| st.wheels[k].load),
        slips: std::array::from_fn(|k| st.wheels[k].slip_ratio),
        spins: std::array::from_fn(|k| st.wheels[k].spin),
        near,
    }
}

fn print_snap(tag: &str, x: &Snap) {
    eprintln!(
        "{tag} tick={} s={:.1} t={:+.2} within={} surf={} v={:+.2} yaw={:+.0} thr={:.2} brk={:.2} \
         g={} st={:+.3} mode={} v_tgt={:.2} wake=({:.3},{:.3},{:.3}) load=[{:.0},{:.0},{:.0},{:.0}] \
         slip=[{:+.2},{:+.2},{:+.2},{:+.2}] spin=[{:+.1},{:+.1},{:+.1},{:+.1}] near: {}",
        x.tick, x.s, x.t, x.within, x.surface, x.v, x.yaw_deg, x.thr, x.brk, x.gear, x.steer, x.mode,
        x.v_target, x.wake.0, x.wake.1, x.wake.2, x.loads[0], x.loads[1], x.loads[2], x.loads[3],
        x.slips[0], x.slips[1], x.slips[2], x.slips[3], x.spins[0], x.spins[1], x.spins[2],
        x.spins[3], x.near
    );
}

/// 全車を監視し、最初に停止連続 600 tick（B2-1 と同一定義）に達した車の直前
/// ~1500 tick を 25 tick 刻みで出力する。`G3_WAKE=0` でウェイク無効、`G3_SEED` で
/// レース seed（既定 7 = B2 と同一）、`G3_CAR` は coarse 出力する車（既定 6）。
#[test]
#[ignore = "diagnostic: TASK-4-6 G3 stall trace (Architect 2026-09-24)"]
fn t_core_task4_6_g3_stall_trace() {
    const MAX_TICKS: u64 = 90_000;
    const SETTLE_TICKS: u64 = 1_200;
    let env_u = |k: &str, d: u64| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let car = env_u("G3_CAR", 6) as usize;
    let seed = env_u("G3_SEED", 7);
    let wake = std::env::var("G3_WAKE").map(|v| v != "0").unwrap_or(true);
    let mut world = world_with_line();
    world.set_aero_wake_enabled(wake);
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xB2, N_CARS);
    spawn_grid_varied(&mut world, &coords, seed, &models);

    let mut hist: Vec<std::collections::VecDeque<Snap>> = vec![Default::default(); N_CARS];
    let mut streak = [0u32; N_CARS];
    let mut max_streak = [0u32; N_CARS];
    let mut wake_nonneutral_in_stall = [0u64; N_CARS];
    let mut last_nonneutral: [Option<u64>; N_CARS] = [None; N_CARS];
    let mut nonneutral_total = [0u64; N_CARS];
    for tick in 0..MAX_TICKS {
        world.step_sim_tick();
        for i in 0..N_CARS {
            let x = snap(&world, i, tick);
            if x.wake != (1.0, 1.0, 1.0) {
                last_nonneutral[i] = Some(tick);
                nonneutral_total[i] += 1;
            }
            if i == car && tick % 3000 == 0 {
                print_snap("  coarse", &x);
            }
            hist[i].push_back(x.clone());
            if hist[i].len() > 1500 {
                hist[i].pop_front();
            }
            if tick < SETTLE_TICKS {
                continue;
            }
            if x.v.abs() < 0.5 {
                streak[i] += 1;
                if x.wake != (1.0, 1.0, 1.0) {
                    wake_nonneutral_in_stall[i] += 1;
                }
            } else {
                streak[i] = 0;
                wake_nonneutral_in_stall[i] = 0;
            }
            max_streak[i] = max_streak[i].max(streak[i]);
            if streak[i] >= 600 {
                eprintln!(
                    "=== seed={seed} wake={wake}: car {i} stall streak 600 at tick {tick}                      (wake non-neutral ticks during this streak: {}) ===",
                    wake_nonneutral_in_stall[i]
                );
                eprintln!(
                    "car {i}: wake non-neutral ticks total={} last non-neutral tick={:?}",
                    nonneutral_total[i], last_nonneutral[i]
                );
                for (k, h) in hist[i].iter().enumerate() {
                    if k % 50 == 0 || k + 1 == hist[i].len() {
                        print_snap("  trace", h);
                    }
                }
                return;
            }
        }
    }
    eprintln!("seed={seed} wake={wake}: no 600-tick stall; max_streak={max_streak:?}");
}
