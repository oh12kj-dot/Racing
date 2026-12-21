from pathlib import Path
p=Path("build/pit-formula-seed3-trace-1214/crates/sim-session/src/pit_timing.rs")
s=p.read_text(encoding="utf8")
needle='        let mut contact = false;'
assert needle in s
s=s.replace(needle,'''        if tick % 30 == 0 && tick >= 9300 {
            let i=13;
            let e=&s.world.vehicles()[i];
            let status=s.car_status()[i];
            if !s.rc.is_retired(i) || tick % 300 == 0 {
                let d=s.world.driver(VehicleId(i)).unwrap();
                let c=d.last_input();
                let st=e.vehicle.state();
                println!("AX14 tick={tick} lap={} s={:.3} t={:.3} v={:.3} ctrl=({:.3},{:.3},{:.3}) ctl={:?}, driver={:?}, plan={:?}, z_enter={:?}, entry={:?}, released={:?}, beached={:?}, run={}, dnf={}, contact={:?}, neighbours={:?}",
                    e.laps_completed,e.coord.s,e.coord.t,st.forward_speed(),c.throttle,c.brake,c.steer,
                    ctl.state(i),d.pit_phase(),d.intent().mode,ctl.zone_entered_tick(i),ctl.entry_lap(i),ctl.released_tick(i),
                    d.beached(),status.run_state,status.dnf_reason,s.world.last_vehicle_contact(VehicleId(i)),
                    s.world.vehicles().iter().enumerate().filter_map(|(j,y)| (i!=j && s.world.track().signed_delta_s(e.coord.s,y.coord.s).abs()<18.0 && (y.coord.t-e.coord.t).abs()<6.0).then(|| (j+1,y.coord.s,y.coord.t,y.vehicle.state().forward_speed(),ctl.state(j)))).collect::<Vec<_>>());
            }
        }
        let mut contact = false;''',1)
p.write_text(s,encoding="utf8")
