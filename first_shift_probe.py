from pathlib import Path
p=Path('crates/sim-driver/src/controller.rs')
b=p.read_bytes().replace(b'\r\n',b'\n')
anchor=b'    pub fn gear(&self) -> i8 {'
assert anchor in b
b=b.replace(anchor,b'''    /// Read-only requested gear and road-estimated RPM.
    pub(crate) fn first_shift_probe(&self, speed:f64) -> (i8,f64,f64,u32,u32) {
        (self.current_gear,self.est_rpm(self.current_gear,speed),
            self.limiter_rpm*UPSHIFT_FRACTION,self.gear_dwell,self.min_gear_dwell)
    }

'''+anchor)
p.write_bytes(b)
p=Path('crates/sim-driver/src/driver.rs')
b=p.read_bytes().replace(b'\r\n',b'\n')
anchor=b'        let mut input = self.controller.update_with_bounds(\n'
assert anchor in b
b=b.replace(anchor,b'''        let tach_observe=obs.sim_tick<941 && obs.state.gear<=3
            && std::env::var_os("RACING_GT3_SHIFT_BENCH_TRACE").is_some();
        let tach_before = tach_observe.then(||self.controller.first_shift_probe(perceived.speed));
'''+anchor)
anchor=b'        use PedalRestriction as P;\n        let mut pedal_source = self.controller.pedal_restrictions();'
assert anchor in b
b=b.replace(anchor,b'''        if let Some((gear,estimate,threshold,dwell,min_dwell))=tach_before {
            eprintln!("gtshift tick={} ego={} speed={:.7} slow={:.7} fast={:.7} rpm={:.6} estimate={:.6} threshold={:.6} gear={} state={} req={} dwell={} min={} delay={} age={:?} raw_l={:.7} raw_r={:.7} th={:.6} br={:.6} clutch={:.6} steer={:.6} path={:?}",
                obs.sim_tick,obs.ego_id+1,obs.state.forward_speed(),perceived.speed,stabilise.speed,obs.state.engine_rpm,
                estimate,threshold,gear,obs.state.gear,input.gear,dwell,min_dwell,self.perception.preview_delay_ticks(),
                view.snapshot().age_ticks(),obs.state.wheels[2].slip_ratio,obs.state.wheels[3].slip_ratio,
                input.throttle,input.brake,input.clutch,input.steer,plan.offset.map(|p|p.owner));
        }
'''+anchor)
p.write_bytes(b)
