//! B1 transport regression: a control/state trace digest. It was captured before the
//! production transport code was edited (pre-B1), but it has been re-frozen on several intended
//! behaviour changes since (the history is in the comments at each value and in git), so it is a
//! regression digest of the latest re-freeze, not a comparison with the pre-B1 code (audit
//! A3-3c-19).
use sim_core::{
    BlueFlagInputError, BlueFlagReason, BlueFlagSignal, DriverModel, RacingLine, VehicleId, World,
};
use sim_math::DetMath;
use sim_math::Rng;
use sim_track::load_track;
use sim_vehicle::VehicleParams;
use std::path::PathBuf;

fn world() -> World {
    world_from(-30.0)
}

/// Two cars, the first `first_s_from_sf` metres past the start/finish line and the second
/// 40 m behind it, both at rest.
fn world_from(first_s_from_sf: f64) -> World {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .unwrap();
    let params = VehicleParams::from_json_str(include_str!(
        "../../../assets/vehicles/gt_proto_a.spec.json"
    ))
    .unwrap();
    let mut world = World::new(track);
    world.attach_racing_line(RacingLine::generate(
        world.track(),
        &params,
        RacingLine::DEFAULT_STEP_M,
    ));
    for i in 0..2 {
        let s = world
            .track()
            .wrap_s(world.track().start_finish_s() + first_s_from_sf - i as f64 * 40.0);
        let t = world.racing_line().unwrap().trajectory().t_at(s);
        world
            .spawn_with_driver(
                params.clone(),
                s,
                t,
                DriverModel {
                    error_rate: 1.0,
                    consistency: 0.5,
                    ..DriverModel::balanced()
                },
                Rng::from_seed(8497).derive(&format!("driver:{i}")),
            )
            .unwrap();
    }
    world
}

fn trace_hash(world: &World, hash: &mut u64) {
    for (i, entry) in world.vehicles().iter().enumerate() {
        let driver = world.driver(VehicleId(i)).unwrap();
        let sample = format!(
            "{:?}|{:?}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
            entry.vehicle.state(),
            entry.coord,
            entry.laps_completed,
            driver.last_input(),
            driver.intent(),
            driver.plan(),
            driver.perceived(),
            driver.traffic(),
            driver.driver_state(),
            driver.gap()
        );
        for byte in sample.bytes() {
            *hash = (*hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
    }
}

#[test]
fn frozen_pre_b1_trace() {
    let mut world = world();
    let mut hash = 0xcbf29ce484222325;
    for _ in 0..600 {
        world.step_sim_tick();
        trace_hash(&world, &mut hash);
    }
    // Captured on HEAD 8d49779 before production transport code was edited (hence the test's
    // name); since then a regression digest, re-frozen on intended behaviour changes.
    // Re-frozen for the lateral controller redesign Amendment 2; previous 0x9ac0a1b58ed05100.
    assert_eq!(hash, 0x921a70233f3265a3); // Phase 6C strategy section 17 (in-path predictor at the meeting station); previous 0x5689a371b498a76f // re-frozen 2026-11-13: plan B libm (+B4); was 0xe1af439bac0872b7
}

/// The trace of `world` with the flag for car 0 refreshed on every tick (or never).
fn refreshed_signals_trace_of(mut world: World, flagged: bool) -> (u64, World) {
    let mut hash = 0xcbf29ce484222325;
    for tick in 0..600 {
        if flagged {
            world
                .set_blue_flags(&[
                    Some(BlueFlagSignal {
                        passer: 1,
                        episode: 1,
                        issue_tick: 0,
                        valid_tick: tick,
                    }),
                    None,
                ])
                .unwrap();
        }
        world.step_sim_tick();
        trace_hash(&world, &mut hash);
    }
    (hash, world)
}

// Re-frozen for the lateral controller redesign Amendment 2; previous 0xfca7601119a1e674.
const EXPECTED_STRAIGHT_LAUNCH_HASH: u64 = 0xe5deb2a0ba5efafd; // overtaking v2 ruling A (physical overlap always bounds, docs/overtaking-v2.md section 2); was 0x55a0b23b9d6bfbab, Phase 6C strategy section 17.1 (current overlap only when about to be reached); previous 0xd899f30633832091 (section 17), 0xc5c00dc915602d3e // re-frozen 2026-11-13: plan B libm (+B4); was 0x2af6e2a393de83f8

/// Start of the second launch layout: on the long straight (350 m to 900 m).
const STRAIGHT_LAUNCH_S: f64 = 300.0;

/// B2-3: a refreshed signal reaches the Driver's yielding state machine. Amendment 3
/// (2026-10-24) triggers the maneuver for a passer within the Following exit range once
/// both cars are at least 15 m/s, which these two cars (40 m apart, launching together on
/// the long straight) reach within the run, so the flagged car legitimately leaves the
/// no-signal trace of the same layout. The run is deterministic, the transport status is
/// the accepted refresh, and the state machine started an episode.
#[test]
fn refreshed_signals_reach_the_state_machine_deterministically() {
    let (hash, world) = refreshed_signals_trace_of(world_from(STRAIGHT_LAUNCH_S), true);
    let (again, _) = refreshed_signals_trace_of(world_from(STRAIGHT_LAUNCH_S), true);
    assert_eq!(hash, again, "the run is deterministic");
    let (no_signal, _) = refreshed_signals_trace_of(world_from(STRAIGHT_LAUNCH_S), false);
    assert_ne!(hash, no_signal, "the signal changes the flagged car");
    // Re-frozen at B2-3, unchanged by Amendment 3 and re-frozen at Amendment 4 (the speed
    // cap is now an absolute speed and binds on the straight). Amendment 5 (the pass
    // corridor around the reference trajectory) moved this test to a launch on the long
    // straight: from the first corner, the layout of the no-signal trace below, the
    // maneuver is now deferred (see the next test) and the trace stays the no-signal one.
    assert_eq!(hash, EXPECTED_STRAIGHT_LAUNCH_HASH);
    let status = world.driver(VehicleId(0)).unwrap().blue_flag_status();
    assert_eq!(status.reason, BlueFlagReason::AwaitingBehavior);
    // The signal reached the state machine: it was perceived and acted on.
    let counters = status.yielding.counters;
    assert!(
        counters.count(sim_core::YieldReason::PerceptionDelay) > 0,
        "{:?}",
        status.yielding
    );
    assert_eq!(counters.episodes_started, 1);
}

/// Amendment 5: from the first corner the target outside the reference-line corridor does
/// not fit (Geometry / NoSide deferrals), the maneuver never starts, and a deferral leaves
/// every Driver output bitwise identical to the frozen no-signal trace.
#[test]
fn a_deferred_maneuver_leaves_the_flagged_trace_unchanged() {
    let (hash, world) = refreshed_signals_trace_of(self::world(), true);
    // Re-frozen for the lateral controller redesign Amendment 2; previous 0x9ac0a1b58ed05100.
    assert_eq!(
        hash, 0x921a70233f3265a3,
        "the frozen no-signal trace digest (`frozen_pre_b1_trace`)"
    ); // Phase 6C strategy section 17 (in-path predictor at the meeting station); previous 0x5689a371b498a76f // re-frozen 2026-11-13: plan B libm (+B4); was 0xe1af439bac0872b7
    let status = world.driver(VehicleId(0)).unwrap().blue_flag_status();
    assert_eq!(status.reason, BlueFlagReason::AwaitingBehavior);
    let counters = status.yielding.counters;
    assert_eq!(counters.episodes_started, 0, "{:?}", status.yielding);
    assert!(counters.count(sim_core::YieldReason::PerceptionDelay) > 0);
    assert!(
        counters.count(sim_core::YieldReason::Geometry)
            + counters.count(sim_core::YieldReason::NoSide)
            > 0,
        "{:?}",
        status.yielding
    );
}

#[test]
fn world_batch_fail_clear_retry_and_override_expiry() {
    let mut world = world();
    let signal = BlueFlagSignal {
        passer: 1,
        episode: 1,
        issue_tick: 0,
        valid_tick: 0,
    };
    assert_eq!(world.set_blue_flags(&[]), Err(BlueFlagInputError::Count));
    assert_eq!(
        world.set_blue_flags(&[
            Some(BlueFlagSignal {
                passer: 0,
                ..signal
            }),
            None
        ]),
        Err(BlueFlagInputError::Passer(0))
    );
    assert_eq!(
        world.set_blue_flags(&[
            Some(BlueFlagSignal {
                episode: 0,
                ..signal
            }),
            None
        ]),
        Err(BlueFlagInputError::Episode(0))
    );
    assert_eq!(
        world.set_blue_flags(&[
            Some(BlueFlagSignal {
                valid_tick: 1,
                ..signal
            }),
            None
        ]),
        Err(BlueFlagInputError::Tick(0))
    );
    world.set_blue_flags(&[Some(signal), None]).unwrap();
    // Invalid later slot must clear the already staged earlier slot atomically.
    assert_eq!(
        world.set_blue_flags(&[
            Some(signal),
            Some(BlueFlagSignal {
                passer: 1,
                ..signal
            })
        ]),
        Err(BlueFlagInputError::Passer(1))
    );
    world.step_sim_tick();
    assert_eq!(
        world
            .driver(VehicleId(0))
            .unwrap()
            .blue_flag_status()
            .current,
        None
    );
    world
        .set_blue_flags(&[
            Some(BlueFlagSignal {
                valid_tick: 1,
                ..signal
            }),
            None,
        ])
        .unwrap();
    world.step_sim_tick();
    assert_eq!(
        world
            .driver(VehicleId(0))
            .unwrap()
            .blue_flag_status()
            .reason,
        BlueFlagReason::PendingPerception
    );
    world.step_sim_tick_with_overrides(&[Some(sim_core::STATIONARY_HOLD), None]);
    world.step_sim_tick();
    assert_eq!(
        world
            .driver(VehicleId(0))
            .unwrap()
            .blue_flag_status()
            .reason,
        BlueFlagReason::Expired
    );
}

#[test]
fn real_timing_authority_to_driver_transport() {
    use sim_math::Vec3;
    use sim_race::{BlueFlagAuthority, BlueFlagCar, BlueFlagConfig, RaceTiming};
    use sim_track::{CrossSection, Track, TrackDefinition};
    let n = 24;
    let track = Track::build(&TrackDefinition {
        name: "B1 transport circle".into(),
        centerline: (0..n)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / n as f64;
                Vec3::new(60.0 * a.dcos(), 0.0, 60.0 * a.dsin())
            })
            .collect(),
        sections: vec![CrossSection::default(); n],
        closed: true,
        sector_splits: vec![1.0 / 3.0, 2.0 / 3.0],
        start_finish: 0.3,
    })
    .unwrap();
    let params = VehicleParams::from_json_str(include_str!(
        "../../../assets/vehicles/gt_proto_a.spec.json"
    ))
    .unwrap();
    let mut world = World::new(track);
    world.attach_racing_line(RacingLine::generate(
        world.track(),
        &params,
        RacingLine::DEFAULT_STEP_M,
    ));
    let sf = world.track().start_finish_s();
    let reference = world.racing_line().unwrap().trajectory().t_at(sf);
    let model = DriverModel {
        reaction_time: 0.2,
        spatial_awareness: 1.0,
        error_rate: 0.0,
        consistency: 1.0,
        ..DriverModel::balanced()
    };
    world
        .spawn_with_driver(params.clone(), sf, reference, model, Rng::from_seed(7))
        .unwrap();
    world
        .spawn_with_driver(params, sf, reference + 3.0, model, Rng::from_seed(8))
        .unwrap();
    let mut timing = RaceTiming::new(world.track(), 2);
    let mut authority = BlueFlagAuthority::new(
        world.track(),
        2,
        BlueFlagConfig {
            approach_m: 100.0,
            retention_m: 150.0,
            release_clearance_m: 20.0,
            max_progress_m: 5.0,
        },
    )
    .unwrap();
    // The free car is then ~150 m behind the held one (outside the 100 m approach).
    const RECONCILE_BEFORE_SECOND_APPROACH_TICK: u64 = 1500;
    let mut first = None;
    let mut received = None;
    for _ in 0..3600 {
        let tick = world.sim_tick();
        for (i, entry) in world.vehicles().iter().enumerate() {
            timing.update(i, world.track(), entry.coord.s, tick, 5.0);
        }
        let cars: Vec<_> = world
            .vehicles()
            .iter()
            .enumerate()
            .map(|(i, entry)| BlueFlagCar {
                confirmed_laps: timing.timer(i).laps_completed(),
                timing_started: timing.timer(i).has_started(),
                s: entry.coord.s,
                eligible: true,
            })
            .collect();
        if tick == 1 || tick == RECONCILE_BEFORE_SECOND_APPROACH_TICK {
            // Reconcile the initial physical projection (~9e-11m backward for
            // the held car) explicitly before lapping. Keep A's exact reverse
            // highwater rule; no epsilon or runtime reanchor loop is introduced.
            // One more explicit reconcile follows the free car's first drive-past
            // (tick ~1000), which leaves the held car jittering at the 1e-10 m level
            // for ~100 ticks and then at rest; the sign of that residue is incidental
            // to the pass dynamics and, under the exact highwater rule, a backward
            // residue would otherwise disable the held car for good.
            authority.reanchor(tick, &cars).unwrap();
        } else {
            authority.update(tick, &cars).unwrap();
        }
        let flags = authority.flags();
        let batch: Vec<_> = flags
            .iter()
            .map(|flag| {
                flag.map(|f| BlueFlagSignal {
                    passer: u32::try_from(f.passer).unwrap(),
                    episode: f.episode,
                    issue_tick: f.issue_tick,
                    valid_tick: tick,
                })
            })
            .collect();
        if let Some(signal) = batch[1] {
            first.get_or_insert((tick, signal.episode));
        }
        world.set_blue_flags(&batch).unwrap();
        if first.is_none() {
            // Establish an actual lap deficit; two equally paced cars never lap.
            // After issue, resume the target Driver for its full perception delay.
            world.step_sim_tick_with_overrides(&[None, Some(sim_core::STATIONARY_HOLD)]);
        } else {
            world.step_sim_tick();
        }
        let status = world.driver(VehicleId(1)).unwrap().blue_flag_status();
        if let Some(signal) = status.perceived {
            received = Some((tick, signal));
            break;
        }
    }
    eprintln!(
        "B1 fixture timing: laps={:?}, first={first:?}, received={received:?}",
        (
            timing.timer(0).laps_completed(),
            timing.timer(1).laps_completed()
        )
    );
    let (issue, episode) = first.expect("fixture must issue actual authority signal");
    let (tick, signal) = received.expect("fixture must deliver actual delayed authority signal");
    assert_eq!(signal.episode, episode);
    assert_eq!(tick, issue + 12);
    world.set_blue_flags(&[None, None]).unwrap();
    world.step_sim_tick();
    assert_eq!(
        world
            .driver(VehicleId(1))
            .unwrap()
            .blue_flag_status()
            .reason,
        BlueFlagReason::Invalidated
    );
    // Reanchor produces a whole absent batch, never an inferred lingering flag.
    let cars: Vec<_> = world
        .vehicles()
        .iter()
        .enumerate()
        .map(|(i, entry)| BlueFlagCar {
            confirmed_laps: timing.timer(i).laps_completed(),
            timing_started: timing.timer(i).has_started(),
            s: entry.coord.s,
            eligible: true,
        })
        .collect();
    authority.reanchor(world.sim_tick(), &cars).unwrap();
    assert!(authority.flags().iter().all(Option::is_none));
    assert!(authority.update(world.sim_tick() + 1, &[]).is_err());
    assert!(authority.flags().iter().all(Option::is_none));
}
