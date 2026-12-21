from pathlib import Path
p=Path("crates/sim-driver/src/interaction.rs")
s=p.read_text(encoding="utf-8")
i=s.index("    /// Read-only breakdown for the matched opening witness.")
s=s[:i]+'''    /// Paired-time read-only shadow. This evaluates an exact longitudinal
    /// motion case and the current production lateral functions at each time;
    /// it neither removes stock bounds nor treats a sampled miss as a certificate.
    pub(crate) fn trace_same_time_route(&self, tick: u64, ego: u32, peer: &PerceivedCar,
        safe_id: Option<u32>, a_obs: f64, a_emergency: f64, a_ego: f64, tau: f64)
    {
        let (predicted, current) = self.relation(peer);
        let emergency_retained = self.braking_on_route(peer, a_obs, tau);
        let a_peer = a_emergency.max(a_obs).max(0.0);
        let (half_l, half_w) = projected_half_extents(peer.half_length, peer.half_width, peer.yaw_rel);
        let lon = self.ego_half_length + half_l;
        let lat = self.ego_half_width + half_w + IN_PATH_MARGIN_M;
        let travel = |v: f64, a: f64, delay: f64, t: f64| {
            let braked = if a > 0.0 { (t-delay).max(0.0).min(v/a) } else { 0.0 };
            v*t.min(delay) + if a > 0.0 { v*braked-0.5*a*braked*braked } else { v*(t-delay).max(0.0) }
        };
        let mut test = |lead_a:f64, lead_delay:f64, ego_a:f64| {
            let mut min_gap = f64::INFINITY;
            let mut first = f64::NAN;
            for k in 0..=200 {
                let t = k as f64 * PREDICT_TIME_MAX_S / 200.0;
                let ds_e = travel(self.ego_speed, ego_a, tau, t);
                let ds_c = peer.ds + travel(peer.s_dot.max(0.0), lead_a, lead_delay, t);
                let d_long = (ds_c - ds_e).abs() - lon;
                let d_lat = (self.predicted_car_t(peer, t, ds_c) - self.predicted_ego_t(ds_e)).abs()-lat;
                let gap = d_long.max(d_lat);
                min_gap = min_gap.min(gap);
                if gap <= 0.0 && first.is_nan() { first = t; }
            }
            (min_gap, first)
        };
        let nominal = test(0.0, 0.0, 0.0);
        let observed = test(a_obs.max(0.0), 0.0, a_ego);
        // Emergency witness uses only feasible braking accelerations and
        // several feasible onset times. A hit is constructive, not a proof that
        // an emergency must happen; a miss is not exhaustive.
        let mut emergency = (f64::INFINITY, f64::NAN, f64::NAN, f64::NAN);
        for step in 0..=8 {
            let onset = (step as f64) * 0.20;
            for fraction in [0.5,0.75,1.0] {
                let brake = a_peer * fraction;
                let (m, hit) = test(brake, onset, a_ego);
                if m < emergency.0 { emergency = (m, hit, onset, brake); }
            }
        }
        eprintln!("TIMESWEEP,{tick},{ego},{},{:?},{:.4},{predicted},{current},{emergency_retained},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{a_obs:.4},{a_peer:.4},{a_ego:.4},{tau:.4}",
            peer.id + 1, safe_id.map(|i|i+1), self.ego_s,
            nominal.0, nominal.1, observed.0, observed.1, emergency.0, emergency.1, emergency.2, emergency.3);
    }

'''+s[i:]
s=s.replace("        let mut test = |lead_a","        let test = |lead_a")
p.write_text(s,encoding="utf-8")
p=Path("crates/sim-driver/src/driver.rs")
s=p.read_text(encoding="utf-8")
needle="                    path.trace_peer_route(obs.sim_tick, obs.ego_id + 1, &c, stock.v_safe_car, stock.v_safe);"
s=s.replace(needle,needle+'''
                    if c.id == 1 && (800..=850).contains(&obs.sim_tick) {
                        path.trace_same_time_route(
                            obs.sim_tick, obs.ego_id + 1, &c, stock.v_safe_car,
                            self.lead_model.decel(c.id), 12.0, a_brake_straight, tau,
                        );
                    }''',1)
p.write_text(s,encoding="utf-8")

