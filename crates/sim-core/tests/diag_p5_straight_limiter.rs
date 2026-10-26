//! Diagnostic (read-only, ignored): what limits the P5-2c attacker on the main straight in
//! Pressure? Dumps per-tick Driver / vehicle telemetry for the attacker in the two-car run and
//! in free air to `target/diag-p5-straight/{pressure,free}.csv`. No behaviour is changed.
//!
//! Run: `cargo test --release -p sim-core --test diag_p5_straight_limiter -- --ignored --nocapture`

#[path = "phase5_p5_2c/spec.rs"]
mod spec;

use sim_core::{DriverModel, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_track::load_track;
use spec::{CarSpec, ATTACKER, LEAD};
use std::fmt::Write as _;
use std::path::PathBuf;

fn model_of(car: &CarSpec) -> DriverModel {
    DriverModel {
        pace: car.skill.0,
        braking_skill: car.skill.1,
        cornering_skill: car.skill.2,
        error_rate: 0.0,
        aggression: car.aggression,
        overtaking_skill: car.overtaking_skill,
        ..DriverModel::balanced()
    }
}

fn track() -> sim_track::Track {
    load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads")
}

const HEADER: &str =
    "tick,lap,s,t,v,a,vcap,vfree,vused,vplan,thr,brk,gear,rpm,mode,phase,gap,cd,off,conf,lead_v";

fn row(world: &World, id: usize, unw: f64, prev_v: f64, lead: Option<usize>) -> (String, f64) {
    let e = &world.vehicles()[id];
    let st = e.vehicle.state();
    let v = st.forward_speed();
    let drv = world.driver(VehicleId(id)).expect("driver");
    let (vf, vu) = drv.target_speeds();
    let inp = drv.last_input();
    let line = world.racing_line_of(VehicleId(id)).expect("line");
    let vcap = line.speed_profile().v_at(e.coord.s);
    let status = drv.engagement_status();
    let phase = status
        .belief
        .map(|b| format!("{:?}", b.phase))
        .unwrap_or_else(|| "-".into());
    let gap = lead.map_or(f64::NAN, |l| {
        world
            .track()
            .signed_delta_s(e.coord.s, world.vehicles()[l].coord.s)
    });
    let cd = world.aero_wake(VehicleId(id)).map_or(1.0, |w| w.cd_mult);
    let lead_v = lead.map_or(f64::NAN, |l| {
        world.vehicles()[l].vehicle.state().forward_speed()
    });
    let off = drv.plan().offset.is_some();
    let mut s = String::new();
    write!(
        s,
        "{},{},{:.1},{:+.2},{:.3},{:.3},{:.2},{:.2},{:.2},{:.2},{:.3},{:.3},{},{:.0},{:?},{},{:.1},{:.4},{},{:.3},{:.2}",
        world.sim_tick(),
        (unw / world.track().length()).floor() as i64,
        e.coord.s,
        e.coord.t,
        v,
        (v - prev_v) * 60.0,
        vcap,
        vf,
        vu,
        drv.plan().v_target,
        inp.throttle,
        inp.brake,
        st.gear,
        st.engine_rpm,
        drv.intent().mode,
        phase,
        gap,
        cd,
        u8::from(off),
        drv.driver_state().confidence,
        lead_v,
    )
    .unwrap();
    (s, v)
}

#[test]
#[ignore = "diagnostic: writes target/diag-p5-straight/*.csv"]
fn diag_p5_straight_limiter() {
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/diag-p5-straight");
    std::fs::create_dir_all(&out).unwrap();
    let race = Rng::from_seed(spec::RACE_SEED);
    let none2: Vec<Option<sim_core::ControlInput>> = vec![None, None];
    let none1: Vec<Option<sim_core::ControlInput>> = vec![None];

    // --- two-car run (same construction as the fixture) ---
    {
        let mut world = World::new(track());
        world.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
        let sf = world.track().start_finish_s();
        for (i, car) in [&LEAD, &ATTACKER].into_iter().enumerate() {
            let s = world.track().wrap_s(sf + car.s_from_sf_m);
            let t = world.racing_line().unwrap().trajectory().t_at(s);
            world
                .spawn_with_driver(
                    sim_core::variants::variant_params(car.variant),
                    s,
                    t,
                    model_of(car),
                    sim_core::rng::driver_rng(&race, VehicleId(i)),
                )
                .expect("spawn");
        }
        let len = world.track().length();
        let mut unw = ATTACKER.s_from_sf_m;
        let mut prev = world.vehicles()[1].coord.s;
        let mut prev_v = 0.0;
        let mut csv = format!("{HEADER}\n");
        for _ in 0..(spec::DURATION_S * 60.0) as u64 {
            world.step_sim_tick_with_overrides(&none2);
            let e = &world.vehicles()[1];
            unw += world.track().signed_delta_s(prev, e.coord.s);
            prev = e.coord.s;
            let (r, v) = row(&world, 1, unw + len, prev_v, Some(0));
            prev_v = v;
            if world.sim_tick() % 6 == 0 {
                csv.push_str(&r);
                csv.push('\n');
            }
        }
        std::fs::write(out.join("pressure.csv"), csv).unwrap();
    }

    // --- attacker alone (free air) ---
    {
        let car = &ATTACKER;
        let p = sim_core::variants::variant_params(car.variant);
        let mut world = World::new(track());
        world.attach_racing_line(RacingLine::generate(
            world.track(),
            &p,
            RacingLine::DEFAULT_STEP_M,
        ));
        let sf = world.track().start_finish_s();
        let len = world.track().length();
        let s0 = world.track().wrap_s(sf + car.s_from_sf_m);
        let t0 = world.racing_line().unwrap().trajectory().t_at(s0);
        world
            .spawn_with_driver(
                p,
                s0,
                t0,
                model_of(car),
                sim_core::rng::driver_rng(&race, VehicleId(1)),
            )
            .expect("spawn");
        let mut unw = car.s_from_sf_m;
        let mut prev = world.vehicles()[0].coord.s;
        let mut prev_v = 0.0;
        let mut csv = format!("{HEADER}\n");
        for _ in 0..(60 * 400) {
            world.step_sim_tick_with_overrides(&none1);
            let e = &world.vehicles()[0];
            unw += world.track().signed_delta_s(prev, e.coord.s);
            prev = e.coord.s;
            let (r, v) = row(&world, 0, unw + len, prev_v, None);
            prev_v = v;
            if world.sim_tick() % 6 == 0 {
                csv.push_str(&r);
                csv.push('\n');
            }
        }
        std::fs::write(out.join("free.csv"), csv).unwrap();
    }
}
