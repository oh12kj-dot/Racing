//! Isolated matched-control GT3 first-upshift counterfactual. Unchanged native World.
use sim_core::{TrackGround, VehicleId, PHYSICS_DT};
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
use sim_vehicle::{AeroWake, Vehicle, WheelIndex};
use std::path::Path;

fn race(mode: &str, seed: u64, assets: &Path) -> Result<RaceSession, Box<dyn std::error::Error>> {
    let (mut config, spec, arm) = match mode {
        "F5" | "F8" => (
            Pb2Config::app(false, mode[1..].parse()?),
            "formula_x",
            StrategyArm::All,
        ),
        "G5" | "G8" | "W5" | "W8" => (
            Pb2Config::app_gt3(true, mode[1..].parse()?),
            "gt_proto_a",
            StrategyArm::All,
        ),
        "R5" => (Pb2Config::app_road(), "road_supra", StrategyArm::None),
        _ => return Err("Expected F5, F8, G5, G8, W5, W8, or R5".into()),
    };
    if mode.starts_with('W') {
        config.surface_condition = sim_track::surface::SurfaceCondition::LightRainWithWets;
    }
    let read = |path: &str| std::fs::read_to_string(assets.join(path));
    let mut session = RaceSession::new_with_config(
        &read("tracks/aoyama_ring.track.json")?,
        &read(&format!("vehicles/{spec}.spec.json"))?,
        &read("tracks/aoyama_ring.pit.json")?,
        seed,
        arm,
        &config.with_desktop_pits(),
    )?;
    session.configure_venue_walls(&read("tracks/aoyama_ring.venue.json")?)?;
    Ok(session)
}

fn raw(v: &Vehicle, w: WheelIndex) -> f64 {
    let s = v.state();
    let radius = v.params().tyre_radius(w);
    let point = v.wheel_world_transform(w).0 - s.up() * radius;
    let ground = (s.velocity + s.angular_velocity.cross(point - s.position)).dot(s.forward());
    (s.wheels[w as usize].spin * radius - ground)
        / ground.abs().max(sim_vehicle::tyre::LOW_SPEED_BLEND)
}
fn step(
    v: &mut Vehicle,
    input: &sim_vehicle::ControlInput,
    ground: &mut TrackGround<'_>,
    wake: AeroWake,
) {
    let s = ground
        .track()
        .world_to_track(v.state().position, ground.hint())
        .s;
    ground.set_hint(s);
    v.step_with_wake(input, ground, &[], wake, PHYSICS_DT);
}
fn wheel_envelope(v: &Vehicle) -> bool {
    let p = v.params();
    let peak = (std::f64::consts::FRAC_PI_2 / p.tyre.cx).tan() / p.tyre.bx;
    [WheelIndex::RearLeft, WheelIndex::RearRight]
        .into_iter()
        .all(|w| {
            let s = &v.state().wheels[w as usize];
            s.grounded
                && raw(v, w).abs() <= peak
                && s.slip_ratio.abs() <= peak
                && s.grip_usage < 1.0
        })
}
struct Case {
    start: u64,
    arms: [Vehicle; 2],
    speeds: [Option<u64>; 2],
    eq: f64,
    advanced: u32,
    stock_caught_up: bool,
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = std::env::args().collect();
    let mode = a.get(1).map_or("G5", String::as_str);
    let seed = a.get(2).map_or(Ok(42), |s| s.parse())?;
    let assets = Path::new(a.get(3).map_or("assets", String::as_str));
    let surface = if mode.starts_with('W') {
        sim_track::surface::SurfaceCondition::LightRainWithWets
    } else {
        sim_track::surface::SurfaceCondition::Dry
    };
    let mut race = race(mode, seed, assets)?;
    while race.green_tick().is_none() {
        race.step(1);
    }
    let mut cases: [Option<Case>; CARS] = std::array::from_fn(|_| None);
    let mut onethou = [None; CARS];
    let mut phase = [1; CARS];
    let mut metadata = [[0u64; 5]; CARS];
    println!("seed,mode,id,tick,sub,arm,start,command,actual,timer,limiter,rpm,shaft,v,th,br,clutch,steer,raw_l,raw_r,relax_l,relax_r,fx_l,fx_r");
    for t in 1..=720u64 {
        let before = race.world();
        for id in 0..CARS {
            let v = &before.vehicles()[id].vehicle;
            let s = v.state();
            let old = before.last_tick_inputs()[id];
            if s.gear > 1 {
                phase[id] = 3;
            }
            let shift_rpm = 0.95 * v.params().engine.limiter_rpm;
            let traction = wheel_envelope(v);
            let getting_through_corner = old.steer.abs() > 0.05
                || before
                    .track()
                    .frame_at(before.vehicles()[id].coord.s)
                    .curvature
                    .abs()
                    > 0.001;
            let possible = s.gear == 1
                && old.gear == 1
                && old.clutch == 0.0
                && old.brake == 0.0
                && old.throttle > 0.0
                && traction
                && !getting_through_corner;
            if phase[id] == 1 && s.gear == 1 && s.engine_rpm >= shift_rpm && !possible {
                metadata[id][0] += u64::from(old.clutch != 0.0);
                metadata[id][1] += u64::from(old.brake != 0.0);
                metadata[id][2] += u64::from(old.throttle <= 0.0);
                metadata[id][3] += u64::from(!traction);
                metadata[id][4] += u64::from(getting_through_corner);
            }
            if possible && s.engine_rpm >= shift_rpm && cases[id].is_none() && phase[id] == 1 {
                cases[id] = Some(Case {
                    start: t,
                    arms: [v.clone(), v.clone()],
                    speeds: [None; 2],
                    eq: 0.0,
                    advanced: 0,
                    stock_caught_up: false,
                });
                phase[id] = 2;
            }
        }
        race.step(1);
        let world = race.world();
        for id in 0..CARS {
            let v = &world.vehicles()[id].vehicle;
            let plan = world.last_tick_inputs()[id];
            let truth = v.state();
            if onethou[id].is_none() && truth.forward_speed() * 3.6 >= 100.0 {
                onethou[id] = Some(t);
            }
            let Some(m) = cases[id].as_mut() else {
                continue;
            };
            if t > m.start + 180 {
                continue;
            }
            // Only eligible first 1->2 command. Stock later shifts are exactly
            // replayed: once stock first requests 2, never rewrite its command again.
            if plan.gear != 1 {
                m.stock_caught_up = true;
            }
            let shift_now = t == m.start
                && plan.gear == 1
                && plan.clutch == 0.
                && plan.brake == 0.
                && plan.throttle > 0.;
            let mut test = plan;
            if shift_now || (m.advanced > 0 && !m.stock_caught_up) {
                test.gear = 2;
                m.advanced += 1;
            }
            let wake = world.aero_wake(VehicleId(id)).unwrap_or(AeroWake::NEUTRAL);
            for (arm, (car, input)) in m.arms.iter_mut().zip([plan, test]).enumerate() {
                let mut g = TrackGround::with_condition(world.track(), None, surface);
                for j in 1..=4 {
                    step(car, &input, &mut g, wake);
                    let q = car.state();
                    let speed = q.forward_speed() * 3.6;
                    if speed >= 100. && m.speeds[arm].is_none() {
                        m.speeds[arm] = Some((t - 1) * 4 + j);
                    }
                    let (timer, limiter, shaft) = car.gear_bench_data();
                    let l = &q.wheels[WheelIndex::RearLeft as usize];
                    let r = &q.wheels[WheelIndex::RearRight as usize];
                    println!("{seed},{mode},{},{t},{j},{arm},{},{},{},{timer:.8},{limiter},{:.4},{shaft:.4},{speed:.8},{:.8},{:.8},{:.8},{:.8},{:.7},{:.7},{:.7},{:.7},{:.5},{:.5}",
                        id+1,m.start,input.gear,q.gear,q.engine_rpm,input.throttle,input.brake,input.clutch,
                        input.steer,raw(car,WheelIndex::RearLeft),raw(car,WheelIndex::RearRight),
                        l.slip_ratio,r.slip_ratio,l.force_long,r.force_long);
                }
                if arm == 0 {
                    m.eq =
                        m.eq.max((car.state().forward_speed() - truth.forward_speed()).abs());
                }
            }
        }
    }
    for (i, m) in cases.into_iter().enumerate() {
        if let Some(m) = m {
            eprintln!("case {} start={} 1_to_2_adv_count={} t100_sub={:?} stock_speed_error_ms={:.6} blocked={:?} real_t100={:?}",
            i+1,m.start,m.advanced,m.speeds,m.eq,metadata[i],onethou[i]);
        } else {
            eprintln!(
                "case {} no qualifying window, blocked={:?}, real_t100={:?}",
                i + 1,
                metadata[i],
                onethou[i]
            );
        }
    }
    Ok(())
}
