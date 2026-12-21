// Audit only: all stock vehicle code remains unchanged.
use sim_core::{ConsumablesConfig, DriverModel, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_session::Pb2Config;
use sim_vehicle::WheelIndex;
const TRACK:&str=include_str!("../../../assets/tracks/aoyama_ring.track.json");
const VENUE:&str=include_str!("../../../assets/tracks/aoyama_ring.venue.json");
fn trace(wet:bool, preview:bool, timing:bool){
 let mut cfg=Pb2Config::app_gt3(true,5);
 if wet {cfg.surface_condition=sim_track::surface::SurfaceCondition::LightRainWithWets;}
 let car=sim_core::variants::expanded_spectator_gt3_params(3);
 let track=sim_track::Track::build(&sim_track::track_from_json_str(TRACK).unwrap()).unwrap();
 let mut w=World::with_surface_condition(track,cfg.surface_condition);
 w.enable_overtaking_foundation();
 w.attach_spectator_gt3_lines(std::slice::from_ref(&car),RacingLine::DEFAULT_STEP_M).unwrap();
 cfg.apply_world_settings(&mut w);
 w.set_consumables(Some(if wet{ConsumablesConfig::race_rain()}else{ConsumablesConfig::race_default()}));
 w.set_start_lanes(true);
 let s=384.;
 let t=w.racing_line().unwrap().trajectory().t_at(s);
 let mut driver=DriverModel::balanced();driver.error_rate=0.;
 w.spawn_with_driver(car,s,t,driver,sim_core::rng::driver_rng(&Rng::from_seed(3),VehicleId(0))).unwrap();
 w.configure_venue_walls(Some(VENUE)).unwrap();
 if preview {w.enable_stationary_launch_preview(VehicleId(0));}
 let start=std::time::Instant::now();
 for _ in 0..61 {
  if timing {w.step_sim_tick();continue;}
  w.step_sim_tick_observed(|tick, _, cars, _| {
    let vehicle=&cars[0].vehicle;
    let s=vehicle.state();
    let p=vehicle.params();
    let u=s.last_input;
    let f=|i:usize| {
       let q=&s.wheels[i]; let g=vehicle.last_wheel_ground(if i==2{WheelIndex::RearLeft}else{WheelIndex::RearRight});
       [q.spin,q.slip_ratio,q.force_long,q.force_lat,q.load,q.friction_limit,q.grip_usage,g.map_or(0.,|g|g.rolling_resistance),g.map_or(0.,|g|g.grip)]
    };
    println!("TRACE,{wet},{tick},{:.17},{:.17},{},{:.17},{:.17},{:.17},{:.17},{:.17},{:.17},{:?},{:?}",
      s.forward_speed(),s.engine_rpm,s.gear,u.throttle,u.brake,u.clutch,s.consumables.and_then(|c|c.fuel_kg).unwrap_or(-1.),
      vehicle.contact_power_loss(),p.tyre.rear.radius,f(2),f(3));
  });
 }
 let elapsed=start.elapsed();
 let mut t20=61;
 while w.vehicles()[0].vehicle.state().forward_speed()*3.6<20. && t20<250 { w.step_sim_tick(); t20+=1; }
 eprintln!("mesa,{wet},{preview},t20 {:.4}s first-second elapsed {:.6}s",t20 as f64/60.,elapsed.as_secs_f64());
}
fn main(){
 let args:Vec<_>=std::env::args().collect();
 if args.iter().any(|s|s=="timing") {
    for order in 0..6 {
     for wet in [false,true]{
      for boo in [order%2==0, order%2!=0] { trace(wet,boo,true); }
     }
    }
 } else {
    let peek=args.iter().any(|s|s=="preview");
    trace(false,peek,false);trace(true,peek,false);
 }
}

