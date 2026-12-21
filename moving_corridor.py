from pathlib import Path
p=Path('crates/sim-driver/src/start_ownership_witness.rs')
s=p.read_text(encoding='utf-8')
s += r'''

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
    let hi = ego_s + stop_dist + h;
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
    for k in 0..=200 {
        let t = k as f64 * HORIZON / 200.0;
        let ds_e = ego_dist(t);
        let e = route(ds_e);
        let e_yaw = e.dq.atan();
        let axes = |p_yaw| [e_yaw,e_yaw+std::f64::consts::FRAC_PI_2,p_yaw,p_yaw+std::f64::consts::FRAC_PI_2];
        let sat = |ds:f64, t_p:f64, p_yaw:f64| axes(p_yaw).into_iter().map(|axis|{
            let z=axis-e_yaw;
            let u=axis-p_yaw;
            (ds*axis.cos()+(t_p-e.q)*axis.sin()).abs()
                -obs.ego_half_length*z.cos().abs()-obs.ego_half_width*z.sin().abs()
                -peer.half_length*u.cos().abs()-peer.half_width*u.sin().abs()
        }).fold(f64::NEG_INFINITY,f64::max);
        let p_nom_s=peer.ds+peer.s_dot*t;
        let p_nom_t=peer.t+peer.t_dot*t;
        nominal_min=nominal_min.min(sat(p_nom_s-ego_v*t,p_nom_t,peer.yaw_rel));
        let p_s=peer.ds+peer.s_dot*t-0.5*PEER_BRAKE*t*t;
        let p_t=peer.t+peer.t_dot*t+0.5*PEER_LAT_ACCEL*t*t;
        let p_yaw=(peer.t_dot+PEER_LAT_ACCEL*t).atan2(peer.s_dot-PEER_BRAKE*t);
        let penetration=-sat(p_s-ds_e,p_t,p_yaw);
        let (wr,wl)=obs.corridor.white_bounds(obs.track.wrap_s(ego_s+p_s));
        if penetration > 0.0 && contingent.is_none() && (wr+0.7..=wl-0.7).contains(&p_t) {
            contingent=Some((t,penetration,p_s-ds_e,p_t,e.q));
        }
    }
    eprintln!("MOVING_CORRIDOR,ego_s={ego_s:.4},yaw={ego_yaw:.4},initial={ego_t:.4},retained={:.4},stop_s={:.4},paint={paint:.4},nominal_sat_min={nominal_min:.4},first_contingency={contingent:?}",
        retained.q, ego_s+stop_dist);
}
'''
# Nominal relative paired time must evaluate ego pose at the nominal station.
s = s.replace('        let e = route(ds_e);\n        let e_yaw = e.dq.atan();\n        let axes = |p_yaw| [e_yaw,e_yaw+std::f64::consts::FRAC_PI_2,p_yaw,p_yaw+std::f64::consts::FRAC_PI_2];\n        let sat = |ds:f64, t_p:f64, p_yaw:f64| axes(p_yaw).into_iter().map(|axis|{','''        let e = route(ds_e);
        let sat = |eg:Jet,ds:f64, t_p:f64, p_yaw:f64| {
            let e_yaw=eg.dq.atan();
            [e_yaw,e_yaw+std::f64::consts::FRAC_PI_2,p_yaw,p_yaw+std::f64::consts::FRAC_PI_2].into_iter().map(|axis|{''')
s = s.replace('(t_p-e.q)*axis.sin()', '(t_p-eg.q)*axis.sin()')
s = s.replace('        }).fold(f64::NEG_INFINITY,f64::max);\n        let p_nom','        }).fold(f64::NEG_INFINITY,f64::max)\n        };\n        let p_nom')
s = s.replace('sat(p_nom_s-ego_v*t,p_nom_t,peer.yaw_rel)', 'sat(route(ego_v*t),p_nom_s-ego_v*t,p_nom_t,peer.yaw_rel)')
s = s.replace('penetration=-sat(p_s-ds_e,p_t,p_yaw)', 'penetration=-sat(e,p_s-ds_e,p_t,p_yaw)')
p.write_text(s,encoding='utf-8')
p=Path('crates/sim-driver/src/driver.rs')
s=p.read_text(encoding='utf-8')
needle='                    if c.id == 1 && (800..=850).contains(&obs.sim_tick) {'
s=s.replace(needle,'''                    if c.id == 1 && obs.sim_tick == 824 {
                        crate::start_ownership_witness::moving_corridor_probe(
                            obs, s_p, perceived.t, v_p, psi_p, &c, a_brake_straight, tau,
                        );
                    }
'''+needle,1)
p.write_text(s,encoding='utf-8')

