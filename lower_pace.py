from pathlib import Path
p=Path('crates/sim-driver/src/driver.rs')
s=p.read_text(encoding='utf-8')
s=s.replace('obs,(s_p,perceived.t,v_p,psi_p),envelope,&view.relative_cars(obs.track).collect::<Vec<_>>(),','obs,(s_p,perceived.t,v_p,psi_p),envelope,&view.relative_cars(obs.track).collect::<Vec<_>>(), self.model.braking_skill,tau,',1)
p.write_text(s,encoding='utf-8')
p=Path('crates/sim-driver/src/start_ownership_witness.rs')
s=p.read_text(encoding='utf-8')
i=s.index('pub(crate) fn early_independent_lane_probe')
tail=s[i:]
tail=tail.replace('    envelope:&sim_line::PerformanceEnvelope, peers:&[crate::PerceivedCar>,','    envelope:&sim_line::PerformanceEnvelope, peers:&[crate::PerceivedCar>,',1)
tail=tail.replace('    envelope:&sim_line::PerformanceEnvelope, peers:&[crate::PerceivedCar],','    envelope:&sim_line::PerformanceEnvelope, peers:&[crate::PerceivedCar], skill:f64, tau:f64,',1)
s=s[:i]+tail
i=s.index('    for p in peers.iter().filter(|p|p.ds.abs()<35.0)',i)
s=s[:i]+'''    // Only the selected central observation is used for the pace follow-up.
    // The per-station speed solver carries this same route through s450,
    // without changing the accelerating/starting policy or forcing a merge.
    if (11.0..11.2).contains(&s0) {
        let step=0.5;
        let n=((450.0-s0)/step).ceil() as usize;
        let g:Vec<_>=(0..=n).map(|i|{
            let d=i as f64*step; let s=s0+d; let q=route(d); let f=obs.track.frame_at(s);
            let h=(1.0-f.curvature*q.q).max(0.5);
            (s,q.q,q.dq,f.curvature/h+q.ddq,f.banking,h.hypot(q.dq))
        }).collect();
        let mut caps:Vec<_>=g.iter().map(|&(s,_,_,k,bank,_)|{
            let mut lo=0.0; let mut hi=obs.speed_profile.v_at(obs.track.wrap_s(s)).min(v);
            for _ in 0..28 {
                let m=0.5*(lo+hi);
                if m*m*k.abs()<=0.95*envelope.max_lat_accel(m,bank,1.0,k.signum()){lo=m;}else{hi=m;}
            }
            lo
        }).collect();
        let brake=|v:f64,k:f64,b:f64|crate::interaction::brake_accel(envelope,v,k,skill,obs.own_aero_wake)
            .min(envelope.tyre_brake_decel(v,b,1.0,v*v*k.abs()));
        for j in (0..n).rev(){
            let (_,_,_,k,b,metric)=g[j];
            let (_,_,_,k2,b2,metric2)=g[j+1];
            let y=caps[j+1];
            if caps[j]<=y {continue;}
            let (mut lo,mut hi)=(y,caps[j]);
            for _ in 0..28{
                let m=0.5*(lo+hi);
                let b=brake(m,k,b).min(brake(m,k2,b2));
                if m*m-y*y <= 2.0*step*metric.min(metric2)*b {lo=m;}else{hi=m;}
            }
            caps[j]=lo;
        }
        let lag_min=caps.iter().take((v*tau/step).ceil() as usize+1).copied().fold(f64::INFINITY,f64::min);
        eprintln!("EARLYPACE_ENTRY,{v:.5},{tau:.5},{lag_min:.5}");
        let (mut time,mut prev)=(0.0,v);
        for (j,&(s,q,dq,k,b,metric)) in g.iter().enumerate(){
            let mut speed=caps[j];
            if j>0 {
                speed=speed.min((prev*prev+2.0*step*metric*envelope.drive_accel(prev,b,1.0,k).max(0.0)).sqrt());
                time+=2.0*step*metric/(prev+speed).max(1.0);
            }
            eprintln!("EARLYPACE,{s:.4},{time:.5},{q:.5},{dq:.5},{speed:.5},{k:.7}");
            prev=speed;
        }
    }
'''+s[i:]
p.write_text(s,encoding='utf-8')

