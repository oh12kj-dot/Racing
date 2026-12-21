from pathlib import Path
p=Path('crates/sim-driver/src/driver.rs')
s=p.read_text('utf8')
hook='        // confidence / '
assert s.count(hook)==1
a=s.index(hook)
s=s[:a]+'''        // Trial: prevent adding drive torque while an already loaded car drifts
        // towards the outside tyre line. Do not interfere with traffic, pit,
        // hazard or rejoin controllers; normal lines and braking stay untouched.
        if rejoin_cmd.is_none() && pit_cmd.is_none() && retire.is_none()
            && !any_hazard && self.engagement.belief().is_none()
            && stabilise.within_limits && stabilise.speed >= 23.0
            && input.throttle > 0.56 && input.brake < 0.06
            && stabilise.grip_usage_max >= 0.76
        {
            let s0=obs.track.wrap_s(stabilise.s);
            let sideslip=stabilise.sideslip;
            let yaw=wrap_angle(stabilise.heading_error+obs.trajectory.heading_offset_at(s0));
            let bearing=yaw+sideslip;
            let (sn,cs)=(bearing.dsin(),bearing.dcos());
            let t_dot=stabilise.speed*sn;
            if cs>0.8 && t_dot.abs()>=2.8 {
                let (r0,l0)=obs.corridor.limit_bounds(s0);
                let s1=obs.track.wrap_s(s0+0.40*stabilise.speed*cs);
                let (r1,l1)=obs.corridor.limit_bounds(s1);
                let margin=if t_dot>0.0 {l0-stabilise.t} else {stabilise.t-r0};
                let future=stabilise.t+0.40*t_dot;
                let projected=if t_dot>0.0 {l1-future} else {future-r1};
                if margin<1.9 && margin>0.0 && projected<0.05 {
                    let risk=(0.05-projected).clamp(0.0,0.6)/0.6;
                    let ceiling=0.58-0.19*risk;
                    // Preserve a bounded transition instead of snapping the pedal shut.
                    let lift=ceiling.max(self.last_input.throttle - 2.0*crate::SIM_DT);
                    input.throttle=input.throttle.min(lift);
                }
            }
        }

'''+s[a:]
if 'self.last_input.throttle' in s and 'last_control:' not in s:
    s=s.replace('        // Trial:', '        // Trial:')
p.write_text(s,encoding='utf8')

