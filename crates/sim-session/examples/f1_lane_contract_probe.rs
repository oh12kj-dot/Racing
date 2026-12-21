use sim_core::VehicleId;
use sim_driver::LateralPath;
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
use sim_track::{Track, TrackCoord};
use std::{io::{BufWriter, Write},path::Path};
fn main() -> Result<(), Box<dyn std::error::Error>> {
 let a:Vec<_>=std::env::args().collect();
 let mode=&a[1];
 let seed=a[2].parse()?;
 let laps=mode[1..].parse()?;
 let root=Path::new(a.get(5).map_or("assets", String::as_str));
 let read=|p:&str| std::fs::read_to_string(root.join(p));
 let (config,spec)=if mode.starts_with("F") { (Pb2Config::app(false,laps),"formula_x") } else if mode.starts_with("W") {
  let mut c=Pb2Config::app_gt3(true,laps);
  c.surface_condition=sim_track::surface::SurfaceCondition::LightRainWithWets;
  (c,"gt_proto_a")
 } else { (Pb2Config::app_gt3(true,laps),"gt_proto_a") };
 let mut r=RaceSession::new_with_config(&read("tracks/aoyama_ring.track.json")?,&read(&format!("vehicles/{spec}.spec.json"))?,&read("tracks/aoyama_ring.pit.json")?,seed,StrategyArm::All,&config.with_desktop_pits())?;
 r.configure_venue_walls(&read("tracks/aoyama_ring.venue.json")?)?;
 let mut w=BufWriter::new(std::fs::File::create(&a[3])?);
 let mut k=BufWriter::new(std::fs::File::create(format!("{}-profiles.csv",&a[3]))?);
 writeln!(w,"tick,car,s,y,v,heading,path,merge,hold,guide,solo,kappaStock,kappa2,kappa5,kappaRef,bend,brake,throttle,source,thSrc,brSrc,target,ref,corner,brakeHorizon,pace,pathCap,owner,paint,hard,lead,hit,rx,key,phase,setup,return,opp,source_path_s,source_path_goal")?;
 writeln!(k,"tick,car,ds,s,y,kStock,k2,k5,kRef,kC,vRef,whiteL,whiteR,heading,poseSlope")?;
 let mut y=BufWriter::new(std::fs::File::create(format!("{}-yield.csv",&a[3]))?);
 writeln!(y,"tick,car,truth_s,truth_y,truth_v,brake,hard,cap,ego_s,ego_y,ego_v,head,beta,ego_l,ego_w,age,modelReaction,peer,chosen,observed_ds,observed_t,observed_v,observed_td,observed_yaw,peer_l,peer_w,ego_path_seq,solo_path_seq")?;
 let end=60*a[4].parse::<u64>()?;
 let curve=|track:&Track,s:f64,h:f64,y:&dyn Fn(f64)->f64| {
  let p=|x|track.track_to_world(TrackCoord::new(x,y(x)));
  let (l,m,r0)=(p(s-h),p(s),p(s+h));
  let (b,c,d)=(m-l,r0-m,r0-l);
  let len=|v:sim_math::Vec3|(v.x*v.x+v.z*v.z).sqrt();
  let den=len(b)*len(c)*len(d);
  if den==0.0 {0.0} else {2.0*(b.z*c.x-b.x*c.z)/den}
 };
 loop {
  r.step(1);
  let Some(g)=r.green_tick() else{continue};
  let world=r.world();let tick=world.sim_tick()-g;
  if tick > end {break}
  if tick%3 != 0 {continue}
  let track=world.track();
  let status=r.car_status();
  for i in 0..CARS{
   let c=&status[i];
   let id=VehicleId(i);
   let d=world.driver(id).unwrap();let l=world.racing_line_of(id).unwrap();
   let traj=l.trajectory();let profile=l.speed_profile();
   let p=d.plan();let ctrl=d.last_input();
   let path=p.offset.as_ref().map(|o|o.lateral);
   let owner=p.offset.as_ref().map(|o|o.owner);
   let (kind,mer)=match path.as_ref(){Some(LateralPath::Lane(a))=>("Lane",a.merge.map(|m|m.x_m)),Some(LateralPath::Offset(_))=>("Offset",None),Some(LateralPath::Settling(_))=>("Settling",None),None=>("Solo",None)};
   let lat=|s:f64|traj.t_at(s)+path.as_ref().map_or(0.,|o|o.dt(track,s));
   let native=|s|path.as_ref().map_or_else(||traj.curvature_at(s),|o|o.kappa_path(track,traj,s));
   let f=track.frame_at(c.s);let fw=world.vehicles()[i].vehicle.state().forward();let head=(fw.x*f.tangent.z-fw.z*f.tangent.x).atan2(fw.x*f.tangent.x+fw.z*f.tangent.z);
   let em=d.engagement_status();let cp=d.free_parts();let (h,_)=d.lane_debug();let pedals=d.pedal_restrictions();
   let hard=d.safe_bound();
   let hit=world.diagnostic_car_contact_force(id).unwrap_or(0.);
   let width=c.t.min(0.)+f.width_right;let margin=width.min(f.width_left-c.t.max(0.));
   writeln!(w,"{tick},{},{:.5},{:.5},{:.5},{head:.6},{kind},{:?},{},{:.5},{:.5},{:.8},{:.8},{:.8},{:.8},{:.8},{:.5},{:.5},{:?},{:?},{:?},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{owner:?},{margin:.6},{:.6},{},{hit:.6},{:.6},{},{:?},{},{},{},{:.5},{:.5}",i+1,c.s,c.t,c.speed_mps,mer,h.is_some() as u8,lat(c.s),traj.t_at(c.s),native(c.s),curve(track,c.s,2.,&lat),curve(track,c.s,5.,&lat),traj.curvature_at(c.s),f.curvature,ctrl.brake,ctrl.throttle,d.target_restriction(),pedals.throttle,pedals.brake,p.v_target,cp[0],cp[1],cp[2],cp[3],cp[4],hard.0,hard.1.map_or(0,|x|x+1),p.t_target,em.decision,d.engagement().map(|e|e.phase),em.setup_decision,em.return_decision,em.decision_opponent.map_or(0,|id|id+1),path.as_ref().map_or(0.,|q|q.start_s()),path.as_ref().map_or(0.,|q|q.target()))?;
   if ((277.0..=605.0).contains(&c.s) && kind=="Lane" && d.target_restriction()==sim_driver::TargetRestriction::StartYield && ctrl.brake>0.04)
      || ((2640.0..=3230.0).contains(&c.s) || (1200.0..=1530.0).contains(&c.s))
            && matches!(i, 7|13|14|15|16|17|18|19|20|21|22|23) {
    use std::fmt::Write as _;
    let eye=d.perceived();
    let tv=d.traffic();let age=tv.snapshot().age_ticks().unwrap_or(999);
    let peer=d.start_yield_debug().1.unwrap_or(u32::MAX);
    let body=&world.vehicles()[i].vehicle.params().dimensions;
    let mut ts=String::new();let mut ss=String::new();
    for j in 0..=79 {let x=eye.s+j as f64*2.;write!(ts,"{:.5};",lat(x))?;write!(ss,"{:.5};",traj.t_at(x))?;}
    for q in tv.relative_cars(track).filter(|q|(-90.0..=165.0).contains(&q.ds)){
      writeln!(y,"{tick},{},{:.5},{:.5},{:.5},{:.5},{:.6},{:.6},{:.5},{:.5},{:.5},{:.6},{:.6},{:.5},{:.5},{age},{:.6},{},{},{:.5},{:.5},{:.5},{:.5},{:.6},{:.5},{:.5},{ts},{ss}",
       i+1,c.s,c.t,c.speed_mps,ctrl.brake,hard.0,p.v_target,eye.s,eye.t,eye.speed,eye.heading_error+traj.heading_offset_at(eye.s),eye.sideslip,body.length*0.5,body.width*0.5,d.model().reaction_time,q.id+1,(q.id==peer) as u8,q.ds,q.t,q.s_dot,q.t_dot,q.yaw_rel,q.half_length,q.half_width)?;
    }
   }
   if (1300.0..=1550.0).contains(&c.s) && matches!(i,13|15|16|17|18|19|20|21|22){
    for j in 0..=29 {let ds=j as f64*5.;let s=c.s+ds;let f=track.frame_at(s);let slope=(lat(s+1.)-lat(s-1.))*0.5;writeln!(k,"{tick},{},{ds:.4},{s:.4},{:.5},{:.8},{:.8},{:.8},{:.8},{:.8},{:.6},{:.6},{:.6},{:.6},{slope:.7}", i+1,lat(s),native(s),curve(track,s,2.,&lat),curve(track,s,5.,&lat),traj.curvature_at(s),f.curvature,profile.v_at(s),f.width_left,f.width_right,traj.heading_offset_at(s))?;}
   }
  }
 }
 Ok(())
}
