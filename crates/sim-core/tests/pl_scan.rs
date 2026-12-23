//! Scratch (2026-12-06): where the "power-limited" test (curvature < 0.002 and the reference profile
//! not falling over the next 5 m) fails on the straights before T2, T3 and the hairpin.
use sim_core::{RacingLine, World};
use sim_track::load_track;
use std::path::PathBuf;

#[test]
#[ignore = "scratch"]
fn pl_scan() {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .unwrap();
    let mut w = World::new(track);
    w.enable_overtaking_foundation();
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    let line = w.racing_line().unwrap();
    let (tr, pr) = (line.trajectory(), line.speed_profile());
    for (a, b) in [(850.0, 1390.0), (1500.0, 1800.0), (2700.0, 3170.0)] {
        let mut s = a;
        let mut runs: Vec<(f64, f64, &str)> = Vec::new();
        while s < b {
            let k = tr.curvature_at(s).abs();
            let dec = pr.v_at(s + 5.0) < pr.v_at(s) - 1e-6;
            let why = if k >= 0.002 {
                "kappa"
            } else if dec {
                "falling"
            } else {
                "ok"
            };
            match runs.last_mut() {
                Some(r) if r.2 == why => r.1 = s,
                _ => runs.push((s, s, why)),
            }
            s += 1.0;
        }
        for r in runs.iter().filter(|r| r.2 != "ok") {
            println!(
                "PL {:.0}-{:.0} {} (v {:.1}, kappa max here {:.4})",
                r.0,
                r.1,
                r.2,
                pr.v_at(r.0),
                (0..=((r.1 - r.0) as usize))
                    .map(|i| tr.curvature_at(r.0 + i as f64).abs())
                    .fold(0.0, f64::max)
            );
        }
    }
}
