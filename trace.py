from pathlib import Path
def rep(f,a,b):
 p=Path('crates/sim-driver/src',f+'.rs');s=p.read_text(encoding='utf8');assert s.count(a)==1,(f,a,s.count(a));p.write_bytes(s.replace(a,b).encode())
rep('interaction','    /// The ego\'s predicted lateral position at the station', '''    /// Diagnostic only. Forecast old assignments, not a controller input.
    pub(crate) fn grid_trace(&self, c: &PerceivedCar, commanded_t: &dyn Fn(f64)->f64) -> [f64; 8] {
        let dt = closing_time(c, self.ego_speed);
        let ds = c.ds + c.s_dot.max(0.) * dt;
        let s_m = self.track.wrap_s(self.ego_s + ds);
        let (_, hw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
        let p = self.relation(c);
        [dt, self.predicted_ego_t(ds), self.predicted_car_t(c, dt, ds),
         commanded_t(s_m), self.ego_half_width + hw + IN_PATH_MARGIN_M,
         f64::from(p.0), f64::from(p.1), s_m]
    }
    /// The ego's predicted lateral position at the station''')
rep('driver','            assess_with_fix(\n','''            let ctx = PathCtx {
                track: obs.track, ego_s: perceived.s, ego_t: perceived.t,
                ego_speed: v_p, ego_half_length: obs.ego_half_length,
                ego_half_width: obs.ego_half_width, planned_t: &planned_t,
                line_t: &|s: f64| obs.trajectory.t_at(s), transition_len: &transition_len,
                release_predicted,
            };
            let r = assess_with_fix(
''')
rep('driver','''                &PathCtx {
                    track: obs.track,
                    ego_s: perceived.s,
                    ego_t: perceived.t,
                    ego_speed: v_p,
                    ego_half_length: obs.ego_half_length,
                    ego_half_width: obs.ego_half_width,
                    planned_t: &planned_t,
                    line_t: &|s: f64| obs.trajectory.t_at(s),
                    transition_len: &transition_len,
                    release_predicted,
                },''','                &ctx,')
rep('driver','''                gap_fix,
            )
        };
        // Telemetry only''','''                gap_fix,
            );
            if (240..=560).contains(&obs.sim_tick) {
                let (h, l) = (r.v_safe_car, r.lead.map(|l| l.id));
                for c in view.relative_cars(obs.track).filter(|c| Some(c.id)==h || Some(c.id)==l) {
                    let cmd = |s:f64| obs.trajectory.t_at(s) + self.last_plan.offset.map_or(0.0, |p|p.lateral.dt(obs.track,s));
                    let forecast = ctx.grid_trace(&c,&cmd);
                    eprintln!("grid {},{},{},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{},{},{:?}", obs.sim_tick,obs.ego_id+1,c.id+1,perceived.s,perceived.t,v_p,c.ds,c.t,c.t_dot,c.s_dot,c.yaw_rel,r.v_safe,self.last_plan.t_target,u8::from(Some(c.id)==h),u8::from(Some(c.id)==l),forecast);
                }
            }
            r
        };
        // Telemetry only''')
