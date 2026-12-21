from pathlib import Path
p=Path("crates/sim-driver/src/driver.rs")
s=p.read_text(encoding="utf-8")
needle="            if *PEER_PROBE.get_or_init(|| std::env::var_os(\"RACING_PEER_ROUTE_TRACE\").is_some())\n                && self.centre_grid"
s=s.replace(needle,"""            if *PEER_PROBE.get_or_init(|| std::env::var_os("RACING_PEER_ROUTE_TRACE").is_some())
                && self.road_grid && obs.ego_id == 6 && (418.7..419.4).contains(&s_p)
                && view_fresh && view.is_complete() && !any_hazard && pit_cmd.is_none()
            {
                let peers: Vec<_> = view.relative_cars(obs.track).collect();
                if let Some(lead) = peers.iter().find(|c| c.id == 4) {
                    let next = crate::attack::braking_ahead(obs.track, obs.speed_profile, s_p);
                    crate::start_ownership_witness::road_progress_probe(
                        obs, s_p, perceived.t, v_p, psi_p, next.start, next.end, next.in_zone,
                        lead, &peers, a_brake_straight, tau,
                    );
                }
            }
            if *PEER_PROBE.get_or_init(|| std::env::var_os("RACING_PEER_ROUTE_TRACE").is_some())
                && self.centre_grid""",1)
p.write_text(s,encoding="utf-8")
p=Path("crates/sim-driver/src/start_ownership_witness.rs")
s=p.read_text(encoding="utf-8")
s += r'''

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
'''
p.write_text(s,encoding="utf-8")

