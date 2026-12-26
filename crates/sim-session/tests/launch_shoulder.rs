//! Measure where cars cross the same station, not where they are on a
//! single frame. A long train and a parallel challenge look different here.
use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
use sim_vehicle::WheelIndex;

#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "24-car production replay; run in release mode"
)]
fn paired_handover_keeps_a_real_shoulder_open() {
    let dense = crossings(
        40493,
        include_str!("../../../assets/vehicles/road_supra.spec.json"),
        StrategyArm::None,
        Pb2Config::app_road(),
    );
    // Stock put 22/24 through one 1.5 m strip at 600 m.
    assert!(dense[4] <= 19, "single file at 600 m: {dense:?}");
}

/// The same start with the reworked racecraft (`racecraft_v2`), still off in the presets.
#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "24-car production replay; run in release mode"
)]
fn paired_handover_with_the_reworked_racecraft() {
    let dense = crossings(
        40493,
        include_str!("../../../assets/vehicles/road_supra.spec.json"),
        StrategyArm::None,
        Pb2Config {
            racecraft_v2: true,
            ..Pb2Config::app_road()
        },
    );
    assert!(dense[4] <= 19, "single file at 600 m: {dense:?}");
}

#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "24-car production replay; run in release mode"
)]
fn a_formula_overlap_can_continue_beside_the_next_car() {
    let dense = crossings(
        1811,
        include_str!("../../../assets/vehicles/formula_x.spec.json"),
        StrategyArm::All,
        Pb2Config::app(false, 5),
    );
    // Baseline averaged 18.67 over the corner exit. Check the entire
    // stretch, without prescribing which cars, lane, or final positions.
    assert!(
        dense.iter().sum::<usize>() <= 18 * dense.len(),
        "single file over exit: {dense:?}"
    );
}

/// Sample the same track positions per driver, from 500 to 700 m every 25 m.
fn crossings(seed: u64, spec: &str, arm: StrategyArm, config: Pb2Config) -> [usize; 9] {
    let mut race = RaceSession::new_with_config(
        include_str!("../../../assets/tracks/aoyama_ring.track.json"),
        spec,
        include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
        seed,
        arm,
        &config.with_desktop_pits(),
    )
    .unwrap();
    race.configure_venue_walls(include_str!(
        "../../../assets/tracks/aoyama_ring.venue.json"
    ))
    .unwrap();
    let mut crossed = [[None; CARS]; 9];
    let mut previous = [None::<(f64, f64)>; CARS];
    loop {
        race.step(1);
        let Some(green) = race.green_tick() else {
            continue;
        };
        let tick = race.sim_tick() - green;
        let world = race.world();
        let track = world.track();
        for (i, car) in world.vehicles().iter().enumerate() {
            if crossed[8][i].is_some() {
                continue;
            }
            let s = track.signed_delta_s(0., car.coord.s);
            let t = car.coord.t;
            if let Some((s0, t0)) = previous[i] {
                for (j, offsets) in crossed.iter_mut().enumerate() {
                    let station = 500. + j as f64 * 25.;
                    if s0 < station && s >= station {
                        offsets[i] = Some(t0 + (t - t0) * (station - s0) / (s - s0));
                    }
                }
            }
            previous[i] = Some((s, t));
            if s < 280. {
                continue;
            }
            let force = world
                .last_vehicle_contact(VehicleId(i))
                .map_or(0., |e| e.force.length());
            assert!(
                force <= 50_000.,
                "hard contact while releasing car {} at {tick}",
                i + 1
            );
            let v = &car.vehicle;
            let any_inside = WheelIndex::ALL.into_iter().any(|k| {
                let (centre, _) = v.wheel_world_transform(k);
                let touch = centre - v.state().up() * v.params().tyre_radius(k);
                track.is_within_limits(track.world_to_track(touch, Some(car.coord.s)))
            });
            assert!(
                any_inside,
                "car {} left the track to gain room at {tick}",
                i + 1
            );
        }
        if crossed[8].iter().all(Option::is_some) || tick > 35 * 60 {
            break;
        }
    }
    crossed.map(|offsets| {
        let t = offsets.map(|at| at.expect("the whole field must reach the timing line"));
        t.iter()
            .map(|&a| t.iter().filter(|&&b| b >= a && b <= a + 1.5).count())
            .max()
            .unwrap()
    })
}
