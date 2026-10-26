//! ADR-0010: per-spec racing lines in the World (`docs/phase-5-car-variation.md`).

use sim_core::variants::{mixed_field_params, variant_params, VARIANT_COUNT};
use sim_core::{RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_track::load_track;
use std::path::PathBuf;

fn world() -> World {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads");
    World::new(track)
}

fn profile_bits(line: &RacingLine) -> Vec<u64> {
    let p = line.speed_profile();
    (0..2000)
        .map(|k| p.v_at(k as f64 * 2.5).to_bits())
        .collect()
}

#[test]
fn single_spec_world_uses_the_attached_line_for_every_car() {
    let mut w = world();
    let a = variant_params(0);
    let line = RacingLine::generate(w.track(), &a, RacingLine::DEFAULT_STEP_M);
    let expect = profile_bits(&line);
    w.attach_racing_line(line);
    let race = Rng::from_seed(1);
    for i in 0..3 {
        let id = w
            .spawn_with_driver(
                a.clone(),
                10.0 + 12.0 * i as f64,
                0.0,
                sim_core::DriverModel::balanced(),
                sim_core::rng::driver_rng(&race, VehicleId(i)),
            )
            .unwrap();
        assert_eq!(profile_bits(w.racing_line_of(id).unwrap()), expect);
    }
}

#[test]
fn mixed_field_drivers_use_their_own_spec_line() {
    let mut w = world();
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    let race = Rng::from_seed(1);
    let mut seen: Vec<Vec<u64>> = Vec::new();
    for i in 0..8 {
        let id = w
            .spawn_with_driver(
                mixed_field_params(i),
                10.0 + 12.0 * i as f64,
                0.0,
                sim_core::DriverModel::balanced(),
                sim_core::rng::driver_rng(&race, VehicleId(i)),
            )
            .unwrap();
        let bits = profile_bits(w.racing_line_of(id).unwrap());
        if i < VARIANT_COUNT {
            assert!(
                !seen.contains(&bits),
                "variant {i} must have its own profile"
            );
            seen.push(bits);
        } else {
            assert_eq!(
                bits,
                seen[i % VARIANT_COUNT],
                "car {i} reuses its spec line"
            );
        }
    }
    // Car 0 (spec A) keeps the default line.
    assert_eq!(
        profile_bits(w.racing_line_of(VehicleId(0)).unwrap()),
        profile_bits(w.racing_line().unwrap())
    );
}

#[test]
fn spawn_without_any_line_still_errors() {
    let mut w = world();
    let race = Rng::from_seed(1);
    let r = w.spawn_with_driver(
        variant_params(1),
        10.0,
        0.0,
        sim_core::DriverModel::balanced(),
        sim_core::rng::driver_rng(&race, VehicleId(0)),
    );
    assert!(matches!(r, Err(sim_core::WorldError::NoRacingLine)));
}
