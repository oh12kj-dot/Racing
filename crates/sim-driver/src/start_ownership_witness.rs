//! Steering continuity and a continuous swept-footprint witness for grid ownership.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Jet {
    pub(crate) q: f64,
    pub(crate) dq: f64,
    pub(crate) ddq: f64,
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
        Self{a,b:at(span),middle:Jet{q:a.q,dq:0.0,ddq:0.0},s,v,span}
    }
    fn jet(&self,d:f64)->Jet {
        let half=0.5*self.span;
        if d<=half {bridge(self.a,self.middle,half,d)} else {bridge(self.middle,self.b,half,d-half)}
    }
    pub(crate) fn value(&self,d:f64)->f64{self.jet(d).q}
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


/// Exact boxes for piecewise affine relative motions; these deterministic
/// fixtures test time/space coupling, not the production reachability budget.
#[cfg(test)]
fn swept_affine_fixture(nodes: &[(f64, f64)]) -> bool {
    nodes.windows(2).all(|x| {
        let (ds0, dl0) = x[0];
        let (ds1, dl1) = x[1];
        separated([ds0.min(ds1), ds0.max(ds1)], [dl0.min(dl1), dl0.max(dl1)], 5.4, 2.4)
    })
}

#[test]
fn peer_motion_and_ego_convergence_have_to_coincide_in_time() {
    // Lateral paths converge over the next two seconds, but the near-equal
    // speeds do not put the vehicles next to one another in that interval.
    assert!(swept_affine_fixture(&[(7.17, -4.72), (7.035, -3.6), (6.90, -1.14)]));
    // Actually visible inward travel and closure reaches both footprints.
    assert!(!swept_affine_fixture(&[(7.17, -4.72), (5.8, -3.5), (4.7, -1.14)]));
    // A formerly separated car can brake. The nominal result must not bypass
    // a collision reachable under the ordinary stopped/braking-lead fallback.
    assert!(!swept_affine_fixture(&[(7.17, -4.72), (6.5, -3.6), (4.5, -1.14)]));
}


/// A necessary endpoint safe set, conditional on overlapping lateral tubes.
/// A nonempty result is not sufficient: the swept path also has to be clear.
#[cfg(test)]
fn terminal_brake_range(
    lead: Option<(f64, f64, f64)>,
    tail: Option<(f64, f64, f64, f64)>,
    length_clearance: f64,
) -> (f64, f64) {
    let front_max = lead.map_or(f64::INFINITY, |(gap, speed, brake)| {
        gap + speed * speed / (2.0 * brake) - length_clearance
    });
    let rear_min = tail.map_or(0.0, |(gap, speed, brake, wait)| {
        speed * wait + speed * speed / (2.0 * brake) - gap + length_clearance
    });
    (rear_min.max(0.0), front_max)
}

#[test]
fn the_shared_corridor_has_no_terminal_stop_under_the_tested_two_sided_contingency() {
    let (lo, hi) = terminal_brake_range(
        Some((7.1746, 51.7307, 12.0)),
        Some((25.2351, 50.2666, 12.0, 1.0)),
        5.4,
    );
    assert!((lo - 135.7120).abs() < 0.001);
    assert!((hi - 113.2773).abs() < 0.001);
    assert!(lo > hi);
}

#[test]
fn separate_terminal_corridor_requires_a_continuous_lateral_invariant() {
    let rear = Some((25.2351, 50.2666, 12.0, 1.0));
    // A case where a continuously certified alternate strip can exclude the
    // front counterpart; the rear remains in the longitudinal fallback.
    let side_is_clear = swept_affine_fixture(&[(7.17, -4.72), (5.0, -4.2), (4.0, -3.9)]);
    assert!(side_is_clear);
    let (lo, hi) = terminal_brake_range(None, rear, 5.4);
    let travel = 51.8661 * 0.5 + 51.8661_f64.powi(2) / (2.0 * 12.0);
    assert!(travel > lo && travel < hi);
    // If the other path can actually move toward this strip, preserve its
    // forward bound. Stopping feasibility vanishes; do not invent room.
    let side_is_clear = swept_affine_fixture(&[(7.17, -4.72), (5.0, -3.0), (4.0, -1.9)]);
    assert!(!side_is_clear);
    let (lo, hi) = terminal_brake_range(Some((7.1746, 51.7307, 12.0)), rear, 5.4);
    assert!(lo > hi);
}


/// One fixed moving-corridor feasibility witness. It retains observable
/// current lateral motion (no steering snap), and has a finite lawfully
/// painted stop/continuation strip. A reachable body contact falsifies the
/// option. No parameter search, path claim or control authority is granted.
pub(crate) fn moving_corridor_probe(
    obs: &crate::DriverObservation<'_>,
    ego_s: f64,
    ego_t: f64,
    ego_v: f64,
    ego_yaw: f64,
    peer: &crate::PerceivedCar,
    ego_brake: f64,
    response: f64,
) {
    const SETTLE_M: f64 = 40.0;
    const PEER_BRAKE: f64 = 12.0;
    const PEER_LAT_ACCEL: f64 = 8.0;
    const HORIZON: f64 = 2.0;
    if ego_v <= 1.0 || ego_brake <= 0.0 || peer.s_dot <= PEER_BRAKE * HORIZON {
        return;
    }
    let a = Jet { q: ego_t, dq: ego_yaw.tan(), ddq: 0.0 };
    let retained = Jet { q: ego_t + 0.5 * SETTLE_M * a.dq, dq: 0.0, ddq: 0.0 };
    let route = |d| bridge(a, retained, SETTLE_M, d);
    let ego_dist = |t:f64| {
        let tb = (t-response).max(0.0).min(ego_v/ego_brake);
        ego_v*t.min(response) + ego_v*tb - 0.5*ego_brake*tb*tb
    };
    let stop_dist = ego_dist(response + ego_v / ego_brake);
    let h = obs.ego_half_length.hypot(obs.ego_half_width);
    let step = obs.track.length() / obs.corridor.station_count() as f64;
    let lo = ego_s - h;
    let hi = ego_s + ego_v * HORIZON + stop_dist + h;
    // Quintic Bernstein hull of the actual retained route; a global enclosure
    // of q(s), q'(s), plus white-bound extrema at all knots over the stop strip.
    let c = [a.q, a.q+a.dq*SETTLE_M/5.0, a.q+2.0*a.dq*SETTLE_M/5.0,
             retained.q, retained.q, retained.q];
    let q_lo = c.into_iter().fold(f64::INFINITY, f64::min);
    let q_hi = c.into_iter().fold(f64::NEG_INFINITY, f64::max);
    let dq = c.windows(2).map(|w| 5.0*(w[1]-w[0]).abs()/SETTLE_M).fold(0.0,f64::max);
    let extra = obs.ego_half_length * (dq.atan() + 0.10).sin() + 0.35;
    let knots = (lo/step).ceil() as i64..=(hi/step).floor() as i64;
    let paint = [lo,hi].into_iter().chain(knots.map(|k| k as f64 * step)).map(|s| {
        let (r,l)=obs.corridor.white_bounds(obs.track.wrap_s(s));
        (q_lo-r).min(l-q_hi)-extra
    }).fold(f64::INFINITY,f64::min);
    let mut nominal_min = f64::INFINITY;
    let mut contingent = None;
    let mut strongest = 0.0_f64;
    let rate_ramp = 0.15;
    for k in 0..=200 {
        let t = k as f64 * HORIZON / 200.0;
        let ds_e = ego_dist(t);
        let e = route(ds_e);
        let sat = |eg:Jet,ds:f64, t_p:f64, p_yaw:f64| {
            let e_yaw=eg.dq.atan();
            [e_yaw,e_yaw+std::f64::consts::FRAC_PI_2,p_yaw,p_yaw+std::f64::consts::FRAC_PI_2].into_iter().map(|axis|{
            let z=axis-e_yaw;
            let u=axis-p_yaw;
            (ds*axis.cos()+(t_p-eg.q)*axis.sin()).abs()
                -obs.ego_half_length*z.cos().abs()-obs.ego_half_width*z.sin().abs()
                -peer.half_length*u.cos().abs()-peer.half_width*u.sin().abs()
        }).fold(f64::NEG_INFINITY,f64::max)
        };
        let p_nom_s=peer.ds+peer.s_dot*t;
        let t_straightens = t.min(peer.t_dot.abs()/2.0);
        let p_nom_t=peer.t+peer.t_dot*t_straightens-peer.t_dot.signum()*t_straightens*t_straightens;
        nominal_min=nominal_min.min(sat(route(ego_v*t),p_nom_s-ego_v*t,p_nom_t,peer.yaw_rel));
        let acc_integral = if t < rate_ramp { t*t/(2.0*rate_ramp) } else { t-rate_ramp/2.0 };
        let dist_integral = if t < rate_ramp { t*t*t/(6.0*rate_ramp) } else { 0.5*t*t-0.5*t*rate_ramp+rate_ramp*rate_ramp/6.0 };
        let p_s=peer.ds+peer.s_dot*t-PEER_BRAKE*dist_integral;
        let p_t=peer.t+peer.t_dot*t+PEER_LAT_ACCEL*dist_integral;
        let yaw_offset=peer.yaw_rel-peer.t_dot.atan2(peer.s_dot);
        let p_yaw=(peer.t_dot+PEER_LAT_ACCEL*acc_integral).atan2(peer.s_dot-PEER_BRAKE*acc_integral)+yaw_offset;
        let penetration=-sat(e,p_s-ds_e,p_t,p_yaw);
        let (wr,wl)=obs.corridor.white_bounds(obs.track.wrap_s(ego_s+p_s));
        if (wr+0.7..=wl-0.7).contains(&p_t) { strongest=strongest.max(penetration); }
        if penetration > 0.0 && contingent.is_none() && (wr+0.7..=wl-0.7).contains(&p_t) {
            contingent=Some((t,penetration,p_s-ds_e,p_t,e.q));
        }
    }
    eprintln!("MOVING_CORRIDOR,ego_s={ego_s:.4},yaw={ego_yaw:.4},initial={ego_t:.4},retained={:.4},stop_s={:.4},paint={paint:.4},nominal_sat_min={nominal_min:.4},first_contingency={contingent:?},max_penetration={strongest:.4}",
        retained.q, ego_s+stop_dist);
}


/// ROAD exact snapshot: a one-way occupied-to-open strip, not a waiver/crossing command.
/// This reports opportunity with measured relative pace and ordinary next brake horizons.
#[allow(clippy::too_many_arguments)]
pub(crate) fn road_progress_probe(obs: &crate::DriverObservation<'_>, s: f64, t: f64, v: f64, yaw: f64,
    brake_start: Option<f64>, brake_end: Option<f64>, in_brake: bool, lead: &crate::PerceivedCar,
    peers: &[crate::PerceivedCar], decel: f64, tau: f64)
{
    if v <= 1.0 || decel <= 0.0 { return; }
    let a = Jet{q:t,dq:yaw.tan(),ddq:0.0};
    let b = Jet{q:t+2.7,dq:0.0,ddq:0.0};
    const SPAN: f64=80.0;
    let close = v-lead.s_dot;
    let nose_margin=obs.ego_half_length+lead.half_length;
    let to_overlap = (lead.ds - nose_margin) / close.max(1.0e-6);
    let to_pass = (lead.ds + nose_margin) / close.max(1.0e-6);
    let commit_time = brake_start.unwrap_or(SPAN)/v;
    let budget = if in_brake {0.0} else {commit_time};
    let fallback = v*tau+v*v/(2.0*decel);
    let mut minimum = (f64::INFINITY, 0, 0.0);
    let mut paint = f64::INFINITY;
    // Conservative screening envelopes; minimum while steering across the
    // finite connector, before invoking any terminal hypothesis. A sample
    // miss is not a proof and never authorizes a vehicle.
    let q_controls = [a.q,a.q+a.dq*SPAN/5.0,a.q+2.0*a.dq*SPAN/5.0,b.q,b.q,b.q];
    let dqmax = q_controls.windows(2).map(|x|5.0*(x[1]-x[0]).abs()/SPAN).fold(0.0,f64::max);
    for k in 0..=200 {
        let time = (k as f64) * SPAN / (200.0*v);
        let ds = v*time;
        let q = bridge(a,b,SPAN,ds);
        let (r,l) = obs.corridor.white_bounds(obs.track.wrap_s(s+ds));
        paint=paint.min((q.q-r).min(l-q.q)-obs.ego_half_length*(dqmax.atan()+0.10).sin()-0.35);
        for p in peers {
            let rel_ds = p.ds + (p.s_dot-v)*time;
            let pt = p.t + p.t_dot*time;
            let lat = obs.ego_half_width + obs.ego_half_length*(dqmax.atan()+0.10).sin()
                + p.half_width + p.half_length*(p.yaw_rel.abs()+0.10).sin() + 0.55 + 0.20*time + 0.5*time*time;
            let lon = obs.ego_half_length.hypot(obs.ego_half_width)+p.half_length.hypot(p.half_width)
                + 0.75 + 0.60*time + 3.0*time*time;
            let sep = (rel_ds.abs()-lon).max((pt-q.q).abs()-lat);
            if sep < minimum.0 { minimum=(sep,p.id+1,time); }
        }
    }
    eprintln!("ROADPROG,{},s={s:.4},ego_t={t:.4},ego_yaw={yaw:.4},ego_v={v:.4},lead={},lead_ds={:.4},lead_v={:.4},closure={close:.4},overlap_at={to_overlap:.4},clear_pass_at={to_pass:.4},brake_start={brake_start:?},brake_end={brake_end:?},already_braking={in_brake},seconds_to_brake={budget:.4},fallback_station={:.4},paint={paint:.4},transition_min={minimum:?}",
        obs.sim_tick,lead.id+1,lead.ds,lead.s_dot,s+SPAN+fallback);
}


/// Independent own-car speed/paint reserve reports for the selected ROAD pair.
/// Does not give #7 access to #5's envelope or any internal route choice.
pub(crate) fn road_turn_route_probe(
    obs: &crate::DriverObservation<'_>, s0: f64, t0: f64, v0: f64, yaw: f64,
    envelope: &sim_line::PerformanceEnvelope, challenger: bool,
) {
    let a = Jet { q: t0, dq: yaw.tan(), ddq: 0.0 };
    let span = if challenger { 80.0 } else { 40.0 };
    let terminal_t = t0 + if challenger { 2.7 } else { 0.0 };
    let b = Jet { q: terminal_t, dq: 0.0, ddq: 0.0 };
    let next = crate::attack::braking_ahead(obs.track, obs.speed_profile, s0);
    let mut k_end = next.end.unwrap_or(560.0).max(560.0) as usize;
    while k_end < 800 && (0..20).any(|k| obs.track.frame_at(s0+(k_end+k) as f64).curvature.abs()>0.001) {
        k_end += 1;
    }
    let peer = obs.ego_id + 1;
    let profile_v = |s: f64| obs.speed_profile.v_at(obs.track.wrap_s(s));
    let mut t_elapsed = 0.0;
    let mut prev_v = v0;
    for k in 0..=2*k_end {
        let ds = 0.5 * k as f64;
        let s = s0+ds;
        let f = obs.track.frame_at(s);
        let q = bridge(a,b,span,ds);
        // The connector is on the near-zero-curvature portion. Through the turn
        // q is fixed and the parallel-path curvature expression is exact under
        // its road-plane approximation. A conservative yaw buffer covers fit.
        let h = (1.0-f.curvature*q.q).max(0.5);
        let derivative = h.hypot(q.dq);
        let k_path = f.curvature/h+q.ddq;
        let v = v0.min(profile_v(s));
        let t_step = 0.5*derivative/v.max(1.0);
        if k != 0 {t_elapsed += t_step;}
        let lat = v*v*k_path.abs();
        let bank = f.banking;
        let avail_lat = envelope.max_lat_accel(v, bank, 1.0, k_path.signum());
        let brake = if k==0 {0.0} else {(prev_v-v).max(0.0)/t_step};
        let avail_brake=envelope.tyre_brake_decel(v, bank, 1.0, lat);
        let (r,l) = obs.corridor.white_bounds(s);
        let paint = (q.q-r).min(l-q.q)
            -obs.ego_half_length*(q.dq.atan().abs()+0.10).sin()-0.35;
        eprintln!("ROADTURN,{peer},{k},{s:.4},{t_elapsed:.5},{:.5},{v:.4},{k_path:.7},{paint:.4},{lat:.4},{avail_lat:.4},{brake:.4},{avail_brake:.4},{:.4}",q.q,profile_v(s));
        prev_v=v;
    }
}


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
    let backward = |speeds: &mut [f64]| {
        for i in (0..range).rev() {
        let (_,_,_,curv,bank,metric)=geometry[i];
        let (_,_,_,k_next,b_next,metric_next)=geometry[i+1];
        let next=speeds[i+1];
        let cap=speeds[i];
        if cap <= next {continue;}
        let mut lo=next;
        let mut hi=cap;
        for _ in 0..30 {
            let m=0.5*(lo+hi);
            let travel=step*metric.min(metric_next);
            let edge_brake=brake_at(m,curv,bank).min(brake_at(m,k_next,b_next));
            if m*m-next*next <= 2.0*travel*edge_brake {lo=m;}else{hi=m;}
        }
        speeds[i]=lo;
    }
    };
    backward(&mut speeds);
    let mut retreat=speeds.clone();
    let retreat_s=818.9185+v0*tau;
    for (i,&(s,_,_,_,_,_)) in geometry.iter().enumerate(){
        if s>=retreat_s {
            let yield_v=(v0*v0-2.0*2.5*(s-retreat_s)).max(20.0_f64.powi(2)).sqrt();
            retreat[i]=retreat[i].min(yield_v);
        }
    }
    backward(&mut retreat);
    let lag_dist=v0*tau;
    let usable=lag_dist/step;
    let min_lag=speeds.iter().take((usable.ceil() as usize+1).min(speeds.len())).copied().fold(f64::INFINITY,f64::min);
    eprintln!("ROADSPEED_ENTRY,{},{s0:.5},{v0:.5},{min_lag:.5},{tau:.5}",obs.ego_id+1);
    for (tag, speeds) in [("ROADSPEED",&speeds),("ROADRETREAT",&retreat)] {
        let mut time=0.0; let mut prev=v0;
    for (i,&(s,q,_,k,bank,metric)) in geometry.iter().enumerate(){
        let mut v=speeds[i];
        if i!=0 {
            let acceleration=envelope.drive_accel(prev,bank,1.0,k).max(0.0);
            v=v.min((prev*prev+2.0*step*metric*acceleration).sqrt());
            time+=2.0*step*metric/(prev+v).max(1.0);
        }
        let (k_prior,b_prior,metric_prior)=if i==0 {(k,bank,metric)} else {(geometry[i-1].3,geometry[i-1].4,geometry[i-1].5)};
        let demand=if i==0{0.0}else{(prev*prev-v*v).max(0.0)/(2.0*step*metric.min(metric_prior))};
        let brake=brake_at(prev.max(v),k,bank).min(brake_at(prev.max(v),k_prior,b_prior));
        let lat=envelope.max_lat_accel(v,bank,1.0,k.signum());
        eprintln!("{tag},{},{s:.4},{time:.5},{q:.5},{v:.5},{k:.7},{:.5},{:.5},{demand:.5},{brake:.5}",obs.ego_id+1,lat-v*v*k.abs(),brake-demand);
        prev=v;
    }
    }
    if challenger { road_monitored_escape_probe(obs,envelope,skill,tau,v0,b.q); }
}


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


/// Symmetric local right to keep an already occupied strip in the presence of
/// a visible neighboring car. Only *this* car's convergence is tested; the
/// other car gets the same rule on its own observations. Never reads its plan.
fn closer_than_retaining(side: f64, own_stock: f64, own_keep: f64, peer_t: f64, reach: f64) -> bool {
    let offered_gap = side*(peer_t-own_stock);
    let keeping_gap = side*(peer_t-own_keep);
    offered_gap < reach && keeping_gap >= reach && keeping_gap-offered_gap > 0.15
}

#[test]
fn local_parallel_rights_mirror_and_release_on_departure() {
    // It is the inward proposal, not the side/rank or existence of the neighbor,
    // which threatens the previously separated corridors.
    assert!(closer_than_retaining(1.0,1.2,0.0,2.8,2.4));
    assert!(closer_than_retaining(-1.0,-1.2,0.0,-2.8,2.4));
    assert!(!closer_than_retaining(1.0,1.2,0.0,4.0,2.4));
    assert!(!closer_than_retaining(1.0,-0.2,0.0,2.8,2.4));
    // Both proposals blocked (real closing neighbor), not permission to waive brake.
    assert!(!closer_than_retaining(1.0,1.2,0.0,1.6,2.4));
}

pub(crate) fn parallel_rights_probe(
    obs: &crate::DriverObservation<'_>, ego: (f64,f64,f64,f64),
    stock: &dyn Fn(f64)->f64, peers:&[crate::PerceivedCar],
) -> Option<Jet> {
    let (s,t,v,yaw)=ego;
    if v<=5.0{return None;}
    const TMAX:f64=1.2;
    let span=(0.55*v).max(12.0);
    // Retain observed roadway heading, then ease its lateral slope to zero.
    // q stays in the occupied strip; never snap to the slot or reserve a lane.
    let initial=Jet{q:t,dq:yaw.tan(),ddq:0.0};
    let settled=Jet{q:t+0.5*span*initial.dq,dq:0.0,ddq:0.0};
    let keep=|d|bridge(initial,settled,span,d);
    let mut paint=f64::INFINITY;
    let mut blockers=0;
    let mut nearest_block=(u32::MAX,f64::INFINITY,0.0,0.0,0.0);
    let mut keep_conflict=(u32::MAX,f64::INFINITY);
    let mut most_shift:f64=0.0;
    let mut paired=false;
    for k in 0..=24 {
        let tm=k as f64*TMAX/24.0;
        let d=v*tm;
        let q=keep(d);
        let ego_s=obs.track.wrap_s(s+d);
        let stock_q=stock(ego_s);
        most_shift=most_shift.max((stock_q-q.q).abs());
        let (r,l)=obs.corridor.white_bounds(ego_s);
        paint=paint.min((q.q-r).min(l-q.q)
            -obs.ego_half_length*(q.dq.atan().abs()+0.10).sin()-0.35);
        for p in peers {
            let gap=p.ds+(p.s_dot-v)*tm;
            let pair_len=obs.ego_half_length+p.half_length+0.7;
            let side=(p.t-t).signum();
            let p_t=p.t+p.t_dot*tm;
            let reach=obs.ego_half_width+p.half_width
                +obs.ego_half_length*(q.dq.atan().abs()+0.10).sin()
                +p.half_length*(p.yaw_rel.abs()+0.10).sin()+0.30;
            // Ordinary launch mode can use only fresh observed parallel neighbors:
            // current trajectory need not move inward if the neighbor is pulling away.
            if gap.abs()<=pair_len+0.4*tm+1.0*tm*tm {
                let c=(p_t-q.q).abs()-reach-0.20*tm-0.50*tm*tm;
                if c<keep_conflict.1 { keep_conflict=(p.id+1,c); }
            }
            if p.ds.abs()>pair_len+5.0 || (p.t-t).abs()<reach || (p.t-t).abs()>5.6 { continue; }
            paired=true;
            if gap.abs()>pair_len+0.4*tm+1.0*tm*tm { continue; }
            if closer_than_retaining(side,stock_q,q.q,p_t,reach) {
                blockers+=1;
                let d_stock=side*(p_t-stock_q)-reach;
                if d_stock<nearest_block.1 {nearest_block=(p.id+1,d_stock,tm,stock_q,q.q);}
            }
        }
        // "Observe, don't certify": no active candidate from this sample
        // without an independent route-specific curvature/escape check.
    }
    if paired || blockers>0 {
        eprintln!("PARARIGHTS,{},{},{s:.4},{t:.4},{v:.4},{blockers},{},{:.5},{:.3},{:.4},{:.4},{paint:.5},{},{:.5},{most_shift:.5}",
            obs.sim_tick,obs.ego_id+1,nearest_block.0,nearest_block.1,nearest_block.2,
            nearest_block.3,nearest_block.4,keep_conflict.0,keep_conflict.1);
    }
    if s>=280.0 && blockers>0 && paint>0.0 && keep_conflict.1>0.0 {
        Some(keep(v*TMAX))
    } else { None }

}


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


/// Lower-speed, pre-blend independent lane witness. The destination is
/// physical extra paint to the visible right/left, not a new grid slot.
/// We do not nominate a timed return or relinquish ordinary brake safeguards.
pub(crate) fn early_independent_lane_probe(
    obs:&crate::DriverObservation<'_>, state:(f64,f64,f64,f64),
    envelope:&sim_line::PerformanceEnvelope, peers:&[crate::PerceivedCar], skill:f64, tau:f64,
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
    // Only the selected central observation is used for the pace follow-up.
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
    for p in peers.iter().filter(|p|p.ds.abs()<35.0) {
        eprintln!("EARLYPEER,{},{},{:.5},{:.5},{:.5},{:.5},{:.5}",obs.sim_tick,p.id+1,p.ds,p.t,p.s_dot,p.t_dot,p.yaw_rel);
    }
}
