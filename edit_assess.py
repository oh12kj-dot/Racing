from pathlib import Path
p=Path('crates/sim-driver/src/engagement.rs')
s=p.read_bytes()
b=lambda x:x.replace('\n','\r\n').encode() if b'\r\n' in s else x.encode()
def replace(a,c):
 global s
 assert b(a) in s
 s=s.replace(b(a),b(c),1)
replace('''                self.pressure_request(phase_is_pressure(self.belief), id)''','''                // A clean sustained run can peak before two seconds of pace restriction
                // qualify as Pressure. Only try the guarded straight plan from Assess.
                if !phase_is_pressure(self.belief)
                    && dwell >= ASSESS_MIN_DWELL_TICKS
                    && nearest.is_some_and(|n| n.id == id)
                    && self.closing_05().is_some_and(|run| run >= 1.8)
                {
                    let prior_decision = self.decision;
                    self.try_attack_mode(i, &opponent, v, dwell, true);
                    if self.belief.is_some_and(|b| b.phase.in_attack()) {
                        return self.pressure_request(true, id);
                    }
                    self.decision = prior_decision;
                }
                self.pressure_request(phase_is_pressure(self.belief), id)''')
replace('''    fn try_attack(&mut self, i: &EngagementInput<'_>, opp: &PerceivedCar, v: f64, dwell: u64) {''','''    fn try_attack(&mut self, i: &EngagementInput<'_>, opp: &PerceivedCar, v: f64, dwell: u64) {
        self.try_attack_mode(i, opp, v, dwell, false);
    }

    fn try_attack_mode(&mut self, i: &EngagementInput<'_>, opp: &PerceivedCar, v: f64, dwell: u64, assess_straight_only: bool) {''')
replace('''        if self.live_abort && straight_ok && self.try_setup''','''        if !assess_straight_only && self.live_abort && straight_ok && self.try_setup''')
replace('''        if dive.is_none() && !straight_ok && !loss && !early_straight {''','''        if assess_straight_only && (!early_straight || dive.is_some()) {
            return;
        }
        if dive.is_none() && !straight_ok && !loss && !early_straight {''')
p.write_bytes(s)
