//! A controlled replay of a GT3 stranded against the finite pit divider.
//! Real walls, tyres, gearbox, rejoin controller and 60 Hz world; no control overrides.
use sim_core::{variants::expanded_spectator_gt3_params, DriverModel, RacingLine, World};
use sim_math::Rng;
use sim_track::surface::SurfaceCondition;

#[derive(Debug, Default)]
struct ResultSample {
    reverse_ticks: u32,
    arrest_ticks: u32,
    first_reverse: Option<u32>,
    hand_back: Option<u32>,
    min_clear: f64,
    peak_reverse: f64,
    progress: f64,
    speed: f64,
}

fn run(
    style: usize,
    wet: bool,
    at: f64,
    yaw: f64,
    enabled: bool,
    with_wall: bool,
    mark: bool,
) -> ResultSample {
    let definition = sim_track::track_from_json_str(include_str!(
        "../../../assets/tracks/aoyama_ring.track.json"
    ))
    .unwrap();
    let condition = if wet {
        SurfaceCondition::LightRainWithWets
    } else {
        SurfaceCondition::Dry
    };
    let mut w =
        World::with_surface_condition(sim_track::Track::build(&definition).unwrap(), condition);
    if with_wall {
        w.configure_venue_walls(Some(include_str!(
            "../../../assets/tracks/aoyama_ring.venue.json"
        )))
        .unwrap();
    }
    if enabled {
        w.enable_divider_recovery();
    }
    let params = expanded_spectator_gt3_params(style);
    w.attach_spectator_gt3_lines(std::slice::from_ref(&params), RacingLine::DEFAULT_STEP_M)
        .unwrap();
    let width = w.track().frame_at(at).width_left;
    let d = params.dimensions;
    let extent = 0.5 * (d.length * yaw.sin().abs() + d.width * yaw.cos().abs());
    let radius = d.length.hypot(d.width) * 0.5;
    // Start 8 cm shy of the wall, moving slowly toward it. Nonzero speed
    // is required for rolling_heading to set a non-tangent starting yaw.
    let id = w
        .spawn_with_driver_rolling_heading(
            params,
            at,
            width + 2.25 - extent - 0.08,
            DriverModel::balanced(),
            Rng::from_seed(1731),
            0.04,
            yaw,
        )
        .unwrap();
    // Run the independent rollover safeguard alongside the divider path.
    w.enable_runoff_overturn_retirement();
    let mut out = ResultSample {
        min_clear: f64::INFINITY,
        ..Default::default()
    };
    for k in 0..900 {
        let active = w.driver(id).unwrap().rejoin_status().0;
        let pos = w.vehicles()[0].coord;
        let (right, left) = w.racing_line_of(id).unwrap().corridor().limit_bounds(pos.s);
        w.set_track_incidents(&[mark && active && (right..=left).contains(&pos.t)]);
        w.step_sim_tick();
        let c = &w.vehicles()[0];
        let v = c.vehicle.state();
        let input = w.last_tick_inputs()[0];
        assert_eq!(v.recovered_steps, 0);
        assert!(!w.driver(id).unwrap().overturned_at_rest());
        assert!(v.velocity.length().is_finite());
        if input.gear < 0 {
            out.first_reverse.get_or_insert(k);
            out.min_clear = out.min_clear.min(c.coord.t - radius);
            out.peak_reverse = out.peak_reverse.max(-v.forward_speed());
            if input.brake > 0.0 {
                assert_eq!(input.throttle, 0.0);
                out.arrest_ticks += 1;
            } else {
                assert_eq!(out.arrest_ticks, 0, "no second reverse");
                out.reverse_ticks += 1;
            }
        } else if out.first_reverse.is_some() && !active {
            out.hand_back.get_or_insert(k);
        }
        out.progress = w.track().signed_delta_s(at, c.coord.s);
        out.speed = v.forward_speed();
    }
    out
}

#[test]
fn parked_nose_needs_both_a_wall_and_a_flag() {
    for (enabled, wall, marked) in [
        (false, true, true),
        (true, true, false),
        (true, false, true),
    ] {
        let r = run(4, false, 165.58, 1.646, enabled, wall, marked);
        eprintln!("control {enabled}/{wall}/{marked} {r:?}");
        assert_eq!(r.reverse_ticks, 0);
        if wall {
            assert!(
                r.progress.abs() < 1.0 && r.speed.abs() < 0.15,
                "should reproduce stall: {r:?}"
            );
        }
    }
}

fn check_recovery(station: f64, yaw: f64) {
    for wet in [false, true] {
        for style in 0..5 {
            let r = run(style, wet, station, yaw, true, true, true);
            assert!(
                (1..=240).contains(&r.reverse_ticks)
                    && r.first_reverse.is_some_and(|t| t >= 90)
                    && r.arrest_ticks >= 24
                    && r.min_clear > 0.30
                    && r.peak_reverse < 1.60
                    && r.hand_back.is_some_and(|t| t < 720)
                    && r.progress > 40.0
                    && r.speed > 15.0,
                "s={station}, yaw={yaw}, style={style}, wet={wet}: {r:?}"
            );
        }
    }
}

#[test]
fn marked_nose_reverses_brakes_and_drives_out_under_its_own_power() {
    check_recovery(165.58, 1.646);
}

/// The Ion's body sits ahead of its centre of gravity, so at a shallower angle its nose is on
/// the divider while the centre of gravity is still 0.6 m clear of the paint.
#[test]
fn a_body_ahead_of_the_centre_of_gravity_is_still_recognised_at_the_divider() {
    for wet in [false, true] {
        let r = run(4, wet, 165.58, 1.274, true, true, true);
        assert!(
            r.first_reverse.is_some_and(|t| t >= 90) && r.progress > 40.0 && r.speed > 15.0,
            "wet={wet}: {r:?}"
        );
    }
}

#[test]
#[ignore = "70 additional full-physics releases; run in release mode"]
fn other_angles_and_both_sides_of_the_timing_line() {
    for (station, yaw) in [
        (165.58, 1.35),
        (165.58, 1.80),
        (105.0, 1.65),
        (100.0, 1.84),
        (3900.0, 1.78),
        (3900.0, 1.35),
        (3900.0, 1.65),
    ] {
        check_recovery(station, yaw);
    }
}
