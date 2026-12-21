from pathlib import Path
def add(file,pairs):
 p=Path(file);s=p.read_bytes()
 b=lambda x:x.replace('\n','\r\n').encode() if b'\r\n' in s else x.encode()
 for a,c in pairs:
  assert b(a) in s,a
  s=s.replace(b(a),b(c),1)
 p.write_bytes(s)
add('crates/sim-driver/src/engagement.rs',[
('''                self.pressure_request(phase_is_pressure(self.belief), id)''',
 '''                if reach_shadow::enabled() && !phase_is_pressure(self.belief)
                    && dwell >= ASSESS_MIN_DWELL_TICKS
                    && nearest.is_some_and(|n| n.id == id)
                    && self.closing_05().is_some_and(|run| run >= 1.8)
                    && i.tick % 12 == 0
                {
                    if let Some(env) = i.attack.as_ref().filter(|e| e.view_fresh && e.lateral.is_none()) {
                        let ahead = braking_ahead(i.track, i.speed_profile, i.track.wrap_s(i.perceived.s));
                        self.reach_shadow(i, env, &opponent, v, 0.0, ahead);
                    }
                }
                self.pressure_request(phase_is_pressure(self.belief), id)''')])
add('crates/sim-driver/src/engagement/reach_shadow.rs',[
('''            || !i.opp_bound
''','''            || (!i.opp_bound && !self.closing_05().is_some_and(|run| run >= 1.8))
'''),
('''            let st = track.wrap_s(s + d_brake * j as f64 / 8.0);''','''            let st = track.wrap_s(s + d_brake.min(55.0) * j as f64 / 8.0);'''),
('''            let span = (hold_dist + 15.0).min(d_brake);
            let qualified_side =''','''            let span = (hold_dist + 15.0).min(d_brake);
            let stabilized_runway = (1..=18).all(|j| {
                let st = track.wrap_s(s + span * j as f64 / 18.0);
                env.trajectory.curvature_at(st).abs() <= 0.003
                    && (env.trajectory.t_at(st) - ref_t).abs() <= 1.25
            });
            if !stabilized_runway { reach_log("sweeping_runway", sign, span); continue; }
            let qualified_side =''')])
