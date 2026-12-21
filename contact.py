from pathlib import Path
p=Path('build/pit-path-release-1214/crates/sim-session/src/pit_timing.rs')
s=p.read_text(encoding='utf-8')
s=s.replace("    s.configure_venue_walls(venue).unwrap();","    s.configure_venue_walls(venue).unwrap();\n    s.pit.ctl.set_swept_release_forecast(true);",1)
s=s.replace("contact |= s.world.last_vehicle_contact(VehicleId(i)).is_some();",'''if let Some(other)=s.world.last_vehicle_contact(VehicleId(i)) {
                    if i < CARS {
                        println!("PITCONTACT tick={tick} car={} at=({:.2},{:.2}) v={:.2} other={other:?} state={:?} released={:?} snapshot={:?}", i+1,e.coord.s,e.coord.t,e.vehicle.state().forward_speed(),ctl.state(i),ctl.released_tick(i),s.world.vehicles().iter().enumerate().filter_map(|(j,y)| ((y.coord.s-e.coord.s).abs()<11.0 && (y.coord.t-e.coord.t).abs()<5.0).then(|| (j+1,y.coord.s,y.coord.t,y.vehicle.state().forward_speed(),ctl.state(j),ctl.released_tick(j)))).collect::<Vec<_>>());
                    }
                    contact=true;
                }''',1)
s=s.replace("0..65_000","0..34_000",1)
p.write_text(s,encoding='utf-8')
