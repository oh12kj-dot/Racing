use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm};
use std::collections::VecDeque;
fn main() {
 let seed=std::env::args().nth(1).and_then(|s|s.parse().ok()).unwrap_or(3);
 let mut r=RaceSession::new_with_config(
  include_str!("../../../assets/tracks/aoyama_ring.track.json"),"",
  include_str!("../../../assets/tracks/aoyama_ring.pit.json"),seed,StrategyArm::None,&Pb2Config::app_road(),
 ).unwrap();
 r.configure_venue_walls(include_str!("../../../assets/tracks/aoyama_ring.venue.json")).unwrap();
 let mut traces: [VecDeque<String>;24]=std::array::from_fn(|_|VecDeque::with_capacity(150));
 let mut suspect=[false;24];
 let mut max_out=[0.0_f64;24];
 while r.sim_tick()<6600 {
  r.step(1);
  let w=r.world(); let tick=w.sim_tick();
  let elapsed=r.green_tick().map(|g|tick.saturating_sub(g)as f64/60.).unwrap_or(0.);
  let status=r.car_status();
  for (i,car) in w.vehicles().iter().enumerate(){
   let id=VehicleId(i); let st=car.vehicle.state(); let d=w.driver(id).unwrap();
   let line=w.racing_line_of(id).unwrap();
   let (lo,hi)=line.corridor().white_bounds(car.coord.s); let t=car.coord.t; let s=car.coord.s;
   let out=(lo-t).max(t-hi).max(0.0);
   max_out[i]=max_out[i].max(out);
   if tick%6!=0 && !(out>4.0 && !suspect[i]){continue;}
   let input=d.last_input(); let plan=d.plan(); let frame=w.track().frame_at(s);
   let raw_yaw=st.yaw() - (-frame.tangent.z).atan2(frame.tangent.x);
   let yaw=(raw_yaw+std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)-std::f64::consts::PI;
   let near=w.vehicles().iter().enumerate().filter_map(|(j,o)|{
    let ds=w.track().signed_delta_s(s,o.coord.s);
    (j!=i && ds.abs()<17.0 && (o.coord.t-t).abs()<5.5).then_some((j+1,ds,o.coord.t-t,o.vehicle.state().velocity.length()*3.6))
   }).collect::<Vec<_>>();
   let row=format!("{tick},+{elapsed:.2},#{} s{s:.2} t{t:.2} out{out:.2} yaw{yaw:.3} speed{:.2} br{:.3} th{:.3} steer{:.3} grip={:?} wheel_ground={:?} xyz={:?} near={:?} last_car_contact={:?} plan_t={:.3} aim_s={:.3} owner={:?} target={:?} pedal={:?} mode={:?} rejoin={:?} dnf={}",i+1,st.velocity.length()*3.6,input.brake,input.throttle,input.steer,st.wheels.map(|w|w.grip_usage),st.wheels.map(|w|w.grounded),st.position,near,w.last_vehicle_contact(id).map(|f|f.force.length()),plan.t_target,plan.aim_s,plan.offset.map(|p|p.owner),d.target_restriction(),d.pedal_restrictions(),d.intent().mode,d.rejoin_status(),status[i].dnf_reason);
   if !suspect[i] {
    if traces[i].len()>=50{traces[i].pop_front();}
    traces[i].push_back(row);
    if out>4.0 {
     suspect[i]=true;
     println!("BEGIN #{} t={elapsed:.2} s={s:.2} out={out:.2}",i+1);
     for line in traces[i].drain(..){println!("{line}");}
    }
   } else if out>1.0 || tick%60==0 { println!("{row}"); }
  }
 }
 println!("TERMINAL {:?}",max_out);
}
