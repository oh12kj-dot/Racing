//! Steering continuity and a continuous swept-footprint witness for grid ownership.
#[derive(Clone, Copy, Debug)]
struct Jet {
    q: f64,
    dq: f64,
    ddq: f64,
}

/// Quintic Hermite bridge in road-station metres, sharing value, slope and curvature
/// with both the departing and receiving guides.
fn bridge(a: Jet, b: Jet, span: f64, s: f64) -> Jet {
    assert!(span.is_finite() && span > 0.0);
    if s <= 0.0 {
        return a;
    }
    if s >= span {
        return b;
    }
    let u = s / span;
    let c0 = a.q;
    let c1 = a.dq * span;
    let c2 = 0.5 * a.ddq * span * span;
    let e = b.q - c0 - c1 - c2;
    let d = b.dq * span - c1 - 2.0 * c2;
    let k = b.ddq * span * span - 2.0 * c2;
    let c3 = 10.0 * e - 4.0 * d + 0.5 * k;
    let c4 = -15.0 * e + 7.0 * d - k;
    let c5 = 6.0 * e - 3.0 * d + 0.5 * k;
    Jet {
        q: c0 + u * (c1 + u * (c2 + u * (c3 + u * (c4 + u * c5)))),
        dq: (c1 + u * (2.0 * c2 + u * (3.0 * c3 + u * (4.0 * c4 + u * 5.0 * c5)))) / span,
        ddq: (2.0 * c2 + u * (6.0 * c3 + u * (12.0 * c4 + u * 20.0 * c5))) / (span * span),
    }
}

/// For an interval covered by certified station/side bounds (including yaw and
/// uncertainty), accept only when a separating axis exists throughout it.
fn separated(ds: [f64; 2], dt: [f64; 2], lon: f64, lat: f64) -> bool {
    ds[0] > lon || ds[1] < -lon || dt[0] > lat || dt[1] < -lat
}

#[test]
fn occupied_guide_and_receiver_share_the_full_steering_jet() {
    let a = Jet {
        q: 2.1,
        dq: 0.028,
        ddq: -0.002,
    };
    let b = Jet {
        q: 0.4,
        dq: -0.034,
        ddq: 0.001,
    };
    for (s, want) in [(0.00001, a), (79.99999, b)] {
        let p = bridge(a, b, 80.0, s);
        assert!((p.q - want.q).abs() < 1e-6);
        assert!((p.dq - want.dq).abs() < 1e-6);
        assert!((p.ddq - want.ddq).abs() < 1e-6);
    }
}

#[test]
fn same_early_decision_can_advance_on_a_clear_side_but_not_through_the_rival() {
    // A rival starts 8 m ahead and is 6 m/s slower. Over 2 s its relative
    // station moves from +8 to -4: the cars actually become abreast.
    // Only the rival's lateral position differs between the fixtures.
    let certificate = |rival_t: f64| {
        (0..20).all(|i| {
            let t0 = i as f64 / 10.0;
            let t1 = (i + 1) as f64 / 10.0;
            // Both footprints, including reserved motion/yaw room.
            separated(
                [8.0 - 6.0 * t1, 8.0 - 6.0 * t0],
                [rival_t - 2.1, rival_t - 2.1],
                5.4,
                2.4,
            )
        })
    };
    assert!(certificate(-2.1));
    assert!(!certificate(1.0));
}
pub(crate) struct Shadow { a: Jet, b: Jet, middle: Jet, s: f64, v: f64, span: f64 }
impl Shadow {
    pub(crate) fn new(line:&sim_line::Trajectory, path:crate::LateralPath, tr:&sim_track::Track, s:f64, v:f64, horizon:f64)->Self {
        let at=|d:f64| {
            let x=tr.wrap_s(s+d);
            let (u,w)=line.lateral_derivatives_at(x);
            Jet{q:line.t_at(x)+path.dt(tr,x),dq:u+path.dt1(tr,x),ddq:w+path.dt2(tr,x)}
        };
        let span=v*horizon;
        let a=at(0.0);
        Self{a,b:at(span),middle:Jet{q:a.q+0.15*span*a.dq,dq:0.0,ddq:0.0},s,v,span}
    }
    fn jet(&self,d:f64)->Jet {
        let half=0.5*self.span;
        if d<=half {bridge(self.a,self.middle,half,d)} else {bridge(self.middle,self.b,half,d-half)}
    }
    pub(crate) fn value(&self,d:f64)->f64{self.jet(d).q}
    pub(crate) fn adversarial(&self, obs:&crate::DriverObservation<'_>, peers:Vec<crate::PerceivedCar>, car:u32, stock:&dyn Fn(f64)->f64) {
        let mut found = None;
        'time: for i in 1..=240 {
            let t=i as f64/100.0;
            for p in &peers {
                for ea in [-2.,-1.,0.,1.,2.] {
                    let es=self.v*t+0.5*ea*t*t;
                    if !(0.0..self.span).contains(&es) { continue; }
                    let a=self.jet(es);
                    let eh=a.dq.atan();
                    for pa in [-4.,-3.,-2.,-1.,0.,1.,2.,3.,4.] {
                        let ds=p.ds+p.s_dot*t+0.5*pa*t*t-es;
                        if ds.abs()>obs.ego_half_length+p.half_length+1.0 { continue; }
                        for pb in [-1.,-0.5,0.,0.5,1.] {
                            let dt=p.t+p.t_dot*t+0.5*pb*t*t-a.q;
                            let ph=(p.t_dot+pb*t).atan2((p.s_dot+pa*t).max(1.0));
                            // SAT of two actual coexisting, unpadded oriented bodies.
                            let margin_at = |eh:f64,dt:f64| {
                            let axes=[eh,eh+std::f64::consts::FRAC_PI_2,ph,ph+std::f64::consts::FRAC_PI_2];
                            axes.into_iter().map(|axis| {
                                let e=axis-eh;
                                let g=axis-ph;
                                obs.ego_half_length*e.cos().abs()+obs.ego_half_width*e.sin().abs()
                                +p.half_length*g.cos().abs()+p.half_width*g.sin().abs()
                                -(ds*axis.cos()+dt*axis.sin()).abs()
                            }).fold(f64::INFINITY,f64::min) };
                            let margin=margin_at(eh,dt);
                            if margin>0.0 {
                                let stock_dt=dt+a.q-stock(es);
                                let stock_yaw=((stock(es+0.1)-stock(es-0.1))/0.2).atan();
                                let stock_margin=margin_at(stock_yaw,stock_dt);
                                found=Some((t,p.id+1,ea,pa,pb,ds,dt,margin,stock_margin));break 'time
                            }
                        }
                    }
                }
            }
        }
        eprintln!("OWNER_COHERENT,{car},{found:?}");
    }
    pub(crate) fn clearance(&self, obs:&crate::DriverObservation<'_>, peers:Vec<crate::PerceivedCar>)->(f64,f64){
        let mut paint=f64::INFINITY;
        let mut body=f64::INFINITY;
        let h=self.span*0.5;
        let slope_bound=|a:Jet,b:Jet| {
            let c=[a.q,a.q+a.dq*h/5.0,a.q+2.0*a.dq*h/5.0+a.ddq*h*h/20.0,
                   b.q-2.0*b.dq*h/5.0+b.ddq*h*h/20.0,b.q-b.dq*h/5.0,b.q];
            c.windows(2).map(|w|5.0*(w[1]-w[0]).abs()/h).fold(0.,f64::max)
        };
        let slope=slope_bound(self.a,self.middle).max(slope_bound(self.middle,self.b));
        // Diagonal encloses either body in station regardless of yaw; the heading
        // reserve encloses the planned heading plus observable steering uncertainty.
        let el=obs.ego_half_length.hypot(obs.ego_half_width);
        let ew=obs.ego_half_width+obs.ego_half_length*((slope/0.85).atan()+0.10).min(1.57).sin();
        let step=obs.track.length()/obs.corridor.station_count() as f64;
        for i in 0..24 {
            let dt=self.span/self.v/24.0;
            let t0=i as f64*dt; let t1=t0+dt;
            let tm=(t0+t1)*0.5;
            let d=tm*self.v;
            let along=self.v*dt*0.5+0.5*2.0*t1*t1;
            let q=self.value(d);
            let side=slope*along;
            let lo=self.s+d-along-el;
            let hi=self.s+d+along+el;
            // Linear corridor envelope reaches extrema at an endpoint or a cell knot.
            let knots=(lo/step).ceil() as i64..=(hi/step).floor() as i64;
            for s in [lo,hi].into_iter().chain(knots.map(|k|k as f64*step)){
                let (r,l)=obs.corridor.white_bounds(obs.track.wrap_s(s));
                paint=paint.min((q-r).min(l-q)-side-(ew-obs.ego_half_width).max(0.0)-0.35);
            }
            for p in &peers{
                let pl=p.half_length.hypot(p.half_width);
                let pw=p.half_width+p.half_length*(p.yaw_rel.abs()+0.10).min(1.57).sin();
                let ds=(p.ds+(p.s_dot-self.v)*tm).abs()-(p.s_dot-self.v).abs()*dt*0.5
                    -el-pl-0.75-0.6*t1-0.5*6.0*t1*t1;
                let dt=(p.t+p.t_dot*tm-q).abs()-p.t_dot.abs()*dt*0.5-side-ew-pw-0.55-0.2*t1-0.5*1.0*t1*t1;
                body=body.min(ds.max(dt));
            }
        }
        (paint,body)
    }
}
