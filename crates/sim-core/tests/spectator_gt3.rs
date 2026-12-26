//! Matched-input vehicle checks for the desktop field, not homologation data.
use sim_core::variants::{spectator_gt3_params, SPECTATOR_GT3_COUNT};
use sim_math::Vec3;
use sim_vehicle::{CombinedSlip, ControlInput, FlatGround, Vehicle, VehicleInit, PHYSICS_DT};

#[test]
fn spectator_gt3_matched_rolling_acceleration_and_braking() {
    let ground = FlatGround::asphalt(0.);
    let mut times = Vec::new();
    for style in 0..SPECTATOR_GT3_COUNT {
        let p = spectator_gt3_params(style);
        let up = p.engine.max_rpm;
        let mut v = Vehicle::new_with_init(
            p.clone(),
            Vec3::new(0., p.mass.cg_height, 0.),
            0.,
            Vec3::new(90. / 3.6, 0., 0.),
            VehicleInit::default(),
        )
        .unwrap();
        v.set_combined_slip(CombinedSlip::Similarity);
        // Same straight surface, initial speed and accelerative/braking inputs.
        let mut gear = 2;
        for _ in 0..120 {
            v.step(
                &ControlInput {
                    gear,
                    ..Default::default()
                },
                &ground,
                &[],
                PHYSICS_DT,
            );
        }
        let mut start = None;
        let mut shifts = Vec::new();
        let mut attained = false;
        for tick in 0..2400 {
            if v.state().forward_speed() * 3.6 >= 100. && start.is_none() {
                start = Some(tick);
            }
            if v.state().engine_rpm >= up && gear < 6 {
                shifts.push((gear, v.state().engine_rpm.round() as i32));
                gear += 1;
            }
            if v.state().forward_speed() * 3.6 >= 200. {
                times.push((tick - start.unwrap()) as f64 * PHYSICS_DT);
                attained = true;
                break;
            }
            v.step(
                &ControlInput {
                    gear,
                    throttle: 1.,
                    ..Default::default()
                },
                &ground,
                &[],
                PHYSICS_DT,
            );
        }
        assert!(attained, "{} failed rolling acceleration", p.name);
        let x = v.state().position.x;
        for _ in 0..2400 {
            if v.state().forward_speed() * 3.6 < 100. {
                break;
            }
            v.step(
                &ControlInput {
                    gear: 0,
                    clutch: 1.,
                    brake: 0.68,
                    ..Default::default()
                },
                &ground,
                &[],
                PHYSICS_DT,
            );
        }
        let d = v.state().position.x - x;
        println!(
            "{} 100-200={:.3}s 200-100={:.2}m shifts={:?}",
            p.name, times[style], d, shifts
        );
        assert!(v.state().forward_speed() * 3.6 < 100.);
        assert!((40. ..170.).contains(&d));
        assert_eq!(v.state().recovered_steps, 0);
        assert!(!shifts.is_empty());
    }
    assert!(
        times.iter().copied().fold(0., f64::max)
            - times.iter().copied().fold(f64::INFINITY, f64::min)
            > 0.10
    );
}
