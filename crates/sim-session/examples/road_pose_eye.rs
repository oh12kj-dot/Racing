//! Short, read-only Windows ROAD pose verification. No actuator or path changes.
use sim_core::{RacingLine,VehicleId};
use sim_driver::LateralPath;
use sim_line::PerformanceEnvelope;
use sim_session::{Pb2Config,RaceSession,StrategyArm};
use std::path::Path;

const STEP:f64=1.0/60.0;
fn ext(l:f64,w:f64,psi:f64)->(f64,f64){
    (l*psi.cos().abs()+w*psi.sin().abs(),w*psi.cos().abs()+l*psi.sin().abs())
}
fn absolute(line:&RacingLine,track:&sim_track::Track,path:&LateralPath,s:f64)->(f64,f64,f64){
    let f=track.wrap_s(s);
    (line.trajectory().t_at(f)+path.dt(track,f),
     (line.trajectory().heading_offset_at(f).tan()+path.dt1(track,f)).atan(),
     path.kappa_path(track,line.trajectory(),f))
}

#[allow(clippy::too_many_arguments)]
fn sweep(
    w:&sim_core::World, id:VehicleId, raw:u64, colour:&str, horizon:f64,
    requested:f64, a_old:f64, reaction:f64, adverse:f64,
){
    let track=w.track();
    let driver=w.driver(id).unwrap();
    let e=driver.perceived();
    let line=w.racing_line_of(id).unwrap();
    let tv=driver.traffic();
    let Some(plan)=driver.plan().offset.as_ref() else {
        eprintln!("ROADPOSE,NOPATH,{raw},{colour}");return;
    };
    let path=&plan.lateral;
    let params=w.vehicles()[id.0].vehicle.params();
    let envelope=PerformanceEnvelope::from_params(params);
    let half_l=params.dimensions.length*0.5;
    let half_w=params.dimensions.width*0.5;
    let grip=driver.perceived_grip().unwrap_or(1.0);
    let init=absolute(line,track,path,e.s);
    let error=e.t-init.0;
    let mut speed=e.speed;
    let mut acc=a_old;
    let mut dist=0.;
    let mut worst_lat=0.0_f64;
    let mut min_drive=f64::INFINITY;
    let mut paint=f64::INFINITY;
    let mut usable=f64::INFINITY;
    let mut signed=f64::INFINITY;
    let mut signed_at=0.;
    let mut actor=0;
    let mut time_edge=f64::INFINITY;
    let mut min_held_acc=f64::INFINITY;
    let mut cap_hit=false;
    let peers=tv.relative_cars(track).collect::<Vec<_>>();
    for k in 0..=(horizon/STEP).ceil() as usize {
        let t=(k as f64*STEP).min(horizon);
        let s=track.wrap_s(e.s+dist);
        let f=track.frame_at(s);
        let (y,heading,kappa)=absolute(line,track,path,s);
        let y=y+error*(1.0-dist/40.0).max(0.);
        let psi=if k==0 {e.heading_error+line.trajectory().heading_offset_at(e.s)} else {heading};
        let (l,q)=ext(half_l,half_w,psi);
        // The old route is frozen; the physical body/edge check is independent of native return T.
        for ds in [-l,0.0,l] {
            let z=track.wrap_s(s+ds);
            let h=track.frame_at(z);
            let (lo,hi)=line.corridor().limit_bounds(z);
            let p=(h.width_left-y).min(h.width_right+y)-q-0.15;
            let road=(hi-y).min(y-lo)-q-0.15;
            paint=paint.min(p);usable=usable.min(road);
            if road<0.0 {time_edge=time_edge.min(t);}
        }
        let kappa_abs=kappa.abs();
        let lateral=speed*speed*kappa_abs;
        let lat_max=envelope.max_lat_accel(speed,f.banking,grip,kappa.signum()).max(1.);
        worst_lat=worst_lat.max(lateral/lat_max);
        // Already side-load-adjusted. Do not charge that same lateral tire force twice.
        let drive=envelope.drive_accel(speed,f.banking,grip,kappa_abs)-9.81*f.tangent.y;
        let brake=(envelope.tyre_brake_decel(speed,f.banking,grip,lateral)+9.81*f.tangent.y).max(0.0);
        min_drive=min_drive.min(drive);
        if t>reaction {
            acc+=(requested-acc).clamp(-7.*STEP,7.*STEP);
        }
        let physical=acc.clamp(-brake,drive.max(-brake));
        min_held_acc=min_held_acc.min(physical);
        if (physical-acc).abs()>0.15 {cap_hit=true;}
        for peer in &peers {
            let ds=peer.ds+peer.s_dot*t-dist;
            let d=(peer.t_dot*t*(1.-0.22*t)).clamp(-8.0,8.0);
            let (pl,pw)=ext(peer.half_length,peer.half_width,peer.yaw_rel.abs()+0.05);
            let lon=(ds-3.2*adverse*t*t).max(-ds-1.9*adverse*t*t)-l-pl-0.33;
            let lat=(peer.t+d.min(0.)-y).max(y-peer.t-d.max(0.))-0.65*adverse*t*t-q-pw-0.26;
            let sep=lon.max(lat);
            if sep<signed {signed=sep;signed_at=t;actor=peer.id+1}
        }

        speed=(speed+physical*STEP).max(0.);
        dist+=speed*STEP;
    }
    // Scalar geometric stopping-distance support check only; trajectory changes after
    // the horizon still need recertification. Conservative real brake from this pose.
    let f=track.frame_at(e.s);
    let k=init.2.abs();
    let braking=(envelope.tyre_brake_decel(e.speed,f.banking,grip,e.speed*e.speed*k)*0.55).clamp(0.35,6.0);
    let stop=e.speed*reaction+e.speed*e.speed/(2.*braking);
    let mut geom_stop=f64::INFINITY;
    let mut edge_station=f64::INFINITY;
    for j in 0..=(stop/2.).ceil() as usize {
        let x=(j as f64*2.).min(stop);
        let s=track.wrap_s(e.s+x);
        let (y,psi,_)=absolute(line,track,path,s);
        let y=y+error*(1.-x/40.).max(0.);
        let (l,w)=ext(half_l,half_w,psi);
        for ds in [-l,0.0,l] {
            let (lo,hi)=line.corridor().limit_bounds(track.wrap_s(s+ds));
            let q=(hi-y).min(y-lo)-w-0.15;
            geom_stop=geom_stop.min(q);
            if q<0. {edge_station=edge_station.min(x);}
        }
    }
    let brake=driver.last_input().brake;
    let hard=driver.safe_bound();
    let target=driver.plan().v_target;
    let free=driver.free_parts().into_iter().fold(f64::INFINITY,f64::min);
    let en=driver.engagement_status();
    eprintln!("ROADPOSE,{raw},{colour},{},{:?},{},{:.4},{:.4},{:.4},{brake:.4},{target:.4},{:.4},{free:.4},{:.4},{a_old:.4},{reaction:.4},{horizon:.3},{requested:.3},{adverse:.2},{paint:.4},{usable:.4},{worst_lat:.4},{min_drive:.4},{min_held_acc:.4},{cap_hit},{signed:.4},{actor},{signed_at:.4},{time_edge:.4},{stop:.3},{geom_stop:.4},{edge_station:.4},{}",
        id.0+1,plan.owner,tv.is_complete(),e.s,e.t,e.speed,hard.0,driver.qa_road_abort().unwrap_or(f64::INFINITY),en.return_decision);
}

fn main()->Result<(),Box<dyn std::error::Error>> {
    let a=std::env::args().collect::<Vec<_>>();
    let seed=a[1].parse::<u64>()?;
    let assets=Path::new(&a[2]);
    let read=|p:&str|std::fs::read_to_string(assets.join(p));
    let cfg=Pb2Config::app_road();
    let mut r=RaceSession::new_with_config(&read("tracks/aoyama_ring.track.json")?,&read("vehicles/gt_proto_a.spec.json")?,
        &read("tracks/aoyama_ring.pit.json")?,seed,StrategyArm::All,&cfg)?;
    r.configure_venue_walls(&read("tracks/aoyama_ring.venue.json")?)?;
    let early=[(2844,6,"actual_alongside"),(3150,6,"early_move_probe"),(3600,6,"rear_control"),
        (3624,6,"held_positive_before"),(3648,6,"held_positive"),(3846,6,"late_edge"),(3948,6,"late_brake")];
    let next=[(4776,21,"passive_early_actor"),(4920,21,"passive_hard_control"),
        (5304,21,"passive_held_positive"),(5376,21,"passive_held_braking"),
        (10092,13,"actual_alongside"),(10464,13,"active_held_early"),(10776,13,"upstream_probe"),
        (10872,13,"before_edge"),(10920,13,"before_pinched_hold"),(11028,13,"late_edge")];
    let anchors:&[(u64,usize,&str)]=if seed==42 {&early}else{&next};
    let mut hist=[[f64::NAN;13];24];
    loop {
        r.step(1);
        let w=r.world();let raw=w.sim_tick();
        if raw>anchors.last().unwrap().0 {break}
        let n=(raw%13) as usize;
        let p=((raw+1)%13) as usize;
        for (i,h) in hist.iter_mut().enumerate() {
            h[n]=w.driver(VehicleId(i)).unwrap().perceived().speed;
        }
        for (_,car,label) in anchors.iter().filter(|q|q.0==raw) {
            let id=VehicleId(*car-1);
            let d=w.driver(id).unwrap();
            let v=d.perceived().speed;
            let a_old=((v-hist[id.0][p])/(12.*STEP)).clamp(-11.,7.);
            let age=d.traffic().snapshot().age_ticks().unwrap_or(999) as f64*STEP;
            let reaction=age+(d.model().reaction_time/STEP).ceil()*STEP+0.5/3.;
            // 0.8 and 1.1s on exactly the same held path, including true rear controls.
            for h in [0.8,1.1] {
                for requested in [-1.,0.,1.] {
                    for adverse in [1.0,1.35] {sweep(w,id,raw,label,h,requested,a_old,reaction,adverse);}
                }
            }
        }
    }
    Ok(())
}
