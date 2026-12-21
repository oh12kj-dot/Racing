use sim_core::{ConsumablesConfig, DriverModel, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_session::{Pb2Config, RaceSession, StrategyArm};
use std::io::{Write,BufWriter};
use std::fs::File;
const TRACK:&str=include_str!("../../../assets/tracks/aoyama_ring.track.json");
const VENUE:&str=include_str!("../../../assets/tracks/aoyama_ring.venue.json");
const PIT:&str=include_str!("../../../assets/tracks/aoyama_ring.pit.json");
const FORMULA:&str=include_str!("../../../assets/vehicles/formula_x.spec.json");
const GT3:&str=include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
fn file(tag:&str)->BufWriter<File>{
 let mut f=BufWriter::new(File::create(format!("target/{}_{tag}.csv",std::env::args().nth(1).unwrap())).unwrap());
 writeln!(f,"frame,car,kmh,s,t,rpm,gear,throttle,brake,clutch,applied_th,applied_br,applied_cl,th_src,br_src,target,target_src,driver_mode,reaction,kappa,spin,contact,out,heading,bodyout,lead,gap,brkavoid,rear_long_n,rear_side_n,rear_available_n,rear_peak_n,rear_grip_use,vehicle_th,vehicle_br,launch_clear").unwrap();
 f
}
fn record(w:&World,frame:u64,f:&mut BufWriter<File>){
 for(i,c)in w.vehicles().iter().enumerate(){
  let d=w.driver(VehicleId(i)).unwrap();
  let p=d.last_input();let q=w.last_tick_inputs()[i];
  let v=c.vehicle.state();
  writeln!(f,"{frame},{},{},{},{},{},{},{},{},{},{},{},{},{:?},{:?},{},{:?},{:?},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",i+1,v.forward_speed()*3.6,c.coord.s,c.coord.t,v.engine_rpm,q.gear,p.throttle,p.brake,p.clutch,q.throttle,q.brake,q.clutch,d.pedal_restrictions().throttle,d.pedal_restrictions().brake,d.plan().v_target*3.6,d.target_restriction(),d.intent().mode,d.model().reaction_time,
 v.wheels[2].slip_ratio.max(v.wheels[3].slip_ratio),
 v.wheels[2].spin.max(v.wheels[3].spin)*c.vehicle.params().tyre.rear.radius,
 w.diagnostic_car_contact_force(VehicleId(i)).unwrap(),
 {let(lo,hi)=w.racing_line().unwrap().corridor().white_bounds(c.coord.s);(lo-c.coord.t).max(c.coord.t-hi)},
 {let fw=v.forward();let f=w.track().frame_at(c.coord.s);(fw.x*f.tangent.z-fw.z*f.tangent.x).atan2(fw.x*f.tangent.x+fw.z*f.tangent.z)},
 body_out(w,i),d.safe_bound().1.unwrap_or(999),d.gap_speeds().0,d.avoid_gap_speed().unwrap_or(-1.),
 v.wheels[2..].iter().map(|a|a.force_long).sum::<f64>(),
 v.wheels[2..].iter().map(|a|a.force_lat).sum::<f64>(),
 v.wheels[2..].iter().map(|a|(a.friction_limit*a.friction_limit-a.force_lat*a.force_lat).max(0.).sqrt()).sum::<f64>(),
 v.wheels[2..].iter().map(|a|a.friction_limit).sum::<f64>(),
 v.wheels[2].grip_usage.max(v.wheels[3].grip_usage), v.last_input.throttle, v.last_input.brake, d.standing_launch_clearance()
 ).unwrap();
 }
}
fn body_out(w:&World,i:usize)->f64 {
 let e=&w.vehicles()[i]; let p=e.vehicle.params(); let v=e.vehicle.state();
 let mut maxc=-999.0_f64;
 let d=&p.dimensions;
 for x in [d.wheelbase*(1.-p.mass.distribution_front)+d.front_overhang,-d.wheelbase*p.mass.distribution_front-d.rear_overhang] {
  for y in [0.5*d.width,-0.5*d.width] {
   let c=w.track().world_to_track(v.position+v.forward()*x+v.right()*y,Some(e.coord.s));
   let(lo,hi)=w.racing_line().unwrap().corridor().white_bounds(c.s);
   maxc=maxc.max(lo-c.t).max(c.t-hi);
  }
 }
 maxc
}
fn grid(spec:&str,cfg:Pb2Config,tag:&str,seed:u64,sec:u64,road:bool){
 let mut f=file(tag);
 let mut r=RaceSession::new_with_config(TRACK,spec,PIT,seed,if road{StrategyArm::None}else{StrategyArm::All},&cfg.with_desktop_pits()).unwrap();
 r.configure_venue_walls(VENUE).unwrap();
 let mut late=file(&format!("late-{tag}"));
 let mut seen=[false;24]; let mut laps=[0u32;24]; let mut winner=0;
 let mut hits=0;let mut peak=0.0_f64;let mut blast=0.0;let mut outs=0;let mut failed=0;let mut slow=0;let mut body=0;let mut first=0;let mut br=0;let mut hand=[false;24];
 let mut sum=File::create(format!("target/{}-{tag}.txt",std::env::args().nth(1).unwrap())).unwrap();
 loop {r.step(1);if let Some(g)=r.green_tick(){
 let frame=r.sim_tick()-g;
 if frame>230*60&&(frame%30==0||frame==21087){record(r.world(),frame,&mut late);
 if frame%600==0{writeln!(sum,"{} {:?} {:?}",frame,r.classification(),r.classification()).unwrap();}}
 if frame<=35*60{record(r.world(),frame,&mut f);}
 let w=r.world();
 let cars=w.vehicles();
 for(i,c)in cars.iter().enumerate(){
 if seen[i]{continue;}
 let cur=c.laps_completed;
 if cur>laps[i] && cur>=cfg.total_laps+1 && winner==0{winner=frame;}
 if cur>laps[i] && winner>0 && cur>1{seen[i]=true;}
 laps[i]=cur;
 let force=w.diagnostic_car_contact_force(VehicleId(i)).unwrap();
 let v=c.vehicle.state().forward_speed()*3.6;
 let(lo,hi)=w.racing_line().unwrap().corridor().white_bounds(c.coord.s);
 let outside=(lo-c.coord.t).max(c.coord.t-hi)>0.0;
 hits+=usize::from(force>0.);
 peak=peak.max(force);blast+=force/60.;
 outs+=usize::from(outside);
 slow+=usize::from(v<60.&&frame>60*15);
 first+=usize::from(v<60.&&frame>60*15&&frame<60*35);
 failed+=usize::from(!v.is_finite()||!c.coord.s.is_finite()||!c.coord.t.is_finite());
 if frame%6==0{body+=usize::from(body_out(w,i)>0.0);}
 if v>2.0{hand[i]=true;}
 if hand[i]&&frame<600 && w.last_tick_inputs()[i].brake>0.1{br+=1;}
 }
 if frame%1800==0 || frame>=sec*60 || seen.iter().all(|x|*x){
 let st=r.car_status();
 writeln!(sum,"time={} winner={} finish={} out={} bodyOut10Hz={} slow={} firstSlow={} hit={} peak={:.3} impulse={:.1} invalid={} passes={} br10={} dnf={} totalStops={} minLap={} laps={:?}",frame,winner,seen.iter().filter(|x|**x).count(),outs,body,slow,first,hits,peak,blast,failed,r.passes().len(),br,st.iter().filter(|x|x.run_state!=0).count(),st.iter().map(|x|x.stops).sum::<u32>(),laps.iter().min().unwrap(),laps).unwrap();
 }
 if frame>=sec*60||seen.iter().all(|x|*x){
 writeln!(sum, "FINAL {:?} {:?} PIT {:?} STOPS {:?}",r.classification(),r.classification(),r.pit_entry_laps(),r.car_status().iter().map(|car|car.stops).collect::<Vec<_>>()).unwrap();break;}
 }}
}
fn solo(style:usize,wet:bool,straight:bool){
 let form=style==5;
 let mut cfg=if form{Pb2Config::app(false,5)}else{Pb2Config::app_gt3(true,5)};
 if wet{cfg.surface_condition=sim_track::surface::SurfaceCondition::LightRainWithWets;}
 let car=if form{sim_vehicle::VehicleParams::from_json_str(FORMULA).unwrap()}else{sim_core::variants::expanded_spectator_gt3_params(style)};
 let track=sim_track::Track::build(&sim_track::track_from_json_str(TRACK).unwrap()).unwrap();
 let mut w=World::with_surface_condition(track,cfg.surface_condition);
 w.enable_overtaking_foundation();
 w.attach_spectator_gt3_lines(std::slice::from_ref(&car),RacingLine::DEFAULT_STEP_M).unwrap();
 cfg.apply_world_settings(&mut w);
 w.set_consumables(Some(if wet{ConsumablesConfig::race_rain()}else{ConsumablesConfig::race_default()}));
 w.set_start_lanes(true);
 let s=if straight {
 let traj=w.racing_line().unwrap().trajectory();
 let track=w.track();
 let peak=|s:f64| (0..260).step_by(4).map(|j|traj.curvature_at(track.wrap_s(s+f64::from(j))).abs()).fold(0.0_f64, f64::max);
 (0..track.length() as u32).step_by(8).map(f64::from).min_by(|&a,&b|peak(a).total_cmp(&peak(b))).unwrap()
 }else{w.track().wrap_s(w.track().start_finish_s()-13.)};
 let t=w.racing_line().unwrap().trajectory().t_at(s);
 let mut driver=DriverModel::balanced();driver.error_rate=0.;
 let id = w.spawn_with_driver(car,s,t,driver,sim_core::rng::driver_rng(&Rng::from_seed(3),VehicleId(0))).unwrap();
 if !form {w.enable_stationary_launch_preview(id);}

 w.configure_venue_walls(Some(VENUE)).unwrap();
 let mut f=file(&format!("{}-{style}-{wet}",if straight{"straight"}else{"solo"}));
 for t in 1..=15*60{w.step_sim_tick();record(&w,t,&mut f);if w.vehicles()[0].vehicle.state().forward_speed()*3.6>=100. {break;}}
}
fn main(){
 let xs:Vec<_>=std::env::args().collect();
 let seed=xs.get(3).and_then(|x|x.parse().ok()).unwrap_or(3);
 let s=xs.get(4).and_then(|x|x.parse().ok()).unwrap_or(35);
 let laps=xs.get(5).and_then(|x|x.parse().ok()).unwrap_or(5);
 for name in xs[2].split(','){
  let tag=format!("{name}-{seed}-{laps}");
  match name{
    "solo"=>for i in 0..5 {solo(i,false,true);solo(i,true,true);},
    "F"=>grid(FORMULA,Pb2Config::app(false,laps),&tag,seed,s,false),
    "G"=>grid(GT3,Pb2Config::app_gt3(true,laps),&tag,seed,s,false),
    "W"=>{let mut cfg=Pb2Config::app_gt3(true,laps);cfg.surface_condition=sim_track::surface::SurfaceCondition::LightRainWithWets;grid(GT3,cfg,&tag,seed,s,false);},
    "R"=>grid(include_str!("../../../assets/vehicles/road_supra.spec.json"),Pb2Config::app_road(),&tag,seed,s,true),
    _=>panic!("unknown mode"),
  }
 }
}
