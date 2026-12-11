use sim_core::{variants::variant_params, venue_wall::VenueWalls, TrackGround};
use sim_math::{DetMath, Vec3};
use sim_track::{
    surface::SurfaceKind, venue::VenueSpec, venue_surface::VenueSurfaces, Track, TrackCoord,
};
use sim_vehicle::{AeroWake, ControlInput, GroundProbe, Vehicle, WheelIndex, PHYSICS_DT};

const S: f64 = 3327.0;
const DATA: &str = include_str!("../../../assets/tracks/aoyama_ring.venue.json");

fn venue() -> (Track, VenueSpec) {
    let d = sim_track::track_from_json_str(include_str!(
        "../../../assets/tracks/aoyama_ring.track.json"
    ))
    .unwrap();
    (
        Track::build(&d).unwrap(),
        VenueSpec::from_json(DATA).unwrap(),
    )
}

fn make_vehicle(track: &Track, t: f64, inward_yaw: f64, speed: f64) -> Vehicle {
    let p = variant_params(0);
    let f = track.ground_frame_at(S);
    let yaw = (-f.tangent.z).datan2(f.tangent.x) + inward_yaw;
    let dir = Vec3::new(yaw.dcos(), 0.0, -yaw.dsin());
    let position = f.position + f.lateral * t + Vec3::Y * p.mass.cg_height;
    Vehicle::new_with_velocity(p, position, yaw, dir * speed).unwrap()
}

fn grip_range(car: &Vehicle) -> (f64, f64) {
    let mut lo = f64::INFINITY;
    let mut hi = 0.0_f64;
    for wheel in &car.state().wheels {
        if wheel.load > 100.0 {
            let mu = wheel.friction_limit / wheel.load;
            lo = lo.min(mu);
            hi = hi.max(mu);
        }
    }
    (lo, hi)
}

fn step(
    car: &mut Vehicle,
    track: &Track,
    venue: Option<&VenueSurfaces>,
    walls: Option<&VenueWalls>,
    dt_steps: usize,
) {
    let mut ground = TrackGround::with_surfaces(track, venue);
    let mut hint = S;
    for _ in 0..dt_steps {
        ground.set_hint(hint);
        car.step_with_constraint(
            &ControlInput::default(),
            &ground,
            &[],
            AeroWake::NEUTRAL,
            PHYSICS_DT,
            walls.map(|w| w as &dyn sim_vehicle::contact::ChassisConstraint),
        );
        hint = track.world_to_track(car.state().position, Some(hint)).s;
    }
}

#[test]
fn authored_profile_matches_exported_vertices_and_limits_are_unchanged() {
    let (track, spec) = venue();
    let patches = spec.bake_surfaces(&track).unwrap();
    let f = track.ground_frame_at(S);
    let white = -f.width_right;
    let crest = patches.sample(TrackCoord::new(S, white - 0.66), f).unwrap();
    assert_eq!(crest.kind, SurfaceKind::Kerb);
    assert!((crest.height - 0.045).abs() < 1e-12);
    let peak = f.position + f.lateral * (white - 0.66) + f.normal * 0.045;
    let meshes = patches.mesh(&track);
    assert!(meshes[0]
        .quads
        .iter()
        .flat_map(|q| q.vertices)
        .any(|[x, y, z]| (Vec3::new(x, y, z) - peak).length() < 1e-9));
    let gravel = patches.sample(TrackCoord::new(S, white - 4.0), f).unwrap();
    assert_eq!(gravel.kind, SurfaceKind::Gravel);
    assert_eq!(gravel.height, 0.0);
    assert!(patches
        .sample(TrackCoord::new(S, white + 0.01), f)
        .is_none());
    let away = track.ground_frame_at(3500.0);
    assert!(patches
        .sample(TrackCoord::new(3500.0, -away.width_right - 2.0), away)
        .is_none());
    let pit = track.ground_frame_at(3680.0);
    assert!(patches.sample(TrackCoord::new(3680.0, 15.0), pit).is_none());
    let mut off = TrackGround::new(&track);
    let mut on = TrackGround::with_surfaces(&track, Some(&patches));
    off.set_hint(S);
    on.set_hint(S);
    let ray = peak + Vec3::Y * 0.25;
    let a = off.probe(ray, 1.0).unwrap();
    let b = on.probe(ray, 1.0).unwrap();
    assert!((b.point.y - peak.y).abs() < 0.001);
    assert!((b.point.y - a.point.y) > 0.043);
    assert_eq!(b.grip, SurfaceKind::Kerb.properties().grip_multiplier);
    let ray = f.position + f.lateral * (white + 0.4) + Vec3::Y * 0.3;
    let a = off.probe(ray, 1.0).unwrap();
    let b = on.probe(ray, 1.0).unwrap();
    assert_eq!(a.point, b.point);
    assert_eq!(a.grip.to_bits(), b.grip.to_bits());
}

#[test]
fn tilted_car_lifts_exactly_one_wheel_onto_the_kerb() {
    let (track, spec) = venue();
    let patches = spec.bake_surfaces(&track).unwrap();
    let f = track.ground_frame_at(S);
    let mut candidate = None;
    for off in [-0.70, -0.60, -0.50, -0.40, -0.30, -0.20] {
        let v = make_vehicle(&track, -f.width_right - off, 0.23, 0.0);
        let mut a = v.clone();
        let mut b = v;
        step(&mut a, &track, None, None, 1);
        step(&mut b, &track, Some(&patches), None, 1);
        let diff: Vec<_> = WheelIndex::ALL
            .iter()
            .map(|w| {
                b.state().wheels[*w as usize].compression
                    - a.state().wheels[*w as usize].compression
            })
            .collect();
        if diff.iter().filter(|d| **d > 0.008).count() == 1 {
            candidate = Some(diff);
            break;
        }
    }
    let diff = candidate.expect("find a placement with only one wheel on the raised kerb");
    println!("change in compression with one wheel on kerb: {diff:?}");
}

#[test]
fn car_drives_from_gravel_through_kerb_back_onto_pavement() {
    let (track, spec) = venue();
    let surfaces = spec.bake_surfaces(&track).unwrap();
    let f = track.ground_frame_at(S);
    let mut v = make_vehicle(&track, -f.width_right - 3.0, 1.25, 13.0);
    let mut saw_gravel = false;
    let mut saw_pavement_after = false;
    for _ in 0..200 {
        step(&mut v, &track, Some(&surfaces), None, 1);
        let (lo, hi) = grip_range(&v);
        saw_gravel |= lo.is_finite() && lo < 0.60;
        saw_pavement_after |= saw_gravel && hi > 0.85 && lo > 0.75;
    }
    assert!(saw_gravel && saw_pavement_after);
    assert_eq!(v.state().recovered_steps, 0);
}

#[test]
fn car_crosses_gravel_and_hits_wall_with_shared_profile_enabled() {
    let (track, spec) = venue();
    let walls = VenueWalls::new(&spec.bake(&track).unwrap());
    let surfaces = spec.bake_surfaces(&track).unwrap();
    let f = track.ground_frame_at(S);
    let initial = make_vehicle(&track, -f.width_right - 11.5, -1.33, 23.0);
    let mut no_wall = initial.clone();
    let mut full = initial;
    let mut saw_gravel = false;
    for _ in 0..90 {
        step(&mut no_wall, &track, Some(&surfaces), None, 1);
        step(&mut full, &track, Some(&surfaces), Some(&walls), 1);
        saw_gravel |= grip_range(&full).0 < 0.60;
    }
    let a = track.world_to_track(no_wall.state().position, Some(S));
    let b = track.world_to_track(full.state().position, Some(S));
    println!("gravel into wall: no wall t={:.3}, wall t={:.3}", a.t, b.t);
    assert!(saw_gravel && a.t < -21.2 && b.t > a.t + 1.0);
    assert_eq!(full.state().recovered_steps, 0);
}
