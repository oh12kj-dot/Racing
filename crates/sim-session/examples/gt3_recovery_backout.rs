use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm};
use sim_vehicle::ControlInput;
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let seed: u64 = args.next().ok_or("seed")?.parse()?;
    let ego: usize = args.next().ok_or("zero-based car")?.parse()?;
    let tick: u64 = args.next().ok_or("tick")?.parse()?;
    let expected_s: f64 = args.next().ok_or("s")?.parse()?;
    let expected_t: f64 = args.next().ok_or("t")?.parse()?;
    let direction: i8 = args.next().unwrap_or("-1".into()).parse()?;
    let power: f64 = args.next().unwrap_or("0.40".into()).parse()?;
    let turn: f64 = args.next().unwrap_or("0".into()).parse()?;
    let load = |f: &str| std::fs::read_to_string(Path::new("assets").join(f));
    let cfg = Pb2Config {
        spectator_gt3: true, spectator_gt3_expanded: true,
        follow_gap_dr: true, follow_gap_geom: true, ..Pb2Config::app(true, 5)
    };
    let mut race = RaceSession::new_with_config(
        &load("tracks/aoyama_ring.track.json")?, &load("vehicles/gt_proto_a.spec.json")?,
        &load("tracks/aoyama_ring.pit.json")?, seed, StrategyArm::All, &cfg,
    )?;
    race.configure_venue_walls(&load("tracks/aoyama_ring.venue.json")?)?;
    for _ in 0..tick { race.step(1); }
    let mut world = race.into_diagnostic_world();
    let e = &world.vehicles()[ego];
    assert!((e.coord.s-expected_s).abs() < 0.12 && (e.coord.t-expected_t).abs() < 0.06,
        "Warm pose mismatch: {:?}",e.coord);
    let state = e.vehicle.state();
    assert!(state.forward_speed().abs() < 0.10, "Not a stationary stall");
    let initial = state.position;
    let forward = state.forward();
    let mut rollback: f64 = 0.;
    let mut forward_progress: f64 = 0.;
    let mut pulse_seconds: f64 = 0.0;
    let mut blocked = false;
    for i in 0..(60*18) {
        let mut inputs = [None;24];
        let e = &world.vehicles()[ego];
        let state = e.vehicle.state();
        let frame = world.track().frame_at(e.coord.s);
        let outside = (e.coord.t-frame.width_left).max(-frame.width_right-e.coord.t);
        let free = world.vehicles().iter().enumerate().all(|(j,o)|
            ego==j || (o.vehicle.state().position-state.position).length()>20.0);
                let yaw=state.forward().dot(frame.lateral).atan2(state.forward().dot(frame.tangent));
        let support=e.vehicle.params().dimensions.width*0.5*yaw.cos().abs()
            +e.vehicle.params().dimensions.length*0.5*yaw.sin().abs();
        let safety=free && if turn!=0.0 {
            outside>support+0.65 && yaw.sin().abs()>0.12
        } else {outside>3.0};
        // Let the normal, powered crawl run for one second before overriding.
        if i >= 60 && i < 60*(if direction==1 {10} else if turn!=0.0 {13} else {5}) && direction!=0 && !blocked && safety {
            let speed=state.forward_speed().abs();
            let brake = if direction<0 && speed>1.2 { 0.35 } else { 0.0 };
            let old=world.last_tick_inputs()[ego];
            let slip=state.wheels[2].slip_ratio.abs().max(state.wheels[3].slip_ratio.abs());
            let ramp = if direction==1 {
                let t=(i-60) as f64 / 60.;
                let rise=(0.32_f64 + t*0.0667).min(power);
                rise - (rise-0.32).max(0.) * (speed/0.8).max(slip/0.30).clamp(0.,1.)
            } else {power};
            inputs[ego]=Some(ControlInput {
                gear:direction, steer:if direction==1 { old.steer } else {turn.clamp(-0.85,0.85)}, clutch:0.0,
                throttle: if brake>0.0 {0.0} else {ramp}, brake,
                ..ControlInput::default()
            });
            pulse_seconds += 1. / 60.;
        } else if i>=60 && !safety {
            blocked = true;
        }
        if i%30==0 {
            let u=world.last_tick_inputs()[ego];
            let yaw = state.forward().dot(frame.lateral).atan2(state.forward().dot(frame.tangent));
            println!("t={:.2} s={:.3} lat={:.3} outside={:.3} yaw={:.3} v={:.4} applied={}/{:.3}/{:.3} rpm={:.0} slip={:.3},{:.3} long={:.0},{:.0},{:.0},{:.0} impact={:.0}",
                i as f64/60.,e.coord.s,e.coord.t,outside,yaw,state.forward_speed(),
                u.gear,u.throttle,u.brake,state.engine_rpm,state.wheels[2].slip_ratio,
                state.wheels[3].slip_ratio,state.wheels[0].force_long,state.wheels[1].force_long,
                state.wheels[2].force_long,state.wheels[3].force_long,
                world.diagnostic_car_contact_force(VehicleId(ego)).unwrap());
        }
        rollback=rollback.max(-(state.position-initial).dot(forward));
        forward_progress=forward_progress.max((state.position-initial).dot(forward));
        world.step_sim_tick_with_commands(&inputs);
    }
    println!("max projected rollback={rollback:.3} m, forward={forward_progress:.3} m, pulse={pulse_seconds:.2} s, abort={blocked}");
    Ok(())
}
