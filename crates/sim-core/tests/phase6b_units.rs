//! Phase 6B unit acceptance (`docs/phase-6b-pits.md` section 7: U2, U3, U4, U6, U7). U5 is in
//! `sim-race`. U1 is the whole workspace, U11 is unchanged.

#[path = "phase6b/mod.rs"]
mod phase6b;

use phase6b::{fixture_rules, pit_def, PitWiring};
use sim_core::rng::driver_rng;
use sim_core::variants::variant_params;
use sim_core::{ConsumablesConfig, DriverModel, RacingLine, VehicleId, World, STATIONARY_HOLD};
use sim_driver::PitPhase;
use sim_math::{Rng, Vec3};
use sim_race::{PitPlan, RaceConfig, RaceControl, RaceState};
use sim_track::{load_track, SurfaceKind, Track, TrackCoord};
use sim_vehicle::{ControlInput, FlatGround, ServiceRequest, Vehicle, VehicleInit, PHYSICS_DT};

fn track() -> Track {
    load_track(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .unwrap()
}

#[test]
fn u2_overlay_only_when_attached_and_asphalt_and_kerb_win() {
    let mut t = track();
    let c = |s, x| TrackCoord::new(s, x);
    let bare = t.surface_at(c(3900.0, 15.0));
    assert!(matches!(bare, SurfaceKind::Grass | SurfaceKind::Gravel));
    let before: Vec<_> = (0..4000)
        .step_by(7)
        .flat_map(|s| [-30.0, -9.0, 0.0, 8.0, 40.0].map(|x| t.surface_at(c(f64::from(s), x))))
        .collect();
    t.attach_pit_lane(pit_def());
    assert_eq!(t.surface_at(c(3900.0, 15.0)), SurfaceKind::PitLane);
    assert_eq!(t.surface_at(c(3900.0, 20.0)), SurfaceKind::PitLane);
    assert_eq!(t.surface_at(c(3900.0, 0.0)), SurfaceKind::Asphalt);
    assert!(t.is_within_limits(c(3900.0, 15.0)));
    // Everything not on the lane is as before, incl. the track and kerb on the road's stretch.
    let after: Vec<_> = (0..4000)
        .step_by(7)
        .flat_map(|s| [-30.0, -9.0, 0.0, 8.0, 40.0].map(|x| t.surface_at(c(f64::from(s), x))))
        .collect();
    assert_eq!(before, after);
}

#[test]
fn garage_apron_matches_shared_pit_asset_without_moving_boxes() {
    let mut t = track();
    let def = pit_def();
    let length = t.length();
    let front = def.garage_front_t.expect("Aoyama garage apron configured");
    let old_edge = def.box_t + def.bay_half_width;
    assert!(front > old_edge);
    t.attach_pit_lane(def);
    for box_index in 0..def.box_count {
        let s = def.box_s(box_index, length);
        assert_eq!(def.road_center_t(s, length), Some(def.lane_t));
        assert_eq!(def.left_bound(s, length), Some(old_edge));
        let apron = TrackCoord::new(s, (front + old_edge) * 0.5);
        assert_eq!(t.surface_at(apron), SurfaceKind::PitLane);
        assert_eq!(
            def.box_class(s, apron.t, s, length),
            sim_track::BoxClass::Outside
        );
        assert_ne!(
            t.surface_at(TrackCoord::new(s, front + 0.4)),
            SurfaceKind::PitLane
        );
    }
}

#[test]
fn u3_derived_line_equals_the_base_off_the_road_and_the_uncapped_profile_is_bitwise() {
    let t = track();
    let p = variant_params(0);
    let line = RacingLine::generate(&t, &p, RacingLine::DEFAULT_STEP_M);
    let def = pit_def();
    let l = t.length();
    let derived = sim_line::Trajectory::derived(
        line.trajectory(),
        &t,
        sim_line::TrajectoryKind::PitIn,
        |s, t0| {
            let w = def.lane_weight(s, l);
            if w == 0.0 {
                t0
            } else {
                t0 + w * (def.lane_t - t0)
            }
        },
    );
    // Well off the road both are the same bits, including the curvature.
    for s in (560..3600).step_by(3) {
        let s = f64::from(s);
        assert_eq!(
            derived.t_at(s).to_bits(),
            line.trajectory().t_at(s).to_bits()
        );
        assert_eq!(
            derived.curvature_at(s).to_bits(),
            line.trajectory().curvature_at(s).to_bits()
        );
    }
    assert_eq!(derived.t_at(3900.0), def.lane_t);
    let env = sim_line::PerformanceEnvelope::from_params(&p);
    let plain = sim_line::SpeedProfile::generate(line.trajectory(), &t, &env, line.step_m());
    let none = sim_line::SpeedProfile::generate_capped(
        line.trajectory(),
        &t,
        &env,
        line.step_m(),
        &|_| None,
    );
    let capped = sim_line::SpeedProfile::generate_capped(&derived, &t, &env, line.step_m(), &|s| {
        def.in_cap_zone(s, l).then_some(def.cap_mps)
    });
    for s in (0..4130).step_by(5) {
        let s = f64::from(s);
        assert_eq!(plain.v_at(s).to_bits(), none.v_at(s).to_bits());
        if def.in_limit_zone(s, l) && def.in_limit_zone(s + 2.01, l) {
            assert!(capped.v_at(s) <= def.cap_mps + 1e-9, "cap at s {s}");
        }
    }
}

fn vehicle(fuel: f64, speed: f64) -> Vehicle {
    let p = variant_params(0);
    let compound = ConsumablesConfig::race_default().compound;
    Vehicle::new_with_init(
        p.clone(),
        Vec3::new(0.0, p.mass.cg_height, 0.0),
        0.0,
        Vec3::new(speed, 0.0, 0.0),
        VehicleInit {
            compound,
            fuel_kg: Some(fuel),
            start_tyre_temp_c: Some(90.0),
            start_tyre_wear: 0.4,
        },
    )
    .unwrap()
}

fn hold_steps(v: &mut Vehicle, input: ControlInput, seconds: f64) {
    for _ in 0..(seconds / PHYSICS_DT).round() as u32 {
        v.step(&input, &FlatGround::default(), &[], PHYSICS_DT);
    }
}

#[test]
fn a3_entry_ramp_slows_to_the_cap_at_the_rate_and_leaves_the_rest_alone() {
    let def = pit_def();
    let l = track().length();
    let start = def.limit_start_s - def.cap_lead_m;
    assert_eq!(def.cap_at(start + 1.0, l), Some(def.cap_mps));
    assert_eq!(def.cap_at(3900.0, l), Some(def.cap_mps));
    let v100 = def.cap_at(start - 100.0, l).unwrap();
    let expect = (def.cap_mps * def.cap_mps + 2.0 * def.entry_decel_mps2 * 100.0).sqrt();
    assert!((v100 - expect).abs() < 1e-9);
    // Continuous into the zone; no cap far from the entry or past the zone.
    assert!((def.cap_at(start - 0.01, l).unwrap() - def.cap_mps).abs() < 0.01);
    assert_eq!(def.cap_at(2000.0, l), None);
    assert_eq!(def.cap_at(def.limit_end_s + 10.0, l), None);
    // The profile honours it on the pit line's approach.
    let t = {
        let mut x = track();
        x.attach_pit_lane(def);
        x
    };
    let p = variant_params(0);
    let line = RacingLine::generate(&track(), &p, RacingLine::DEFAULT_STEP_M);
    let env = sim_line::PerformanceEnvelope::from_params(&p);
    let prof =
        sim_line::SpeedProfile::generate_capped(line.trajectory(), &t, &env, line.step_m(), &|s| {
            def.cap_at(s, l)
        });
    for d in [10.0, 50.0, 150.0, 250.0] {
        let s = start - d;
        assert!(
            prof.v_at(s) <= def.cap_at(s, l).unwrap() + 1.0,
            "ramp at s {s}"
        );
    }
}

#[test]
fn u4_service_needs_a_stationary_car_with_the_brake_held() {
    let req = ServiceRequest {
        tyre_time_s: Some(2.0),
        refuel_kg: 7.5,
        fit_temp_c: 60.0,
        compound: None,
    };
    // Settle first: the vehicle stops under the brake.
    let mut v = vehicle(30.0, 0.0);
    hold_steps(&mut v, STATIONARY_HOLD, 1.0);
    v.request_service(req);
    // Brake off: no progress.
    hold_steps(
        &mut v,
        ControlInput {
            brake: 0.0,
            clutch: 1.0,
            gear: 1,
            ..ControlInput::default()
        },
        0.2,
    );
    assert!(v.state().consumables.unwrap().tyres[0].wear > 0.39);
    assert_eq!(v.tyre_fits(), 0);
    // Stationary and braked.
    hold_steps(&mut v, STATIONARY_HOLD, 1.0);
    assert_eq!(v.tyre_fits(), 0, "still changing");
    assert!(v.service_active());
    hold_steps(&mut v, STATIONARY_HOLD, 1.1);
    assert_eq!(v.tyre_fits(), 1);
    let c = v.state().consumables.unwrap();
    assert!(c.tyres.iter().all(|t| t.wear < 1e-6));
    assert!(c.tyres.iter().all(|t| (t.temp_c - 60.0).abs() < 1.0));
    assert!(v.service_active(), "fuel still going");
    let before = c.fuel_kg.unwrap();
    assert!(before > 30.0);
    hold_steps(&mut v, STATIONARY_HOLD, 1.0);
    assert!(!v.service_active());
    assert_eq!(v.services_done(), 1);
    let fuel = v.state().consumables.unwrap().fuel_kg.unwrap();
    assert!((fuel - 37.5).abs() < 0.05, "fuel {fuel}");
}

#[test]
fn u4_moving_car_gets_no_service_and_the_tank_clamps() {
    let mut v = vehicle(30.0, 20.0);
    v.request_service(ServiceRequest {
        tyre_time_s: Some(0.1),
        refuel_kg: 0.0,
        fit_temp_c: 60.0,
        compound: None,
    });
    hold_steps(
        &mut v,
        ControlInput {
            brake: 0.6,
            gear: 1,
            ..ControlInput::default()
        },
        0.5,
    );
    assert_eq!(v.tyre_fits(), 0);
    let cap = variant_params(0).fuel.capacity_kg;
    let mut v = vehicle(cap - 1.0, 0.0);
    hold_steps(&mut v, STATIONARY_HOLD, 1.0);
    v.request_service(ServiceRequest {
        tyre_time_s: None,
        refuel_kg: 10.0,
        fit_temp_c: 60.0,
        compound: None,
    });
    hold_steps(&mut v, STATIONARY_HOLD, 6.0);
    assert!(!v.service_active());
    assert!(v.state().consumables.unwrap().fuel_kg.unwrap() <= cap);
}

#[test]
fn u4_service_is_ignored_with_consumables_off() {
    let p = variant_params(0);
    let mut v = Vehicle::new(p.clone(), Vec3::new(0.0, p.mass.cg_height, 0.0), 0.0).unwrap();
    v.request_service(ServiceRequest {
        tyre_time_s: Some(0.1),
        refuel_kg: 1.0,
        fit_temp_c: 60.0,
        compound: None,
    });
    assert!(!v.service_active());
    assert!(v.state().consumables.is_none());
}

#[test]
fn u6_retire_holds_the_car() {
    let mut rc = RaceControl::new(
        &[0.0, 0.0],
        RaceConfig {
            sim_dt: sim_core::SIM_DT,
            countdown_ticks: 0,
            total_laps: 1_000,
            retire_stall_ticks: u64::MAX,
            retire_stall_ds: 0.5,
        },
    );
    rc.try_transition(RaceState::Gridded).unwrap();
    assert!(!rc.is_retired(0));
    rc.retire(0);
    rc.retire(99);
    assert!(rc.is_retired(0));
    assert!(rc.is_held(0));
    assert!(!rc.is_retired(1));
}

#[test]
fn hold_progress_keeps_the_stall_rule_off_and_without_it_the_rule_works() {
    let cfg = RaceConfig {
        sim_dt: sim_core::SIM_DT,
        countdown_ticks: 0,
        total_laps: 1_000,
        retire_stall_ticks: 100,
        retire_stall_ds: 0.5,
    };
    let run = |progress: bool| {
        let mut rc = RaceControl::new(&[0.0], cfg);
        rc.try_transition(RaceState::Gridded).unwrap();
        rc.try_transition(RaceState::Countdown).unwrap();
        for tick in 0..300 {
            if progress {
                rc.hold_progress(0, 5.0, tick);
            }
            rc.update(tick, &[sim_race::CarSnapshot { laps: 0, s: 5.0 }]);
        }
        rc.is_retired(0)
    };
    assert!(!run(true));
    assert!(run(false));
}

#[test]
fn a_withdrawn_car_is_in_no_contact_and_no_view_and_the_view_stays_complete() {
    let build = |withdraw: bool| {
        let mut w = World::new(track());
        w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
        for (k, t) in [(0usize, 0.0), (1, 0.5)] {
            w.spawn_with_driver(
                variant_params(0),
                1000.0,
                t,
                DriverModel::balanced(),
                driver_rng(&Rng::from_seed(0x6B0E_0003), VehicleId(k)),
            )
            .unwrap();
        }
        if withdraw {
            w.withdraw(VehicleId(1));
        }
        assert_eq!(w.is_withdrawn(VehicleId(1)), withdraw);
        for _ in 0..120 {
            w.step_sim_tick_with_overrides(&[Some(STATIONARY_HOLD), Some(STATIONARY_HOLD)]);
        }
        w
    };
    // Overlapping bodies push each other apart, unless one is withdrawn.
    let lateral = |w: &World| (w.vehicles()[0].coord.t, w.vehicles()[1].coord.t);
    let (a0, a1) = lateral(&build(false));
    let (b0, b1) = lateral(&build(true));
    assert!((a1 - a0) > 0.6, "contact separates them: {a0} {a1}");
    assert!((b1 - b0 - 0.5).abs() < 0.02, "no contact: {b0} {b1}");
    // A driving car behind it: its view stays complete and does not hold the car.
    let mut w = build(true);
    for _ in 0..30 {
        w.step_sim_tick_with_overrides(&[None, Some(STATIONARY_HOLD)]);
    }
    let snap = w.driver(VehicleId(0)).unwrap().traffic_snapshot();
    assert!(snap.is_complete());
    assert!(snap.cars().iter().all(|c| c.id != 1));
}

#[test]
fn u7_box_hold_outputs_exactly_the_stationary_hold_and_stint_laps_restart() {
    let mut w = World::new(track());
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    w.set_consumables(Some(ConsumablesConfig::race_default()));
    let specs: Vec<_> = (0..4).map(variant_params).collect();
    w.enable_pit_lane(pit_def(), &specs);
    let s = 3200.0;
    let t = w.racing_line().unwrap().trajectory().t_at(s);
    w.spawn_with_driver_rolling(
        variant_params(0),
        s,
        t,
        DriverModel::balanced(),
        driver_rng(&Rng::from_seed(0x6B0E_0002), VehicleId(0)),
        20.0,
    )
    .unwrap();
    let mut p = PitWiring::new(
        &w,
        pit_def(),
        fixture_rules(),
        PitPlan {
            stop_lap: vec![0],
            tyre_time_s: vec![2.0],
            box_index: vec![0],
        },
    );
    let mut held = 0u32;
    while p.ctl.stops(0) == 0 && w.sim_tick() < 60 * 120 {
        p.update(&mut w, Some(0), &|_| false);
        w.step_sim_tick();
        let d = w.driver(VehicleId(0)).unwrap();
        if d.pit_phase() == Some(PitPhase::Hold) {
            held += 1;
            assert_eq!(d.last_input(), STATIONARY_HOLD);
        }
    }
    assert!(held > 60, "held {held} ticks");
    assert_eq!(w.vehicles()[0].vehicle.tyre_fits(), 1);
}
