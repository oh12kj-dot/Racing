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
    .with_desktop_pits()
    .with_diagnostic_switches(|k| std::env::var(k).ok());
    if wet {
        cfg.surface_condition = sim_track::surface::SurfaceCondition::LightRainWithWets;
    }
    let mut s =
        RaceSession::new_with_config(track, spec, pit, seed, StrategyArm::All, &cfg).unwrap();
    s.configure_venue_walls(venue).unwrap();
    let mut mark = [(0, 0, 0); CARS]; // on-mark, service-complete, released
    let mut last_decision = [None; CARS];
    let mut pit_contact_ticks = 0;
    let mut checked_departure = [false; CARS];
    let mut nan = 0;
    for _ in 0..65_000 {
        s.step(1);
        let tick = s.sim_tick();
        let ctl = &s.pit.ctl;
        let mut contact = false;
        for (i, e) in s.world.vehicles().iter().enumerate() {
            if let Some(decision) = s.pit.team_strategy.as_ref().and_then(|a| a.decisions[i]) {
                if last_decision[i] != Some(decision.lap) {
                    println!(
                        "TEAMDECISION car={} lap={} reason={:?} now={:.3} wait={:.3}",
                        i + 1,
                        decision.lap,
                        decision.reason,
                        decision.now_cost,
                        decision.wait_cost
                    );
                    last_decision[i] = Some(decision.lap);
                }
            }
            let m = &mut mark[i];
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
                let id = VehicleId(i);
                contact |= s.world.last_vehicle_contact(id).is_some();
                if ctl.state(i) == PitState::Released && ctl.stops(i) == 1 {
                    // A dormant attack path is invisible while the bay tracker
                    // owns the wheel, but would steer the car as soon as it
                    // hands back. Detect the bad ownership before a collision.
                    checked_departure[i] = true;
                    let path = s.world.driver(id).unwrap().plan().offset;
                    assert_ne!(
                        path.map(|p| p.owner),
                        Some(sim_driver::PathOwner::Engagement),
                        "racing manoeuvre survived pit service: car={} tick={tick} s={} t={}",
                        i + 1,
                        e.coord.s,
                        e.coord.t,
                    );
                }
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
    let peak_mps = (0..CARS).map(|i| ctl.max_zone_speed(i)).fold(0.0, f64::max);
    println!(
        "PITCONTROL peak_mps={peak_mps:.3} violations={:?}",
        ctl.violations()
    );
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
            assert!(
                checked_departure[i],
                "never observed car {} leaving the pit",
                i + 1
            );
            if let Some(strategy) = &s.pit.team_strategy {
                let decision =
                    strategy.decisions[i].expect("every stop was a team decision or deadline");
                assert_eq!(Some(decision.lap), ctl.entry_lap(i));
                assert_ne!(decision.reason, super::team_pit::Reason::Wait);
            }
            assert!(ctl.entry_lap(i).is_some_and(|lap| (3..=5).contains(&lap)));
            assert!(m.0 > 0 && m.1 > m.0 && m.2 >= m.1 && !ctl.forced_release(i));
        } else {
            assert_eq!(m, (0, 0, 0));
        }
    }
}

fn road_session(seed: u64) -> RaceSession {
    let mut session = RaceSession::new_with_config(
        include_str!("../../../assets/tracks/aoyama_ring.track.json"),
        "",
        include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
        seed,
        StrategyArm::All,
        &Pb2Config::app_road(),
    )
    .unwrap();
    session
        .configure_venue_walls(include_str!(
            "../../../assets/tracks/aoyama_ring.venue.json"
        ))
        .unwrap();
    session
}

#[test]
fn road_eight_laps_requires_a_tyre_stop_and_the_ninth_raw_crossing() {
    let cfg = Pb2Config {
        // A stale five-lap no-stop setting cannot override the selected distance.
        pit_call_policy: PitCallPolicy::Disabled,
        ..Pb2Config::app_road_laps(8)
    };
    let s = RaceSession::new_with_config(
        include_str!("../../../assets/tracks/aoyama_ring.track.json"),
        "",
        include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
        42,
        StrategyArm::None, // Same arm as the Road Sport menu/ABI request.
        &cfg,
    )
    .unwrap();
    assert_eq!(s.results.distance, 9);
    assert_eq!(s.results.mandatory[0], Some((3, 5)));
    assert_eq!(s.pit.call_policy, PitCallPolicy::Laps { first: 3, last: 5 });
    assert!(s.pit.team_strategy.is_some());
    assert_eq!(
        s.pit.fit_temp_c[0],
        sim_core::ConsumablesConfig::road_summer().start_tyre_temp_c
    );
}

#[test]
fn road_seats_repeat_without_pace_handicaps() {
    let assigned = |seed| {
        let session = road_session(seed);
        (0..CARS)
            .map(|i| *session.world.driver(VehicleId(i)).unwrap().model())
            .collect::<Vec<_>>()
    };
    let mut actual = assigned(7);
    assert_eq!(actual, assigned(7));
    let mut qualified = seeded_field(&Rng::from_seed(7), abilities());
    for driver in &mut qualified {
        driver.aggression *= 0.80;
        driver.risk_tolerance *= 0.75;
        driver.error_rate *= 0.30;
    }
    assert_ne!(actual, qualified);
    // Each driver's form and skill survive the draw exactly once.
    actual.sort_by(|a, b| a.reaction_time.total_cmp(&b.reaction_time));
    qualified.sort_by(|a, b| a.reaction_time.total_cmp(&b.reaction_time));
    assert_eq!(actual, qualified);
}

#[test]
fn road_field_slowest_first_on_road_tyres() {
    let mut session = road_session(7);
    let names = [
        "Road Supra",
        "Road Z",
        "Road Mustang",
        "Road M2",
        "Road 718",
        "Road R8",
        "Road GT-R",
        "Road FL5",
        "Road GR86",
        "Road Corvette ZR1 ZTK",
        "Road Camaro ZL1 1LE",
        "Road Aston Martin DB11 AMR",
        "Road Maserati MC20",
        "Road Ferrari 296 GTB",
        "Road McLaren 765LT",
        "Road Lamborghini Revuelto",
        "Road Dodge Charger R/T 1970",
    ];
    let wheelbases = [
        2.470, 2.550, 2.719, 2.747, 2.475, 2.650, 2.780, 2.735, 2.575, 2.723, 2.811, 2.805, 2.700,
        2.600, 2.670, 2.779, 2.972,
    ];
    let expected = [
        8, 8, 7, 7, 2, 2, 1, 1, 0, 0, 3, 3, 4, 4, 11, 6, 12, 5, 16, 13, 14, 10, 15, 9,
    ];
    let mut counts = [0; ROAD_FAMILY_COUNT];
    let field = session.world.vehicles();
    assert_eq!(field.len(), 24);
    for (slot, entry) in field.iter().enumerate() {
        let family = expected[slot];
        counts[family] += 1;
        assert_eq!(road_family_for_slot(slot), Some(family));
        assert_eq!(entry.vehicle.params().name, names[family]);
        assert_eq!(
            entry.vehicle.params().dimensions.wheelbase,
            wheelbases[family]
        );
    }
    assert_eq!(counts, [2, 2, 2, 2, 2, 1, 1, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1]);
    assert_eq!(road_family_for_slot(CARS - 1), Some(9));
    assert_eq!(session.results.distance, 5 + GRID_LINE_CROSSINGS);
    assert_eq!(session.world.profile_family_count(), names.len());
    assert_eq!(
        session.world.consumables(),
        Some(&sim_core::ConsumablesConfig::road_summer())
    );
    assert_eq!(session.pit.call_policy, PitCallPolicy::Disabled);
    session.step(600);
    assert!(session
        .car_status()
        .iter()
        .all(|c| c.speed_mps.is_finite() && c.stops == 0));
}

#[test]
#[ignore = "full 24-car road field; run under --release"]
fn road_desktop_two_complete_races() {
    let seeds: Vec<u64> = std::env::var("ROAD_SEED").ok().map_or_else(
        || vec![3, 1812594824],
        |value| vec![value.parse().expect("ROAD_SEED must be an integer")],
    );
    for seed in seeds {
        let mut session = road_session(seed);
        let mut peak_kmh = [0_f64; ROAD_FAMILY_COUNT];
        let mut green_to_100 = [None; CARS];
        let mut best_laps = [f64::INFINITY; ROAD_FAMILY_COUNT];
        let mut contact_ticks = 0u32;
        let mut slow_cluster_streak = 0u32;
        let mut longest_slow_cluster = 0u32;
        for _ in 0..81_000 {
            session.step(1);
            contact_ticks += u32::from(
                (0..CARS).any(|i| session.world.last_vehicle_contact(VehicleId(i)).is_some()),
            );
            let cars = session.car_status();
            for (i, c) in cars.iter().enumerate() {
                let style = road_family_for_slot(i).unwrap();
                peak_kmh[style] = peak_kmh[style].max(c.speed_mps * 3.6);
                if green_to_100[i].is_none() && c.speed_mps >= 100.0 / 3.6 {
                    green_to_100[i] = session
                        .green_tick()
                        .map(|green| (session.sim_tick() - green) as f64 / 60.);
                }
                if c.last_lap_s.is_finite() && c.last_lap_s > 0. {
                    best_laps[style] = best_laps[style].min(c.last_lap_s);
                }
            }
            // Observe four active, unclassified cars within a 60 m moving
            // queue (none above 70 km/h). Skip rolling launch and cooldown.
            if session.sim_tick() >= 600 && session.sim_tick() % 6 == 0 {
                let slow: Vec<_> = cars
                    .iter()
                    .filter(|c| {
                        c.speed_mps <= 70.0 / 3.6 && session.results.order[c.car as usize].is_none()
                    })
                    .collect();
                let length = session.world.track().length();
                let clustered = slow.iter().any(|rear| {
                    slow.iter()
                        .filter(|ahead| (ahead.s - rear.s).rem_euclid(length) < 60.0)
                        .count()
                        >= 4
                });
                slow_cluster_streak = if clustered {
                    slow_cluster_streak + 1
                } else {
                    0
                };
                longest_slow_cluster = longest_slow_cluster.max(slow_cluster_streak);
            }
            if session.sim_tick() % 6000 == 0 {
                println!(
                    "road seed={seed} ticks={} best={best_laps:.2?} contact_ticks={contact_ticks}",
                    session.sim_tick()
                );
            }
            assert!(cars.iter().all(|c| {
                c.s.is_finite()
                    && c.t.is_finite()
                    && c.speed_mps.is_finite()
                    && c.pit_phase == PIT_RACING
                    && c.stops == 0
                    && c.compound_id == 3
            }));
            if let Some(c) = cars.iter().find(|c| c.dnf_reason != DNF_NONE) {
                panic!(
                    "road seed={seed} dt={} car={} reason={} s={} t={} v={}",
                    session.sim_tick(),
                    c.car,
                    c.dnf_reason,
                    c.s,
                    c.t,
                    c.speed_mps
                );
            }
            if session.results.order.iter().all(Option::is_some) {
                break;
            }
        }
        let finished = session.results.order.iter().flatten().count();
        println!(
            "road seed={seed} ticks={} finish={finished}/24 passes={} order={:?}",
            session.sim_tick(),
            session.passes().len(),
            session.classification()
        );
        let passes_by_car: Vec<_> = session
            .passes()
            .iter()
            .map(|pass| {
                (
                    pass.tick,
                    pass.car + 1,
                    road_family_for_slot(pass.car).unwrap(),
                    pass.opponent.map(|car| car + 1),
                )
            })
            .collect();
        println!("pass events (tick, car, family, passed car)={passes_by_car:?}");
        println!(
            "longest slow cluster={:.1}s",
            f64::from(longest_slow_cluster) / 10.0
        );
        println!("green-to-100s (traffic and reaction time)={green_to_100:.2?}");
        println!("peak_kmh={peak_kmh:.1?} best_laps={best_laps:.2?} contact_ticks={contact_ticks}");
        assert!(best_laps.iter().all(|x| x.is_finite()));
        assert_eq!(finished, 24, "race must record all 24 finishers");
        assert!(session.pit_entry_laps().iter().all(|&lap| lap == 0));
    }
}
