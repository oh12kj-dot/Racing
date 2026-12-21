use sim_core::{RacingLine,World};
use sim_driver::{BlueFlagSignal,DriverModel,PitInstruction};
use sim_math::Rng;
use sim_vehicle::{ControlInput,VehicleParams};
use sim_session::Pb2Config;
fn main()->Result<(),Box<dyn std::error::Error>>{
 std::thread::Builder::new().stack_size(32*1024*1024).spawn(||fixture().map_err(|e|e.to_string()))?.join().expect("fixture thread panicked").map_err(Into::into)
}
fn fixture()->Result<(),Box<dyn std::error::Error>>{
 let assets=std::env::args().nth(1).expect("assets");
 let load=|n:&str|std::fs::read_to_string(std::path::Path::new(&assets).join(n));
 let def=sim_track::track_from_json_str(&load("tracks/aoyama_ring.track.json")?)?;
 let pit:sim_track::PitLaneDef=sim_track::PitLaneDef::from_json_str(&load("tracks/aoyama_ring.pit.json")?)?;
 let spec=VehicleParams::from_json_str(&load("vehicles/formula_x.spec.json")?)?;
 for kind in ["pressure","blue","pit_flag"]{
  let mut w=World::new(sim_track::Track::build(&def).map_err(|e|format!("{e:?}"))?);
  w.enable_overtaking_foundation();
  let line=RacingLine::generate(w.track(),&spec,RacingLine::DEFAULT_STEP_M);
  w.attach_racing_line(line);
  Pb2Config::app(false,5).apply_world_settings(&mut w);
  w.set_start_lanes(false);
  w.set_traffic_avoidance_enabled(true);
  if kind=="pit_flag"{w.enable_pit_lane(pit,&[spec.clone()]);}
  let (s,ds,v,vp)=match kind{
   "pressure"=>(640.,16.,57.,48.),
   "blue"=>(640.,-38.,40.,56.),
   _=>(pit.entry_start_s-160.,24.,47.,43.),
  };
  let a=w.spawn_with_driver_rolling_heading(spec.clone(),s,0.,DriverModel::balanced(),Rng::from_seed(88579),v,0.)?;
  let b=w.spawn_with_driver_rolling_heading(spec.clone(),s+ds,0.,DriverModel::balanced(),Rng::from_seed(912387),vp,0.)?;
  let mut states=std::collections::BTreeSet::new();
  for tick in 0..600 {
   if kind=="blue" && (90..250).contains(&tick){
    w.set_blue_flags(&[Some(BlueFlagSignal{passer:1,episode:1,issue_tick:90,valid_tick:w.sim_tick()}),None]).unwrap();
   } else {w.set_blue_flags(&[None,None]).unwrap();}
   if kind=="pit_flag" {
    w.set_pit_call(a, Some(PitInstruction{box_s:pit.box_first_s,box_offset_m:pit.box_t,released:false}));
    w.set_track_hazards(&[false,(260..410).contains(&tick)]);
   }
   let cmd=(kind=="pressure" && tick<360).then_some(ControlInput{throttle:0.20,gear:5,..Default::default()});
   w.step_sim_tick_with_commands(&[None,cmd]);
   for id in [a,b] {
    let d=w.driver(id).unwrap();
    let c=&w.vehicles()[id.0];
    let p=d.plan(); let u=w.last_tick_inputs()[id.0];
    let f=d.blue_flag_status(); let e=d.engagement_status();
    let bits=[c.coord.s,c.coord.t,c.vehicle.state().forward_speed(),p.t_target,p.v_target,p.safe_v,u.throttle,u.brake,u.steer,u.clutch].map(f64::to_bits);
    states.insert(format!("{:?}/{:?}/{:?}/{:?}/{:?}",d.intent().mode,d.pit_phase(),f.yielding.state,e.belief.map(|b|b.phase),d.target_restriction()));
    println!("{kind},{tick},{},{bits:?},{:?},{f:?},{e:?},{:?},{:?},{:?},{:?}",id.0,d.intent(),d.pit_phase(),d.eye_status(),d.pedal_restrictions(),d.lane_debug());
   }
  }
  eprintln!("{kind}: {states:?}");
 }
 Ok(())
}
