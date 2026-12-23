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

/// Overtaking step 0 (report only): each spec's planned time per stretch of track, from its
/// speed profile (`∫ ds / v`), and where on the lap the specs gain on one another.
#[test]
#[ignore = "probe: per-stretch planned times of the four specs (report only)"]
fn probe_spec_stretch_times() {
    let mut w = world();
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    // `SPEC_FILES` (comma separated spec paths): those specs instead of A-D, against the first.
    let params: Vec<sim_core::VehicleParams> = match std::env::var("SPEC_FILES") {
        Ok(v) => v
            .split(',')
            .map(|f| {
                sim_core::VehicleParams::from_json_str(&std::fs::read_to_string(f).unwrap())
                    .unwrap()
            })
            .collect(),
        Err(_) => (0..VARIANT_COUNT).map(mixed_field_params).collect(),
    };
    let lines: Vec<RacingLine> = params
        .iter()
        .map(|p| RacingLine::generate(w.track(), p, RacingLine::DEFAULT_STEP_M))
        .collect();
    let length = w.track().length();
    let ds = 1.0;
    let n = (length / ds) as usize;
    // Stretches: runs of the same kind (straight |kappa| < 2e-3, else corner), at least 60 m.
    let traj = w.racing_line().unwrap().trajectory();
    let kind = |s: f64| traj.curvature_at(s).abs() < 2e-3;
    let mut stretches: Vec<(f64, f64, bool)> = Vec::new();
    let mut start = 0.0;
    for k in 1..=n {
        let s = k as f64 * ds;
        if k == n || kind(s) != kind(start) {
            if s - start >= 60.0 || stretches.is_empty() {
                stretches.push((start, s, kind(start)));
            } else {
                stretches.last_mut().unwrap().1 = s;
            }
            start = s;
        }
    }
    let k = lines.len();
    let mut totals = vec![0.0f64; k];
    println!("stretch s0-s1 kind | time per spec [s] | vmin/vmax first | each minus first [s]");
    for &(s0, s1, straight) in &stretches {
        let mut t = vec![0.0f64; k];
        let (mut vmin, mut vmax) = (f64::INFINITY, 0.0f64);
        for (j, line) in lines.iter().enumerate() {
            let p = line.speed_profile();
            let mut s = s0;
            while s < s1 {
                let v = p.v_at(s + 0.5 * ds).max(1.0);
                t[j] += ds / v;
                if j == 0 {
                    vmin = vmin.min(v);
                    vmax = vmax.max(v);
                }
                s += ds;
            }
            totals[j] += t[j];
        }
        let times: Vec<String> = t.iter().map(|x| format!("{x:.3}")).collect();
        let diffs: Vec<String> = t
            .iter()
            .skip(1)
            .map(|x| format!("{:+.3}", x - t[0]))
            .collect();
        println!(
            "{s0:.0}-{s1:.0} {} | {} | {vmin:.1}/{vmax:.1} | {}",
            if straight { "straight" } else { "corner" },
            times.join(" "),
            diffs.join(" ")
        );
    }
    for j in 0..k {
        println!(
            "total {}: {:.3} s (vs first {:+.3})",
            params[j].name,
            totals[j],
            totals[j] - totals[0]
        );
    }
}
