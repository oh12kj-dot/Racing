from pathlib import Path
def upd(name,f):
 p=Path('crates/sim-driver/src')/name
 p.write_text(f(p.read_text(encoding='utf-8')),encoding='utf-8',newline='\n')
def rejoin(s):
 s=s.replace('    edge_weave: (i8, u8, u8, bool),','''    edge_weave: (i8, u8, u8, bool),
    assisted_steer: bool,
    pending_lane_handoff: bool,''',1)
 s=s.replace('            self.edge_weave = (0, 0, 0, false);','''            self.edge_weave = (0, 0, 0, false);
            self.assisted_steer=false;
            self.pending_lane_handoff=false;''',1)
 s=s.replace('            if self.clear_ticks >= REJOIN_EXIT_TICKS {','''            if self.clear_ticks >= REJOIN_EXIT_TICKS {
                self.pending_lane_handoff=self.assisted_steer && lane_handoff_enabled();''',1)
 s=s.replace('                steer=clamp(-bearing/0.95+0.24*rate,-0.62,0.62);','''                steer=clamp(-bearing/0.95+0.24*rate,-0.62,0.62);
                self.assisted_steer=true;''',1)
 s=s.replace('impl Rejoin {','''fn lane_handoff_enabled()->bool {
    static ENABLED:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    *ENABLED.get_or_init(||std::env::var_os("RACING_REJOIN_LANE_HANDOFF").is_some())
}

impl Rejoin {
    pub(crate) fn take_lane_handoff(&mut self)->bool {
        std::mem::take(&mut self.pending_lane_handoff)
    }
''',1)
 return s
upd('rejoin.rs',rejoin)
def plan(s):
 m='    pub fn lateral_path(&self) -> Option<(PathOwner, LateralPath)> {'
 i=s.index(m)
 j=s.index('    ///',i+len(m))
 return s[:j]+'''    /// Restart tracking from the driver's actual recovered lane, not the stale line
    /// it would have followed before recovery took exclusive steering authority.
    pub(crate) fn anchor_recovered_lane(&mut self, s:f64, offset:f64) {
        self.lateral=Some(LateralPath::Offset(OffsetPath{
            start_s:s,start_offset:offset,target:offset,l_trans:CONSTANT_HOLD_SPAN_M,
        }));
        self.owner=PathOwner::SideClearance;
    }

'''+s[j:]
upd('planner.rs',plan)
def drive(s):
 i=s.index('pub struct Driver {')
 # preserve existing derive/docs immediately before Driver
 m='    green_prep:'
 j=s.index(m,i)
 s=s[:j]+'''    recovery_lane: Option<RecoveryLane>,
'''+s[j:]
 m='            green_prep:'
 j=s.index(m)
 s=s[:j]+'''            recovery_lane: None,
'''+s[j:]
 m='        // The low-speed pass by eye'
 j=s.index(m)
 s=s[:j]+'''        if self.rejoin.take_lane_handoff() {
            self.recovery_lane=Some(RecoveryLane{
                start:obs.sim_tick,t:stabilise.t,v:stabilise.speed.max(0.),quiet:0,
            });
            let s=obs.track.wrap_s(stabilise.s);
            self.planner.anchor_recovered_lane(s,stabilise.t-obs.trajectory.t_at(s));
            if std::env::var_os("RACING_SLOW_WEAVE_TRACE").is_some() {
                eprintln!("REJOIN_HANDOFF_BEGIN {} {} {:.3} {:.3}",obs.sim_tick,obs.ego_id+1,s,stabilise.t);
            }
        } else if rejoin_cmd.is_some() || pit_cmd.is_some() || retire.is_some() {
            self.recovery_lane=None;
        }
'''+s[j:]
 m='        // Side clearance (Phase 5 P5-A1, audit N6):'
 j=s.index(m)
 s=s[:j]+'''        let mut handoff_cap=None;
        let (target_offset,target_owner)=if let Some(mut hold)=self.recovery_lane {
            let t_ref=obs.trajectory.t_at(s_p);
            let (lo,hi)=obs.corridor.limit_bounds(s_p);
            let hold_t=sim_math::clamp(hold.t,lo+obs.ego_half_width+0.35,hi-obs.ego_half_width-0.35);
            let target_t=t_ref+target_offset;
            let age=obs.sim_tick.saturating_sub(hold.start);
            // Do not postpone an explicit collision-avoidance path. Other requests
            // (including an alternate BlueFlag lane) retain their speed treatment
            // but must wait for a physically available lateral gap.
            if target_owner==PathOwner::Avoidance || !stabilise.within_limits {
                self.recovery_lane=None;
                (target_offset,target_owner)
            } else {
                let safe=view.is_complete() && recovery_merge_clear(
                    &view,obs.track,stabilise.t,hold_t,target_t,v_p,
                    obs.ego_half_length,obs.ego_half_width,
                );
                hold.quiet=if safe {hold.quiet.saturating_add(1)}else{0};
                if age>=75 && hold.quiet>=24 {
                    self.recovery_lane=None;
                    if std::env::var_os("RACING_SLOW_WEAVE_TRACE").is_some() {
                        eprintln!("REJOIN_HANDOFF_END {} {} {:.3} {:.3}",obs.sim_tick,obs.ego_id+1,s_p,target_t);
                    }
                    (target_offset,target_owner)
                } else {
                    // Normal interaction/yellow/pit caps remain minima; this is
                    // only an upper pace during the first return to normal tyres.
                    handoff_cap=Some((hold.v+age as f64/60.*3.6).min(28.));
                    self.recovery_lane=Some(hold);
                    (hold_t-t_ref,PathOwner::SideClearance)
                }
            }
        }else{(target_offset,target_owner)};
'''+s[j:]
 m='        self.planner.set_speed_cap(match pit_cap {'
 s=s.replace(m,'''        let speed_cap=handoff_cap.map_or(speed_cap,|v|Some(speed_cap.map_or(v,|c|c.min(v))));
'''+m,1)
 m='pub(crate) fn start_merge_clear('
 j=s.index(m)
 # insert before documentation lines applying specifically to start_merge_clear, locate nearest blank
 j=s.rfind('\n\n',0,j)+2
 s=s[:j]+'''#[derive(Clone, Copy)]
struct RecoveryLane {start:u64,t:f64,v:f64,quiet:u8}

/// A short simultaneous occupancy check before surfacing an ordinary lane target.
#[allow(clippy::too_many_arguments)]
fn recovery_merge_clear(view:&TrafficView, track:&sim_track::Track, current:f64, hold:f64,target:f64,
                        speed:f64, hl:f64,hw:f64)->bool {
    let low=current.min(hold).min(target);
    let high=current.max(hold).max(target);
    !view.relative_cars(track).filter(|c|c.ds.abs()<145.0).any(|c| {
        let (cl,cw)=crate::traffic_gate::projected_half_extents(c.half_length,c.half_width,c.yaw_rel);
        [0.0,0.35,0.70,1.05,1.40,1.75,2.10].into_iter().any(|u:f64| {
            let s=c.ds+(c.s_dot-speed)*u; let t=c.t+c.t_dot*u;
            let m=hw+cw+0.8+0.45*u*u;
            s.abs()<hl+cl+4.0+u*u && (low-m..=high+m).contains(&t)
        })
    })
}

'''+s[j:]
 return s
upd('driver.rs',drive)
