//! Phase 6A-2: `ProfileFamily`（docs/phase-6-tyres-fuel.md §3.5）の U10。

use std::path::PathBuf;
use std::time::Instant;

use sim_line::{
    default_grip_grid, default_mass_grid, Corridor, PerformanceEnvelope, ProfileFamily,
    SpeedProfile, Trajectory,
};
use sim_track::{load_track, Track};
use sim_vehicle::VehicleParams;

const STEP_M: f64 = 2.0;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn track() -> Track {
    load_track(root().join("assets/tracks/aoyama_ring.track.json")).expect("track loads")
}

fn params(name: &str) -> VehicleParams {
    let s = std::fs::read_to_string(root().join(format!("assets/vehicles/{name}.spec.json")))
        .expect("spec readable");
    VehicleParams::from_json_str(&s).expect("spec valid")
}

fn build(name: &str, tr: &Track) -> (Trajectory, PerformanceEnvelope, ProfileFamily) {
    let p = params(name);
    let c = Corridor::from_track(tr, STEP_M, 1.03, 0.15);
    let traj = Trajectory::reference(&c, tr, STEP_M);
    let env = PerformanceEnvelope::from_params(&p);
    let fam = ProfileFamily::generate(
        &traj,
        tr,
        &env,
        STEP_M,
        &default_grip_grid(),
        &default_mass_grid(p.mass.total_kg, p.fuel.capacity_kg),
    );
    (traj, env, fam)
}

#[test]
fn u10_grid_construction() {
    let g = default_grip_grid();
    assert_eq!(g.len(), 21);
    assert_eq!(g[0], 0.60);
    assert_eq!(g[20], 1.0);
    assert!(g.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn u10_reference_node_bitwise_and_monotone() {
    let tr = track();
    let (traj, env, fam) = build("gt_proto_a", &tr);
    let reference = SpeedProfile::generate(&traj, &tr, &env, STEP_M);
    let ig = fam.grips().len() - 1;
    let len = tr.length();
    let ms = fam.masses().to_vec();
    let mut s = 0.0;
    let mut k = 0u32;
    while s < len {
        // 基準節点はビット一致。
        assert_eq!(
            fam.v_at(s, 1.0, ms[0]).to_bits(),
            reference.v_at(s).to_bits(),
            "s={s}"
        );
        assert_eq!(
            fam.node(ig, 0).v_at(s).to_bits(),
            reference.v_at(s).to_bits()
        );
        // g・m を格子外・格子間で掃引し単調性と v_family <= v_ref を確認。
        let gs = [0.5, 0.60, 0.63, 0.7, 0.81, 0.9, 0.97, 1.0, 1.3];
        let mm = [
            ms[0] - 50.0,
            ms[0],
            ms[0] + 20.0,
            ms[1],
            ms[1] + 33.0,
            ms[2],
            ms[2] + 50.0,
        ];
        let vr = reference.v_at(s);
        for (i, &m) in mm.iter().enumerate() {
            for (j, &g) in gs.iter().enumerate() {
                let v = fam.v_at(s, g, m);
                assert!(v <= vr + 1e-9, "v_family>v_ref s={s} g={g} m={m}");
                if j > 0 {
                    assert!(
                        v >= fam.v_at(s, gs[j - 1], m) - 1e-9,
                        "not monotone in g s={s}"
                    );
                }
                if i > 0 {
                    assert!(
                        v <= fam.v_at(s, g, mm[i - 1]) + 1e-9,
                        "not monotone in m s={s}"
                    );
                }
            }
        }
        k += 1;
        s += 7.3;
    }
    assert!(k > 100);
    // 負のテスト: 最低グリップは実際に基準より遅い（族が定数でない）。
    let slower = (0..200).any(|i| {
        let s = i as f64 * len / 200.0;
        fam.v_at(s, 0.6, ms[2]) < reference.v_at(s) - 1.0
    });
    assert!(slower);
}

// Wall-clock budget (audit A1-1-04): kept out of the default run, where parallel load and slow
// machines make it flaky. Run with `cargo test --release -- --ignored`.
#[test]
#[ignore = "wall-clock budget; run alone with --ignored"]
fn u10_generation_time_four_specs() {
    let tr = track();
    let t0 = Instant::now();
    for name in ["gt_proto_a", "gt_proto_b", "gt_proto_c", "gt_proto_d"] {
        let _ = build(name, &tr);
    }
    let dt = t0.elapsed().as_secs_f64();
    eprintln!("ProfileFamily generation, 4 specs x 63 profiles: {dt:.3} s");
    if !cfg!(debug_assertions) {
        assert!(dt <= 2.0, "generation {dt:.3} s exceeds 2 s budget");
    }
}
