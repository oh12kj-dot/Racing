//! Read-only input replay on cloned vehicles; never a race steering authorizer.
use sim_core::{TrackGround, VehicleId};
use sim_session::{Pb2Config, RaceSession, StrategyArm};
use sim_track::surface::SurfaceCondition;
use sim_vehicle::{AeroWake, ControlInput, Vehicle, WheelIndex, PHYSICS_DT};

fn step(v: &mut Vehicle, input: &ControlInput, ground: &mut TrackGround<'_>, wake: AeroWake) {
    let s = ground
        .track()
        .world_to_track(v.state().position, ground.hint())
        .s;
    ground.set_hint(s);
    v.step_with_wake(input, ground, &[], wake, PHYSICS_DT);
}

fn slip(v: &Vehicle) -> (f64, f64) {
    let s = v.state();
    [WheelIndex::RearLeft, WheelIndex::RearRight]
        .into_iter()
        .map(|w| {
            let r = v.params().tyre_radius(w);
            let (c, _) = v.wheel_world_transform(w);
            let point = c - s.up() * r;
            let vx = (s.velocity + s.angular_velocity.cross(point - s.position)).dot(s.forward());
            let w = &s.wheels[w as usize];
            (
                (w.spin * r - vx).abs() / vx.abs().max(sim_vehicle::tyre::LOW_SPEED_BLEND),
                w.slip_ratio.abs(),
            )
        })
        .fold((0.0_f64, 0.0_f64), |(a, b), (x, y)| (a.max(x), b.max(y)))
}

// Reconstruct the built-in longitudinal tyre curve's own peak; no extra
// grip/torque at the solver. Margin is the documented conservative reserve.
fn peak(v: &Vehicle) -> f64 {
    (std::f64::consts::FRAC_PI_2 / v.params().tyre.cx).tan() / v.params().tyre.bx
}

fn choose(
    v: &Vehicle,
    input: ControlInput,
    ground: &mut TrackGround<'_>,
    wake: AeroWake,
) -> ControlInput {
    if input.brake > 0.0
        || input.throttle <= 0.0
        || input.clutch <= 0.0
        || input.gear != 1
        || v.state().gear != 1
        || !v.state().wheels[2..].iter().all(|w| w.grounded)
    {
        return input;
    }
    let peak = peak(v);
    let (raw, relaxed) = slip(v);
    if raw >= peak || relaxed >= peak {
        return input;
    }
    let limit = input.throttle + (1.0 - input.throttle) * input.clutch;
    let test = |command: ControlInput, ground: &mut TrackGround<'_>| {
        let mut trial = v.clone();
        // Two real solver ticks. The second forecasts the lower admissible
        // clutch opening from the model's own speed law, not a frame jump.
        for k in 0..2 {
            let mut p = command;
            if k == 1 {
                p.clutch = p
                    .clutch
                    .min(0.6 * (1.0 - trial.state().forward_speed().max(0.0) / 3.0).max(0.0));
            }
            step(&mut trial, &p, ground, wake);
            let (raw, relaxed) = slip(&trial);
            if raw >= peak
                || relaxed >= peak
                || trial.state().recovered_steps != v.state().recovered_steps
            {
                return None;
            }
        }
        Some(trial.state().forward_speed())
    };
    let h = ground.hint();
    let base = test(input, ground);
    if let Some(base) = base {
        let mut lo = input.throttle;
        let mut hi = limit;
        for j in 0..4 {
            let p = if j == 0 { hi } else { 0.5 * (lo + hi) };
            let trial = ControlInput {
                throttle: p,
                ..input
            };
            if test(trial, ground).is_some_and(|v| v >= base) {
                lo = p;
                if p == hi {
                    break;
                }
            } else {
                hi = p;
            }
            if lo == hi {
                break;
            }
        }
        if let Some(h) = h {
            ground.set_hint(h);
        }
        return ControlInput {
            throttle: lo,
            ..input
        };
    }
    input
}

fn main() {
    let wet = std::env::args().any(|a| a == "wet");
    let condition = if wet {
        SurfaceCondition::LightRainWithWets
    } else {
        SurfaceCondition::Dry
    };
    let mut config = Pb2Config::app_gt3(true, 5).with_desktop_pits();
    config.surface_condition = condition;
    let mut race = RaceSession::new_with_config(
        include_str!("../../../assets/tracks/aoyama_ring.track.json"),
        include_str!("../../../assets/vehicles/gt_proto_a.spec.json"),
        include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
        42,
        StrategyArm::All,
        &config,
    )
    .unwrap();
    race.configure_venue_walls(include_str!(
        "../../../assets/tracks/aoyama_ring.venue.json"
    ))
    .unwrap();
    while race.green_tick().is_none() {
        race.step(1);
    }
    let car = race.world().vehicles()[0].vehicle.clone();
    let mut arms = [car.clone(), car.clone(), car.clone(), car];
    let mut threshold = [[None; 3]; 4];
    let mut high_slip = [0; 4];
    let mut extra_frames = 0;
    let mut baseline_error = 0.0_f64;
    println!(
        "arm,tick,speed,rpm,clutch,req,base_throttle,brake,relaxed,raw,tyre_peak,rear_fx,condition"
    );
    for tick in 1..=540 {
        race.step(1);
        let world = race.world();
        let stock = world.last_tick_inputs()[0];
        let truth = world.vehicles()[0].vehicle.state().forward_speed();
        let wake = world.aero_wake(VehicleId(0)).unwrap_or(AeroWake::NEUTRAL);
        for (i, arm) in arms.iter_mut().enumerate() {
            let mut ground = TrackGround::with_condition(world.track(), None, condition);
            let mut ratio = 0.0_f64;
            let mut raw_peak = 0.0_f64;
            for _ in 0..4 {
                let p = match i {
                    1 if stock.brake == 0.0 && stock.throttle > 0.0 && truth * 3.6 < 20.0 => {
                        ControlInput {
                            throttle: 1.0,
                            ..stock
                        }
                    }
                    2 if stock.brake == 0.0 && stock.throttle > 0.0 && truth * 3.6 >= 20.0 => {
                        ControlInput {
                            throttle: 1.0,
                            ..stock
                        }
                    }
                    3 if world
                        .driver(VehicleId(0))
                        .unwrap()
                        .pedal_restrictions()
                        .throttle
                        == sim_driver::PedalRestriction::TractionLimit =>
                    {
                        choose(arm, stock, &mut ground, wake)
                    }
                    _ => stock,
                };
                ratio = ratio.max(p.throttle);
                extra_frames += u32::from(i == 3 && p.throttle > stock.throttle);
                step(arm, &p, &mut ground, wake);
                raw_peak = raw_peak.max(slip(arm).0);
            }
            let speed = arm.state().forward_speed();
            if i == 0 && truth < 100.0 / 3.6 {
                baseline_error = baseline_error.max((truth - speed).abs());
            }
            if speed < 100.0 / 3.6 && raw_peak > peak(arm) {
                high_slip[i] += 1;
            }
            for (j, km) in [20.0, 50.0, 100.0].into_iter().enumerate() {
                if speed * 3.6 >= km && threshold[i][j].is_none() {
                    threshold[i][j] = Some(tick as f64 / 60.0);
                }
            }
            let tyre = arm.state().wheels[2..]
                .iter()
                .map(|w| w.force_long)
                .sum::<f64>();
            println!("{i},{tick},{:.6},{:.2},{:.6},{ratio:.6},{:.6},{:.6},{:.6},{raw_peak:.6},{:.6},{tyre:.2},{condition:?}",
                speed*3.6,arm.state().engine_rpm,stock.clutch,stock.throttle,stock.brake,slip(arm).1,peak(arm));
        }
    }
    eprintln!("{condition:?} thresholds={threshold:?} slip_frames={high_slip:?} certified_physics_steps={extra_frames} ref_error_mps={baseline_error:.9}");
}
