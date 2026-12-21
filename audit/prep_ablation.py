from pathlib import Path
p=Path('crates/sim-session/src/lib.rs'); s=p.read_text(encoding='utf-8'); s=s.replace('        let road_grid = config.spectator_road && world.track().name() == "Aoyama Ring"\n            && config.real_grid && config.start_lanes && config.total_laps == 5\n            && config.surface_condition == sim_track::surface::SurfaceCondition::Dry;', '''        // A standing launch is independent of whether a wet race uses the dry racecraft/routes.
        let road_launch = config.spectator_road && world.track().name() == "Aoyama Ring"
            && config.real_grid && config.start_lanes && config.total_laps == 5;
        let road_grid = road_launch && config.surface_condition == sim_track::surface::SurfaceCondition::Dry;
        // DIAGNOSTIC-ONLY ABLATION; remove these switches from the production patch.
        let probe = std::env::var("RACING_LAUNCH_PROBE").unwrap_or_default();
        let stage = road_grid || (road_launch && !matches!(probe.as_str(), "stock" | "control"));
        let control = road_grid || (road_launch && !matches!(probe.as_str(), "stock" | "stage"));'''); s=s.replace('        } else if road_grid {\n            world.prepare_road_grid();','''        } else if road_launch {
            world.prepare_road_grid(road_grid,stage,control);'''); s=s.replace('            road_grid,\n','            road_grid: stage,\n'); assert 'let stage =' in s and 'world.prepare_road_grid(road_grid' in s;p.write_text(s,encoding='utf-8')
p=Path('crates/sim-core/src/world.rs');s=p.read_text(encoding='utf-8').replace('pub fn prepare_road_grid(&mut self) {','pub fn prepare_road_grid(&mut self, dry_routes: bool, stage: bool, control: bool) {').replace('driver.prepare_road_grid(entry.vehicle.params());\n                entry.vehicle.prepare_grid_launch();','if control { driver.prepare_road_grid(entry.vehicle.params(),dry_routes); }\n                if stage { entry.vehicle.prepare_grid_launch(); }');assert 'if control { driver.prepare_road_grid' in s;p.write_text(s,encoding='utf-8')
p=Path('crates/sim-driver/src/driver.rs');s=p.read_text(encoding='utf-8').replace('pub fn prepare_road_grid(&mut self, car: &sim_vehicle::VehicleParams) {\n        self.road_grid = true;\n        self.engagement.production_release = true;', 'pub fn prepare_road_grid(&mut self, car: &sim_vehicle::VehicleParams, dry_routes: bool) {\n        self.road_grid = dry_routes;\n        self.engagement.production_release = dry_routes;');assert 'self.road_grid = dry_routes;' in s;p.write_text(s,encoding='utf-8')
p=Path('crates/sim-session/examples/launch_control_trace.rs');s=p.read_text(encoding='utf-8').replace('pub fn ', 'pub fn '); s=s.replace('    loop {','''    let mut hits=[[None;4];24];let mut prior=[0.;24];let mut spin=[0u64;24];let mut max_contact=[0.0_f64;24];let mut brake=[0u64;24];
    loop {''',1);s=s.replace('            if ![0,1,22,23].contains(&i) {continue}\n            let s=c.vehicle.state();','''            let s=c.vehicle.state();
            let v=s.forward_speed()*3.6;
            for(j,t)in[0.1,20.,50.,100.].iter().enumerate(){
                if hits[i][j].is_none()&&v>=*t&&prior[i]<*t {hits[i][j]=Some((tick as f64-(v-*t)/(v-prior[i]))/60.);}
            }
            prior[i]=v;
            if hits[i][3].is_none()&&v>3. {
                if (s.wheels[2].slip_ratio+s.wheels[3].slip_ratio)*0.5>0.2 {spin[i]+=1;}
                if w.last_tick_inputs()[i].brake>0.1 {brake[i]+=1;}
            }
            max_contact[i]=max_contact[i].max(w.last_vehicle_contact(VehicleId(i)).map_or(0.,|ev|ev.force.length()/1000.0));
            if ![0,1,22,23].contains(&i) {continue}''');s=s.replace('    Ok(())\n}', '''    let mut summary=BufWriter::new(std::fs::File::create(format!("{}.summary",&a[5]))?);
    writeln!(summary,"slot,move,t20,t50,t100,spin20s,brake10s,hit_kn")?;
    for i in 0..24 {let h=hits[i].map(|t|t.unwrap_or(-1.0)); writeln!(summary,"{},{:.5},{:.5},{:.5},{:.5},{:.4},{:.4},{:.3}",i+1,h[0],h[1],h[2],h[3],spin[i] as f64/60.,brake[i] as f64/60.,max_contact[i])?;}
    Ok(())
}''');Path('crates/sim-session/examples/launch_causal_test.rs').write_text(s,encoding='utf-8')