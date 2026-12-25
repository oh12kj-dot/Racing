//! Clear-road longitudinal check for the added production car profiles.
//! This is a flat, dry native vehicle simulation, not a recorded OEM launch.
//! The scripted clutch/traction policy is common to all vehicles.
use sim_math::Vec3;
use sim_vehicle::{ControlInput, FlatGround, Vehicle, VehicleParams, PHYSICS_DT};

fn main() {
    for json in [
        include_str!("../../../assets/vehicles/road_zr1.spec.json"),
        include_str!("../../../assets/vehicles/road_camaro_zl1.spec.json"),
        include_str!("../../../assets/vehicles/road_db11.spec.json"),
        include_str!("../../../assets/vehicles/road_mc20.spec.json"),
        include_str!("../../../assets/vehicles/road_296gtb.spec.json"),
        include_str!("../../../assets/vehicles/road_765lt.spec.json"),
        include_str!("../../../assets/vehicles/road_revuelto.spec.json"),
        include_str!("../../../assets/vehicles/road_charger70.spec.json"),
    ] {
        let p = VehicleParams::from_json_str(json).expect("bundled ROAD spec");
        let mut v = Vehicle::new(p.clone(), Vec3::new(0., p.mass.cg_height, 0.), 0.)
            .expect("spawn clear-road dynamics fixture");
        let ground = FlatGround::asphalt(0.);
        v.prepare_grid_launch();
        let mut held = ControlInput {
            throttle: 0.50,
            brake: 1.,
            clutch: 1.,
            gear: 1,
            ..ControlInput::default()
        };
        let target_rpm = p.engine.limiter_rpm * 0.52;
        for _ in 0..720 {
            held.throttle = ((target_rpm - v.state().engine_rpm) / 500.).clamp(0., 0.50);
            v.step(&held, &ground, &[], PHYSICS_DT);
        }
        let start_rpm = v.state().engine_rpm;
        assert!(
            v.state().forward_speed().abs() < 0.10,
            "staging must not roll"
        );
        let mut launch = [None; 3];
        let mut gear = 1;
        for tick in 1..=4800 {
            let s = v.state();
            let speed = s.forward_speed();
            let avg_slip = (s.wheels[2].slip_ratio + s.wheels[3].slip_ratio) * 0.5;
            let wheel_rpm = speed.max(0.) / p.tyre.rear.radius * 60. / std::f64::consts::TAU;
            let gear_rpm =
                wheel_rpm * p.drivetrain.gear_ratios[gear as usize - 1] * p.drivetrain.final_drive;
            if gear_rpm > p.engine.limiter_rpm * 0.955
                && (gear as usize) < p.drivetrain.gear_ratios.len()
            {
                gear += 1;
            }
            let u = ControlInput {
                throttle: if s.engine_rpm > p.engine.limiter_rpm - 100. {
                    0.0
                } else {
                    (1. - 4. * (avg_slip - 0.09)).clamp(0., 1.)
                },
                clutch: 0.23 * (1. - speed / 7.).clamp(0., 1.),
                gear,
                ..ControlInput::default()
            };
            v.step(&u, &ground, &[], PHYSICS_DT);
            for (i, kph) in [96.56064, 100., 200.].iter().enumerate() {
                if launch[i].is_none() && v.state().forward_speed() >= kph / 3.6 {
                    launch[i] = Some(f64::from(tick) * PHYSICS_DT);
                }
            }
            if launch[2].is_some() {
                break;
            }
        }
        println!(
            "{}: launch {:.0} rpm, 0-60mph/100/200kmh = {:.3?} s",
            p.name, start_rpm, launch
        );
        assert!(
            launch.iter().all(Option::is_some),
            "{} did not reach 200 km/h",
            p.name
        );
        assert_eq!(
            v.state().recovered_steps,
            0,
            "{} needed numerical recovery",
            p.name
        );
    }
}
