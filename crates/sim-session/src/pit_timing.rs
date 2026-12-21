use super::*;

// Full 24-car desktop fixture. Disabled in the fast test suite.
#[test]
#[ignore = "full desktop race; see docs/gt3-pit-timing.md"]
fn gt3_pit_timing_matrix() {
    let seed = std::env::var("GT3_PIT_SEED")
        .unwrap_or("1812594824".into())
        .parse()
        .unwrap();
    let wet = std::env::var("GT3_PIT_WET").as_deref() == Ok("1");
    let formula = std::env::var("GT3_PIT_FORMULA").as_deref() == Ok("1");
    let laps = std::env::var("GT3_PIT_LAPS")
        .unwrap_or("8".into())
        .parse()
        .unwrap();
    let track = include_str!("../../../assets/tracks/aoyama_ring.track.json");
    let spec = if formula {
        include_str!("../../../assets/vehicles/formula_x.spec.json")
    } else {
        include_str!("../../../assets/vehicles/gt_proto_a.spec.json")
    };
    let pit = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
    let venue = include_str!("../../../assets/tracks/aoyama_ring.venue.json");
    let mut cfg = if formula {
        Pb2Config::app(false, laps)
    } else {
        Pb2Config::app_gt3(true, laps)
    }
    .with_desktop_pits();
    if wet {
        cfg.surface_condition = sim_track::surface::SurfaceCondition::LightRainWithWets;
    }
    let mut s =
        RaceSession::new_with_config(track, spec, pit, seed, StrategyArm::All, &cfg).unwrap();
    s.configure_venue_walls(venue).unwrap();
    let mut mark = [(0, 0, 0); CARS]; // on-mark, service-complete, released
    let mut pit_contact_ticks = 0;
    let mut gate = [(0, 0, 0); CARS]; // speed zone entry, initial motion, speed zone exit
    let mut nan = 0;
    for _ in 0..65_000 {
        s.step(1);
        let tick = s.sim_tick();
        let ctl = &s.pit.ctl;
        let mut contact = false;
        for (i, e) in s.world.vehicles().iter().enumerate() {
            let m = &mut mark[i];
            let g = &mut gate[i];
            if g.0 == 0 {g.0 = ctl.zone_entered_tick(i).unwrap_or(0);}
            if g.1 == 0 && m.2 > 0 && e.vehicle.state().forward_speed() > 0.1 {
                g.1 = tick;
            }
            if g.2 == 0 && g.1 > 0 && e.coord.s > 120.0 && e.coord.s < 400.0 {
                g.2 = tick;
                println!("TRANSIT car={} entry={} roll={} zoneout={} actual_stop={} zone_time={}", i+1,g.0,g.1,g.2,g.1-m.0,g.2-g.0);
            }
            if m.0 == 0 && ctl.stationary_s(i) > 0. {
                m.0 = tick;
            }
            if m.1 == 0 && e.vehicle.services_done() > 0 {
                m.1 = tick;
            }
            if m.2 == 0 && ctl.state(i) == PitState::Released {
                m.2 = tick;
                println!(
                    "GT3STOP car={} lap={} service={} wait={} total={} forced={} outcome={:?}",
                    i + 1,
                    ctl.entry_lap(i).unwrap_or(0),
                    m.1.saturating_sub(m.0),
                    m.2.saturating_sub(m.1),
                    m.2.saturating_sub(m.0),
                    ctl.forced_release(i),
                    ctl.outcome(i)
                );
            }
            if ctl.is_called(i) && s.world.track().surface_at(e.coord) == SurfaceKind::PitLane {
                contact |= s.world.last_vehicle_contact(VehicleId(i)).is_some();
            }
            nan += u32::from(
                !(e.coord.s.is_finite()
                    && e.coord.t.is_finite()
                    && e.vehicle.state().forward_speed().is_finite()),
            );
        }
        pit_contact_ticks += u32::from(contact);
        if tick % 6000 == 0 {
            println!("GT3PROGRESS tick={tick}");
        }
        if s.results
            .order
            .iter()
            .enumerate()
            .all(|(i, f)| f.is_some() || s.rc.is_retired(i))
        {
            break;
        }
    }
    let ctl = &s.pit.ctl;
    let actual = (0..CARS).filter(|&i| ctl.stops(i) > 0).count();
    let unsafe_release = ctl
        .violations()
        .iter()
        .filter(|v| matches!(v.2, sim_race::PitViolation::UnsafeRelease))
        .count();
    let bad_stop = ctl
        .violations()
        .iter()
        .filter(|v| {
            matches!(
                v.2,
                sim_race::PitViolation::MissedWindow
                    | sim_race::PitViolation::StoppedOutsideBox
                    | sim_race::PitViolation::StopUnserved
            )
        })
        .count();
    let finished = s.results.order.iter().flatten().count();
    let retired = (0..CARS).filter(|&i| s.rc.is_retired(i)).count();
    let order = s.classification();
    println!("GT3RESULT seed={seed} rain={wet} formula={formula} laps={laps} tick={} stopped={actual} finished={finished} retired={retired} unsafe={unsafe_release} bad={bad_stop} contacts={pit_contact_ticks} nan={nan} order={order:?}",s.sim_tick());
    assert_eq!(finished, CARS);
    assert_eq!(actual, if laps == 8 { CARS } else { 0 });
    assert_eq!(
        (unsafe_release, bad_stop, pit_contact_ticks, nan),
        (0, 0, 0, 0)
    );
    for (i, m) in mark.into_iter().enumerate() {
        if laps == 8 {
            assert_eq!(ctl.stops(i), 1);
            assert!(ctl.entry_lap(i).is_some_and(|lap| (3..=5).contains(&lap)));
            assert!(m.0 > 0 && m.1 > m.0 && m.2 >= m.1 && !ctl.forced_release(i));
        } else {
            assert_eq!(m, (0, 0, 0));
        }
    }
}
