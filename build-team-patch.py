from pathlib import Path
root=Path("build/pit-team-strategy-1214")
p=root/"crates/sim-race/src/pit.rs"
s=p.read_text(encoding="utf8")
pos=s.index("    /// The box of car",s.index("pub fn advance_for_strategy"))
s=s[:pos]+"""    /// Accept an independent team's call at the legal gate. The controller still
    /// owns entry, service and release, and the deadline remains the last lap.
    pub fn call_for_team_strategy(&mut self, i: usize, lap: u32, s: f64) -> bool {
        let PitCallPolicy::Laps { first, last } = self.policy else { return false; };
        if !self.at_call_gate(s) || !(first..=last).contains(&lap)
            || self.cars.get(i).is_none_or(|car| car.state != PitState::Out)
        {
            return false;
        }
        self.plan.stop_lap[i] = lap;
        true
    }

"""+s[pos:]
p.write_text(s,encoding="utf8")
p=root/"crates/sim-session/src/lib.rs"
s=p.read_text(encoding="utf8")
s=s.replace("use std::sync::Arc;","use std::sync::Arc;\n\nmod team_pit;")
s=s.replace("    call_policy: PitCallPolicy,\n    fit_temp_c:", "    call_policy: PitCallPolicy,\n    team_strategy: Option<team_pit::TeamPit>,\n    fit_temp_c:",1)
s=s.replace("            call_policy: PitCallPolicy::Legacy,\n            fit_temp_c:", "            call_policy: PitCallPolicy::Legacy,\n            team_strategy: None,\n            fit_temp_c:",1)
s=s.replace("fn update(&mut self, world: &mut World, green: Option<u64>, retired: &dyn Fn(usize) -> bool) {","fn update(&mut self, world: &mut World, green: Option<u64>, retired: &dyn Fn(usize) -> bool, cross: &[Vec<u64>]) {",1)
s=s.replace("        if green.is_some() && self.race_running {\n            if let PitCallPolicy::Laps", """        if green.is_some() && self.race_running {
            if let Some(strategy) = self.team_strategy.as_mut() {
                strategy.update(&mut self.ctl, world, &inputs, cross);
            } else if let PitCallPolicy::Laps""",1)
s=s.replace(".update(&mut self.world, self.green_tick, &|i| retired[i]);", ".update(&mut self.world, self.green_tick, &|i| retired[i], &self.cross);",1)
s=s.replace("        let mut plan = PitPlan::for_field(","""        // Do not tie the new policy to service speed (the legacy timing switch
        // still changes service time only), and keep custom/legacy races stable.
        let team_strategy = (formula || config.spectator_gt3)
            && config.total_laps == 8
            && matches!(config.pit_call_policy, PitCallPolicy::Laps { .. })
            && std::env::var("RACING_TEAM_PITS").as_deref() != Ok("0");
        let mut plan = PitPlan::for_field(""",1)
s=s.replace("            PitCallPolicy::Laps { first, last } => {\n                // Seed", """            PitCallPolicy::Laps { last, .. } if team_strategy => {
                // Race control keeps only the mandatory fallback, not a rival's plan.
                plan.stop_lap.fill(last);
            }
            PitCallPolicy::Laps { first, last } => {
                // Seed""",1)
s=s.replace("        pit.call_policy = config.pit_call_policy;", """        pit.call_policy = config.pit_call_policy;
        if let PitCallPolicy::Laps { first, last } = config.pit_call_policy {
            if team_strategy {
                pit.team_strategy = Some(team_pit::TeamPit::new(
                    pit_def, first, last, rules.min_stationary_s, rain,
                    consumables.compound.map_or(90.0, |c| c.t_opt_c),
                ));
            }
        }""",1)
p.write_text(s,encoding="utf8")
