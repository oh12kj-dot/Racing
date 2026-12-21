use sim_core::VehicleId;
use sim_line::PerformanceEnvelope;
use sim_driver::LateralPath;
use sim_session::{Pb2Config,RaceSession,StrategyArm,CARS};
use sim_track::TrackCoord;
use std::{io::{BufWriter,Write},path::Path};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let a:Vec<_>=std::env::args().collect();
    let mode=&a[1]; let seed=a[2].parse()?; let laps=mode[1..].parse()?; let out=&a[3]; let duration=a[4].parse::<u64>()?;
    let root=Path::new(a.get(5).map_or("assets",String::as_str));
    let read=|p:&str|std::fs::read_to_string(root.join(p));
    let (cfg,spec)=if mode.starts_with("F") { (Pb2Config::app(false,laps),"formula_x") }
       else if mode.starts_with("W") {let mut c=Pb2Config::app_gt3(true,laps);c.surface_condition=sim_track::surface::SurfaceCondition::LightRainWithWets;(c,"gt_proto_a")}
       else if mode.starts_with("R") {(Pb2Config::app_road(),"gt_proto_a")} else {(Pb2Config::app_gt3(true,laps),"gt_proto_a")};
    let mut r=RaceSession::new_with_config(&read("tracks/aoyama_ring.track.json")?,&read(&format!("vehicles/{spec}.spec.json"))?,&read("tracks/aoyama_ring.pit.json")?,seed,StrategyArm::All,&cfg.with_desktop_pits())?;
    r.configure_venue_walls(&read("tracks/aoyama_ring.venue.json")?)?;
    let mut dry=BufWriter::new(std::fs::File::create(format!("{out}.dry"))?);
    let world=r.world(); let line=world.racing_line_of(VehicleId(0)).unwrap(); let tr=world.track(); let e=PerformanceEnvelope::from_params(world.vehicles()[0].vehicle.params());
    writeln!(dry,"s,x,z,lx,lz,wl,wr,bank,k,y,ref")?;
    for s in -30..=1080 {let x=s as f64;let f=tr.frame_at(tr.wrap_s(x)); let wp=tr.track_to_world(TrackCoord::new(x,0.));let sp=tr.track_to_world(TrackCoord::new(x,1.));write!(dry,"{x},{:.9},{:.9},{:.9},{:.9},{:.7},{:.7}",wp.x,wp.z,sp.x-wp.x,sp.z-wp.z,f.width_left,f.width_right)?;writeln!(dry,",{:.9},{:.9},{:.9},{:.9}",f.banking,f.curvature,line.trajectory().t_at(x),line.speed_profile().v_at(x))?;}
    dry.flush()?;
    let mut fys=BufWriter::new(std::fs::File::create(format!("{out}.envelope"))?);
    writeln!(fys,"v,k,alat,long_drive,long_brake")?;
    for v in 5..=102 {let v=v as f64; for k in 0..=90 {let k=k as f64*0.0003; let al=e.max_lat_accel(v,0.,1.,1.); writeln!(fys,"{v},{k:.6},{al:.8},{:.8},{:.8}",e.drive_accel(v,0.,1.,k),e.tyre_brake_decel(v,0.,1.,k*v*v))?;}}
    fys.flush()?;
    if duration==0{return Ok(());}
    let mut hits=BufWriter::new(std::fs::File::create(format!("{out}.contacts"))?);
    writeln!(hits,"tick,car,k_N")?;
    let mut x=BufWriter::new(std::fs::File::create(format!("{out}.state"))?);
    let mut y=BufWriter::new(std::fs::File::create(format!("{out}.eye"))?);
    writeln!(x,"tick,car,s,t,v,head,br,th,key,hard,hard_id,v_target,k_ref,k_own,paint,bodyhit,guide,path,merge,hold")?;
    writeln!(y,"tick,car,s,t,v,head,age,react,half_l,half_w,guide_t,guide_future,peer,ds,px,pv,p_yaw,p_lat,p_l,p_w")?;
    let is_field=std::env::var_os("JOINT_QA_EYE").is_some();
    loop{r.step(1); let Some(g)=r.green_tick() else {continue}; let w=r.world(); let ti=w.sim_tick()-g; if ti>duration*60 {break};
        for i in 0..CARS {let h=w.diagnostic_car_contact_force(VehicleId(i)).unwrap_or(0.0); if h>0.01 {writeln!(hits,"{ti},{},{h:.9}",i+1)?;}}
        if ti%3!=0 {continue}; let tr=w.track(); let cs=r.car_status();
        for i in 0..CARS {let id=VehicleId(i);let c=&cs[i];let d=w.driver(id).unwrap();let line=w.racing_line_of(id).unwrap();let traj=line.trajectory();let pl=d.plan();let ctrl=d.last_input();let p=pl.offset.as_ref().map(|o|o.lateral);let frame=tr.frame_at(c.s);let hard=d.safe_bound();let f=w.vehicles()[i].vehicle.state().forward();let psi=(f.x*frame.tangent.z-f.z*frame.tangent.x).atan2(f.x*frame.tangent.x+f.z*frame.tangent.z);let absline=|s:f64|traj.t_at(s)+p.as_ref().map_or(0.,|p|p.dt(tr,s));let k_own=p.as_ref().map_or_else(||traj.curvature_at(c.s),|p|p.kappa_path(tr,traj,c.s)); let hit=w.diagnostic_car_contact_force(id).unwrap_or(0.);let edge=(frame.width_right+c.t).min(frame.width_left-c.t);
            let (kind,mer)=match p.as_ref(){Some(LateralPath::Lane(l))=>("Lane",l.merge.map_or(f64::INFINITY,|m|m.x_m)),Some(LateralPath::Offset(_))=>("Offset",f64::INFINITY),Some(LateralPath::Settling(_))=>("Settling",f64::INFINITY),None=>("Solo",f64::INFINITY)};
            let (hold,_)=d.lane_debug();
            writeln!(x,"{ti},{},{:.6},{:.6},{:.6},{psi:.6},{:.6},{:.6},{:?},{:.7},{},{:.7},{:.8},{k_own:.8},{edge:.7},{hit:.7},{:.7},{kind},{mer:.5},{}",i+1,c.s,c.t,c.speed_mps,ctrl.brake,ctrl.throttle,d.target_restriction(),hard.0,hard.1.map_or(0,|k|k+1),pl.v_target,traj.curvature_at(c.s),absline(c.s),hold.is_some() as u8)?;
            if !is_field || !(130.0..=615.0).contains(&c.s){continue;} let o=d.perceived();let tv=d.traffic();let age=tv.snapshot().age_ticks().unwrap_or(999);let m=d.model();let body=&w.vehicles()[i].vehicle.params().dimensions;let a_psi=o.heading_error+traj.heading_offset_at(o.s);let y0=absline(o.s);
            let h=(0..=25).map(|j|format!("{:.5}",absline(o.s+5.*j as f64))).collect::<Vec<_>>().join(";");
            for q in tv.relative_cars(tr).filter(|q|(-55.0..=125.0).contains(&q.ds)) {writeln!(y,"{ti},{},{:.7},{:.7},{:.7},{a_psi:.7},{age},{:.7},{:.5},{:.5},{y0:.7},{h},{},{:.7},{:.7},{:.7},{:.7},{:.7},{:.5},{:.5}",i+1,o.s,o.t,o.speed,m.reaction_time,body.length*0.5,body.width*0.5,q.id+1,q.ds,q.t,q.s_dot,q.yaw_rel,q.t_dot,q.half_length,q.half_width)?;}
        }
    }
    Ok(())
}
