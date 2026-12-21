use sim_core::ConsumablesConfig;
use sim_math::Vec3;
use sim_vehicle::{ControlInput, FlatGround, Vehicle, VehicleInit, VehicleParams, PHYSICS_DT};
use std::path::Path;
fn main(){
 println!("name,wet,stage,mass,fuel,staged_rpm,gr20,gr50,gr100,gr160,spin20_s,cut_s");
 let args:Vec<_>=std::env::args().collect();
 for name in ["road_gr86","road_zr1","road_db11","road_mc20","road_camaro_zl1","gt_proto_a","formula_x"]{
  let p=VehicleParams::from_json_str(&std::fs::read_to_string(Path::new(&args[1]).join(format!("vehicles/{name}.spec.json"))).unwrap()).unwrap();
  for wet in [false,true]{for stage in [0.43,0.52]{
   let c=if name.starts_with("road_"){ConsumablesConfig::road_summer()}else if wet{ConsumablesConfig::race_rain()}else{ConsumablesConfig::race_default()};
   let init=VehicleInit{compound:c.compound,fuel_kg:c.start_fuel_kg,start_tyre_temp_c:Some(c.start_tyre_temp_c),start_tyre_wear:c.start_tyre_wear};
   let mut v=Vehicle::new_with_init(p.clone(),Vec3::new(0.,p.mass.cg_height,0.),0.,Vec3::ZERO,init).unwrap();
   let mut g=FlatGround::asphalt(0.); if wet{g.grip=0.77}
   v.prepare_grid_launch();
   let hold=ControlInput{brake:1.,clutch:1.,gear:1,..ControlInput::default()};
   for _ in 0..1800 {let u=ControlInput{throttle:((stage*p.engine.limiter_rpm-v.state().engine_rpm)/700.).clamp(0.,0.65),..hold};v.step(&u,&g,&[],PHYSICS_DT);}
   let staged=v.state().engine_rpm;let mut h=[0.;4];let mut gear=1_i8;let mut over=0.;let mut limit=0.;
   for n in 1..=7200{
    let s=v.state();let vel=s.forward_speed().max(0.);let slip=(s.wheels[2].slip_ratio+s.wheels[3].slip_ratio)*0.5;
    let sync=vel/p.tyre.rear.radius*60./std::f64::consts::TAU*p.drivetrain.gear_ratios[gear as usize-1]*p.drivetrain.final_drive;
    if sync>p.engine.limiter_rpm*0.955 && (gear as usize)<p.drivetrain.gear_ratios.len(){gear+=1;}
    let cut=s.engine_rpm>p.engine.limiter_rpm-100.;
    if slip>0.2 {over+=PHYSICS_DT;} if cut{limit+=PHYSICS_DT;}
    let u=ControlInput{throttle:if cut{0.}else{(1.-4.*(slip-0.09)).clamp(0.,1.)},clutch:0.23*(1.-vel/7.).clamp(0.,1.),gear,..Default::default()};
    v.step(&u,&g,&[],PHYSICS_DT);
    for(j,sp)in[20.,50.,100.,160.].iter().enumerate(){if h[j]==0. && v.state().forward_speed()*3.6>=*sp {h[j]= f64::from(n)*PHYSICS_DT;}}
    if h[3]>0.{break}
   }
   println!("{name},{wet},{stage},{:.1},{:.1},{staged:.1},{:.3},{:.3},{:.3},{:.3},{over:.3},{limit:.3}",p.mass.total_kg,c.start_fuel_kg.unwrap_or(0.),h[0],h[1],h[2],h[3]);
  }}
 }
}