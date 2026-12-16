//! Frozen native GT3 pedal replay; enabling the existing clutch-state flag
//! on cloned physics cannot modify the actual race or reserve extra throttle.
use sim_core::{TrackGround, VehicleId};
use sim_session::{Pb2Config, RaceSession, StrategyArm};
use sim_track::surface::SurfaceCondition;
use sim_vehicle::{AeroWake, ControlInput, Vehicle, WheelIndex, PHYSICS_DT};

fn step(v: &mut Vehicle, input: &ControlInput, g: &mut TrackGround<'_>, wake: AeroWake) {
    let s = g.track().world_to_track(v.state().position, g.hint()).s;
    g.set_hint(s);
    v.step_with_wake(input, g, &[], wake, PHYSICS_DT);
}

fn raw(v: &Vehicle, w: WheelIndex) -> f64 {
    let s = v.state();
    let radius = v.params().tyre_radius(w);
    let (c, _) = v.wheel_world_transform(w);
    let point = c - s.up() * radius;
    let vx = (s.velocity + s.angular_velocity.cross(point - s.position)).dot(s.forward());
    (s.wheels[w as usize].spin * radius - vx) / vx.abs().max(sim_vehicle::tyre::LOW_SPEED_BLEND)
}

fn main() {
    let mut it = std::env::args().skip(1);
    let wet = it.next().as_deref() == Some("wet");
    let seed = it.next().and_then(|s|s.parse().ok()).unwrap_or(42);
    let condition = if wet { SurfaceCondition::LightRainWithWets } else { SurfaceCondition::Dry };
    let mut config = Pb2Config::app_gt3(true, 5).with_desktop_pits();
    config.surface_condition = condition;
    let mut race = RaceSession::new_with_config(
        include_str!("../../../assets/tracks/aoyama_ring.track.json"),
        include_str!("../../../assets/vehicles/gt_proto_a.spec.json"),
        include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
        seed, StrategyArm::All, &config,
    ).unwrap();
    race.configure_venue_walls(include_str!("../../../assets/tracks/aoyama_ring.venue.json")).unwrap();
    while race.green_tick().is_none() { race.step(1); }
    let ids = [0, 10, 20];
    let mut arms = ids.map(|id| {
        let mut armed = race.world().vehicles()[id].vehicle.clone();
        let baseline = armed.clone();
        armed.prepare_grid_launch(); // flag only, no control or RPM change
        assert_eq!(armed.state().engine_rpm.to_bits(), baseline.state().engine_rpm.to_bits());
        assert_eq!(armed.state().forward_speed().to_bits(), baseline.state().forward_speed().to_bits());
        [baseline, armed]
    });
    let mut negative = [false; 3];
    let mut eq_error = [0f64; 3];
    let mut threshold = [[[None; 4]; 2]; 3];
    let mut triggered = [[None; 3]; 3];
    println!("seed,wet,car,arm,driver_tick,physics_tick,speed_kmh,rpm,th,br,clutch,gear,steer,raw_l,raw_r,slip_l,slip_r,fx_l,fx_r,limit_l,limit_r,load_l,load_r");
    for tick in 1..=450 {
        race.step(1);
        let world = race.world();
        for (i,id) in ids.into_iter().enumerate() {
            let input = world.last_tick_inputs()[id];
            let wake = world.aero_wake(VehicleId(id as u32)).unwrap_or(AeroWake::NEUTRAL);
            let truth = world.vehicles()[id].vehicle.state().forward_speed();
            if input.throttle > 0. && triggered[i][0].is_none() { triggered[i][0] = Some(tick); }
            if input.brake == 0. && triggered[i][1].is_none() { triggered[i][1] = Some(tick); }
            if input.clutch == 0. && input.throttle > 0. && triggered[i][2].is_none() { triggered[i][2] = Some(tick); }
            if input.gear > 1 && !negative[i] {
                let mut stock = world.vehicles()[id].vehicle.clone();
                let mut late = stock.clone();
                late.prepare_grid_launch();
                let mut a = TrackGround::with_condition(world.track(), None, condition);
                let mut b = TrackGround::with_condition(world.track(), None, condition);
                for _ in 0..4 {
                    step(&mut stock, &input, &mut a, wake);
                    step(&mut late, &input, &mut b, wake);
                    assert_eq!(stock.state().forward_speed().to_bits(), late.state().forward_speed().to_bits());
                    assert_eq!(stock.state().engine_rpm.to_bits(), late.state().engine_rpm.to_bits());
                }
                negative[i] = true;
            }
            for (flag,v) in arms[i].iter_mut().enumerate() {
                let mut g = TrackGround::with_condition(world.track(), None, condition);
                for k in 1..=4 {
                    step(v, &input, &mut g, wake);
                    let s = v.state();
                    let speed = s.forward_speed()*3.6;
                    for (j, lim) in [0.1, 30., 50., 100.].into_iter().enumerate() {
                        if speed >= lim && threshold[i][flag][j].is_none() {
                            threshold[i][flag][j] = Some((tick-1)*4+k);
                        }
                    }
                    let l = s.wheels[2]; let r = s.wheels[3];
                    println!("{seed},{wet},{},{flag},{tick},{},{speed:.8},{:.5},{:.8},{:.8},{:.8},{},{:.8},{:.9},{:.9},{:.9},{:.9},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5}",
                        id+1,(tick-1)*4+k,s.engine_rpm,input.throttle,input.brake,input.clutch,input.gear,
                        input.steer,raw(v,WheelIndex::RearLeft),raw(v,WheelIndex::RearRight),l.slip_ratio,r.slip_ratio,
                        l.force_long,r.force_long,l.friction_limit,r.friction_limit,l.load,r.load);
                }
                if flag == 0 && threshold[i][0][3].is_none() {
                    eq_error[i] = eq_error[i].max((v.state().forward_speed()-truth).abs());
                }
            }
        }
    }
    eprintln!("seed={seed} wet={wet} green={} arm=at_green first_th_br0_clutch0_tick={triggered:?}",
        race.green_tick().unwrap());
    eprintln!("ids={ids:?} thresholds_240Hz={threshold:?} late_arm_exact={negative:?} max_native_speed_error_to_100={eq_error:?}");
}
