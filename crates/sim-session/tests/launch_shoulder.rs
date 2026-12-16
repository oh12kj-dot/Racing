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
    let mut race = RaceSession::new_with_config(
        include_str!("../../../assets/tracks/aoyama_ring.track.json"),
        include_str!("../../../assets/vehicles/formula_x.spec.json"),
        include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
        57631,
        StrategyArm::All,
        &Pb2Config::app(false, 5).with_desktop_pits(),
    )
    .unwrap();
    race.configure_venue_walls(include_str!(
        "../../../assets/tracks/aoyama_ring.venue.json"
    ))
    .unwrap();
    let mut crossed = [None; CARS];
    let mut previous = [None::<(f64, f64)>; CARS];
    loop {
        race.step(3);
        let Some(green) = race.green_tick() else {
            continue;
        };
        let tick = race.sim_tick() - green;
        let world = race.world();
        let track = world.track();
        for (i, car) in world.vehicles().iter().enumerate() {
            if crossed[i].is_some() {
                continue;
            }
            let s = track.signed_delta_s(0., car.coord.s);
            let t = car.coord.t;
            if let Some((s0, t0)) = previous[i] {
                if s0 < 600. && s >= 600. {
                    crossed[i] = Some(t0 + (t - t0) * (600. - s0) / (s - s0));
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
        if crossed.iter().all(Option::is_some) || tick > 35 * 60 {
            break;
        }
    }
    let t = crossed.map(|at| at.expect("the whole field must reach the timing line"));
    let dense = t
        .iter()
        .map(|&a| t.iter().filter(|&&b| b >= a && b <= a + 1.5).count())
        .max()
        .unwrap();
    // Stock put 22/24 through one 1.5 m strip. Leave margin for future tuning
    // without prescribing particular cars, positions, or which side to occupy.
    assert!(
        dense <= 19,
        "single file: {dense} through one strip, t={t:?}"
    );
}
