from pathlib import Path
p=Path("crates/sim-driver/src/driver.rs")
s=p.read_text(encoding="utf-8")
needle='''                    obs, s_p, perceived.t, v_p, psi_p, envelope, obs.ego_id == 6,
                );
            }'''
s=s.replace(needle,needle[:-13]+'''    let measured = if obs.ego_id == 4 {
                    // Observer-only peer row copied from #7's native ROADALIGN at this
                    // exact snapshot; use #5 only as independent vehicle-model control.
                    (441.021003, -3.074832, 41.343833, 0.000393)
                } else { (s_p, perceived.t, v_p, psi_p) };
                crate::start_ownership_witness::road_speed_envelope_probe(
                    obs, measured, envelope, obs.ego_id == 6, self.model.braking_skill, tau,
                );
            }''',1)
p.write_text(s,encoding="utf-8")
p=Path("crates/sim-driver/src/start_ownership_witness.rs")
s=p.read_text(encoding="utf-8")
s += r'''

/// Read-only backward/forward speed feasibility on this exact route. Use
/// the same 95% lateral utilization and the ordinary delivered brake bound.
pub(crate) fn road_speed_envelope_probe(
    obs: &crate::DriverObservation<'_>, snapshot: (f64,f64,f64,f64),
    envelope: &sim_line::PerformanceEnvelope, challenger: bool, skill: f64, tau: f64,
) {
    let (s0,t0,v0,yaw)=snapshot;
    let range = ((1116.0-s0)*2.0).ceil() as usize;
    let step=0.5;
    let a=Jet{q:t0,dq:yaw.tan(),ddq:0.0};
    let b=Jet{q:t0+if challenger{2.7}else{0.0},dq:0.0,ddq:0.0};
    let span=if challenger{80.0}else{40.0};
    let geometry: Vec<_>=(0..=range).map(|k|{
        let ds=k as f64*step;let s=s0+ds;let q=bridge(a,b,span,ds);let f=obs.track.frame_at(s);
        let h=(1.0-f.curvature*q.q).max(0.5);
        (s,q.q,q.dq,f.curvature/h+q.ddq,f.banking,h.hypot(q.dq))
    }).collect();
    let mut speeds: Vec<f64>=geometry.iter().map(|&(s,_,_,curv,bank,_)|{
        let mut lo=0.0;
        let mut hi=obs.speed_profile.v_at(obs.track.wrap_s(s)).min(v0);
        for _ in 0..30 {
            let m=0.5*(lo+hi);
            if m*m*curv.abs()<=0.95*envelope.max_lat_accel(m,bank,1.0,curv.signum()){lo=m;}else{hi=m;}
        }
        lo
    }).collect();
    let brake_at=|v:f64,k:f64,bank:f64| crate::interaction::brake_accel(envelope,v,k,skill,obs.own_aero_wake)
        .min(envelope.tyre_brake_decel(v,bank,1.0,v*v*k.abs()));
    for i in (0..range).rev() {
        let (_,_,_,curv,bank,metric)=geometry[i];
        let next=speeds[i+1];
        let cap=speeds[i];
        if cap <= next {continue;}
        let mut lo=next;
        let mut hi=cap;
        for _ in 0..30 {
            let m=0.5*(lo+hi);
            let travel=step*metric;
            if m*m-next*next <= 2.0*travel*brake_at(m,curv,bank) {lo=m;}else{hi=m;}
        }
        speeds[i]=lo;
    }
    let lag_dist=v0*tau;
    let usable=lag_dist/step;
    let min_lag=speeds.iter().take((usable.ceil() as usize+1).min(speeds.len())).copied().fold(f64::INFINITY,f64::min);
    let mut time=0.0;
    let mut prev=v0;
    eprintln!("ROADSPEED_ENTRY,{},{s0:.5},{v0:.5},{min_lag:.5},{tau:.5}",obs.ego_id+1);
    for (i,&(s,q,_,k,bank,metric)) in geometry.iter().enumerate(){
        let mut v=speeds[i];
        if i!=0 {
            let acceleration=envelope.drive_accel(prev,bank,1.0,k).max(0.0);
            v=v.min((prev*prev+2.0*step*metric*acceleration).sqrt());
            time+=2.0*step*metric/(prev+v).max(1.0);
        }
        let demand=if i==0{0.0}else{(prev*prev-v*v).max(0.0)/(2.0*step*metric)};
        let brake=brake_at(v,k,bank);
        let lat=envelope.max_lat_accel(v,bank,1.0,k.signum());
        eprintln!("ROADSPEED,{},{s:.4},{time:.5},{q:.5},{v:.5},{k:.7},{:.5},{:.5},{demand:.5},{brake:.5}",obs.ego_id+1,lat-v*v*k.abs(),brake-demand);
        prev=v;
    }
}
'''
p.write_text(s,encoding="utf-8")

