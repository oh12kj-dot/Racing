use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm};
fn main() -> Result<(),Box<dyn std::error::Error>> {
 let a=std::env::args().nth(1).unwrap_or("road".into());
 let (cfg,spec,arm)=match a.as_str(){
  "road"=>(Pb2Config::app_road(),"road_supra",StrategyArm::None),
  "gt3"=>(Pb2Config::app_gt3(true,5).with_desktop_pits(),"gt_proto_a",StrategyArm::All),
  "formula"=>(Pb2Config::app(false,5).with_desktop_pits(),"formula_x",StrategyArm::All),
  _=>return Err("class".into())
 };
 let read=|p:&str| std::fs::read_to_string(format!("assets/{p}"));
 let mut r=RaceSession::new_with_config(&read("tracks/aoyama_ring.track.json")?,&read(&format!("vehicles/{spec}.spec.json"))?,&read("tracks/aoyama_ring.pit.json")?,1812594824,arm,&cfg)?;
 r.configure_venue_walls(&read("tracks/aoyama_ring.venue.json")?)?;
 println!("elapsed_s,car,v_kph,target_kph,throttle,brake,clutch,gear,throttle_cap_source,target_source,mode");
 loop {
  r.step(3);
  let Some(g)=r.green_tick() else{continue};
  let tick=r.sim_tick().saturating_sub(g);
  if tick%60==0 {
   for i in [0,1,11] {
    let d=r.world().driver(VehicleId(i)).unwrap();
    let c=d.last_input(); let s=&r.car_status()[i]; let p=d.plan();
    println!("{},{},{:.2},{:.2},{:.5},{:.5},{:.5},{},{:?},{:?},{:?}",tick/60,i+1,s.speed_mps*3.6,p.v_target*3.6,c.throttle,c.brake,c.clutch,c.gear,d.pedal_restrictions().throttle,d.target_restriction(),d.intent().mode);
   }
  }
  if tick>=60*18 {break;}
 }
 Ok(())
}
