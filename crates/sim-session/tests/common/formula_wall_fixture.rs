use sim_core::World;
use sim_driver::DriverModel;
use sim_math::Rng;
use sim_session::Pb2Config;
use sim_vehicle::VehicleParams;

/// Existing narrow-runoff fixture: a real Formula car facing the Aoyama wall.
/// Keep the previously qualified coordinates, seed and settings unchanged.
pub fn build(ds: f64, dt: f64, escape: bool) -> World {
    let track = sim_track::track_from_json_str(include_str!(
        "../../../../assets/tracks/aoyama_ring.track.json"
    ))
    .unwrap();
    let mut world = World::with_surface_condition(
        sim_track::Track::build(&track).unwrap(),
        sim_track::surface::SurfaceCondition::Dry,
    );
    let params = VehicleParams::from_json_str(include_str!(
        "../../../../assets/vehicles/formula_x.spec.json"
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
            "../../../../assets/tracks/aoyama_ring.venue.json"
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
    world.set_close_runoff_escape(escape);
    world
}

pub fn recovered(world: &World) -> bool {
    let entry = &world.vehicles()[0];
    entry.coord.s > 3370.0
        && world.track().is_within_limits(entry.coord)
        && entry.vehicle.state().forward_speed() > 8.0
}
