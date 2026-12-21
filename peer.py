from pathlib import Path
p=Path('crates/sim-driver/src/interaction.rs')
s=p.read_text(encoding='utf-8')
needle='    /// `(in_path, overlapping_now)`'
i=s.index(needle)
s=s[:i]+'''    /// Read-only breakdown for the matched opening witness. A flat road-frame
    /// drift model is a diagnostic comparison, never an applied safety cap.
    pub(crate) fn trace_peer_route(&self, tick: u64, ego: u32, peer: &PerceivedCar, safe_id: Option<u32>, v_safe: f64) {
        let dt = closing_time(peer, self.ego_speed);
        let ds_m = peer.ds + peer.s_dot.max(0.0) * dt;
        let s0 = self.track.wrap_s(self.ego_s + peer.ds);
        let s1 = self.track.wrap_s(self.ego_s + ds_m);
        let solo_delta = (self.line_t)(s1) - (self.line_t)(s0);
        let ego_t = self.predicted_ego_t(ds_m);
        let stock_t = self.predicted_car_t(peer, dt, ds_m);
        let observed_t = peer.t + (peer.t_dot * dt).clamp(-PREDICT_DRIFT_MAX_M, PREDICT_DRIFT_MAX_M);
        let (_, hw_c) = projected_half_extents(peer.half_length, peer.half_width, peer.yaw_rel);
        let reach = self.ego_half_width + hw_c + IN_PATH_MARGIN_M;
        let (future, current) = self.relation(peer);
        eprintln!("PEERROUTE,{tick},{ego},{},{:?},{v_safe:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{dt:.4},{:.4},{solo_delta:.4},{ego_t:.4},{stock_t:.4},{observed_t:.4},{reach:.4},{future},{current}",
            peer.id + 1, safe_id.map(|i|i+1), self.ego_s, self.ego_t, self.ego_speed,
            peer.ds, peer.t, peer.s_dot, peer.t_dot, peer.yaw_rel);
    }

'''+s[i:]
p.write_text(s,encoding='utf-8')
p=Path('crates/sim-driver/src/driver.rs')
s=p.read_text(encoding='utf-8')
needle='            let stock = assess(&planned_t);'
new=needle+'''
            static PEER_PROBE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            if *PEER_PROBE.get_or_init(|| std::env::var_os("RACING_PEER_ROUTE_TRACE").is_some())
                && self.centre_grid && obs.ego_id == 2 && (630..=722).contains(&obs.sim_tick)
            {
                let path = PathCtx {
                    track: obs.track, ego_s: perceived.s, ego_t: perceived.t, ego_speed: v_p,
                    ego_half_length: obs.ego_half_length, ego_half_width: obs.ego_half_width,
                    planned_t: &planned_t, line_t: &|s| obs.trajectory.t_at(s), transition_len: &transition_len,
                    release_predicted,
                };
                // All visible peers, to detect a different bound replacing #2.
                for c in view.relative_cars(obs.track) {
                    path.trace_peer_route(obs.sim_tick, obs.ego_id + 1, &c, stock.v_safe_car, stock.v_safe);
                }
            }'''
s=s.replace(needle,new,1)
p.write_text(s,encoding='utf-8')

