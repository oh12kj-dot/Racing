use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm};
fn main() {
 let mut r=RaceSession::new_with_config(
    include_str!("../../../assets/tracks/aoyama_ring.track.json"),
    "",
    include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
    1812594824,StrategyArm::None,&Pb2Config::app_road(),
 ).unwrap();
 r.configure_venue_walls(include_str!("../../../assets/tracks/aoyama_ring.venue.json")).unwrap();
 let id=VehicleId(22);
 while r.sim_tick()<6500 {
  r.step(1);
  let w=r.world();
  let c=&w.vehicles()[id.0]; let d=w.driver(id).unwrap(); let car=c.vehicle.state();
  if 820.0<c.coord.s && c.coord.s<1100.0 && w.sim_tick()%6==0 {
    let input=d.last_input();
    let track=w.track();
    let frame=track.frame_at(c.coord.s);
    let dyaw=car.yaw() - (-frame.tangent.z).atan2(frame.tangent.x);
    let dyaw=(dyaw+std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)-std::f64::consts::PI;
    let nearest=w.vehicles().iter().enumerate().filter_map(|(i,o)|{
        let ds=track.signed_delta_s(c.coord.s,o.coord.s);
        (i!=id.0 && ds.abs()<15.0 && (o.coord.t-c.coord.t).abs()<5.0)
           .then_some((i+1,ds,o.coord.t-c.coord.t,o.vehicle.state().velocity.length()*3.6))
    }).collect::<Vec<_>>();
    let bounds=w.racing_line_of(id).unwrap().corridor().white_bounds(c.coord.s);
    let mode=d.intent().mode;
    println!("{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.3},{:.3},{:.3},{:.2},{:?},{:?},{:?},{:?},{:?},{:?},{:?},{:?},{:?}",w.sim_tick(),r.green_tick().map(|g|w.sim_tick().saturating_sub(g) as f64/60.).unwrap_or(0.),c.coord.s,c.coord.t,car.velocity.length()*3.6,bounds.0,bounds.1,input.steer,input.throttle,input.brake,dyaw,d.target_restriction(),d.pedal_restrictions(),mode,d.rejoin_status(),d.rejoin_telemetry(),d.beached(),nearest,d.plan(),car.wheels.map(|w| (w.slip_ratio, w.grip_usage)));
  }
 } let car=&r.world().vehicles()[id.0];
 let status=r.car_status();
 println!("TERMINAL,#23,s={:.3},t={:.3},laps={},dnf={},all_dnf={}",car.coord.s,car.coord.t,car.laps_completed,status[id.0].dnf_reason,status.iter().filter(|c|c.dnf_reason!=0).count());
}
