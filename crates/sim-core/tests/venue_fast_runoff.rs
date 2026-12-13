use sim_core::{variants::variant_params, venue_wall::VenueWalls, TrackGround};
use sim_math::{DetMath, Vec3};
use sim_track::{surface::SurfaceKind, venue::VenueSpec, Track, TrackCoord};
use sim_vehicle::{AeroWake, ControlInput, GroundProbe, Vehicle, PHYSICS_DT};

const START: f64 = 980.0;
const FINISH: f64 = 1270.0;
const FIXTURE: f64 = 1002.0;
const SOURCE: &str = include_str!("../../../assets/tracks/aoyama_ring.venue.json");

fn bundle() -> (Track, VenueSpec) {
    let def = sim_track::track_from_json_str(include_str!(
        "../../../assets/tracks/aoyama_ring.track.json"
    ))
    .unwrap();
    (
        Track::build(&def).unwrap(),
        VenueSpec::from_json(SOURCE).unwrap(),
    )
}

#[test]
fn paved_runoff_is_physically_distinct_but_not_a_legal_racing_surface() {
    let (track, spec) = bundle();
    let surfaces = spec.bake_surfaces(&track).unwrap();
    let frame = track.ground_frame_at(FIXTURE);
    let width = frame.width_right;
    let mut ground = TrackGround::with_surfaces(&track, Some(&surfaces));
    ground.set_hint(FIXTURE);

    for (d, kind) in [
        (0.5, SurfaceKind::Kerb),
        (3.0, SurfaceKind::Asphalt),
        (10.0, SurfaceKind::Gravel),
    ] {
        let c = TrackCoord::new(FIXTURE, -width - d);
        assert_eq!(surfaces.sample(c, frame).unwrap().kind, kind);
        let ray = frame.position + frame.lateral * c.t + Vec3::Y * 0.6;
        let hit = ground.probe(ray, 1.5).unwrap();
        assert_eq!(
            hit.grip.to_bits(),
            kind.properties().grip_multiplier.to_bits()
        );
        assert_eq!(
            hit.rolling_resistance.to_bits(),
            kind.properties().rolling_resistance.to_bits()
        );
    }
    // Track limits run through the unchanged Track, not through wheel grip.
    let runoff = TrackCoord::new(FIXTURE, -width - 3.0);
    assert!(!track.surface_at(runoff).properties().within_limits);
    for s in [START - 0.1, FINISH, 820.0, 3660.0] {
        let f = track.ground_frame_at(s);
        assert!(surfaces
            .sample(TrackCoord::new(s, -f.width_right - 3.0), f)
            .is_none());
    }

    let patches = surfaces.mesh(&track);
    let fast = patches
        .iter()
        .find(|m| m.id.starts_with("fast_left"))
        .unwrap();
    let hairpin = patches
        .iter()
        .find(|m| m.id.starts_with("hairpin"))
        .unwrap();
    assert!(fast.quads.iter().any(|q| q.material == "paved_runoff"));
    assert!(fast.quads.iter().any(|q| q.material == "gravel"));
    assert_eq!(hairpin.quads.len(), 610);
    assert!(hairpin.quads.iter().all(|q| q.material != "paved_runoff"));
}

#[test]
fn fast_car_crosses_pavement_and_gravel_and_wall_prevents_escape() {
    let (track, spec) = bundle();
    let surfaces = spec.bake_surfaces(&track).unwrap();
    let walls = VenueWalls::new(&spec.bake(&track).unwrap());
    let frame = track.ground_frame_at(FIXTURE);
    let p = variant_params(0);
    let yaw = (-frame.tangent.z).datan2(frame.tangent.x) - 0.29;
    let v = Vec3::new(yaw.dcos(), 0.0, -yaw.dsin()) * 58.0;
    let pos =
        frame.position + frame.lateral * (-frame.width_right - 2.5) + Vec3::Y * p.mass.cg_height;
    let initial = Vehicle::new_with_velocity(p, pos, yaw, v).unwrap();
    let mut open = initial.clone();
    let mut barrier = initial.clone();
    let mut repeat = initial;
    let mut saw_paved = false;
    let mut saw_gravel_after = false;
    let mut worst_barrier_clearance: f64 = f64::INFINITY;

    let input = ControlInput::default();
    let mut open_ground = TrackGround::with_surfaces(&track, Some(&surfaces));
    let mut bar_ground = TrackGround::with_surfaces(&track, Some(&surfaces));
    let mut open_s = FIXTURE;
    let mut bar_s = FIXTURE;
    for _ in 0..200 {
        open_ground.set_hint(open_s);
        bar_ground.set_hint(bar_s);
        open.step(&input, &open_ground, &[], PHYSICS_DT);
        for car in [&mut barrier, &mut repeat] {
            car.step_with_constraint(
                &input,
                &bar_ground,
                &[],
                AeroWake::NEUTRAL,
                PHYSICS_DT,
                Some(&walls),
            );
        }
        let open_c = track.world_to_track(open.state().position, Some(open_s));
        let bar_c = track.world_to_track(barrier.state().position, Some(bar_s));
        open_s = open_c.s;
        bar_s = bar_c.s;
        let f = track.ground_frame_at(bar_s);
        if START <= bar_s && bar_s <= FINISH {
            worst_barrier_clearance = worst_barrier_clearance.min(bar_c.t + f.width_right + 15.2);
        }
        let kind = surfaces.sample(bar_c, f).map(|s| s.kind);
        let mu = barrier
            .state()
            .wheels
            .iter()
            .filter(|w| w.load > 100.0)
            .map(|w| w.friction_limit / w.load)
            .fold(f64::INFINITY, f64::min);
        if mu.is_finite() {
            saw_paved |= kind == Some(SurfaceKind::Asphalt) && mu > 0.8;
            saw_gravel_after |= saw_paved && kind == Some(SurfaceKind::Gravel) && mu < 0.6;
        }
        assert_eq!(barrier.state(), repeat.state());
        assert_eq!(barrier.state().recovered_steps, 0);
        assert!(barrier.state().velocity.length() < 65.0);
    }
    let open_c = track.world_to_track(open.state().position, Some(open_s));
    let bar_c = track.world_to_track(barrier.state().position, Some(bar_s));
    println!("fast runoff: open t={:.2}, wall t={:.2}, min center-to-wall={worst_barrier_clearance:.2} m", open_c.t, bar_c.t);
    assert!(saw_paved && saw_gravel_after);
    assert!(open_c.t < -23.0 && bar_c.t > open_c.t + 1.0);
    assert!(worst_barrier_clearance > 0.9);
}
#[test]
#[ignore = "fixture obsolete as seeded: under the current driver no car exceeds the white line in the s1140-1260 window (verified 2026-12-13 across seeds 1-10/42/999/2026/12345/20261211/1812594824, all cars; the corner-exit spin this fixture exercised no longer occurs). Barrier containment physics remains covered by the synthetic vehicle test above. Re-enable only with a seed/scenario that reproduces the spin; run with --include-ignored to inspect."]
fn seeded_race_keeps_the_corner_exit_spin_inside_the_extended_barrier() {
    use sim_session::{Pb2Config, RaceSession, StrategyArm};

    let mut race = RaceSession::new_with_config(
        include_str!("../../../assets/tracks/aoyama_ring.track.json"),
        include_str!("../../../assets/vehicles/gt_proto_a.spec.json"),
        include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
        1_812_594_824,
        StrategyArm::All,
        &Pb2Config::app(true, 1),
    )
    .unwrap();
    race.configure_venue_walls(SOURCE).unwrap();
    race.step(27 * 60);
    let mut worst_outside_white_line: f64 = 0.0;
    for _ in 0..7 * 60 {
        race.step(1);
        let world = race.world();
        let car = &world.vehicles()[0];
        if (1140.0..1260.0).contains(&car.coord.s) {
            let f = world.track().ground_frame_at(car.coord.s);
            worst_outside_white_line = worst_outside_white_line.max(-car.coord.t - f.width_right);
        }
    }
    println!("original spin, max outward beyond white line: {worst_outside_white_line:.3} m");
    assert!(
        worst_outside_white_line > 7.0,
        "fixture must exercise the real runoff"
    );
    assert!(
        worst_outside_white_line < 14.7,
        "car center must stay inside the wall"
    );
}
