from pathlib import Path
p=Path('crates/sim-driver/src/controller.rs');s=p.read_text(encoding='utf-8');s=s.replace('''        self.trail_braking_lead = true;
        self.yaw_brake_reserve = true;
        self.start = Some(StandingStart {''','''        self.trail_braking_lead = true;
        self.yaw_brake_reserve = true;
        self.prepare_launch_actuation(car, measured);
    }
    /// Arm only the clutch-bite/tach feedback, without changing ordinary corner braking.
    pub(crate) fn prepare_launch_actuation(&mut self, car: &VehicleParams, measured: bool) {
        self.start = Some(StandingStart {''');assert s.count('fn prepare_launch_actuation')==1;p.write_text(s,encoding='utf-8')
p=Path('crates/sim-driver/src/driver.rs');s=p.read_text(encoding='utf-8');s=s.replace('''        self.engagement.production_release = dry_routes;
        self.controller.prepare_grid(car, true);''','''        self.engagement.production_release = dry_routes;
        if dry_routes {
            self.controller.prepare_grid(car, true);
        } else {
            self.controller.prepare_launch_actuation(car, true);
        }''');assert 'self.controller.prepare_launch_actuation' in s;p.write_text(s,encoding='utf-8')
p=Path('crates/sim-session/examples/launch_causal_test.rs');s=p.read_text(encoding='utf-8');s=s.replace('for (i,c) in w.vehicles().iter().enumerate() {','for (i,c) in w.vehicles().iter().enumerate() {\n            if solo.is_some_and(|keep|keep!=i+1){continue;}');s=s.replace('if let Some(x) = a.get(6) { r.withdraw_others_for_launch_probe(x.parse::<usize>()?-1); }','let solo=a.get(6).and_then(|x|x.parse::<usize>().ok());\n    if let Some(n)=solo {r.withdraw_others_for_launch_probe(n-1);}');Path('crates/sim-session/examples/launch_causal_v2.rs').write_text(s,encoding='utf-8');Path('crates/sim-session/examples/launch_full_v2.rs').write_bytes(Path('crates/sim-session/examples/launch_full_race.rs').read_bytes())
