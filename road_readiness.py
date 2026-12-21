from pathlib import Path
p=Path('crates/sim-driver/src/start_ownership_witness.rs')
s=p.read_text(encoding='utf-8')
i=s.index('    for i in (0..range).rev()', s.index('pub(crate) fn road_speed_envelope_probe'))
j=s.index('    let lag_dist=v0*tau;',i)
raw=s[i:j].replace('    for i','        for i',1)
s=s[:i]+'    let backward = |speeds: &mut [f64]| {\n'+raw+'    };\n    backward(&mut speeds);\n    let mut retreat=speeds.clone();\n    let retreat_s=818.9185+v0*tau;\n    for (i,&(s,_,_,_,_,_)) in geometry.iter().enumerate(){\n        if s>=retreat_s {\n            let yield_v=(v0*v0-2.0*2.5*(s-retreat_s)).max(20.0_f64.powi(2)).sqrt();\n            retreat[i]=retreat[i].min(yield_v);\n        }\n    }\n    backward(&mut retreat);\n'+s[j:]
a=s.index('    let mut time=0.0;',j)
b=s.index('\n}',a)
old=s[a:b].replace('    for (i,','    for (tag, speeds) in [("ROADSPEED",&speeds),("ROADRETREAT",&retreat)] {\n        time=0.0; prev=v0;\n    for (i,',1).replace('eprintln!("ROADSPEED,{},','eprintln!("{tag},{},')
s=s[:a]+old+'\n    }\n    if challenger { road_monitored_escape_probe(obs,envelope,skill,tau,v0,b.q); }'+s[b:]
s += r'''

/// An ordinary observation-triggered backup reaches a second, painted strip.
/// Exact-pair observer calculation only, not a route command or altered brake.
fn road_monitored_escape_probe(obs:&crate::DriverObservation<'_>,env:&sim_line::PerformanceEnvelope,
    skill:f64,tau:f64,v0:f64,route_t:f64)
{
    const EVENT_S: f64=807.3439;
    const SEEN_INWARD_MPS: f64=0.5;
    const TURN_ACC:f64=2.0;
    const RAMP:f64=0.15;
    // Same nominal same-time predecessor and vehicle shapes as the counterexample.
    let peer_v=41.343833;
    let peer_t=-3.074832;
    let peer_l=4.595*0.5;
    let peer_w=1.890*0.5;
    let observed_at=SEEN_INWARD_MPS/TURN_ACC+RAMP*0.5;
    let response_at=observed_at+tau;
    let mut v=v0;let mut d=0.0;let mut start_escape=None;
    let mut min_sat=f64::INFINITY;
    let mut min_paint=f64::INFINITY;
    let mut min_lat=f64::INFINITY;
    let mut first_failure=None;
    for tick in 0..=300 {
        let t=tick as f64*0.01;
        if t>=response_at && start_escape.is_none() {start_escape=Some(d);}
        let x=start_escape.map_or(0.0,|d0|d-d0);
        let q=bridge(Jet{q:route_t,dq:0.0,ddq:0.0},Jet{q:route_t+2.0,dq:0.0,ddq:0.0},60.0,x);
        let frame=obs.track.frame_at(EVENT_S+d);
        let curv=frame.curvature/(1.0-frame.curvature*q.q).max(0.5)+q.ddq;
        let lateral=v*v*curv.abs();
        let lat_margin=env.max_lat_accel(v,frame.banking,1.0,curv.signum())-lateral;
        min_lat=min_lat.min(lat_margin);
        let (r,l)=obs.corridor.white_bounds(EVENT_S+d);
        min_paint=min_paint.min((q.q-r).min(l-q.q)-obs.ego_half_length*(q.dq.atan().abs()+0.10).sin()-0.35);
        let acc_int=if t<RAMP{t*t/(2.0*RAMP)}else{t-RAMP*0.5};
        let pos_int=if t<RAMP{t*t*t/(6.0*RAMP)}else{0.5*t*t-0.5*t*RAMP+RAMP*RAMP/6.0};
        // Counterpart stops turning once at the nominal challenged strip;
        // no indefinite adversarial pursuit of wherever the ego goes.
        let p_t=(peer_t+TURN_ACC*pos_int).min(route_t);
        let p_yaw=if p_t<route_t {(TURN_ACC*acc_int).atan2(peer_v)}else{0.0};
        let e_yaw=q.dq.atan();
        let gap_s=peer_v*t-d;
        let gap_t=p_t-q.q;
        let sat=[e_yaw,e_yaw+std::f64::consts::FRAC_PI_2,p_yaw,p_yaw+std::f64::consts::FRAC_PI_2].into_iter().map(|axis|{
            let e=axis-e_yaw;let p=axis-p_yaw;
            (gap_s*axis.cos()+gap_t*axis.sin()).abs()
                -obs.ego_half_length*e.cos().abs()-obs.ego_half_width*e.sin().abs()
                -peer_l*p.cos().abs()-peer_w*p.sin().abs()
        }).fold(f64::NEG_INFINITY,f64::max);
        min_sat=min_sat.min(sat);
        if first_failure.is_none() && (sat<=0.0 || lat_margin<0.0) { first_failure=Some((t,sat,lat_margin,d,q.q)); }
        let brake=if start_escape.is_some() {
            env.tyre_brake_decel(v,frame.banking,1.0,lateral)
                .min(crate::interaction::brake_accel(env,v,curv,skill,obs.own_aero_wake))
        } else {0.0};
        let next=(v-0.01*brake).max(1.0);
        d+=0.005*(v+next);v=next;
    }
    eprintln!("ROADESCAPE,{EVENT_S:.4},{observed_at:.4},{response_at:.4},{min_sat:.5},{min_paint:.5},{min_lat:.5},{first_failure:?}");
}
'''
p.write_text(s,encoding='utf-8')

