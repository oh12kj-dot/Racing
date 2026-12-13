use sim_core::World;
use sim_driver::DriverModel;
use sim_math::Rng;
use sim_session::Pb2Config;
/// Reproduce the terminal pose, not the full approach or other cars' trajectories.
/// The complete desktop-preset race is the independent integration check.
#[test]
fn wet_outward_stall_recovers_under_its_own_power() -> Result<(), Box<dyn std::error::Error>> {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tracks");
    let def = sim_track::track_from_json_str(&std::fs::read_to_string(
        assets.join("aoyama_ring.track.json"),
    )?)?;
    let track = sim_track::Track::build(&def).map_err(|e| format!("{e:?}"))?;
    let mut w = World::with_surface_condition(
        track,
        sim_track::surface::SurfaceCondition::LightRainWithWets,
    );
    let specs = (0..3)
        .map(sim_core::variants::spectator_gt3_params)
        .collect::<Vec<_>>();
    w.enable_overtaking_foundation();
    w.attach_spectator_gt3_lines(&specs, sim_core::RacingLine::DEFAULT_STEP_M)?;
    Pb2Config::app_gt3(true, 8)
        .with_desktop_pits()
        .apply_world_settings(&mut w);
    w.set_consumables(Some(sim_core::ConsumablesConfig::race_default()));
    w.configure_venue_walls(Some(&std::fs::read_to_string(
        assets.join("aoyama_ring.venue.json"),
    )?))?;

    // A nonzero initial speed is required to initialise the yawed pose.
    let id = w.spawn_with_driver_rolling_heading(
        specs[2].clone(),
        3362.09,
        10.1348,
        DriverModel::balanced(),
        Rng::from_seed(909),
        0.003,
        1.67,
    )?;
    let mut legs = 0;
    let mut reversing = false;
    let mut peak_reverse: f64 = 0.0;
    let mut margin = f64::INFINITY;
    let mut returned = false;
    for i in 0..60 * 40 {
        w.step_sim_tick();
        let e = &w.vehicles()[0];
        let body = e.vehicle.state();
        let f = w.track().frame_at(e.coord.s);
        let fw = body.forward();
        let yaw = (fw.x * f.tangent.z - fw.z * f.tangent.x).atan2(fw.dot(f.tangent));
        let ctrl = w.driver(id).unwrap().last_input();
        if ctrl.gear < 0 {
            assert!(i >= 659);
            if !reversing {
                legs += 1;
            }
            let dims = &e.vehicle.params().dimensions;
            let extent = 0.5 * (dims.length * yaw.sin().abs() + dims.width * yaw.cos().abs());
            margin = margin.min(e.coord.t - f.width_left - extent);
            peak_reverse = peak_reverse.max(-body.forward_speed());
            assert!(ctrl.brake == 0.0 || ctrl.throttle == 0.0);
        } else if reversing {
            assert!(body.forward_speed().abs() < 0.2);
        }
        reversing = ctrl.gear < 0;
        returned |= e.coord.s > 3402.0
            && w.track().is_within_limits(e.coord)
            && yaw.abs() < 0.3
            && body.forward_speed() > 8.0;
    }
    eprintln!("legs={legs}, peak_reverse={peak_reverse:.3}, projected_margin={margin:.3}");
    assert!((1..=2).contains(&legs));
    assert!(margin > 0.0 && (0.2..1.6).contains(&peak_reverse));
    assert!(returned && w.vehicles()[0].coord.s > 3500.0);
    Ok(())
}
