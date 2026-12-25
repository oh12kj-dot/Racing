use sim_core::variants::variant_params;
use sim_core::venue_wall::VenueWalls;
use sim_math::{Quat, Vec3};
use sim_track::venue::{BarrierSide, BarrierStation, BarrierStrip};
use sim_vehicle::contact::{ChassisConstraint, ChassisMotion};
use sim_vehicle::{AeroWake, ControlInput, FlatGround, Vehicle, PHYSICS_DT};

fn walls(slope: f64) -> VenueWalls {
    let station = |x, y| BarrierStation {
        s: x + 5.0,
        bottom: [x, y, 0.0],
        top: [x, y + 1.1, 0.0],
        inward: [0.0, 0.0, 1.0],
    };
    VenueWalls::new(&[BarrierStrip {
        id: "wall".into(),
        side: BarrierSide::Right,
        two_sided: false,
        keep_legacy_boards: false,
        stations: vec![
            station(-5.0, 0.0),
            station(0.0, slope * 0.5),
            station(5.0, slope),
        ],
    }])
}

fn motion(position: Vec3, velocity: Vec3) -> ChassisMotion {
    ChassisMotion {
        position,
        velocity,
        orientation: Quat::default(),
        angular_velocity: Vec3::ZERO,
        mass: 1300.0,
        inverse_inertia: Vec3::new(0.001, 0.0005, 0.0006),
        half_extents: Vec3::new(2.3, 0.5, 1.0),
        box_offset: Vec3::ZERO,
        dt: PHYSICS_DT,
    }
}

#[test]
fn separating_touch_and_airborne_near_a_sloped_wall_are_not_contacts() {
    let leaving = motion(Vec3::new(0.0, 0.6, 1.0), Vec3::Z * 24.0);
    assert!(walls(0.0).first_impact(leaving).is_none());
    let high = ChassisMotion {
        half_extents: Vec3::new(0.4, 0.5, 0.3),
        dt: 1.0, // diagnostic traverse for checking finite polygon height
        ..motion(Vec3::new(-4.0, 1.7, 1.0), -Vec3::Z * 2.0)
    };
    assert!(walls(0.4).first_impact(high).is_none());
    let end = motion(Vec3::new(7.4, 0.6, 1.05), -Vec3::Z * 45.0);
    assert!(walls(0.0).first_impact(end).is_none());
}

#[test]
fn rotation_without_translation_reaches_the_barrier() {
    let m = ChassisMotion {
        angular_velocity: Vec3::Y * (0.5_f64.to_radians() / PHYSICS_DT),
        ..motion(Vec3::new(-2.5, 0.6, 1.01), Vec3::ZERO)
    };
    let w = walls(0.0);
    let hit = w
        .first_impact(m)
        .expect("rotating front corner reaches wall");
    assert!((0.45..0.55).contains(&hit.fraction), "{hit:?}");
    let out = w.resolve(m).unwrap();
    assert!(out.velocity.z > 0.0);
    assert!(out.angular_velocity.length() < m.angular_velocity.length());
}

#[test]
fn late_head_on_hit_preserves_travel_and_rebounds_once_at_seam() {
    let w = walls(0.0);
    let m = motion(Vec3::new(0.0, 0.6, 1.16875), -Vec3::Z * 45.0);
    let hit = w.first_impact(m).unwrap();
    assert!((hit.fraction - 0.9).abs() < 0.002, "{hit:?}");
    let out = w.resolve(m).unwrap();
    assert!((out.position.z - 1.0015).abs() < 0.0025, "{out:?}");
    assert!((out.velocity.z - 3.6).abs() < 0.02, "{out:?}");
    // Identical faces along a seam must not create a second impact after separation.
    let next = ChassisMotion {
        position: out.position,
        orientation: out.orientation,
        velocity: out.velocity,
        angular_velocity: out.angular_velocity,
        ..m
    };
    assert!(w.first_impact(next).is_none());
}

#[test]
fn query_box_is_the_collision_box_for_every_gt3() {
    use sim_core::variants::{expanded_spectator_gt3_params, EXPANDED_SPECTATOR_GT3_COUNT};

    for style in 0..EXPANDED_SPECTATOR_GT3_COUNT {
        let params = expanded_spectator_gt3_params(style);
        // The spec's true-size box, not `dimensions` centred on the CG (stage 2).
        let body = params.collision.expect("every GT3 has a collision box");
        let (length, width) = (body.length.unwrap(), body.width.unwrap());
        let full_height = body.height.unwrap();
        let clearance = 0.10_f64.min(full_height * 0.25);
        let height = full_height - clearance;
        let half = Vec3::new(length * 0.5, height * 0.5, width * 0.5);
        let offset = Vec3::new(
            body.center_x,
            clearance + height * 0.5 - params.mass.cg_height,
            0.0,
        );
        let v = Vehicle::new_with_velocity(params, Vec3::ZERO, 0.0, Vec3::ZERO).unwrap();
        assert_eq!(v.chassis_box(), (half, offset));
    }
}

#[test]
fn existing_vehicle_step_uses_wall_impulse_only_when_enabled() {
    let p = variant_params(0);
    let width = p.dimensions.width;
    let pos = Vec3::new(-3.0, p.mass.cg_height, width * 0.5 + 0.03);
    let v = Vehicle::new_with_velocity(p, pos, 0.0, Vec3::new(30.0, 0.0, -18.0)).unwrap();
    let mut legacy = v.clone();
    let mut disabled = v.clone();
    let mut enabled = v;
    let ground = FlatGround::default();
    let controls = ControlInput::default();
    let constraint = walls(0.0);
    legacy.step(&controls, &ground, &[], PHYSICS_DT);
    disabled.step_with_constraint(&controls, &ground, &[], AeroWake::NEUTRAL, PHYSICS_DT, None);
    enabled.step_with_constraint(
        &controls,
        &ground,
        &[],
        AeroWake::NEUTRAL,
        PHYSICS_DT,
        Some(&constraint),
    );
    for (a, b) in [
        (legacy.state().position.z, disabled.state().position.z),
        (legacy.state().velocity.z, disabled.state().velocity.z),
        (
            legacy.state().angular_velocity.y,
            disabled.state().angular_velocity.y,
        ),
    ] {
        assert_eq!(a.to_bits(), b.to_bits());
    }
    assert!(legacy.state().position.z < width * 0.5);
    assert!(enabled.state().position.z > legacy.state().position.z + 0.02);
    assert!(enabled.state().velocity.z > legacy.state().velocity.z + 4.0);
    assert_eq!(enabled.state().recovered_steps, 0);
}
#[test]
fn two_cars_pushing_at_aoyama_barrier_match_serial_and_parallel() {
    use sim_core::{pool::StepPool, World};
    use std::sync::Arc;

    fn make(on: bool, parallel: bool) -> World {
        let definition = sim_track::track_from_json_str(include_str!(
            "../../../assets/tracks/aoyama_ring.track.json"
        ))
        .unwrap();
        let track = sim_track::Track::build(&definition).unwrap();
        let mut world = World::new(track);
        if on {
            world
                .configure_venue_walls(Some(include_str!(
                    "../../../assets/tracks/aoyama_ring.venue.json"
                )))
                .unwrap();
        }
        if parallel {
            world.set_step_pool(Some(Arc::new(StepPool::new(2))));
        }
        let p = variant_params(0);
        let half_width = p.dimensions.width * 0.5;
        // Purposefully start with side overlap to drive a repeatable
        // existing car/car force into the experimental wall.
        let outer = -21.2 + half_width + 0.075;
        world.spawn(p.clone(), 3327.0, outer).unwrap();
        world
            .spawn(p, 3327.0, outer + 2.0 * half_width - 0.36)
            .unwrap();
        world
    }
    let mut off = make(false, false);
    let mut on = make(true, false);
    let mut threaded = make(true, true);
    for _ in 0..80 {
        off.step(&[]);
        on.step(&[]);
        threaded.step(&[]);
        for (a, b) in on.vehicles().iter().zip(threaded.vehicles()) {
            let a = a.vehicle.state();
            let b = b.vehicle.state();
            assert_eq!(a.position, b.position);
            assert_eq!(a.velocity, b.velocity);
            assert_eq!(a.orientation, b.orientation);
            assert_eq!(a.angular_velocity, b.angular_velocity);
            assert_eq!(a.recovered_steps, 0);
            assert!(a.velocity.length() < 20.0, "{a:?}");
        }
    }
    let side_off = off.vehicles()[0].coord.t;
    let side_on = on.vehicles()[0].coord.t;
    println!("Aoyama pressure test, t off={side_off:.4} on={side_on:.4}");
    assert!(side_on > side_off + 0.05);
}

#[test]
fn full_lap_clearance_and_both_perimeter_faces_in_each_sector() {
    let def = sim_track::track_from_json_str(include_str!(
        "../../../assets/tracks/aoyama_ring.track.json"
    ))
    .unwrap();
    let track = sim_track::Track::build(&def).unwrap();
    let source = include_str!("../../../assets/tracks/aoyama_ring.venue.json");
    let walls = sim_track::venue::VenueSpec::from_json(source)
        .unwrap()
        .bake(&track)
        .unwrap();
    let physical = VenueWalls::new(&walls);
    for i in (0..track.length().floor() as usize).step_by(4) {
        let s = i as f64;
        let f = track.ground_frame_at(s);
        let yaw = -f.tangent.z.atan2(f.tangent.x);
        let outline = ChassisMotion {
            orientation: Quat::from_axis_angle(Vec3::Y, yaw),
            velocity: f.tangent * 64.0,
            ..motion(Vec3::ZERO, Vec3::ZERO)
        };
        for t in [-f.width_right + 1.8, 0.0, f.width_left - 1.8] {
            let m = ChassisMotion {
                position: f.position + f.lateral * t + Vec3::Y * 0.6,
                ..outline
            };
            assert!(
                physical.first_impact(m).is_none(),
                "phantom wall near racing line: s={s} t={t}"
            );
        }
    }
    for wall in walls.iter().filter(|w| !w.two_sided) {
        for point in wall
            .stations
            .iter()
            .skip(2)
            .take(wall.stations.len() - 4)
            .step_by(85)
        {
            let p = Vec3::new(point.bottom[0], point.bottom[1], point.bottom[2]) + Vec3::Y * 0.60;
            let n = Vec3::new(point.inward[0], 0.0, point.inward[2]);
            let hit = physical
                .first_impact(ChassisMotion {
                    position: p + n * 3.1,
                    velocity: -n * 18.0,
                    half_extents: Vec3::new(1.0, 0.5, 1.0),
                    dt: 0.25,
                    ..motion(Vec3::ZERO, Vec3::ZERO)
                })
                .unwrap_or_else(|| panic!("missing collision: {} @ {}", wall.id, point.s));
            assert!(
                hit.inward.dot(n) > 0.65,
                "wrong side: {} @ {}",
                wall.id,
                point.s
            );
        }
    }
}
