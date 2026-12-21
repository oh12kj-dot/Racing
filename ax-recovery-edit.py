from pathlib import Path
def change(path, edits):
    p=Path(path)
    s=p.read_text(encoding='utf8')
    for a,b in edits:
        assert s.count(a)==1,(path,a,s.count(a))
        s=s.replace(a,b)
    p.write_text(s,encoding='utf8')

change('crates/sim-driver/src/rejoin.rs', [
('Moving { remaining: u32, steer: f64 }','Moving { remaining: u32, steer: f64, shoulder: bool }'),
('''    active: bool,
    back_out:''', '''    active: bool,
    pub(crate) close_runoff_escape: bool,
    back_out:'''),
('        let mut room_behind = short.is_some();','''        let mut room_behind = short.is_some();
        let mut shoulder_clear = short.is_some();'''),
('            room_behind &= c.ds.abs() > 20.0 + 2.5 * closing;','''            room_behind &= c.ds.abs() > 20.0 + 2.5 * closing;
            if self.close_runoff_escape {
                // The fallback may reach the outer paved shoulder. Reserve the full
                // reverse/brake manoeuvre and time for the approaching driver to see us.
                shoulder_clear &= c.ds.abs() > 40.0 + 5.5 * closing;
            }'''),
('''        if (first || second) && clear && d_in > 0.15 && margin > 1.0
            && side * psi.dsin() > 0.8 && self.stuck(i.track, pos)
            && short.is_some_and(|q| q.speed.abs() < 0.12 && q.yaw_rate.abs() < 0.12)
        {
            self.turn_origin = first.then_some((psi, self.age));
            self.back_out = BackOut::Moving { remaining: 240, steer: -side };
        }
        if let BackOut::Moving { remaining, steer: lock } = self.back_out {''','''        let outside_heading = side * psi.dsin();
        let ordinary_room = d_in > 0.15 && margin > 1.0 && outside_heading > 0.8;
        // A long car can reach a wall before its whole body clears a narrow shoulder.
        // Do not retry this fallback or use it from inside the race track.
        let shoulder = self.close_runoff_escape && first && !ordinary_room
            && shoulder_clear && (-0.25..=1.0).contains(&margin) && outside_heading > 0.50
            && i.track.surface_at(TrackCoord::new(p.s, p.t)) == SurfaceKind::Grass;
        if (first || second) && clear && (ordinary_room || shoulder)
            && self.stuck(i.track, pos)
            && short.is_some_and(|q| q.speed.abs() < 0.12 && q.yaw_rate.abs() < 0.12)
        {
            self.turn_origin = (first && !shoulder).then_some((psi, self.age));
            self.back_out = BackOut::Moving { remaining: 240, steer: -side, shoulder };
        }
        if let BackOut::Moving { remaining, steer: lock, shoulder } = self.back_out {'''),
('''            if !clear || remaining == 0 || margin < stopping || side * psi.dsin() < 0.35
                || v > 1.6
''','''            const MAX_SHOULDER_INTRUSION_M: f64 = 2.25;
            let allowed = if shoulder { MAX_SHOULDER_INTRUSION_M } else { 0.0 };
            if !clear || (shoulder && !shoulder_clear) || remaining == 0
                || margin + allowed < stopping || outside_heading < 0.35 || v > 1.6
'''),
('''BackOut::Moving { remaining: remaining - 1, steer: lock }''','''BackOut::Moving { remaining: remaining - 1, steer: lock, shoulder }'''),
])
change('crates/sim-driver/src/driver.rs',[
('''    /// Whether the REJOIN-1 off-track rejoin is active, and how many rejoins have started.''','''    /// Allow the tightly bounded shoulder reverse for a long car pinned at the edge.
    /// Defaults off; existing GT3 and road recovery envelopes are unchanged.
    pub fn set_close_runoff_escape(&mut self, enabled: bool) {
        self.rejoin.close_runoff_escape = enabled;
    }

    /// Whether the REJOIN-1 off-track rejoin is active, and how many rejoins have started.''')
])
change('crates/sim-core/src/world.rs',[
('''    /// Overtaking v3 G2 Amendment 2: gives car `i` the baked dive limits of its track, spec, tyre and line.''','''    /// Opt the current field into bounded narrow-runoff recovery.
    pub fn set_close_runoff_escape(&mut self, enabled: bool) {
        for driver in self.drivers.iter_mut().flatten() {
            driver.set_close_runoff_escape(enabled);
        }
    }

    /// Overtaking v3 G2 Amendment 2: gives car `i` the baked dive limits of its track, spec, tyre and line.''')
])
change('crates/sim-session/src/lib.rs', [
('''        // Tyres only: no driver handover or refuelling. Allow the''','''        if formula_stop {
            world.set_close_runoff_escape(true);
        }
        // Tyres only: no driver handover or refuelling. Allow the''')
])
