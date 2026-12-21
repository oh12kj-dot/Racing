from pathlib import Path
p=Path('crates/sim-driver/src/driver.rs')
x=p.read_text(encoding='utf-8')
m='        self.last_input = input;'
assert x.count(m)==1
s='''        if obs.sim_tick % 12 == 0 && truth.speed < 20.0 {
            static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            if *TRACE.get_or_init(|| std::env::var_os("RACING_SLOW_WEAVE_TRACE").is_some()) {
                let status=self.engagement.status();
                let yaw=wrap_angle(truth.heading_error + obs.trajectory.heading_offset_at(obs.coord.s));
                eprintln!("WEAVE {} {} {} {:.3} {:.3} {:.3} {:.4} {:.4} {:.4} {:.3} {:.3} pit={:?} lim={:.2} pit_cap={:.2} rejoin={} re_age={} rw={} retire={} eye={} flags={} yellow={} cap={:.2} queue={:.2} release={} peer={:?} path={:?}",
                    obs.sim_tick, obs.ego_id+1, obs.laps_completed.get(obs.ego_id as usize).copied().unwrap_or(0),
                    obs.coord.s,obs.coord.t,truth.speed,yaw,truth.yaw_rate,input.steer,input.throttle,input.brake,
                    self.pit.phase(),pit_cmd.and_then(|c| c.limiter).unwrap_or(f64::NAN),pit_cap.unwrap_or(f64::NAN),
                    rejoin_cmd.is_some(),self.rejoin_status().1,truth.within_limits,retire.is_some(),eye_cmd.is_some(),
                    flagged(obs.track_hazards,obs.ego_id),near_hazard.is_some_and(|h| h.yellow),interaction.v_safe,queue_cap.unwrap_or(f64::NAN),
                    status.return_decision,status.decision_opponent.map(|x|x+1),
                    self.planner.lateral_path().map(|(owner,_)|owner));
            }
        }
'''
# Pit command limiter type is printed separately by phase; do not depend on its representation.
s=s.replace(' lim={:.2}', '').replace('self.pit.phase(),pit_cmd.and_then(|c| c.limiter).unwrap_or(f64::NAN),pit_cap','self.pit.phase(),pit_cap')
p.write_text(x.replace(m,s+m),encoding='utf-8',newline='\n')
