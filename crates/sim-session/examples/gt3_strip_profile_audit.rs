use sim_core::VehicleId;
use sim_driver::heavy_braking_zones;
use sim_session::{Pb2Config, RaceSession, StrategyArm};
fn main() {
 let mut cfg=Pb2Config::app_gt3(true,5);
 cfg.surface_condition=sim_track::surface::SurfaceCondition::LightRainWithWets;
 let race=RaceSession::new_with_config(
   include_str!("../../../assets/tracks/aoyama_ring.track.json"),
   include_str!("../../../assets/vehicles/gt_proto_a.spec.json"),
   include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
   3,StrategyArm::All,&cfg.with_desktop_pits()).unwrap();
 let w=race.world();
 for i in [0,1,2,3,4,23] {
   let s=w.vehicles()[i].coord.s;
   let line=w.racing_line_of(VehicleId(i)).unwrap();
   let t=w.track();
   let mut zones:Vec<_>=heavy_braking_zones(t,line.speed_profile()).into_iter()
    .filter_map(|z| {
      let end=t.signed_delta_s(s,z.apex);
      (end>0.).then_some((end,z.start,z.apex,line.speed_profile().v_at(z.start)-line.speed_profile().v_at(z.apex)))
    }).collect();
   zones.sort_by(|a,b|a.0.total_cmp(&b.0));
   println!("{} {} s {:.3} first reference zones {:?}",
     i+1,w.vehicles()[i].vehicle.params().name,s,&zones[..zones.len().min(3)]);
   let scan=5.0;
   let mut from=None;
   let mut drops=Vec::new();
   for k in 0..=70 {
      let d=k as f64*scan;
      let x=t.wrap_s(s+d); let y=t.wrap_s(s+d+scan);
      let a=line.speed_profile().v_at(x);let b=line.speed_profile().v_at(y);
      if a > b + 1e-6 {
         if from.is_none() {from=Some((d,a));}
      } else if let Some((begin,peak))=from.take() {
         if peak-a>0.1 {drops.push((begin,d,peak-a));}
      }
   }
   println!("{} contiguous prefix profile drops (elapsed distance ds0, ds1, m/s) {:?}",i+1,drops);
 }
}
