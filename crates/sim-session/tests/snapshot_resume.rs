#![cfg(feature = "snapshot-tools")]

use sim_session::{CarStatus, Pb2Config, RaceSession, SnapshotError, StrategyArm};
use sim_snapshot::Encoder;
use std::sync::Arc;

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const CAR: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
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

fn assert_same(a: &RaceSession, b: &RaceSession) {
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
    let mut a_bytes = Vec::new();
    let mut b_bytes = Vec::new();
    for (id, (av, bv)) in aw.vehicles().iter().zip(bw.vehicles()).enumerate() {
        a_bytes.clear();
        b_bytes.clear();
        av.vehicle
            .write_continuation(&mut Encoder::new(&mut a_bytes))
            .unwrap();
        bv.vehicle
            .write_continuation(&mut Encoder::new(&mut b_bytes))
            .unwrap();
        assert!(
            a_bytes == b_bytes,
            "vehicle {id} internal bits at tick {tick}"
        );
    }
}

fn verify(session: &mut RaceSession, steps: u32) {
    let checkpoint = session.save_state().unwrap();
    let mut ahead = RaceSession::resume(&checkpoint);
    ahead.step(1);
    assert_eq!(ahead.sim_tick(), session.sim_tick() + 1);
    assert!(ahead
        .car_status()
        .into_iter()
        .map(status_bits)
        .ne(session.car_status().into_iter().map(status_bits)));
    let mut resumed = RaceSession::resume(&checkpoint);
    assert_same(session, &resumed);
    for _ in 0..steps {
        session.step(1);
        resumed.step(1);
        assert_same(session, &resumed);
    }
    let end = resumed.save_state().unwrap();
    assert_same(&resumed, &RaceSession::resume(&end));
    assert_ne!(
        session.sim_tick(),
        RaceSession::resume(&checkpoint).sim_tick()
    );
}

#[test]
fn gt3_countdown_green_and_launch_checkpoints() {
    let mut race = build(Pb2Config::app_gt3(true, 5).with_desktop_pits());
    race.step(30);
    assert!(race.green_tick().is_none());
    // Keep one uninterrupted path for both later checkpoint selections.
    let countdown = race.save_state().unwrap();
    let mut from_countdown = RaceSession::resume(&countdown);
    assert_same(&race, &from_countdown);
    for _ in 0..600 {
        race.step(1);
        from_countdown.step(1);
        assert_same(&race, &from_countdown);
        if race.green_tick().is_some() {
            break;
        }
    }
    let green = race.green_tick().expect("scenario goes green");
    let at_green = race.save_state().unwrap();
    let mut from_green = RaceSession::resume(&at_green);
    assert_same(&race, &from_green);
    let mut from_launch = None;
    let end = green + 720;
    while race.sim_tick() < end {
        if race.sim_tick() == green + 120 {
            let launched = RaceSession::resume(&race.save_state().unwrap());
            assert_same(&race, &launched);
            from_launch = Some(launched);
        }
        race.step(1);
        if race.sim_tick() <= 630 {
            from_countdown.step(1);
            assert_same(&race, &from_countdown);
        }
        if race.sim_tick() - green <= 601 {
            from_green.step(1);
            assert_same(&race, &from_green);
        }
        if let Some(launch) = &mut from_launch {
            launch.step(1);
            assert_same(&race, launch);
        }
    }
    assert!(from_launch.is_some());
}

#[test]
fn formula_midrace_checkpoint() {
    let mut race = build(Pb2Config::app(false, 5).with_desktop_pits());
    race.step(210);
    verify(&mut race, 600);
}

#[test]
fn road_checkpoint_recreates_workers_and_scheduled_retirement() {
    let mut race = build(Pb2Config::app_road_laps(5));
    race.set_step_pool(Some(Arc::new(sim_core::pool::StepPool::with_spin(2, 25))));
    race.schedule_retire(1, 290);
    race.step(210);
    let restored = RaceSession::resume(&race.save_state().unwrap());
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
