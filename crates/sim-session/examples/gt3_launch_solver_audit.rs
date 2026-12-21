//! Diagnostic clamped replay, not an AI controller. Vehicle clones have identical
//! native state at green, no other cars or driver decisions. Use the record
//! from the reference pole command as a fixed input trace.
use sim_core::{TrackGround, VehicleId};
use sim_session::{Pb2Config, RaceSession, StrategyArm};
use sim_track::surface::SurfaceCondition;
use sim_vehicle::{AeroWake, Vehicle, PHYSICS_DT};
use std::env;

const T: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const V: &str = include_str!("../../../assets/tracks/aoyama_ring.venue.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");

struct Arm {
    name: &'static str,
    car: Vehicle,
    thresholds: [Option<f64>; 3],
    prev: f64,
}

fn main() {
    let wet = env::args().any(|a| a == "wet");
    let mut c = Pb2Config::app_gt3(true, 5).with_desktop_pits();
    if wet { c.surface_condition = SurfaceCondition::LightRainWithWets; }
    let mut r = RaceSession::new_with_config(T, SPEC, PIT, 42, StrategyArm::All, &c).unwrap();
    r.configure_venue_walls(V).unwrap();
    while r.green_tick().is_none() { r.step(1); }
    let pole = &r.world().vehicles()[0].vehicle;
    let mut arms = ["stock_commands", "full_before_20", "full_after_20"].map(|name|
        Arm { name, car: pole.clone(), thresholds: [None; 3], prev: 0.0 });
    eprintln!("GT3 {:?} {}, gear-ratios {:?}", c.surface_condition, pole.params().name, pole.params().drivetrain.gear_ratios);
    println!("arm,frame,speed,rpm,gear,brake,clutch,throttle,stock_dem,stock_br,accel_force,reverse_force,slip,tyre_load,tyre_limit,nominal_engine_torque,vehicle_gear,pole_speed,th_restr,b_restr,copied_wake");
    let mut max_stock_delta: f64 = 0.0;
    for tick in 1..=660 {
        r.step(1);
        let world = r.world();
        let reference = world.last_tick_inputs()[0];
        let wake = world.aero_wake(VehicleId(0)).unwrap_or(AeroWake::NEUTRAL);
        let mut ground = TrackGround::with_condition(world.track(), None, c.surface_condition);
        let truth = world.vehicles()[0].vehicle.state();
        let actual = truth.forward_speed() * 3.6;
        let driver = world.driver(VehicleId(0)).unwrap();
        for a in &mut arms {
            let prev = a.car.state().forward_speed() * 3.6;
            let mut cmd = reference;
            if cmd.brake < 0.0001 && cmd.throttle > 0.0
                && ((a.name == "full_before_20" && actual < 20.0)
                    || (a.name == "full_after_20" && actual >= 20.0))
            { cmd.throttle = 1.0; }
            for _ in 0..4 {
                let s = ground.track().world_to_track(a.car.state().position, ground.hint()).s;
                ground.set_hint(s);
                a.car.step_with_wake(&cmd, &ground, &[], wake, PHYSICS_DT);
            }
            let st = a.car.state();
            let vs = st.forward_speed() * 3.6;
            for (j, threshold) in [20.0, 50.0, 100.0].into_iter().enumerate() {
                if vs >= threshold && a.thresholds[j].is_none() {
                    let frac = (threshold - prev) / (vs - prev).max(1.0e-9);
                    a.thresholds[j] = Some((tick as f64 - 1.0 + frac) / 60.0);
                }
            }
            let rear = &st.wheels[2..];
            let pos = rear.iter().map(|w| w.force_long.max(0.0)).sum::<f64>();
            let neg = rear.iter().map(|w| w.force_long.min(0.0)).sum::<f64>();
            let slip = rear.iter().map(|w| w.slip_ratio).fold(0.0_f64,f64::max);
            let load = rear.iter().map(|w| w.load).sum::<f64>();
            let lim = rear.iter().map(|w| w.friction_limit).sum::<f64>();
            let torque = sim_vehicle::powertrain::torque_at_rpm(&a.car.params().engine.torque_curve, st.engine_rpm);
            println!("{},{},{:.5},{:.1},{},{:.5},{:.5},{:.5},{:.5},{:.5},{:.2},{:.2},{:.5},{:.2},{:.2},{:.2},{},{:.5},{:?},{:?},{:?}",
                a.name,tick,vs,st.engine_rpm,cmd.gear,cmd.brake,cmd.clutch,cmd.throttle,reference.throttle,
                reference.brake,pos,neg,slip,load,lim,torque,st.gear,actual,driver.pedal_restrictions().throttle,
                driver.pedal_restrictions().brake,wake);
            if a.name=="stock_commands" && actual <= 100.0 { max_stock_delta = max_stock_delta.max((actual-vs).abs()); }
            a.prev = vs;
        }
    }
    for a in &arms { eprintln!("{} {:?}",a.name,a.thresholds); }
    eprintln!("max_stock_pole_delta_kmh={max_stock_delta:.5}");
}
