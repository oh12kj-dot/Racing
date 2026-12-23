use sim_core::TrackGround;
use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_math::{DetMath, Vec3};
use sim_track::{
    surface::{SurfaceCondition, SurfaceKind},
    Track, TrackCoord,
};
use sim_vehicle::{AeroWake, ControlInput, GroundProbe, Vehicle, VehicleParams, PHYSICS_DT};

const ASSET: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const GT3: &[(&str, &str)] = &[
    (
        "crest",
        include_str!("../../../assets/vehicles/gt3_crest.spec.json"),
    ),
    (
        "flare",
        include_str!("../../../assets/vehicles/gt3_flare.spec.json"),
    ),
    (
        "ridge",
        include_str!("../../../assets/vehicles/gt3_ridge.spec.json"),
    ),
    (
        "mesa",
        include_str!("../../../assets/vehicles/gt3_mesa.spec.json"),
    ),
    (
        "ion",
        include_str!("../../../assets/vehicles/gt3_ion.spec.json"),
    ),
];
const WET: SurfaceCondition = SurfaceCondition::LightRainWithWets;

fn track() -> Track {
    Track::build(&sim_track::track_from_json_str(ASSET).unwrap()).unwrap()
}

#[test]
fn wet_contact_is_per_material_and_does_not_change_ground_geometry() {
    let tr = track();
    let s = 3327.0;
    let f = tr.ground_frame_at(s);
    let checked = SurfaceKind::Asphalt.properties().grip_multiplier;
    let venue = sim_track::venue::VenueSpec::from_json(include_str!(
        "../../../assets/tracks/aoyama_ring.venue.json"
    ))
    .unwrap();
    let surfaces = venue.bake_surfaces(&tr).unwrap();
    let a = TrackGround::with_surfaces(&tr, Some(&surfaces));
    let b = TrackGround::with_condition(&tr, Some(&surfaces), WET);
    let at = |t| {
        (
            a.probe(
                tr.track_to_world(TrackCoord::new(s, t)) + Vec3::Y * 0.5,
                2.0,
            )
            .unwrap(),
            b.probe(
                tr.track_to_world(TrackCoord::new(s, t)) + Vec3::Y * 0.5,
                2.0,
            )
            .unwrap(),
        )
    };
    let (road, wet_road) = at(0.0);
    let (kerb, wet_kerb) = at(-f.width_right - 0.66);
    for (d, w) in [(road, wet_road), (kerb, wet_kerb)] {
        assert_eq!(d.point, w.point);
        assert_eq!(d.normal, w.normal);
        assert_eq!(d.roughness.to_bits(), w.roughness.to_bits());
        assert_eq!(
            d.rolling_resistance.to_bits(),
            w.rolling_resistance.to_bits()
        );
    }
    assert_eq!(road.grip, checked);
    assert_eq!(kerb.grip, SurfaceKind::Kerb.properties().grip_multiplier);
    assert_eq!(wet_road.grip, WET.grip(SurfaceKind::Asphalt));
    assert_eq!(wet_kerb.grip, WET.grip(SurfaceKind::Kerb));
    assert!(wet_kerb.grip / kerb.grip < wet_road.grip / road.grip);
}

fn stop(
    tr: &Track,
    p: &VehicleParams,
    condition: Option<SurfaceCondition>,
) -> (f64, usize, [u64; 6], f64) {
    const START: f64 = 300.0; // Exact zero centerline curvature along the complete braking zone.
    let f = tr.ground_frame_at(START);
    let heading = (-f.tangent.z).datan2(f.tangent.x);
    let mut car = Vehicle::new_with_velocity(
        p.clone(),
        f.position + Vec3::Y * p.mass.cg_height,
        heading,
        f.tangent * 50.0,
    )
    .unwrap();
    let mut ground = match condition {
        Some(c) => TrackGround::with_condition(tr, None, c),
        None => TrackGround::new(tr),
    };
    let mut peak_t: f64 = 0.0;
    let mut coord = TrackCoord::new(START, 0.0);
    for j in 1..(9.0 / PHYSICS_DT) as usize {
        ground.set_hint(coord.s);
        car.step_with_wake(
            &ControlInput {
                brake: 1.0,
                ..ControlInput::default()
            },
            &ground,
            &[],
            AeroWake::NEUTRAL,
            PHYSICS_DT,
        );
        let st = car.state();
        coord = tr.world_to_track(st.position, Some(coord.s));
        peak_t = peak_t.max(coord.t.abs());
        if st.forward_speed() < 2.0 {
            return (
                coord.s - START,
                j,
                [
                    st.position.x.to_bits(),
                    st.position.y.to_bits(),
                    st.position.z.to_bits(),
                    st.velocity.x.to_bits(),
                    st.velocity.y.to_bits(),
                    st.velocity.z.to_bits(),
                ],
                peak_t,
            );
        }
    }
    panic!("braking fixture failed to stop")
}

#[test]
fn actual_gt3_wheels_take_longer_to_stop_in_light_rain() {
    let tr = track();
    for (name, json) in GT3 {
        let p = VehicleParams::from_json_str(json).unwrap();
        let legacy = stop(&tr, &p, None);
        let dry = stop(&tr, &p, Some(SurfaceCondition::Dry));
        let wet = stop(&tr, &p, Some(WET));
        println!("{name} stop 180 to 7.2 km/h: dry {:.2} m ({:.2}s), wet {:.2} m ({:.2}s), drift {:.2}/{:.2} m",
            dry.0,dry.1 as f64*PHYSICS_DT,wet.0,wet.1 as f64*PHYSICS_DT,dry.3,wet.3);
        assert_eq!(legacy, dry, "explicit dry equals legacy wheel steps");
        assert!(dry.0 > 55.0 && dry.0 < 180.0);
        assert!(wet.0 > 1.12 * dry.0 && wet.0 < 1.45 * dry.0);
        assert!(wet.1 > dry.1);
        assert!(
            wet.3 < 4.0 && dry.3 < 4.0,
            "stopping pair stayed on asphalt"
        );
    }
}

#[test]
fn same_contact_model_plans_slower_apex_and_earlier_braking_without_a_flat_speed_cap() {
    let tr = track();
    let p = VehicleParams::from_json_str(GT3[0].1).unwrap();
    let env = PerformanceEnvelope::from_params(&p);
    let c = Corridor::from_track(&tr, 2.0, p.dimensions.width / 2.0, 0.15);
    let path = Trajectory::reference(&c, &tr, 2.0);
    let legacy = SpeedProfile::generate(&path, &tr, &env, 2.0);
    let dry = SpeedProfile::generate_with_condition(&path, &tr, &env, 2.0, SurfaceCondition::Dry);
    let wet = SpeedProfile::generate_with_condition(&path, &tr, &env, 2.0, WET);
    for k in 0..4139 {
        assert_eq!(
            legacy.v_at(k as f64).to_bits(),
            dry.v_at(k as f64).to_bits()
        );
    }
    let min = |z: &SpeedProfile| {
        (3240..3420)
            .map(|k| z.v_at(k as f64))
            .fold(f64::INFINITY, f64::min)
    };
    let first = |z: &SpeedProfile| (3020..3320).find(|k| z.v_at(*k as f64) < 45.0).unwrap();
    println!("Aoyama apex {:.2}->{:.2} m/s; 45m/s approach at {}->{}m; example straight {:.2}->{:.2} m/s",
        min(&dry),min(&wet),first(&dry),first(&wet),dry.v_at(3020.0),wet.v_at(3020.0));
    assert!(min(&wet) < 0.96 * min(&dry) && min(&wet) > 0.75 * min(&dry));
    assert!(first(&wet) + 8 < first(&dry));
    // Straight speed may lose something from the preceding wet exit, but the change in
    // hairpin and straight must not simply be the same global speed multiplier.
    let straight = (2660..3080)
        .map(|s| wet.v_at(s as f64) / dry.v_at(s as f64))
        .fold(0.0_f64, f64::max);
    println!(
        "best straight speed ratio {straight:.4}; apex ratio {:.4}",
        min(&wet) / min(&dry)
    );
    assert!(straight > min(&wet) / min(&dry) + 0.035);
}
