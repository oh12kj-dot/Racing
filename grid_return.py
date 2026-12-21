from pathlib import Path
p=Path('crates/sim-driver/src/lateral.rs')
s=p.read_text(encoding='utf-8')
i=s.index('/// Origin of the two columns')
s=s[:i]+'''/// Finite additive grid route that departs and rejoins the same ordinary guide.
/// The offset jet is zero at both outer endpoints.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GridReturn {
    pub x0: f64,
    pub span: f64,
    pub midpoint: (f64, f64, f64),
}

impl GridReturn {
    fn delta(self, x: f64) -> (f64, f64, f64) {
        let d=x-self.x0;
        if !(0.0..self.span).contains(&d) { return (0.0,0.0,0.0); }
        let half=0.5*self.span;
        let second=d>half;
        let u=if second {(self.span-d)/half}else{d/half};
        let (q,dq,ddq)=self.midpoint;
        let q1=half*dq*if second {-1.0}else{1.0};
        let q2=half*half*ddq;
        let c3=10.0*q-4.0*q1+0.5*q2;
        let c4=-15.0*q+7.0*q1-q2;
        let c5=6.0*q-3.0*q1+0.5*q2;
        let p=u*u*u*(c3+u*(c4+u*c5));
        let p1=u*u*(3.0*c3+u*(4.0*c4+u*5.0*c5))/half*if second {-1.0}else{1.0};
        let p2=u*(6.0*c3+u*(12.0*c4+u*20.0*c5))/(half*half);
        (p,p1,p2)
    }
}

'''+s[i:]
s=s.replace('    pub merge: Option<LaneMerge>,\n}', '    pub merge: Option<LaneMerge>,\n    local_return: Option<GridReturn>,\n}',1)
s=s.replace('paired_start, samples, gs, merge: None }','paired_start, samples, gs, merge: None, local_return: None }',1)
needle='    pub(crate) fn paired_hold(&self, track: &Track, s: f64) -> bool {'
s=s.replace(needle,'''    pub(crate) fn with_local_return(mut self, path: GridReturn) -> Option<Self> {
        if self.merge.is_some() || self.local_return.is_some() || path.span <= 0.0
            || path.x0 < 0.0 || path.x0+path.span > LANE_WINDOW_M
        { return None; }
        self.local_return=Some(path);
        Some(self)
    }

'''+needle,1)
s=s.replace('        (dt, dt1, dt2)\n    }\n\n    /// The merge has finished', '''        let (r,r1,r2)=self.local_return.map_or((0.0,0.0,0.0), |p| p.delta(x));
        // Preserve bitwise legacy behavior when no proposal was selected.
        if self.local_return.is_none() {(dt,dt1,dt2)} else {(dt+r,dt1+r1,dt2+r2)}
    }

    /// The merge has finished''',1)
s += '''
#[test]
fn local_grid_return_matches_ordinary_guide_at_both_ends() {
    let r=GridReturn { x0: 100.0, span: 80.0, midpoint:(1.0,0.025,-0.001) };
    assert_eq!(r.delta(100.0),(0.0,0.0,0.0));
    assert_eq!(r.delta(180.0),(0.0,0.0,0.0));
    let middle=r.delta(140.0);
    assert!((middle.0-1.0).abs()<1e-12 && (middle.1-0.025).abs()<1e-12 && (middle.2+0.001).abs()<1e-12);
    for (x, expected) in [(100.00001,(0.,0.,0.)),(139.99999,middle),(140.00001,middle),(179.99999,(0.,0.,0.))] {
        let v=r.delta(x);
        assert!((v.0-expected.0).abs()<1e-6);
        assert!((v.1-expected.1).abs()<1e-6);
        assert!((v.2-expected.2).abs()<1e-6);
    }
}
'''
p.write_text(s,encoding='utf-8')
p=Path('crates/sim-driver/src/start_ownership_witness.rs')
s=p.read_text(encoding='utf-8').replace('stock: &dyn Fn(f64)->f64, peers:&[crate::PerceivedCar],\n) {','stock: &dyn Fn(f64)->f64, peers:&[crate::PerceivedCar],\n) -> Option<Jet> {',1).replace('    if v<=5.0{return;}','    if v<=5.0{return None;}',1)
i=s.rfind('\n}')
s=s[:i]+'''
    if s>=280.0 && blockers>0 && paint>0.0 && keep_conflict.1>0.0 {
        Some(keep(v*TMAX))
    } else { None }
'''+s[i:]
s=s.replace('struct Jet {\n    q: f64,\n    dq: f64,\n    ddq: f64,','pub(crate) struct Jet {\n    pub(crate) q: f64,\n    pub(crate) dq: f64,\n    pub(crate) ddq: f64,',1)
s += r'''

/// Test both halves of the exact finite path using the same LateralPath
/// implementation as ordinary interaction/controller curvature evaluation.
pub(crate) fn finite_grid_return_probe(
    obs:&crate::DriverObservation<'_>, ego:(f64,f64,f64,f64), path:crate::LateralPath,
    horizon:f64, peers:&[crate::PerceivedCar], envelope:&sim_line::PerformanceEnvelope,
) -> (f64,f64,f64,u32,f64) {
    let (s0,t0,v,_)=ego;
    let mut paint=f64::INFINITY;
    let mut speed=f64::INFINITY;
    let mut body=f64::INFINITY;
    let mut worst=(0,0.0);
    let at=|s:f64| obs.trajectory.t_at(s)+path.dt(obs.track,s);
    for k in 0..=100 {
        let tm=k as f64*horizon/100.0;
        let ds=v*tm;
        let s=obs.track.wrap_s(s0+ds);
        let q=at(s);
        let heading=obs.trajectory.lateral_derivatives_at(s).0+path.dt1(obs.track,s);
        let actual_q=q+(t0-at(s0))*(1.0-ds/20.0).clamp(0.0,1.0);
        let half_lat=obs.ego_half_width+obs.ego_half_length*(heading.atan().abs()+0.10).sin();
        let (r,l)=obs.corridor.white_bounds(s);
        paint=paint.min((actual_q-r).min(l-actual_q)-(half_lat-obs.ego_half_width)-0.35);
        let curvature=path.kappa_path(obs.track,obs.trajectory,s);
        let bank=obs.track.frame_at(s).banking;
        speed=speed.min(0.95*envelope.max_lat_accel(v,bank,1.0,curvature.signum())-v*v*curvature.abs());
        for p in peers {
            // Visible motion plus the ordinary local uncertainty allowance;
            // no inference of hidden grid allocation or scheduled merge.
            let pt=p.t+(p.t_dot*tm).clamp(-1.0,1.0);
            let dx=(p.ds+(p.s_dot-v)*tm).abs()
                -obs.ego_half_length.hypot(obs.ego_half_width)-p.half_length.hypot(p.half_width)
                -0.7-0.4*tm-1.0*tm*tm;
            let dy=(pt-actual_q).abs()-half_lat-p.half_width
                -p.half_length*(p.yaw_rel.abs()+0.10).sin()-0.30-0.2*tm-0.5*tm*tm;
            let m=dx.max(dy);
            if m<body {body=m;worst=(p.id+1,tm);}
        }
    }
    (paint,speed,body,worst.0,worst.1)
}
'''
p.write_text(s,encoding='utf-8')
p=Path('crates/sim-driver/src/driver.rs')
s=p.read_text(encoding='utf-8')
a=s.index('                crate::start_ownership_witness::parallel_rights_probe(')
b=s.index('\n            }',a)
s=s[:a]+'''                let peers:Vec<_>=view.relative_cars(obs.track).collect();
                let state=(s_p,perceived.t,v_p,psi_p);
                if let Some(mid)=crate::start_ownership_witness::parallel_rights_probe(obs,state,&planned_t,&peers) {
                    if let Some(crate::lateral::LateralPath::Lane(lap))=committed_offset {
                        let full_horizon=2.4;
                        let span=v_p*full_horizon;
                        let s_mid=obs.track.wrap_s(s_p+0.5*span);
                        let (dq,ddq)=obs.trajectory.lateral_derivatives_at(s_mid);
                        let raw=crate::lateral::LateralPath::Lane(lap);
                        let proposal=crate::lateral::GridReturn {
                            x0:lap.x(obs.track,s_p),span,
                            midpoint:(mid.q-planned_t(s_mid),mid.dq-dq-raw.dt1(obs.track,s_mid),
                                mid.ddq-ddq-raw.dt2(obs.track,s_mid)),
                        };
                        if let Some(owner_path)=lap.with_local_return(proposal) {
                            // Exactly one owned LateralPath is queried by the
                            // clearance, interaction and existing steering curvature models.
                            // Commit remains disabled unless the full release is validated.
                            let finite=crate::lateral::LateralPath::Lane(owner_path);
                            let prospective=|s|obs.trajectory.t_at(s)+finite.dt(obs.track,s);
                            let alt=assess(&prospective);
                            let (paint,steer,peer,id,tm)=crate::start_ownership_witness::finite_grid_return_probe(
                                obs,state,finite,full_horizon,&peers,envelope,
                            );
                            eprintln!("GRIDRETURN,{},{},{s_p:.4},{paint:.5},{steer:.5},{peer:.5},{id},{tm:.4},{:.5},{:.5}",
                                obs.sim_tick,obs.ego_id+1,stock.v_safe,alt.v_safe);
                        }
                    }
                }'''+s[b:]
p.write_text(s,encoding='utf-8')

