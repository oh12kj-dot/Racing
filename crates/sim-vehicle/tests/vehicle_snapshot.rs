#![cfg(all(feature = "snapshot-tools", feature = "serde"))]

mod common;

use common::{params, state_bits};
use sim_math::Vec3;
use sim_snapshot::Encoder;
use sim_vehicle::{
    CombinedSlip, ControlInput, FlatGround, ServiceRequest, TyreCompoundParams, Vehicle,
    VehicleInit, WheelIndex, PHYSICS_DT,
};

fn continuation(vehicle: &Vehicle) -> Vec<u8> {
    let mut bytes = Vec::new();
    vehicle
        .write_continuation(&mut Encoder::new(&mut bytes))
        .unwrap();
    bytes
}

fn loaded_vehicle() -> Vehicle {
    let params = params();
    let height = params.mass.cg_height;
    Vehicle::new_with_init(
        params,
        Vec3::new(0.0, height, 0.0),
        0.0,
        Vec3::ZERO,
        VehicleInit {
            compound: Some(TyreCompoundParams::default()),
            fuel_kg: Some(25.0),
            start_tyre_wear: 0.15,
            ..VehicleInit::default()
        },
    )
    .unwrap()
}

fn step(vehicle: &mut Vehicle, input: &ControlInput, ground: &FlatGround) {
    vehicle.step(input, ground, &[], PHYSICS_DT);
}

fn compare_warm_continuation(
    original: &mut Vehicle,
    ground: &FlatGround,
    inputs: impl IntoIterator<Item = ControlInput>,
) -> Vehicle {
    let checkpoint = original.save_snapshot();
    let mut restored = Vehicle::from_snapshot(&checkpoint);
    let mut saved_bytes = Vec::new();
    checkpoint
        .write_continuation(&mut Encoder::new(&mut saved_bytes))
        .unwrap();
    assert_eq!(continuation(original), saved_bytes);
    assert_eq!(continuation(&restored), saved_bytes);
    assert_eq!(state_bits(original.state()), state_bits(restored.state()));
    for (tick, input) in inputs.into_iter().enumerate() {
        step(original, &input, ground);
        step(&mut restored, &input, ground);
        assert_eq!(
            state_bits(original.state()),
            state_bits(restored.state()),
            "visible state at step {}",
            tick + 1
        );
        assert_eq!(
            continuation(original),
            continuation(&restored),
            "continuation at step {}",
            tick + 1
        );
    }
    assert_eq!(original.state().recovered_steps, 0);
    let mut saved_bytes_again = Vec::new();
    checkpoint
        .write_continuation(&mut Encoder::new(&mut saved_bytes_again))
        .unwrap();
    assert_eq!(
        saved_bytes_again, saved_bytes,
        "the checkpoint is independent"
    );
    restored
}

#[test]
fn checkpoint_preserves_grid_launch_then_warm_driveline_and_tyres() {
    let mut vehicle = loaded_vehicle();
    let ground = FlatGround::default();
    let before_launch = continuation(&vehicle);
    vehicle.prepare_grid_launch();
    assert_ne!(
        continuation(&vehicle),
        before_launch,
        "launch state is encoded"
    );

    let accelerating = ControlInput {
        throttle: 0.9,
        gear: 1,
        ..ControlInput::default()
    };
    let _ = compare_warm_continuation(
        &mut vehicle,
        &ground,
        std::iter::repeat_n(accelerating, 120),
    );
    assert!(vehicle.last_wheel_ground(WheelIndex::FrontLeft).is_some());
    assert!(vehicle.state().forward_speed() > 0.0);
    vehicle.set_combined_slip(CombinedSlip::Similarity);
    vehicle.record_contact_power_loss(0.08);

    let mut shift = ControlInput {
        gear: 2,
        ..accelerating
    };
    step(&mut vehicle, &shift, &ground);
    let restored = compare_warm_continuation(
        &mut vehicle,
        &ground,
        (0..240).map(|i| {
            shift.steer = if i < 120 { 0.15 } else { -0.1 };
            shift.throttle = if i < 180 { 0.65 } else { 0.0 };
            shift.brake = if i < 180 { 0.0 } else { 0.3 };
            shift
        }),
    );
    assert_eq!(
        restored.params().tyre.combined_slip,
        CombinedSlip::Similarity
    );
    assert_eq!(restored.contact_power_loss().to_bits(), 0.08_f64.to_bits());
}

#[test]
fn checkpoint_preserves_partly_completed_pit_service() {
    let mut vehicle = loaded_vehicle();
    let ground = FlatGround::default();
    let held = ControlInput {
        brake: 1.0,
        clutch: 1.0,
        ..ControlInput::default()
    };
    vehicle.request_service(ServiceRequest {
        tyre_time_s: Some(0.45),
        refuel_kg: 1.25,
        fit_temp_c: 70.0,
        compound: None,
    });
    for _ in 0..60 {
        step(&mut vehicle, &held, &ground);
    }
    assert!(vehicle.service_active());
    assert_eq!(vehicle.services_done(), 0);
    assert!(vehicle.state().consumables.unwrap().fuel_kg.unwrap() > 25.0);

    let restored = compare_warm_continuation(&mut vehicle, &ground, std::iter::repeat_n(held, 180));
    assert!(!restored.service_active());
    assert_eq!(restored.services_done(), 1);
    assert_eq!(restored.tyre_fits(), 1);
}

#[test]
fn strategy_compound_fit_checkpoint_and_rollback() {
    use sim_vehicle::AeroWake;
    use sim_vehicle::contact::{ChassisConstraint, ChassisMotion, ChassisResolution};
    struct FailPose;
    impl ChassisConstraint for FailPose {
        fn resolve(&self, motion: ChassisMotion) -> Option<ChassisResolution> {
            Some(ChassisResolution { position: Vec3::new(f64::NAN, 0.0, 0.0), orientation: motion.orientation, velocity: Vec3::ZERO, angular_velocity: Vec3::ZERO })
        }
    }
    let mut v = loaded_vehicle();
    let ground = FlatGround::default();
    let held = ControlInput { brake: 1.0, clutch: 1.0, ..ControlInput::default() };
    let released = ControlInput { brake: 0.0, clutch: 1.0, ..ControlInput::default() };
    let old = *v.compound().unwrap();
    let next = TyreCompoundParams { mu_scale: 0.98, ..old };
    let req = ServiceRequest { tyre_time_s: Some(PHYSICS_DT), refuel_kg: 0.0, fit_temp_c: 65.0, compound: Some(next) };
    // Fuel-only and invalid replacements are ignored rather than switching the physical recipe.
    v.request_service(ServiceRequest { tyre_time_s: None, ..req });
    assert!(!v.service_active());
    v.request_service(ServiceRequest { compound: Some(TyreCompoundParams { mu_scale: f64::NAN, ..next }), ..req });
    assert!(!v.service_active());
    v.request_service(req);
    step(&mut v, &released, &ground);
    assert_eq!(v.tyre_fits(), 0);
    assert_eq!(v.compound(), Some(&old));
    // The step reaches tyre completion, then the invalid pose causes invariant rollback.
    let before = v.state().consumables;
    let rec = v.state().recovered_steps;
    v.step_with_constraint(&held, &ground, &[], AeroWake::NEUTRAL, PHYSICS_DT, Some(&FailPose));
    assert_eq!(v.state().recovered_steps, rec+1);
    assert_eq!(v.state().consumables, before);
    assert_eq!(v.compound(), Some(&old));
    assert_eq!(v.tyre_fits(), 0);
    assert_eq!(v.services_done(), 0);
    assert!(v.service_active());
    // Warm snapshot must carry the exact pending recipe through successful completion.
    let saved = v.save_snapshot();
    let mut restored = Vehicle::from_snapshot(&saved);
    for _ in 0..240 {
        step(&mut v, &held, &ground);
        step(&mut restored, &held, &ground);
        assert_eq!(continuation(&v), continuation(&restored));
    }
    assert_eq!(v.compound(), Some(&next));
    assert_eq!(v.tyre_fits(), 1);
    assert_eq!(v.services_done(), 1);
    assert!(!v.service_active());
}
