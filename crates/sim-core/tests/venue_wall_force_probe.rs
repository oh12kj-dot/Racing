//! Design-review fixture only: no code is called by a normal race or UE build.

use sim_core::variants::variant_params;
use sim_math::Vec3;
use sim_track::venue::{BarrierSide, BarrierStation, BarrierStrip};
use sim_track::venue_sweep::BodySweep;
use sim_vehicle::{ContactWrench, ControlInput, FlatGround, Vehicle, PHYSICS_DT};

struct Probe {
    hit_fraction: f64,
    incoming_normal: f64,
    normal_after: f64,
    tangent_delta: f64,
    before_contact_m: f64,
    yaw_delta_rad_s: f64,
}

fn wall() -> [BarrierStrip; 1] {
    [BarrierStrip {
        id: "fixture_right_wall".into(),
        side: BarrierSide::Right,
        two_sided: false,
        keep_legacy_boards: false,
        stations: [-25.0, 0.0, 25.0]
            .into_iter()
            .map(|x| BarrierStation {
                s: x + 25.0,
                bottom: [x, 0.0, 0.0],
                top: [x, 1.13, 0.0],
                inward: [0.0, 0.0, 1.0],
            })
            .collect(),
    }]
}

fn measure(approach: f64, tangent: f64, hit_at: f64, lever_x: f64) -> Probe {
    let params = variant_params(0);
    let mass = params.mass.total_kg;
    let half_length = params.dimensions.length / 2.0;
    let half_width = params.dimensions.width / 2.0;
    let half_height = 0.5;
    let nose_first = tangent == 0.0;
    let (yaw, heading, wall_extent) = if nose_first {
        (std::f64::consts::FRAC_PI_2, -Vec3::Z, half_length)
    } else {
        (0.0, Vec3::X, half_width)
    };
    let position = Vec3::new(
        0.0,
        params.mass.cg_height,
        wall_extent + approach * PHYSICS_DT * hit_at,
    );
    let vehicle =
        Vehicle::new_with_velocity(params, position, yaw, Vec3::new(tangent, 0.0, -approach))
            .unwrap();
    let ground = FlatGround::default();
    let controls = ControlInput::default();
    let mut reference = vehicle.clone();
    reference.step(&controls, &ground, &[], PHYSICS_DT);
    let next = reference.state();
    let walls = wall();
    let hit = BodySweep {
        start: position,
        end: next.position,
        heading,
        half_length,
        half_width,
        half_height,
    }
    .first_hit(&walls)
    .expect("the reference step crosses the wall");
    let approach_at_end = -next.velocity.dot(hit.inward);
    assert!(approach_at_end > 0.0);
    // Candidate *measurement*, not a production resolver: cancel COM incoming
    // normal speed with a constant force during the tick, no friction/restitution.
    let response = ContactWrench {
        point: Vec3::new(lever_x, position.y, 0.0),
        force: hit.inward * (mass * approach_at_end / PHYSICS_DT),
    };
    let mut replay = vehicle;
    replay.step(&controls, &ground, &[response], PHYSICS_DT);
    let resolved = replay.state();

    Probe {
        hit_fraction: hit.fraction,
        incoming_normal: approach_at_end,
        normal_after: resolved.velocity.dot(hit.inward),
        tangent_delta: resolved.velocity.x - next.velocity.x,
        // A perfectly inelastic center impact should finish at this plane.
        // The fixed-tick replay stops the car early by this amount because
        // semi-implicit Euler moves using the final, not the pre-impact velocity.
        before_contact_m: resolved.position.z - wall_extent,
        yaw_delta_rad_s: resolved.angular_velocity.y - next.angular_velocity.y,
    }
}

#[test]
fn external_force_changes_speed_but_removes_preimpact_travel() {
    let head_on = measure(45.0, 0.0, 0.90, 0.0);
    let grazing = measure(3.0, 45.0, 0.90, 0.0);
    for (name, p) in [("head_on", head_on), ("grazing", grazing)] {
        println!(
            "{name}: toi={:.4} incoming={:.4} normal_after={:.6} tangent_delta={:.6} early_stop_cm={:.3}",
            p.hit_fraction, p.incoming_normal, p.normal_after, p.tangent_delta, p.before_contact_m * 100.0
        );
        assert!((0.80..1.0).contains(&p.hit_fraction));
        assert!(p.normal_after.abs() < 1e-8);
        assert!(p.tangent_delta.abs() < 1e-8);
        assert!(p.before_contact_m > 0.0);
        if name == "head_on" {
            assert!(p.before_contact_m > 0.15);
        }
    }
}

#[test]
fn contact_point_changes_yaw_without_mutating_vehicle_outside_step() {
    let center = measure(5.0, 35.0, 0.45, 0.0);
    let nose = measure(5.0, 35.0, 0.45, 0.7);
    let repeated = measure(5.0, 35.0, 0.45, 0.7);
    println!(
        "yaw delta rad/s: center={:.6}, front offset 0.7 m={:.6}",
        center.yaw_delta_rad_s, nose.yaw_delta_rad_s
    );
    assert!(center.yaw_delta_rad_s.abs() < 1e-8);
    assert!(nose.yaw_delta_rad_s < -0.05);
    assert_eq!(
        nose.yaw_delta_rad_s.to_bits(),
        repeated.yaw_delta_rad_s.to_bits()
    );
}
// These are counterexamples to promoting the read-only candidate query directly
// into a physical solver. A conservative candidate is not a verified impact.
#[test]
fn review_candidate_does_not_distinguish_an_already_touching_car_leaving() {
    let hit = BodySweep {
        start: Vec3::new(0.0, 0.6, 1.0),
        end: Vec3::new(0.0, 0.6, 1.1),
        heading: Vec3::X,
        half_length: 2.3,
        half_width: 1.0,
        half_height: 0.5,
    };
    let walls = wall();
    let candidate = hit.first_hit(&walls).unwrap();
    let inward_travel = (hit.end - hit.start).dot(candidate.inward);
    println!(
        "leaving wall: candidate time={:.3}, signed inward travel={:.3} m",
        candidate.fraction, inward_travel
    );
    assert_eq!(candidate.fraction, 0.0);
    assert!(inward_travel > 0.0, "moving away from the wall");
}

#[test]
fn review_fixed_heading_misses_a_corner_that_rotates_through_the_wall() {
    let center = Vec3::new(-2.5, 0.6, 1.01);
    let probe = BodySweep {
        start: center,
        end: center,
        heading: Vec3::X,
        half_length: 2.3,
        half_width: 1.0,
        half_height: 0.5,
    };
    let walls = wall();
    assert!(probe.first_hit(&walls).is_none());
    // 0.5 degrees of rotation, without any translation. The footprint
    // projection of an oriented box onto the wall normal is analytic.
    let angle = 0.5_f64.to_radians();
    let radius_after = probe.half_length * angle.sin() + probe.half_width * angle.cos();
    let intrusion_m = radius_after - center.z;
    println!("rotation only: fixed-heading candidate=none, end intrusion={intrusion_m:.6} m");
    assert!(intrusion_m > 0.009);
}

#[test]
fn review_slope_bound_can_report_a_car_that_is_above_the_local_wall() {
    let sloped = [BarrierStrip {
        id: "fixture_sloped_wall".into(),
        side: BarrierSide::Right,
        two_sided: false,
        keep_legacy_boards: false,
        stations: vec![
            BarrierStation {
                s: 0.0,
                bottom: [-5.0, 0.0, 0.0],
                top: [-5.0, 1.10, 0.0],
                inward: [0.0, 0.0, 1.0],
            },
            BarrierStation {
                s: 10.0,
                bottom: [5.0, 0.40, 0.0],
                top: [5.0, 1.50, 0.0],
                inward: [0.0, 0.0, 1.0],
            },
        ],
    }];
    let probe = BodySweep {
        start: Vec3::new(-4.0, 1.70, 1.0),
        end: Vec3::new(-4.0, 1.70, -1.0),
        heading: Vec3::X,
        half_length: 0.4,
        half_width: 0.3,
        half_height: 0.5,
    };
    let body_underside = probe.start.y - probe.half_height;
    let wall_top_under_body = 1.10 + (probe.start.x + probe.half_length + 5.0) * 0.04;
    let candidate = probe.first_hit(&sloped).unwrap();
    let clearance = body_underside - wall_top_under_body;
    println!(
        "sloped wall: candidate time={:.3}, real local clearance={clearance:.6} m",
        candidate.fraction
    );
    assert!(clearance > 0.04);
}
