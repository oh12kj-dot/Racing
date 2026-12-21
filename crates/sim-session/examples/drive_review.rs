//! Desktop-preset driving review (see docs/driving-review.md). No control overrides.
use sim_core::VehicleId;
use sim_driver::LateralPath;
use sim_session::{Pb2Config,RaceSession, StrategyArm, CARS};
use std::io::{Write,BufWriter};
use std::fs::File;
fn main(){
 let argv:Vec<_>=std::env::args().collect();
 let tag=&argv[1];
 let mode=&argv[2];let seed:u64=argv[3].parse().unwrap();
 let sec:u64=argv.get(4).map_or(1200,|s|s.parse().unwrap());
 let step:u64=argv.get(5).map_or(0,|s|s.parse().unwrap());
 let laps:u32=mode[1..].parse().unwrap();
 let name=format!("target/exp/{tag}-{mode}-{seed}");
 let mut sum=File::create(format!("{name}.log")).unwrap();
 let mut csv=BufWriter::new(File::create(format!("{name}.csv")).unwrap());
 writeln!(csv,"tick,car,lap,pos,s,t,v,vlat,heading,yaw,th,br,steer,clutch,gear,rpm,frontSlip,rearSlip,frontUse,rearUse,frontLong,rearLong,frontLoad,rearLoad,fuel,frontTemp,rearTemp,safe,lead,target,restriction,thSource,brSource,plan,owner,mode,k,y,ref,profile,cap,horizon,offsetCap,gapcap,aim,edge,hit,attack,setup,return,opp,pit,run,mistake,gate,wear,grip").unwrap();
 let mut cfg=match &mode[..1]{"R"=>Pb2Config::app_road(),"F"=>Pb2Config::app(false,laps),"G"|"W"=>Pb2Config::app_gt3(true,laps),_=>panic!()}.with_desktop_pits();
 if mode.starts_with('W'){cfg.surface_condition=sim_track::surface::SurfaceCondition::LightRainWithWets;}
 if mode.starts_with('R'){assert_eq!(laps,5);}
 let assets=std::path::Path::new(argv.get(6).map_or("assets",String::as_str));
 let read=|p:&str|std::fs::read_to_string(assets.join(p)).unwrap();
 let spec=match &mode[..1]{"R"=>"road_supra","F"=>"formula_x",_=>"gt_proto_a"};
 let t0=std::time::Instant::now();
 let mut r=RaceSession::new_with_config(&read("tracks/aoyama_ring.track.json"), &read(&format!("vehicles/{spec}.spec.json")), &read("tracks/aoyama_ring.pit.json"),seed,
 if mode.starts_with('R'){StrategyArm::None}else{StrategyArm::All},&cfg).unwrap();
 r.configure_venue_walls(&read("tracks/aoyama_ring.venue.json")).unwrap();
 writeln!(sum,"READY {:.3}", t0.elapsed().as_secs_f64()).unwrap();
 let mut timings=[[f64::NAN;CARS];4]; let mut previous=[0.;CARS];let mut won=0;let mut movefirst=[false;CARS];let mut slip=[false;CARS];let mut spin=[false;CARS];let mut stationary=[0;CARS];let mut stationmax=[0;CARS];
 let (mut off,mut stop,mut slow,mut fastslow,mut brake,mut hit,mut hard,mut invalid,mut tail,mut yawed,mut spin_ct,mut ahead,mut contact_ticks)=(0,0,0,0,0,0,0,0,0,0,0,0,0);
 let(mut peak,mut score)=(0f64,0f64);
 let mut stuck=false;let mut frame=0;
 while frame<sec*60{
  r.step(1);
  let Some(g)=r.green_tick()else{continue};
  frame=r.sim_tick()-g;
  let w=r.world();
  let cars=w.vehicles();
  let mut hit_frame=false;
  let statuses=r.car_status();
  let mut crossed=0;let mut dnf=0;
  for(i,(c,st))in cars.iter().zip(&statuses).enumerate(){
   if r.checker_crossing(i).is_some(){crossed+=1;if won==0{won=frame;} continue;}
   if st.run_state!=0{dnf+=1;continue;}
   let v=c.vehicle.state();
   let x=c.coord.s;let y=c.coord.t;
   let speed=v.forward_speed()*3.6;let lat=v.velocity.dot(v.right())*3.6;
   let q=w.last_tick_inputs()[i];
   let d=w.driver(VehicleId(i)).unwrap();
   let plan=d.plan();
   let f=w.track().frame_at(x);
   let fw=v.forward();let hd=(fw.x*f.tangent.z-fw.z*f.tangent.x).atan2(fw.x*f.tangent.x+fw.z*f.tangent.z);
   let force=w.last_vehicle_contact(VehicleId(i)).map_or(0., |e|e.force.length());
   let line=w.racing_line_of(VehicleId(i)).unwrap();
   let (lo,hi)=line.corridor().white_bounds(x);
   let edge=(hi-y).min(y-lo);
   let profile=line.speed_profile().v_at(x)*3.6;
   let da=d.engagement_status();
   let active=st.pit_phase==0;
   invalid+=i32::from(!speed.is_finite()||!x.is_finite()||!y.is_finite()||!hd.is_finite()||v.recovered_steps!=0);
   if force>0.{hit+=1;score+=force/60000.;peak=peak.max(force*0.001);hit_frame=true;if force>50000.{hard+=1}};
   for (idx,target)in [0.1,20.,50.,100.].iter().enumerate(){
    if timings[idx][i].is_nan() && speed>=*target && previous[i]<*target{
     timings[idx][i]=(frame as f64-(speed-target)/(speed-previous[i]))/60.;
    }
   }
   previous[i]=speed;
   if speed>2.{movefirst[i]=true;}
   if movefirst[i]&&timings[3][i].is_nan()&&q.brake>0.1 {brake+=1;}
   if active{
    off+=i32::from(edge<0.);
    if frame>2700{
     slow+=i32::from(speed<60.);
     fastslow+=i32::from(speed<60.&&profile>110.);
     if speed.abs()<7.2{
       stationary[i]+=1;stationmax[i]=stationmax[i].max(stationary[i]);stop+=1;
       if stationary[i]==180{writeln!(sum,"stopped {} {:.2} x={:.1} y={:.1} hd={:.2} pedal={:.2}/{:.2} mode={:?} lead={:?} gate={:?}",i+1,frame as f64/60.,x,y,hd,q.throttle,q.brake,d.intent().mode,d.safe_bound().1,d.rejoin_telemetry()).unwrap();}
     }else{stationary[i]=0;}
     if frame%6==0&&cars.iter().enumerate().any(|(j,o)|{let ds=w.track().signed_delta_s(x,o.coord.s); j!=i && (0.5..20.).contains(&ds) && (o.coord.t-y).abs()<2.5&&statuses[j].pit_phase==0 && statuses[j].run_state==0}){
       tail+=1;
       if profile>110.&&speed<70.{ahead+=1;}
     }
    }
    let now_slip=lat.abs()>speed.abs()*0.22 && speed.abs()>70.;
    if now_slip && !slip[i]{writeln!(sum,"slip {} {:.2} x={:.1} y={:.1} hd={:.2} v={:.2}/{:.2} yaw={:.2} pedal={:.2}/{:.2} mode={:?} src={:?} lead={:?} target={:.1} ref={:.1} force={:.1}",i+1,frame as f64/60.,x,y,hd,speed,lat,v.angular_velocity.y,q.throttle,q.brake,d.intent().mode,d.target_restriction(),d.safe_bound().1,plan.v_target*3.6,profile,force).unwrap();}
    slip[i]=now_slip;
    if hd.abs()>1.3 && !spin[i]{spin_ct+=1;spin[i]=true;writeln!(sum,"spin {} {:.2} x={:.1} y={:.1} hd={:.2} v={:.2}/{:.2} yaw={:.2} pedal={:.2}/{:.2} mode={:?} force={:.1}",i+1,frame as f64/60.,x,y,hd,speed,lat,v.angular_velocity.y,q.throttle,q.brake,d.intent().mode,force).unwrap();}
    if hd.abs()<0.5{spin[i]=false;}
    yawed+=i32::from(hd.abs()>0.40);
   }
   if step>0&&frame%step==0{
    let (path,owner)=plan.offset.map_or(("ref",sim_driver::PathOwner::Scenario),|o|(match o.lateral{LateralPath::Lane(l) if l.merge.is_none()=>"lane",LateralPath::Lane(_)=>"merge",LateralPath::Offset(_)=>"offset",LateralPath::Settling(_)=>"settle"},o.owner));
    let pg=d.pedal_restrictions();let ws=&v.wheels;
    let k=plan.offset.map_or_else(||line.trajectory().curvature_at(x),|o|o.lateral.kappa_path(w.track(),line.trajectory(),x));
    let fp=d.free_parts();let cons=v.consumables.unwrap();
    write!(csv,"{frame},{},{},{},{x:.3},{y:.3},{speed:.3},{lat:.3},{hd:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{},{:.1},",i+1,c.laps_completed,st.position,v.angular_velocity.y,q.throttle,q.brake,q.steer,q.clutch,q.gear,v.engine_rpm).unwrap();
    write!(csv,"{:.5},{:.5},{:.4},{:.4},{:.0},{:.0},{:.0},{:.0},{:.2},{:.1},{:.1},",ws[0].slip_ratio.min(ws[1].slip_ratio),ws[2].slip_ratio.min(ws[3].slip_ratio),ws[0].grip_usage.max(ws[1].grip_usage),ws[2].grip_usage.max(ws[3].grip_usage),ws[0].force_long+ws[1].force_long,ws[2].force_long+ws[3].force_long,ws[0].load+ws[1].load,ws[2].load+ws[3].load,st.fuel_kg,st.tyre_temp_front_c,st.tyre_temp_rear_c).unwrap();
    write!(csv,"{:.3},{},{:.3},{:?},{:?},{:?},{path},{owner:?},{:?},{k:.6},{:.3},{:.3},{profile:.3},{:.3},{:.3},{:.3},{:.3},{:.2},{edge:.3},{force:.1},",plan.safe_v*3.6,d.safe_bound().1.map_or(0,|i|i+1),plan.v_target*3.6,d.target_restriction(),pg.throttle,pg.brake,d.intent().mode,plan.t_target,line.trajectory().t_at(x),fp[0]*3.6,fp[2]*3.6,fp[4]*3.6,d.gap_speeds().1*3.6,plan.aim_s).unwrap();
    writeln!(csv,"{},{},{},{},{},{},{},{},{:.5},{:.5}",da.decision,da.setup_decision,da.return_decision,da.decision_opponent.map_or(0,|id|id+1),st.pit_phase,st.run_state,d.corner_mistake_active() as u8,d.rejoin_telemetry().1,cons.tyres[2].wear,cons.tyres[2].grip_factor).unwrap();
   }
  }
  if hit_frame{contact_ticks+=1;}
  if frame==2700||frame%3600==0||frame>=sec*60||crossed+dnf==CARS{
   let t=frame as f64/60.;
   writeln!(sum,"m={mode} seed={seed} t={t:.2} win={:.2} chk={crossed} dnf={dnf} bad={invalid} passes={} stops={} br={:.2} off={:.2} slip={:.2} spin={spin_ct} slow={:.1} fastslow={:.1} stuck={:.1} longest={:.1} tail={:.1} slowlead={:.1} hit={hit} hitTicks={contact_ticks} hard={hard} peak={peak:.2} score={score:.2} cost={:.2}",won as f64/60.,r.passes().len(),statuses.iter().map(|x|x.stops).sum::<u32>(),brake as f64/60.,off as f64/60.,yawed as f64/60.,slow as f64/60.,fastslow as f64/60.,stop as f64/60.,*stationmax.iter().max().unwrap() as f64/60.,tail as f64/10.,ahead as f64/10.,t0.elapsed().as_secs_f64()).unwrap();
   csv.flush().unwrap();
   if crossed+dnf==CARS{break;}
  }
  if !stuck && frame>=2700{stuck=true;for mut group in timings{group.sort_by(f64::total_cmp);writeln!(sum,"launch {:.5} {:.5} {:.5} {:?}",group[0],(group[11]+group[12])*0.5,group[23],group).unwrap();}}
 }
 writeln!(sum,"order {:?} checks {:?} pits {:?} stops {:?}",r.classification().into_iter().map(|i|i+1).collect::<Vec<_>>(),(0..CARS).map(|i|r.checker_crossing(i)).collect::<Vec<_>>(),r.pit_entry_laps(),r.car_status().iter().map(|x|x.stops).collect::<Vec<_>>()).unwrap();
}
