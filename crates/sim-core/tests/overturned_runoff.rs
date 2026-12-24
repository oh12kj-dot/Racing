//! Closed-loop rollover on the bundled course, with no launch or pose overrides.
use sim_core::{variants::expanded_spectator_gt3_params, DriverModel, RacingLine, World};
use sim_math::{Rng, Vec3};
use sim_track::surface::SurfaceCondition;

#[derive(Debug, PartialEq)]
struct Sample {
    pose: Vec3,
    speed: f64,
    s: f64,
    t: f64,
    up: f64,
    throttle: f64,
    brake: f64,
    steer: f64,
    clutch: f64,
    gear: i32,
    done: bool,
}

fn run(s: f64, t: f64, yaw: f64, speed: f64, wet: bool, enabled: bool) -> Vec<Sample> {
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
    w.configure_venue_walls(Some(include_str!(
        "../../../assets/tracks/aoyama_ring.venue.json"
    )))
    .unwrap();
    w.enable_divider_recovery();
    let params = expanded_spectator_gt3_params(0);
    w.attach_spectator_gt3_lines(std::slice::from_ref(&params), RacingLine::DEFAULT_STEP_M)
        .unwrap();
    let id = w
        .spawn_with_driver_rolling_heading(
            params,
            s,
            t,
            DriverModel::balanced(),
            Rng::from_seed(1731),
            speed,
            yaw,
        )
        .unwrap();
    if enabled {
        w.enable_runoff_overturn_retirement();
    }
    (0..1200)
        .map(|_| {
            w.step_sim_tick();
            let c = &w.vehicles()[0];
            let state = c.vehicle.state();
            let input = w.last_tick_inputs()[0];
            assert_eq!(state.recovered_steps, 0);
            assert!(state.velocity.length().is_finite());
            Sample {
                pose: state.position,
                speed: state.velocity.length(),
                s: c.coord.s,
                t: c.coord.t,
                up: state.up().dot(w.track().frame_at(c.coord.s).normal),
                throttle: input.throttle,
                brake: input.brake,
                steer: input.steer,
                clutch: input.clutch,
                gear: i32::from(input.gear),
                done: w.driver(id).unwrap().overturned_at_rest(),
            }
        })
        .collect()
}

#[test]
fn rolled_car_stops_in_the_runoff_instead_of_driving_wrong_way_on_its_roof() {
    let stock = run(1590., 17.5, 1.90, 16., false, false);
    let guarded = run(1590., 17.5, 1.90, 16., false, true);
    let first = stock
        .iter()
        .zip(&guarded)
        .position(|(a, b)| a != b)
        .expect("guard must intervene");
    let stop = guarded
        .iter()
        .position(|p| p.done)
        .expect("retire only at confirmed rest");
    let powered_on_roof = stock
        .iter()
        .filter(|p| p.up < -0.8 && p.throttle > 0.1)
        .count();
    let stock_travel = 1590. - stock.last().unwrap().s;
    let guarded_travel = 1590. - guarded.last().unwrap().s;
    eprintln!("rollover: first={first} stop={stop} powered_on_roof={powered_on_roof} stock_delta={stock_travel:.3} guarded_delta={guarded_travel:.3} hold_t={:.3} stop_t={:.3}", guarded[first].t,guarded[stop].t);
    assert!(powered_on_roof > 600 && stock_travel > 60.);
    assert!((first..first + 150).contains(&stop));
    assert!(guarded_travel + 30. < stock_travel);
    assert!(guarded[first..].iter().all(|p| p.up <= -0.8
        && p.t > 16.0
        && p.throttle == 0.0
        && p.steer == 0.0
        && p.brake == 0.65
        && p.clutch == 1.0
        && p.gear == 1));
    assert!(guarded[stop..].iter().all(|p| p.done && p.speed < 0.12));
    assert!(guarded
        .windows(2)
        .all(|pair| (pair[1].pose - pair[0].pose).length() < 0.40));
}

#[test]
fn a_transient_rollover_that_self_rights_is_not_retired() {
    let stock = run(1590., 17.5, 1.90, 19., false, false);
    let guarded = run(1590., 17.5, 1.90, 19., false, true);
    assert!(stock.iter().any(|p| p.up < -0.80));
    let end = stock.last().unwrap();
    assert!(
        end.up > 0.9 && end.s > 1600.0 && end.t.abs() < 9.0,
        "{end:?}"
    );
    assert_eq!(stock, guarded);
}

#[test]
fn a_rolling_upright_car_beside_the_same_outer_wall_can_turn_back() {
    for wet in [false, true] {
        let stock = run(1571.17, 21.630, std::f64::consts::PI, 5.25, wet, false);
        let guarded = run(1571.17, 21.630, std::f64::consts::PI, 5.25, wet, true);
        assert!(stock.iter().all(|p| p.up > 0.0));
        let end = stock.last().unwrap();
        assert!(end.s > 1600.0 && end.t.abs() < 9.0, "{end:?}");
        assert_eq!(stock, guarded);
    }
}
