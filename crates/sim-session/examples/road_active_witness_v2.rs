//! Isolated, read-only observation of the published ROAD configuration.
use sim_core::VehicleId;
use sim_session::{Pb2Config,RaceSession,StrategyArm,CARS};
use std::{fs::File,io::{BufWriter,Write},path::Path};

fn main()->Result<(),Box<dyn std::error::Error>> {
    let a=std::env::args().collect::<Vec<_>>();
    let seed=a[1].parse::<u64>()?;
    let out=&a[2];
    let seconds=a[3].parse::<u64>()?;
    let assets=Path::new(&a[4]);
    let read=|p:&str| std::fs::read_to_string(assets.join(p));
    let cfg=Pb2Config::app_road();
    let mut r=RaceSession::new_with_config(
        &read("tracks/aoyama_ring.track.json")?,&read("vehicles/gt_proto_a.spec.json")?,
        &read("tracks/aoyama_ring.pit.json")?,seed,StrategyArm::All,&cfg)?;
    r.configure_venue_walls(&read("tracks/aoyama_ring.venue.json")?)?;
    let mut f=BufWriter::new(File::create(format!("{out}.csv"))?);
    let mut ey=BufWriter::new(File::create(format!("{out}.eyes"))?);
    let mut pace=BufWriter::new(File::create(format!("{out}.pace"))?);
    writeln!(pace,"tick,car,profile,corner,braking,pace,path")?;
    writeln!(f,"tick,raw,car,pos,lap,s,t,v,yaw,br,th,key,v_target,hard,hard_id,plan_safe,hard_brake,free,following,abort,phase,phase_start,phase_id,decision,decision_id,return_gate,setup_gate,owner,path_start,path_end,path_remaining,target_offset,side_wanted,side_projected,side_delta,guide,profile_a,profile_b,profile_c,profile_d,curvature,width_l,width_r,contact,half_l,half_w,age,state,compound")?;
    writeln!(ey,"tick,car,self_s,self_t,self_v,self_yaw,peer,ds,t,v,drift,yaw,half_l,half_w,route_t,route_mid,curvature")?;
    eprintln!("ROAD_RUN,seed={seed},class=ROAD,field={CARS},specs=13,laps={},no_pit=true",cfg.total_laps);
    loop {
        r.step(1);
        let Some(green)=r.green_tick() else {continue};
        let w=r.world(); let raw=w.sim_tick(); let tick=raw-green;
        if tick>seconds*60 {break}
        if tick%12!=0 {continue}
        let status=r.car_status(); let track=w.track();
        if tick%600==0 {
            // Flush useful complete intervals to make status independent of the finish.
            f.flush()?;ey.flush()?;pace.flush()?;
            eprintln!("ROAD_PROGRESS,seed={seed},green_s={:.1},leader_laps={}",tick as f64/60.,status.iter().map(|q|q.laps).max().unwrap_or(0));
        }
        for (i,at) in status.iter().enumerate() {
            let id=VehicleId(i);
            let d=w.driver(id).unwrap();
            let line=w.racing_line_of(id).unwrap(); let trajectory=line.trajectory();
            let profile=line.speed_profile();
            let p=d.plan();
            let path=p.offset.as_ref().map(|o|o.lateral);
            let env=&w.vehicles()[i].vehicle.params().dimensions;
            let v=w.vehicles()[i].vehicle.state().forward(); let frame=track.frame_at(at.s);
            let yaw=(v.x*frame.tangent.z-v.z*frame.tangent.x).atan2(v.x*frame.tangent.x+v.z*frame.tangent.z);
            let ctrl=d.last_input();
            let (hard,hard_id)=d.safe_bound(); let (free,following)=d.gap_speeds();
            let (side_wanted,side_projected,side_delta)=d.side_clearance_debug();
            let own=d.perceived(); let tv=d.traffic(); let age=tv.snapshot().age_ticks().unwrap_or(999);
            let en=d.engagement_status();
            let (phase,phase_start,phase_id)=en.belief.map_or(("-".to_owned(),0,0),|q|(format!("{:?}",q.phase),q.phase_entered_at,q.opponent+1));
            let owner=p.offset.as_ref().map_or("-".to_owned(),|x|format!("{:?}",x.owner));
            let a0=path.as_ref().map_or(f64::NAN,|x|x.start_s());
            let span=path.as_ref().map_or(f64::NAN,|x|x.span());
            let offset=path.as_ref().map_or(0.0,|x|x.target());
            let remain=if path.is_some(){span-track.signed_delta_s(a0,own.s)}else{f64::NAN};
            let t_at=|s:f64| {let s=track.wrap_s(s);trajectory.t_at(s)+path.as_ref().map_or(0.0,|x|x.dt(track,s))};
            let k_at=|s:f64| {let s=track.wrap_s(s);path.as_ref().map_or_else(||trajectory.curvature_at(s),|x|x.kappa_path(track,trajectory,s))};
            let profile_at=|ds:f64|profile.v_at(track.wrap_s(at.s+ds));
            let planned=t_at(at.s);
            let state=at.run_state;
            let contact=w.diagnostic_car_contact_force(id).unwrap_or(0.0);
            let room=at.s;
            let [x0,x1,x2,x3,x4]=d.free_parts();
            writeln!(pace,"{tick},{},{x0:.5},{x1:.5},{x2:.5},{x3:.5},{x4:.5}",at.car+1)?;
            writeln!(f,"{tick},{raw},{},{},{},{room:.6},{:.6},{:.5},{yaw:.5},{:.5},{:.5},{:?},{:.5},{hard:.5},{},{:.5},{:.5},{free:.5},{following:.5},{:.5},{phase},{phase_start},{phase_id},{},{},{},{},{owner},{a0:.4},{span:.4},{remain:.4},{offset:.5},{side_wanted:.4},{side_projected:.4},{side_delta:.5},{planned:.5},{:.5},{:.5},{:.5},{:.5},{:.6},{:.4},{:.4},{contact:.6},{:.4},{:.4},{age},{state},{}",
                at.car+1,at.position,at.laps,at.t,at.speed_mps,ctrl.brake,ctrl.throttle,d.target_restriction(),p.v_target,
                hard_id.map_or(0,|x|x+1),p.safe_v,p.safe_brake_decel.unwrap_or(f64::INFINITY),d.qa_road_abort().unwrap_or(f64::INFINITY),
                en.decision,en.decision_opponent.map_or(0,|x|x+1),en.return_decision,en.setup_decision,
                profile_at(0.),profile_at(30.),profile_at(60.),profile_at(100.),k_at(at.s),frame.width_left,frame.width_right,
                env.length*0.5,env.width*0.5,at.compound_id)?;
            if tick>720 && (at.speed_mps<27.0 || phase=="Abort" || p.v_target<22.5 || d.qa_road_abort().is_some()) {
                let e_yaw=own.heading_error+trajectory.heading_offset_at(own.s);
                for peer in tv.relative_cars(track).filter(|q|(-75.0..=135.0).contains(&q.ds)) {
                    writeln!(ey,"{tick},{},{:.6},{:.5},{:.5},{e_yaw:.6},{},{:.5},{:.5},{:.5},{:.5},{:.6},{:.4},{:.4},{:.5},{:.5},{:.6}",
                        at.car+1,own.s,own.t,own.speed,peer.id+1,peer.ds,peer.t,peer.s_dot,peer.t_dot,peer.yaw_rel,
                        peer.half_length,peer.half_width,t_at(own.s+peer.ds),t_at(own.s+peer.ds*0.5),k_at(own.s))?;
                }
            }
        }
        if status.iter().enumerate().all(|(i,c)|r.checker_crossing(i).is_some() || c.dnf_reason!=0) { f.flush()?;ey.flush()?;pace.flush()?;break; }
    }
    let finish=(0..CARS).filter_map(|i|r.checker_crossing(i).map(|x|(i+1,x))).collect::<Vec<_>>(); eprintln!("ROAD_DONE,seed={seed},checker={finish:?}");
    Ok(())
}
