#![cfg(feature = "snapshot-tools")]

use sim_session::{CarStatus, Pb2Config, RaceSession, SnapshotError, StrategyArm};
use std::sync::Arc;

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const CAR: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const FORMULA: &str = include_str!("../../../assets/vehicles/formula_x.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
const SEED: u64 = 0x6C0A_0051;

fn build(config: Pb2Config) -> RaceSession {
    RaceSession::new_with_config(TRACK, CAR, PIT, SEED, StrategyArm::All, &config).unwrap()
}

fn status_bits(status: CarStatus) -> [u64; 19] {
    let CarStatus {
        car,
        position,
        laps,
        s,
        t,
        speed_mps,
        pit_phase,
        stops,
        compound_id,
        stint_laps,
        fuel_kg,
        tyre_temp_front_c,
        tyre_temp_rear_c,
        pace_mode,
        run_state,
        dnf_reason,
        gap_to_leader_s,
        interval_s,
        last_lap_s,
    } = status;
    [
        car.into(),
        position.into(),
        laps.into(),
        s.to_bits(),
        t.to_bits(),
        speed_mps.to_bits(),
        pit_phase.into(),
        stops.into(),
        compound_id.into(),
        stint_laps.into(),
        fuel_kg.to_bits(),
        tyre_temp_front_c.to_bits(),
        tyre_temp_rear_c.to_bits(),
        pace_mode.into(),
        run_state.into(),
        dnf_reason.into(),
        gap_to_leader_s.to_bits(),
        interval_s.to_bits(),
        last_lap_s.to_bits(),
    ]
}

#[derive(Default)]
struct Continuations {
    a: Vec<u8>,
    b: Vec<u8>,
}

impl Continuations {
    fn assert_same(&mut self, a: &RaceSession, b: &RaceSession) {
        let tick = a.sim_tick();
        assert_eq!(tick, b.sim_tick());
        assert_eq!(a.green_tick(), b.green_tick());
        assert_eq!(a.passes(), b.passes());
        assert_eq!(a.class_positions(), b.class_positions());
        assert_eq!(a.class_flags(), b.class_flags());
        assert_eq!(a.last_blue_flags(), b.last_blue_flags());
        assert_eq!(a.track_hazards(), b.track_hazards());
        let aw = a.world();
        let bw = b.world();
        assert_eq!(aw.tick(), bw.tick());
        assert_eq!(aw.vehicles().len(), bw.vehicles().len());
        assert!(
            a.car_status()
                .into_iter()
                .map(status_bits)
                .eq(b.car_status().into_iter().map(status_bits)),
            "race observations at tick {tick}"
        );
        assert_eq!(aw.last_tick_inputs().len(), bw.last_tick_inputs().len());
        for (ai, bi) in aw.last_tick_inputs().iter().zip(bw.last_tick_inputs()) {
            assert_eq!(
                [ai.steer, ai.throttle, ai.brake, ai.clutch].map(f64::to_bits),
                [bi.steer, bi.throttle, bi.brake, bi.clutch].map(f64::to_bits)
            );
            assert_eq!((ai.gear, ai.drs), (bi.gear, bi.drs));
        }
        assert_eq!(
            a.snapshot_observation_digest(),
            b.snapshot_observation_digest(),
            "external observation fingerprint at tick {tick}"
        );
        a.write_continuation(&mut self.a).unwrap();
        b.write_continuation(&mut self.b).unwrap();
        assert!(
            self.a == self.b,
            "full continuation bytes at tick {tick}; first differing byte: {:?}",
            self.a
                .iter()
                .zip(&self.b)
                .position(|(left, right)| left != right)
        );
    }
}

fn verify(session: &mut RaceSession, steps: u32) {
    let checkpoint = session.save_state().unwrap();
    let mut compare = Continuations::default();
    let inputs = session.resume_inputs().unwrap();
    let mut ahead = RaceSession::resume(&inputs, &checkpoint).unwrap();
    ahead.step(1);
    assert_eq!(ahead.sim_tick(), session.sim_tick() + 1);
    assert!(ahead
        .car_status()
        .into_iter()
        .map(status_bits)
        .ne(session.car_status().into_iter().map(status_bits)));
    let mut resumed = RaceSession::resume(&inputs, &checkpoint).unwrap();
    compare.assert_same(session, &resumed);
    assert!(
        checkpoint.canonical_bytes().unwrap()
            == resumed.save_state().unwrap().canonical_bytes().unwrap(),
        "save → resume → save differs at the checkpoint"
    );
    for _ in 0..steps {
        session.step(1);
        resumed.step(1);
        compare.assert_same(session, &resumed);
    }
    let end = resumed.save_state().unwrap();
    assert!(
        end.canonical_bytes().unwrap() == session.save_state().unwrap().canonical_bytes().unwrap(),
        "uninterrupted and resumed end checkpoints differ"
    );
    compare.assert_same(&resumed, &RaceSession::resume(&inputs, &end).unwrap());
    assert_ne!(
        session.sim_tick(),
        RaceSession::resume(&inputs, &checkpoint)
            .unwrap()
            .sim_tick()
    );
}

#[test]
fn gt3_countdown_green_and_launch_checkpoints() {
    let mut race = build(Pb2Config::app_gt3(true, 5).with_desktop_pits());
    let mut compare = Continuations::default();
    race.step(30);
    assert!(race.green_tick().is_none());
    // Keep one uninterrupted path for both later checkpoint selections.
    let countdown = race.save_state().unwrap();
    let inputs = race.resume_inputs().unwrap();
    let mut from_countdown = RaceSession::resume(&inputs, &countdown).unwrap();
    compare.assert_same(&race, &from_countdown);
    for _ in 0..600 {
        race.step(1);
        from_countdown.step(1);
        compare.assert_same(&race, &from_countdown);
        if race.green_tick().is_some() {
            break;
        }
    }
    let green = race.green_tick().expect("scenario goes green");
    let at_green = race.save_state().unwrap();
    let mut from_green = RaceSession::resume(&inputs, &at_green).unwrap();
    compare.assert_same(&race, &from_green);
    let mut from_launch = None;
    let end = green + 720;
    while race.sim_tick() < end {
        if race.sim_tick() == green + 120 {
            let launched = RaceSession::resume(&inputs, &race.save_state().unwrap()).unwrap();
            compare.assert_same(&race, &launched);
            from_launch = Some(launched);
        }
        race.step(1);
        if race.sim_tick() <= 630 {
            from_countdown.step(1);
            compare.assert_same(&race, &from_countdown);
        }
        if race.sim_tick() - green <= 601 {
            from_green.step(1);
            compare.assert_same(&race, &from_green);
        }
        if let Some(launch) = &mut from_launch {
            launch.step(1);
            compare.assert_same(&race, launch);
        }
    }
    assert!(from_launch.is_some());
}

#[test]
fn formula_midrace_checkpoint() {
    let mut race = RaceSession::new_with_config(
        TRACK,
        FORMULA,
        PIT,
        SEED,
        StrategyArm::All,
        &Pb2Config::app(false, 5).with_desktop_pits(),
    )
    .unwrap();
    assert_eq!(race.world().vehicles()[0].vehicle.params().name, "AX-26");
    race.step(210);
    verify(&mut race, 600);
}

#[test]
fn road_checkpoint_recreates_workers_and_scheduled_retirement() {
    let mut race = build(Pb2Config::app_road_laps(5));
    race.set_step_pool(Some(Arc::new(sim_core::pool::StepPool::with_spin(2, 25))));
    race.schedule_retire(1, 290);
    race.step(210);
    let restored =
        RaceSession::resume(&race.resume_inputs().unwrap(), &race.save_state().unwrap()).unwrap();
    assert_eq!(
        restored.world().snapshot_pool_settings(),
        Some(Some((2, 25)))
    );
    verify(&mut race, 600);
    assert_ne!(race.car_status()[1].run_state, sim_session::RUN_RUNNING);
}

#[test]
fn trial_drive_rejects_snapshot() {
    let mut race = build(Pb2Config::app_road_laps(5));
    assert!(race.set_player(0, true));
    assert!(matches!(
        race.save_state(),
        Err(SnapshotError::PlayerActive)
    ));
}

#[test]
fn mixed_grid_keeps_its_classes_across_resume() {
    use sim_session::{
        mixed::MixPair,
        race_setup::{resolve, RaceClass, RaceSetup},
    };

    let setup = RaceSetup {
        class: RaceClass::Mixed,
        mix: MixPair::FormulaGt3,
        ..RaceSetup::default()
    };
    let resolved = resolve(&setup, SEED).unwrap_or_else(|reason| panic!("{}", reason.text()));
    let mut race = RaceSession::new_from_resolved(TRACK, CAR, PIT, SEED, &resolved).unwrap();
    assert_eq!(race.classes().len(), 2);
    race.step(210);
    verify(&mut race, 180);
}

#[test]
fn mixed_grid_of_three_classes_resumes() {
    use sim_session::{
        mixed::MixPair,
        race_setup::{resolve, RaceClass, RaceSetup},
    };

    let setup = RaceSetup {
        class: RaceClass::Mixed,
        mix: MixPair::FormulaGt3Road,
        laps: 8,
        ..RaceSetup::default()
    };
    let resolved = resolve(&setup, SEED).unwrap_or_else(|reason| panic!("{}", reason.text()));
    let mut race = RaceSession::new_from_resolved(TRACK, CAR, PIT, SEED, &resolved).unwrap();
    assert_eq!(race.classes().len(), 3);
    race.step(210);
    verify(&mut race, 180);
}

#[test]
fn external_worker_spawner_rejects_snapshot() {
    let mut race = build(Pb2Config::app_road_laps(5));
    let workers = std::cell::RefCell::new(Vec::new());
    race.set_step_pool(Some(Arc::new(sim_core::pool::StepPool::with_spawner(
        2,
        &|worker| workers.borrow_mut().push(std::thread::spawn(worker)),
    ))));
    let rejected = matches!(race.save_state(), Err(SnapshotError::CustomStepPool));
    race.set_step_pool(None);
    for worker in workers.into_inner() {
        worker.join().unwrap();
    }
    assert!(rejected);
}

#[test]
fn resume_checks_the_actual_race_inputs_before_reconstructing() {
    let config = Pb2Config::app_road_laps(5);
    let mut source = build(config);
    source.configure_contact_consequence(true);
    source.schedule_retire(1, 290);
    source.step(1);
    let saved = source.save_state().unwrap();

    let other = RaceSession::new_with_config(TRACK, CAR, PIT, SEED + 1, StrategyArm::None, &config)
        .unwrap();
    // Road normalizes the requested All and None arms to the same value.
    // The provenance records both the request and what was actually used.
    assert!(matches!(
        RaceSession::resume(&other.resume_inputs().unwrap(), &saved),
        Err(SnapshotError::IncompatibleInputs(fields)) if fields == [
            "seed", "requested settings", "contact consequence", "initial retirements"
        ]
    ));

    let mut matching = build(config);
    matching.configure_contact_consequence(true);
    matching.schedule_retire(1, 290);
    let resumed = RaceSession::resume(&matching.resume_inputs().unwrap(), &saved).unwrap();
    Continuations::default().assert_same(&source, &resumed);
}

#[test]
fn checkpoint_owner_boundary_keeps_vehicle_construction_out_of_driver() {
    fn inspect(path: &std::path::Path) {
        for entry in std::fs::read_dir(path).unwrap() {
            let entry = entry.unwrap();
            let child = entry.path();
            if entry.file_type().unwrap().is_dir() {
                inspect(&child);
            } else if child.extension().is_some_and(|ext| ext == "rs") {
                let source = std::fs::read_to_string(&child).unwrap();
                for identifier in source.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
                    assert!(
                        !matches!(identifier,
                            "VehicleCheckpointCodec" | "VehicleSnapshot" | "from_snapshot" | "save_snapshot"
                        ),
                        "live driver source {:?} references vehicle checkpoint construction: {identifier}",
                        child,
                    );
                }
            }
        }
    }
    inspect(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../sim-driver/src"));
}

#[test]
fn mixed_resume_checks_prestart_class_rules() {
    use sim_session::{
        mixed::{ClassRules, MixPair},
        race_setup::{resolve, RaceClass, RaceSetup},
    };

    let resolved = resolve(
        &RaceSetup {
            class: RaceClass::Mixed,
            mix: MixPair::FormulaGt3,
            ..RaceSetup::default()
        },
        SEED,
    )
    .unwrap();
    let build = || RaceSession::new_from_resolved(TRACK, FORMULA, PIT, SEED, &resolved).unwrap();
    let rules = ClassRules {
        flag_moves_aside: true,
        no_racing_between_classes: false,
    };
    let mut source = build();
    source.set_class_rules(rules);
    source.step(1);
    let saved = source.save_state().unwrap();

    let mut expected = build();
    assert!(matches!(
        RaceSession::resume(&expected.resume_inputs().unwrap(), &saved),
        Err(SnapshotError::IncompatibleInputs(fields)) if fields == ["initial class rules"]
    ));

    expected.set_class_rules(rules);
    let resumed = RaceSession::resume(&expected.resume_inputs().unwrap(), &saved).unwrap();
    Continuations::default().assert_same(&source, &resumed);
}

#[test]
fn personality_policy_and_roster_are_exact_resume_identity() {
    use sim_session::{
        mixed::MixPair,
        race_setup::{resolve, RaceClass, RaceSetup},
    };
    let config = Pb2Config {
        personas: Some(31),
        ..Pb2Config::app_gt3(true, 5).with_desktop_pits()
    };
    let mut source = build(config);
    source.step(180);
    let saved = source.save_state().unwrap();
    let assert_policy = |r: &RaceSession, on| {
        assert!((0..r.cars()).all(|i| r
            .world()
            .driver(sim_core::VehicleId(i))
            .unwrap()
            .persona_battle_enabled()
            == on));
    };
    assert_policy(&source, true);
    for personas in [None, Some(32)] {
        let other = build(Pb2Config { personas, ..config });
        assert!(
            matches!(RaceSession::resume(&other.resume_inputs().unwrap(), &saved),
            Err(SnapshotError::IncompatibleInputs(fields)) if fields.contains(&"requested settings") && fields.contains(&"effective settings"))
        );
    }
    let matching = build(config);
    let resumed = RaceSession::resume(&matching.resume_inputs().unwrap(), &saved).unwrap();
    assert_policy(&resumed, true);
    Continuations::default().assert_same(&source, &resumed);
    verify(&mut source, 12);

    let mut mixed = resolve(
        &RaceSetup {
            class: RaceClass::Mixed,
            mix: MixPair::FormulaGt3,
            ..RaceSetup::default()
        },
        SEED,
    )
    .unwrap();
    mixed.config.personas = Some(31);
    let mut race = RaceSession::new_from_resolved(TRACK, FORMULA, PIT, SEED, &mixed).unwrap();
    race.step(180);
    let mixed_saved = race.save_state().unwrap();
    assert_policy(&race, true);
    let mut other = mixed.clone();
    other.config.personas = Some(32);
    let wrong = RaceSession::new_from_resolved(TRACK, FORMULA, PIT, SEED, &other).unwrap();
    assert!(
        matches!(RaceSession::resume(&wrong.resume_inputs().unwrap(), &mixed_saved),
        Err(SnapshotError::IncompatibleInputs(fields)) if fields.contains(&"requested settings") && fields.contains(&"resolved field"))
    );
    let resumed = RaceSession::resume(&race.resume_inputs().unwrap(), &mixed_saved).unwrap();
    assert_policy(&resumed, true);
    verify(&mut race, 12);

    let off = build(Pb2Config::app_road_laps(5));
    let resumed =
        RaceSession::resume(&off.resume_inputs().unwrap(), &off.save_state().unwrap()).unwrap();
    assert_policy(&resumed, false);
}

#[test]
fn strategy_v2_real_pit_restore_and_input_rejection() {
    use sim_session::race_setup::{resolve, PitChoice, RaceClass, RaceSetup};
    let seed = 1812594769;
    let setup = RaceSetup {
        class: RaceClass::Formula,
        field_size: 1,
        laps: 15,
        pit: PitChoice::Mandatory,
        strategy_v2: true,
        ..RaceSetup::default()
    };
    let resolved = resolve(&setup, seed).unwrap();
    let venue = include_str!("../../../assets/tracks/aoyama_ring.venue.json");
    let build = |r: &sim_session::race_setup::Resolved| {
        let mut s = RaceSession::new_from_resolved(TRACK, FORMULA, PIT, seed, r).unwrap();
        s.configure_venue_walls(venue).unwrap();
        s
    };
    let mut race = build(&resolved);
    let original = race.car_status()[0].compound_id;
    let initial = race.save_state().unwrap();
    let different = if original == 6 { 7 } else { 6 };
    let mut changed = resolved.clone();
    changed.set_initial_compounds(&[different]).unwrap();
    assert!(
        matches!(RaceSession::resume(&build(&changed).resume_inputs().unwrap(),&initial),Err(SnapshotError::IncompatibleInputs(fields)) if fields.contains(&"resolved field"))
    );
    let off = resolve(
        &RaceSetup {
            strategy_v2: false,
            ..setup
        },
        seed,
    )
    .unwrap();
    assert!(matches!(
        RaceSession::resume(&build(&off).resume_inputs().unwrap(), &initial),
        Err(SnapshotError::IncompatibleInputs(_))
    ));
    let mut bad = resolved.clone();
    bad.strategy_catalog.as_mut().unwrap()[0].source.push(' ');
    assert!(RaceSession::new_from_resolved(TRACK, FORMULA, PIT, seed, &bad).is_err());
    for _ in 0..100000 {
        race.step(1);
        if race.world().vehicles()[0].vehicle.service_active()
            && race.car_status()[0].pit_phase == sim_session::PIT_STATIONARY
        {
            break;
        }
    }
    assert!(race.world().vehicles()[0].vehicle.service_active());
    assert!(race.car_status()[0].pit_phase == sim_session::PIT_STATIONARY);
    assert_eq!(race.car_status()[0].compound_id, original);
    verify(&mut race, 600);
    assert_ne!(race.car_status()[0].compound_id, original);
    assert!(race.strategy_events().unwrap().iter().any(|e| e.kind == 3));
    verify(&mut race, 600);
    assert_eq!(race.car_status()[0].stops, 1);
}
