from pathlib import Path
def edit(file, pairs):
 p=Path(file)
 s=p.read_bytes()
 b=lambda x:x.replace('\n','\r\n').encode() if b'\r\n' in s else x.encode()
 for a,c in pairs:
  assert b(a) in s,(file,a)
  s=s.replace(b(a),b(c),1)
 p.write_bytes(s)
edit('crates/sim-session/src/lib.rs',[('        if self.tow_look != 0 {\n            world.set_tow_look(self.tow_look);\n        }','        if self.tow_look != 0 {\n            world.set_tow_look(self.tow_look);\n        } else if self.spectator_gt3 && self.real_grid {\n            world.set_tow_look(3);\n        }')])
edit('crates/sim-driver/src/driver.rs',[('''            self.look.step(&crate::look::LookInput {''','''            let (free, following) = self.planner.held_up_speeds();
            self.look.step(&crate::look::LookInput {
                pace_surplus: free - following,''')])
edit('crates/sim-driver/src/look.rs',[
 ('//! Modes: 0 off (no code runs, bitwise), 1 dry (evaluates and records, never acts), 2 on.',
  '//! Modes: 0 off, 1 dry, 2 original look, 3 a visible pursuit look with held-up pace evidence.'),
 ("    pub ego_half_width: f64,","    pub ego_half_width: f64,\n    pub pace_surplus: f64,"),
 ('''        let a_mag = 0.4 + 0.5 * i.overtaking_skill.clamp(0.0, 1.0);
        let l = offset_transition_length(a_mag, v, i.reaction_time, i.envelope);''',
  '''        let looking_for_room = self.mode == 3;
        let a_mag = if looking_for_room {
            // The driver moves enough to see past the lead, but stays within its lateral
            // path and under normal following control. No move from mere proximity.
            let bumper_gap = leader.ds - i.ego_half_length - leader.half_length;
            if i.pace_surplus < 2.0 || bumper_gap < 5.0 || v < 32.0
                || leader.yaw_rel.abs() > 0.08 || leader.t_dot.abs() > 0.35
            {
                return None;
            }
            0.8 + 0.45 * i.overtaking_skill.clamp(0.0, 1.0)
        } else {
            0.4 + 0.5 * i.overtaking_skill.clamp(0.0, 1.0)
        };
        let l = offset_transition_length(a_mag, v, i.reaction_time, i.envelope);'''),
 ('''        let target = q_l + sign * a_mag;''','''        let q_e = i.t - i.trajectory.t_at(s);
        let target = if looking_for_room {
            let lateral = q_e + sign * a_mag;
            // A second car in the wake must not turn a visibility look into an
            // uncommitted pass. The engagement still owns all real overtakes.
            if (lateral - q_l).abs() > own_hw + leader.half_width - 0.30 {
                return None;
            }
            lateral
        } else {
            q_l + sign * a_mag
        };'''),
 ('''        let q_e = i.t - i.trajectory.t_at(s);
        let lo =''','''        let lo =''')
])
