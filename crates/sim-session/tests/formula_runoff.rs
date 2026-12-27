use sim_core::World;
use sim_driver::DriverModel;
use sim_math::Rng;
use sim_session::Pb2Config;
use sim_vehicle::VehicleParams;

#[test]
fn formula_narrow_outward_wall_can_recover_when_clear() {
    let mut outcome = [false; 2];
    for (idx, enabled) in [false, true].into_iter().enumerate() {
        let track = sim_track::track_from_json_str(include_str!(
            "../../../assets/tracks/aoyama_ring.track.json"
        ))
        .unwrap();
        let track = sim_track::Track::build(&track).unwrap();
        let mut world =
            World::with_surface_condition(track, sim_track::surface::SurfaceCondition::Dry);
        let params = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/formula_x.spec.json"
        ))
        .unwrap();
        world.enable_overtaking_foundation();
        world
            .attach_spectator_gt3_lines(
                std::slice::from_ref(&params),
                sim_core::RacingLine::DEFAULT_STEP_M,
            )
            .unwrap();
        Pb2Config::app(false, 8)
            .with_desktop_pits()
            .apply_world_settings(&mut world);
        world.set_consumables(Some(sim_core::ConsumablesConfig::race_default()));
        world
            .configure_venue_walls(Some(include_str!(
                "../../../assets/tracks/aoyama_ring.venue.json"
            )))
            .unwrap();
        let _id = world
            .spawn_with_driver_rolling_heading(
                params,
                3296.632,
                9.928,
                DriverModel::balanced(),
                Rng::from_seed(909),
                0.01,
                2.255,
            )
            .unwrap();
        world.set_close_runoff_escape(enabled);
        let mut reversals = 0;
        let mut was_rev = false;
        let mut max_rev_speed: f64 = 0.0;
        for tick in 0..60 * 110 {
            world.step_sim_tick();
            let e = &world.vehicles()[0];
            let body = e.vehicle.state();
            let reversing = body.gear < 0;
            if reversing && !was_rev {
                eprintln!(
                    "enabled={enabled} rev_started={tick} s={:.3} t={:.3}",
                    e.coord.s, e.coord.t
                );
                reversals += 1;
            }
            if reversing {
                max_rev_speed = max_rev_speed.max(-body.forward_speed());
            }
            was_rev = reversing;
            if e.coord.s > 3370.
                && world.track().is_within_limits(e.coord)
                && body.forward_speed() > 8.0
            {
                outcome[idx] = true;
                break;
            }
        }
        let e = &world.vehicles()[0];
        eprintln!(
            "enabled={enabled} allowed={reversals} max-speed={max_rev_speed:.3} end=({:.3},{:.3})",
            e.coord.s, e.coord.t
        );
        if enabled {
            assert!((1..=2).contains(&reversals));
            assert!(max_rev_speed < 1.6);
        }
    }
    assert_eq!(outcome, [false, true]);
}

/// The same nose-in stop from 25 starts 10 cm apart: before the collision boxes reached the
/// real nose every one recovered, so every one has to (docs/driving/notes.md, stage 1b).
#[test]
fn formula_narrow_outward_wall_recovers_from_every_nearby_start() {
    let starts: Vec<(f64, f64)> = (-2..=2)
        .flat_map(|i| (-2..=2).map(move |j| (0.1 * f64::from(i), 0.1 * f64::from(j))))
        .collect();
    let failed: Vec<(f64, f64)> = std::thread::scope(|scope| {
        let runs: Vec<_> = starts
            .iter()
            .map(|&(ds, dt)| (ds, dt, scope.spawn(move || recovers(ds, dt))))
            .collect();
        runs.into_iter()
            .filter_map(|(ds, dt, run)| (!run.join().unwrap()).then_some((ds, dt)))
            .collect()
    });
    assert!(
        failed.is_empty(),
        "{} of 25 stayed: {failed:?}",
        failed.len()
    );
}

fn recovers(ds: f64, dt: f64) -> bool {
    let track = sim_track::track_from_json_str(include_str!(
        "../../../assets/tracks/aoyama_ring.track.json"
    ))
    .unwrap();
    let mut world = World::with_surface_condition(
        sim_track::Track::build(&track).unwrap(),
        sim_track::surface::SurfaceCondition::Dry,
    );
    let params =
        VehicleParams::from_json_str(include_str!("../../../assets/vehicles/formula_x.spec.json"))
            .unwrap();
    world.enable_overtaking_foundation();
    world
        .attach_spectator_gt3_lines(
            std::slice::from_ref(&params),
            sim_core::RacingLine::DEFAULT_STEP_M,
        )
        .unwrap();
    Pb2Config::app(false, 8)
        .with_desktop_pits()
        .apply_world_settings(&mut world);
    world.set_consumables(Some(sim_core::ConsumablesConfig::race_default()));
    world
        .configure_venue_walls(Some(include_str!(
            "../../../assets/tracks/aoyama_ring.venue.json"
        )))
        .unwrap();
    world
        .spawn_with_driver_rolling_heading(
            params,
            3296.632 + ds,
            9.928 + dt,
            DriverModel::balanced(),
            Rng::from_seed(909),
            0.01,
            2.255,
        )
        .unwrap();
    world.set_close_runoff_escape(true);
    (0..60 * 110).any(|_| {
        world.step_sim_tick();
        let e = &world.vehicles()[0];
        e.coord.s > 3370.
            && world.track().is_within_limits(e.coord)
            && e.vehicle.state().forward_speed() > 8.0
    })
}
