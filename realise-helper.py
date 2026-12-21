from pathlib import Path
q=Path('crates/sim-driver/src')
p=q/'lateral.rs';s=p.read_text(encoding='utf-8')
s=s.replace('    pub(crate) exempt_clamped_heading: bool,','    pub(crate) exempt_clamped_heading: bool,\n    pub(crate) realise_engagement: bool,')
s=s.replace('            exempt_clamped_heading: false,','            exempt_clamped_heading: false,\n            realise_engagement: false,')
i=s.index('/// Gate G for a path as the Planner **realises** it')
helper='''/// C2 upper stop for constant bounds, never outside the upper limit.
fn smooth_ceiling(x:f64, cap:f64, band:f64)->f64 {
    let d=x-cap;
    if d<=-band {return x;}
    if d>=band {return cap;}
    let u=(d+band)/(2.0*band);
    x-band*u*u*u*(2.0-u)
}

/// Canonical physical engagement offset. Outside the bounded blend region
/// preserve existing raw offsets/derivatives exactly.
pub(crate) fn realised_engagement_point(
    track:&Track, trajectory:&Trajectory, corridor:&Corridor, half_width:f64,
    path:&LateralPath, s:f64,
)->(f64,f64,f64,bool) {
    const BLEND:f64=0.45;
    let q_at=|x:f64| {
        let x=track.wrap_s(x);
        let (lo,hi)=engagement_bounds(corridor,x,half_width);
        let reference=trajectory.t_at(x);
        let q=path.dt(track,x);
        let raw=reference+q;
        if hi-lo<=2.0*BLEND {return ((lo+hi)*0.5-reference,true);}
        if raw>=lo+BLEND && raw<=hi-BLEND {return (q,false);}
        let t=-smooth_ceiling(-smooth_ceiling(raw,hi,BLEND),-lo,BLEND);
        (t-reference,true)
    };
    let (c,hit)=q_at(s);
    let (m,lo)=q_at(s-REALISED_FD_M);
    let (p,hi)=q_at(s+REALISED_FD_M);
    if !(hit||lo||hi) {return (c,path.dt1(track,s),path.dt2(track,s),false);}
    (c,(p-m)/(2.0*REALISED_FD_M),(p-2.0*c+m)/(REALISED_FD_M*REALISED_FD_M),true)
}

pub(crate) fn realised_engagement_kappa(
    track:&Track, trajectory:&Trajectory, corridor:&Corridor, half_width:f64,
    path:&LateralPath,s:f64,
)->f64 {
    let (q,_,d2,clipped)=realised_engagement_point(track,trajectory,corridor,half_width,path,s);
    if !clipped {return path.kappa_path(track,trajectory,s);}
    let k=trajectory.curvature_at(s);
    k/(1.0-k*q).max(0.5)+d2
}

'''
s=s[:i]+helper+s[i:]
i=s.index('    let q_eff = |x: f64|',s.index('pub(crate) fn check_geometry_realised'))
j=s.index('        let v_eval =',i)
s=s[:i]+'''    for dist in ctx.sample_distances(path, start, length) {
        let s = ctx.track.wrap_s(start + dist);
        let (q,d,e,clamped)=realised_engagement_point(
            ctx.track,ctx.trajectory,ctx.corridor,0.5*ctx.vehicle_width,path,s);
'''+s[j:]
s=s.replace('''        // Amendment 4 A: along the bound the realised path runs along the track edge.''','''        let body_clearance=g.body_clearance+BODY_CLEARANCE_M-0.10;
        report.body_ok &= body_clearance>=0.0;
        report.min_body_clearance=report.min_body_clearance.min(body_clearance);
        // Amendment 4 A: along the bound the realised path runs along the track edge.''')
a='    report.pass =\n        report.denominator_ok && report.heading_ok && report.envelope_ok && report.points > 0;'
assert s.count(a)==1
s=s.replace(a,a.replace('&& report.points','&& report.body_ok && report.points'))
p.write_text(s,encoding='utf-8')
p=q/'traffic_gate.rs';s=p.read_text(encoding='utf-8')
a='        let q = query.path.dt(track, s_ego);\n        let slope = query.path.dt1(track, s_ego);'
b='''        let (q,slope)=if ctx.realise_engagement {
            let (q,d,_,_)=crate::lateral::realised_engagement_point(
                track,ctx.trajectory,ctx.corridor,0.5*ctx.vehicle_width,query.path,s_ego);
            (q,d)
        }else{(query.path.dt(track,s_ego),query.path.dt1(track,s_ego))};'''
assert s.count(a)==1;p.write_text(s.replace(a,b),encoding='utf-8')
p=q/'engagement.rs';s=p.read_text(encoding='utf-8')
a='        ctx.exempt_clamped_heading = exempt_clamped_heading;'
assert s.count(a)==1;p.write_text(s.replace(a,a+'\n        ctx.realise_engagement = true;'),encoding='utf-8')
