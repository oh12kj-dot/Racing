from pathlib import Path
p=Path('crates/sim-driver/src/driver.rs')
s=p.read_text(encoding='utf-8')
needle='            let stock = assess(&planned_t);'
s=s.replace(needle,needle+'''
            static EARLIER_ROUTE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            if *EARLIER_ROUTE.get_or_init(|| std::env::var_os("RACING_EARLIER_ROUTE_TRACE").is_some())
                && self.road_grid && obs.ego_id == 20 && (10.5..11.8).contains(&s_p)
                && view_fresh && view.is_complete() && !any_hazard && pit_cmd.is_none()
            {
                // A single diagnostic witness selected from physical replay,
                // not a car-dependent driving rule or look into peer intent.
                crate::start_ownership_witness::early_independent_lane_probe(
                    obs,(s_p,perceived.t,v_p,psi_p),envelope,&view.relative_cars(obs.track).collect::<Vec<_>>(),
                );
            }''',1)
p.write_text(s,encoding='utf-8')
p=Path('crates/sim-driver/src/start_ownership_witness.rs')
s=p.read_text(encoding='utf-8')
s += r'''

/// Lower-speed, pre-blend independent lane witness. The destination is
/// physical extra paint to the visible right/left, not a new grid slot.
/// We do not nominate a timed return or relinquish ordinary brake safeguards.
pub(crate) fn early_independent_lane_probe(
    obs:&crate::DriverObservation<'_>, state:(f64,f64,f64,f64),
    envelope:&sim_line::PerformanceEnvelope, peers:&[crate::PerceivedCar],
) {
    let (s0,t0,v,yaw)=state;
    let start=Jet{q:t0,dq:yaw.tan(),ddq:0.0};
    let end=Jet{q:t0+2.7,dq:0.0,ddq:0.0};
    let f=obs.track.frame_at(s0);
    // Single span from lateral authority and geometric curvature. No sweep,
    // alternative throttle, shifting grid positions, or jamming predetection.
    let goal_curvature=f.curvature/(1.0-f.curvature*end.q).max(0.5);
    let available=0.95*envelope.max_lat_accel(v,f.banking,1.0,goal_curvature.signum())/(v*v);
    let reserve=available-goal_curvature.abs();
    if reserve<=0.0 {
        eprintln!("EARLYLANE_NO_CURVATURE,{},{s0:.5},{t0:.5},{v:.5},{reserve:.6}",obs.sim_tick);
        return;
    }
    let span=(6.0*2.7/reserve).sqrt().max(35.0);
    let route=|d|bridge(start,end,span,d);
    let mut min_paint=f64::INFINITY;
    let mut min_lateral=f64::INFINITY;
    let mut min_cap=f64::INFINITY;
    for k in 0..=((450.0-s0)*2.0).ceil() as usize {
        let ds=k as f64*0.5; let s=s0+ds; let q=route(ds);
        let f=obs.track.frame_at(s);
        let kappa=f.curvature/(1.0-f.curvature*q.q).max(0.5)+q.ddq;
        let peak=0.95*envelope.max_lat_accel(v,f.banking,1.0,kappa.signum());
        let cap=if kappa.abs()>1e-8{(peak/kappa.abs()).sqrt()}else{v};
        min_cap=min_cap.min(cap.min(obs.speed_profile.v_at(obs.track.wrap_s(s))));
        min_lateral=min_lateral.min(peak-v*v*kappa.abs());
        let (r,l)=obs.corridor.white_bounds(s);
        min_paint=min_paint.min((q.q-r).min(l-q.q)-obs.ego_half_length*(q.dq.atan().abs()+0.10).sin()-0.35);
    }
    let Some(lead)=peers.iter().filter(|p| (6.0..25.0).contains(&p.ds) && (p.t-t0).abs()<1.9 && v-p.s_dot>1.5)
        .min_by(|a,b|a.ds.total_cmp(&b.ds)) else {return;};
    let clear_pass=(lead.ds+obs.ego_half_length+lead.half_length)/(v-lead.s_dot);
    let mut pure=(f64::INFINITY,0,0.0);
    let mut ordinary=(f64::INFINITY,0,0.0);
    // Hold actor's currently measured pace; test the launch transition and
    // through the first putative pass opportunity, never infer another
    // driver's hidden line. Winning the nominal time is not itself a permit.
    let time=(span/v).max(clear_pass).min(5.0);
    for k in 0..=200 {
        let dt=k as f64*time/200.0;
        let ds=v*dt;
        let q=route(ds);
        for p in peers {
            let rel_s=p.ds+(p.s_dot-v)*dt;
            let rel_t=p.t+(p.t_dot*dt).clamp(-1.0,1.0)-q.q;
            let e=q.dq.atan();
            let p_yaw=p.yaw_rel;
            let m=[e,e+std::f64::consts::FRAC_PI_2,p_yaw,p_yaw+std::f64::consts::FRAC_PI_2].into_iter().map(|a|{
                let ea=a-e;
                let pa=a-p_yaw;
                (rel_s*a.cos()+rel_t*a.sin()).abs()
                    -obs.ego_half_length*ea.cos().abs()-obs.ego_half_width*ea.sin().abs()
                    -p.half_length*pa.cos().abs()-p.half_width*pa.sin().abs()
            }).fold(f64::NEG_INFINITY,f64::max);
            if m<pure.0 {pure=(m,p.id+1,dt);}
            let lon=rel_s.abs()-obs.ego_half_length.hypot(obs.ego_half_width)
                -p.half_length.hypot(p.half_width)-0.70-0.4*dt-1.0*dt*dt;
            let lat=rel_t.abs()-obs.ego_half_width-p.half_width
                -obs.ego_half_length*(e.abs()+0.10).sin()-p.half_length*(p_yaw.abs()+0.10).sin()
                -0.30-0.20*dt-0.5*dt*dt;
            let m=lon.max(lat);
            if m<ordinary.0{ordinary=(m,p.id+1,dt);}
        }
    }
    eprintln!("EARLYLANE,{},{s0:.5},{t0:.5},{v:.5},{span:.5},{min_cap:.5},{min_paint:.5},{min_lateral:.5},{},{:.4},{:.4},{clear_pass:.4},{pure:?},{ordinary:?}",
        obs.sim_tick,lead.id+1,lead.ds,v-lead.s_dot);
    for p in peers.iter().filter(|p|p.ds.abs()<35.0) {
        eprintln!("EARLYPEER,{},{},{:.5},{:.5},{:.5},{:.5},{:.5}",obs.sim_tick,p.id+1,p.ds,p.t,p.s_dot,p.t_dot,p.yaw_rel);
    }
}
'''
p.write_text(s,encoding='utf-8')

