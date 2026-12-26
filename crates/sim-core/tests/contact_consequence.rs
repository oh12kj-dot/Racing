use sim_core::World;
use sim_math::Vec3;
use sim_track::{surface::SurfaceCondition, Track};
use sim_vehicle::{ControlInput, FlatGround, Vehicle, VehicleParams, PHYSICS_DT};

const SPEC: &str = include_str!("../../../assets/vehicles/gt3_crest.spec.json");
fn spec() -> VehicleParams {
    VehicleParams::from_json_str(SPEC).unwrap()
}
fn race(on: bool, peer: bool, wet: bool) -> World {
    let track = Track::build(
        &sim_track::track_from_json_str(include_str!(
            "../../../assets/tracks/aoyama_ring.track.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let mut w = World::with_surface_condition(
        track,
        if wet {
            SurfaceCondition::LightRainWithWets
        } else {
            SurfaceCondition::Dry
        },
    );
    w.set_contact_consequence(on);
    w.spawn(spec(), 300.0, 0.0).unwrap();
    if peer {
        w.spawn(spec(), 395.0, 0.0).unwrap();
    }
    w
}

#[test]
fn actual_world_consequence_requires_severe_contact() {
    for (peer, wet) in [(false, false), (false, true), (true, false)] {
        let (mut stock, mut armed) = (race(false, peer, wet), race(true, peer, wet));
        let mut onset = None;
        for i in 0..240 * 9 {
            let gear = if i < 240 {
                1
            } else if i < 240 * 3 {
                2
            } else {
                3
            };
            let commands = [
                ControlInput {
                    throttle: 1.0,
                    gear,
                    ..ControlInput::default()
                },
                ControlInput {
                    brake: 1.0,
                    ..ControlInput::default()
                },
            ];
            stock.step(&commands);
            armed.step(&commands);
            if armed
                .vehicles()
                .iter()
                .any(|e| e.vehicle.contact_power_loss() > 0.0)
            {
                onset = Some(i);
                let v = armed.vehicles()[0].vehicle.contact_power_loss();
                println!(
                    "real severe world contact @ {:.3}s, loss {:.2}%",
                    i as f64 * PHYSICS_DT,
                    100.0 * v
                );
                assert!((0.06..=0.12).contains(&v));
                assert_eq!(
                    stock.last_vehicle_contact(sim_core::VehicleId(0)),
                    armed.last_vehicle_contact(sim_core::VehicleId(0))
                );
                break;
            }
            for (x, y) in stock.vehicles().iter().zip(armed.vehicles()) {
                assert_eq!(x.vehicle.state().position, y.vehicle.state().position);
                assert_eq!(x.vehicle.state().velocity, y.vehicle.state().velocity);
            }
        }
        assert_eq!(onset.is_some(), peer);
    }
}

#[test]
fn power_loss_has_no_effect_below_crawl_or_on_service_braking() {
    let p = spec();
    let g = FlatGround::asphalt(0.0);
    for (v, throttle, brake, gear, affected) in [
        (3.0, 0.3, 0.0, 1, false),
        (0.0, 0.30, 0.0, -1, false),
        (42.0, 0.0, 0.6, 4, false),
        (42.0, 1.0, 0.0, 4, true),
    ] {
        let car = || {
            Vehicle::new_with_velocity(
                p.clone(),
                Vec3::new(0.0, p.mass.cg_height, 0.0),
                0.0,
                Vec3::X * v,
            )
            .unwrap()
        };
        let (mut base, mut impaired) = (car(), car());
        impaired.record_contact_power_loss(0.12);
        let command = ControlInput {
            throttle,
            brake,
            gear,
            ..ControlInput::default()
        };
        for _ in 0..180 {
            base.step(&command, &g, &[], PHYSICS_DT);
            impaired.step(&command, &g, &[], PHYSICS_DT);
        }
        let (a, b) = (
            base.state().forward_speed(),
            impaired.state().forward_speed(),
        );
        println!("start {v}: stock {a:.6} impaired {b:.6}");
        if affected {
            assert!((0.06..=2.0).contains(&(a - b)));
        } else {
            assert_eq!(a.to_bits(), b.to_bits());
        }
    }
}
