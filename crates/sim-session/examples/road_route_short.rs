//! Dry, read-only counterfactual paths for the same published R5/42 scene.
//! No driver intent, controller input, or committed route is changed.
use sim_core::{RacingLine,VehicleId};
use sim_driver::LateralPath;
use sim_line::PerformanceEnvelope;
use sim_session::{Pb2Config,RaceSession,StrategyArm};
use std::path::Path;
const DT:f64=1.0/40.0;
fn box2(l:f64,w:f64,p:f64)->(f64,f64) {
    (l*p.cos().abs()+w*p.sin().abs(),w*p.cos().abs()+l*p.sin().abs())
}
#[derive(Clone,Copy)]
struct Trial{delta:f64,join:f64,span:f64,ax:f64}
#[derive(Clone,Copy)]
struct Shot{y:f64,l:f64,w:f64,kap:f64,p:f64,g:f64,road:f64,paint:f64}
fn sample(line:&RacingLine,tr:&sim_track::Track,old:&LateralPath,own_s:f64,own_yaw:f64,
          error:f64,hl:f64,hw:f64,q:Trial,x:f64)->Shot{
    let s=tr.wrap_s(own_s+x);let fr=tr.frame_at(s);
    let t=((x-q.join)/q.span).clamp(0.,1.);
    let z=t*t*t*(10.-15.*t+6.*t*t);
    let dz=30.*t*t*(1.-t)*(1.-t)/q.span;
    let ddz=60.*t*(1.-t)*(1.-2.*t)/(q.span*q.span);
    let offset=old.dt(tr,s)+q.delta*z;
    let base=line.trajectory().t_at(s);
    let y=base+offset+error*(1.-x/42.).max(0.);
    let psi=if x==0. {own_yaw} else {
        (line.trajectory().heading_offset_at(s).tan()+old.dt1(tr,s)+q.delta*dz).atan()
    };
    let k=line.trajectory().curvature_at(s);
    let kap=k/(1.-k*offset).max(0.5)+old.dt2(tr,s)+q.delta*ddz;
    let(l,w)=box2(hl,hw,psi);
    let (mut road,mut paint)=(f64::INFINITY,f64::INFINITY);
    for dx in [-l,0.,l] {
        let s=tr.wrap_s(s+dx);let fr=tr.frame_at(s);let (lo,hi)=line.corridor().limit_bounds(s);
        road=road.min((hi-y).min(y-lo)-w-0.15);
        paint=paint.min((fr.width_left-y).min(fr.width_right+y)-w-0.15);
    }
    Shot{y,l,w,kap,p:fr.banking,g:fr.tangent.y,road,paint}
}
fn assess(w:&sim_core::World,raw:u64,a0:f64) {
    let id=VehicleId(5);
    let d=w.driver(id).unwrap();let own=d.perceived();let line=w.racing_line_of(id).unwrap();
    let tr=w.track();let tv=d.traffic();
    let Some(s0)=d.plan().offset.as_ref() else {return};
    let path=&s0.lateral;
    let params=w.vehicles()[id.0].vehicle.params();
    let env=PerformanceEnvelope::from_params(params);
    let grip=d.perceived_grip().unwrap_or(1.0);
    let error=own.t-line.trajectory().t_at(own.s)-path.dt(tr,own.s);
    let yaw=own.heading_error+line.trajectory().heading_offset_at(own.s);
    let hl=params.dimensions.length/2.;let hw=params.dimensions.width/2.;
    let delay=tv.snapshot().age_ticks().unwrap_or(999) as f64/60.
        +(d.model().reaction_time*60.).ceil()/60.+1./6.;
    let start=own.speed*delay+0.5*a0*delay*delay+3.0;
    let peers=tv.relative_cars(tr).collect::<Vec<_>>();
    let phase=d.engagement_status();
    eprintln!("ROUTEFRAME,{raw},{:.5},{:.4},{:.4},{a0:.4},{delay:.4},{:?},{},{:.5},{},{}",own.s,
        own.t,own.speed,s0.owner,phase.return_decision,path.target(),tv.is_complete(),peers.len());
    for delta in [0.0_f64,-1.35,-1.45,-1.55,-1.65,-1.75,-1.9,-2.1]{
        for span in [22.0_f64,24.,26.,28.,30.,32.,35.]{
            for ax in [-2.5_f64,-1.,0.,1.] {
                if delta==0. && span!=28. {continue}
                let q=Trial{delta,join:start,span,ax};
                let end=(1954.-own.s).max(q.join+q.span+24.0);
                let mut static_usable=f64::INFINITY;let mut static_paint=f64::INFINITY;
                for j in 0..=(end/2.).ceil() as usize {
                    let st=sample(line,tr,path,own.s,yaw,error,hl,hw,q,(j as f64*2.).min(end));
                    static_usable=static_usable.min(st.road);static_paint=static_paint.min(st.paint);
                }
                let mut v=own.speed;let mut a=a0;let mut x=0.;
                let mut first_a=f64::INFINITY;let mut first_id=0;
                let mut first_actual=f64::INFINITY;let mut actual_id=0;
                let mut entry_t=f64::INFINITY;let mut finish_t=f64::INFINITY;
                let mut latmax=0.0_f64;let mut usable=f64::INFINITY;
                let mut short_traffic=f64::INFINITY;let mut short_force=0.0_f64;
                let mut reached_speed=0.;
                for j in 0..=200 {
                    let T=j as f64*DT;
                    let st=sample(line,tr,path,own.s,yaw,error,hl,hw,q,x);
                    if x>q.join && entry_t.is_infinite() {entry_t=T}
                    if x>=q.join+q.span && finish_t.is_infinite() {finish_t=T;reached_speed=v;}
                    let lat=v*v*st.kap.abs();
                    let lim=env.max_lat_accel(v,st.p,grip,st.kap.signum()).max(1.);
                    let ratio=lat/lim;latmax=latmax.max(ratio);
                    usable=usable.min(st.road);
                    if T<=1.1 {short_force=short_force.max(ratio);}
                    for p in &peers {
                        let predicted_x=p.ds+p.s_dot*T-x;
                        let drift=(p.t_dot*T*(1.-0.22*T)).clamp(-8.0,8.0);
                        let (l,w)=box2(p.half_length,p.half_width,p.yaw_rel.abs()+0.045);
                        let signed_long=predicted_x.abs()-st.l-l;
                        let signed_lat=(p.t+drift-st.y).abs()-st.w-w;
                        let signed= signed_long.max(signed_lat);
                        if signed<0.0 && first_actual.is_infinite(){first_actual=T;actual_id=p.id+1;}
                        let xmargin=(predicted_x-4.32*T*T).max(-predicted_x-2.565*T*T)-st.l-l-0.33;
                        let ymargin=(p.t+drift.min(0.)-st.y).max(st.y-p.t-drift.max(0.))
                            -0.8775*T*T-st.w-w-0.26;
                        let adverse=xmargin.max(ymargin);
                        if T<=1.1 {short_traffic=short_traffic.min(adverse);}
                        if adverse<0.0 && first_a.is_infinite(){first_a=T;first_id=p.id+1;}
                    }
                    if !finish_t.is_infinite() && T>finish_t+delay+0.10 {break;}
                    let drive=(env.drive_accel(v,st.p,grip,st.kap.abs())-9.81*st.g);
                    let brake=(env.tyre_brake_decel(v,st.p,grip,lat)+9.81*st.g).max(0.);
                    if T>delay {a+=(q.ax-a).clamp(-7.*DT,7.*DT);}
                    v=(v+a.clamp(-brake,drive.max(-brake))*DT).max(0.);x+=v*DT;
                }
                eprintln!("ROUTETRY,{raw},{delta:.3},{span:.1},{ax:.2},{static_usable:.5},{static_paint:.5},{usable:.5},{latmax:.5},{short_traffic:.5},{short_force:.5},{first_a:.3},{first_id},{first_actual:.3},{actual_id},{entry_t:.3},{finish_t:.3},{reached_speed:.4}");
            }
        }
    }
}

fn main()->Result<(),Box<dyn std::error::Error>> {
    let a=std::env::args().collect::<Vec<_>>();
    let root=Path::new(&a[1]);
    let read=|p:&str|std::fs::read_to_string(root.join(p));
    let mut r=RaceSession::new_with_config(&read("tracks/aoyama_ring.track.json")?,&read("vehicles/gt_proto_a.spec.json")?,
        &read("tracks/aoyama_ring.pit.json")?,42,StrategyArm::All,&Pb2Config::app_road())?;
    r.configure_venue_walls(&read("tracks/aoyama_ring.venue.json")?)?;
    let ts=[2844_u64,3264,3540,3624,3648,3720,3774,3780,3792,3804,3816,3846];
    let mut history=[0.0_f64;13];
    loop {
        r.step(1);let w=r.world();let raw=w.sim_tick();
        if raw>*ts.last().unwrap(){break}
        let v=w.driver(VehicleId(5)).unwrap().perceived().speed;
        history[(raw%13) as usize]=v;
        if ts.contains(&raw) {
            let previous=history[((raw+1)%13) as usize];
            assess(w,raw,((v-previous)*5.).clamp(-11.0,7.0));
        }
    }
    Ok(())
}
