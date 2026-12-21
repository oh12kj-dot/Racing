use sim_track::{TrackCoord,SurfaceKind};
use sim_session::{RaceSession,Pb2Config,StrategyArm};
use std::collections::BTreeMap;
use std::io::{BufRead,BufReader};
use std::path::Path;
fn main() -> Result<(),Box<dyn std::error::Error>> {
 let mut args=std::env::args().skip(1);
 let asset_arg=args.next().unwrap();let a=Path::new(&asset_arg);
 let read=|name:&str|std::fs::read_to_string(a.join(name));
 let sess=RaceSession::new_with_config(&read("tracks/aoyama_ring.track.json")?,
  &read("vehicles/road_supra.spec.json")?,&read("tracks/aoyama_ring.pit.json")?,
 44213,StrategyArm::None,&Pb2Config::app_road().with_desktop_pits())?;
 let world=sess.world(); let track=world.track();
 for name in args {
  let mut center=BTreeMap::<(u32,bool),usize>::new();let mut body=BTreeMap::<(u32,bool),usize>::new();
  let mut wheels=BTreeMap::<u32,usize>::new(); let mut wheel_events=Vec::new(); let mut borderline=0;let mut all=[0usize;3];
  for row in BufReader::new(std::fs::File::open(&name)?).lines().skip(1) {
   let row=row?;let x:Vec<_>=row.split(',').collect();
   let tick:u64=x[0].parse()?;
   if tick<31884{continue}
   let id:u32=x[1].parse()?;
   let s=x[4].parse()?;let t=x[5].parse()?;
   let c=TrackCoord::new(s,t);
   let edge=x[31].parse::<f64>()?;
   if edge<0.0 {
      all[0]+=1;*center.entry((id,track.is_within_limits(c))).or_insert(0)+=1;
   }
   // Early reject only when even the full center-line clearance is
   // much greater than car half-diagonal. This keeps borderline samples.
   if edge>4.0 {continue;}
   let params=world.vehicles()[id as usize-1].vehicle.params(); let dim=&params.dimensions;
   let f=track.frame_at(s);let p=track.track_to_world(c);
   let yaw:f64=x[7].parse()?;let (sin,cos)=yaw.sin_cos();
   let forw=f.tangent*cos+f.lateral*sin;
   let side=f.lateral*cos-f.tangent*sin;
   let mut bad=false; let mut wide=false; let mut unsure=false;
   for sign1 in [-1.0,1.0] {for sign2 in [-1.0,1.0] {
     let corner=track.world_to_track(p+forw*(sign1*dim.length*0.5)+side*(sign2*dim.width*0.5),Some(s));
     let eps=0.015*corner.t.signum();
     let within=track.is_within_limits(corner);
     let tight=track.is_within_limits(TrackCoord::new(corner.s,corner.t-eps));
     let loose=track.is_within_limits(TrackCoord::new(corner.s,corner.t+eps));
     unsure|=loose!=tight; bad|=!within; wide|=!tight;
   }}
   let mut wheeled=false; for w in sim_vehicle::WheelIndex::ALL { let m=params.wheel_mount_local(w); let c=track.world_to_track(p+forw*m.x+side*m.z,Some(s)); wheeled|=!track.is_within_limits(c); } if wheeled { *wheels.entry(id).or_insert(0)+=1; wheel_events.push((id,tick)); } if bad {all[1]+=1;*body.entry((id,edge<0.0)).or_insert(0)+=1;}
   if wide {all[2]+=1;}
   if unsure {borderline+=1;}
  }
  println!("wheel-center proxy outside {wheels:?}; id/tick {wheel_events:?}"); println!("{name}\ncentre map {center:?}\nchassis planar proxy outside {body:?}, all={all:?}, boundary ±1.5cm uncertain {borderline}");
 }
 Ok(())
}
