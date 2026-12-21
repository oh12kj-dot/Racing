from pathlib import Path
p=Path('crates/sim-driver/src/driver.rs')
s=p.read_text(encoding='utf-8')
m='                    self.recovery_lane=Some(hold);\n                    (hold_t-t_ref,PathOwner::SideClearance)'
assert s.count(m)==1
s=s.replace(m,'''                    self.recovery_lane=Some(hold);
                    if obs.sim_tick%12==0 && std::env::var_os("RACING_SLOW_WEAVE_TRACE").is_some() {
                        let s2=obs.track.wrap_s(s_p+25.);
                        let ref_t=obs.trajectory.t_at(s2);
                        let actual_aim=ref_t+self.planner.lateral_path().map_or(0.,|(_,p)|p.dt(obs.track,s2));
                        eprintln!("HOLD_AIM {} {} {:.3} {:.3} {:.3} {:.3} {:.3} clear={safe}",
                            obs.sim_tick,obs.ego_id+1,s_p,stabilise.t,hold_t,ref_t,actual_aim);
                    }
                    (hold_t-t_ref,PathOwner::SideClearance)''')
p.write_text(s,encoding='utf-8',newline='\n')
