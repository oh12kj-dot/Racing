from pathlib import Path
p=Path("crates/sim-driver/src/driver.rs")
s=p.read_text(encoding="utf-8")
needle='            if *PEER_PROBE.get_or_init(|| std::env::var_os("RACING_PEER_ROUTE_TRACE").is_some())\n                && self.road_grid && obs.ego_id == 6'
s=s.replace(needle,'''            if *PEER_PROBE.get_or_init(|| std::env::var_os("RACING_PEER_ROUTE_TRACE").is_some())
                && self.road_grid && obs.sim_tick == 1340 && matches!(obs.ego_id, 4 | 6)
            {
                crate::start_ownership_witness::road_turn_route_probe(
                    obs, s_p, perceived.t, v_p, psi_p, envelope, obs.ego_id == 6,
                );
            }
'''+needle,1)
p.write_text(s,encoding="utf-8")
p=Path("crates/sim-driver/src/start_ownership_witness.rs")
s=p.read_text(encoding="utf-8")
s += r'''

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
'''
p.write_text(s,encoding="utf-8")

