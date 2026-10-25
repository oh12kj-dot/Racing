//! Synthetic check of `Track::world_to_track` convergence at the hairpin (s ~ 3340 m):
//! points `track_to_world(s0, t)` for inner (t>0) and outer (t<0) offsets. Compares the
//! production fixed-point update (`s -= g`) with a damped Newton variant (`s -= g/(1-k*t)`)
//! reimplemented here. Read-only diagnostic.
//! Run: `cargo test --release -p sim-core --test diag_projection_synth -- --ignored --nocapture`.

use sim_core::Track;
use sim_math::Vec3;
use sim_track::{load_track, TrackCoord};
use std::path::PathBuf;

fn g_at(track: &Track, s: f64, p: Vec3) -> f64 {
    let f = track.frame_at(s);
    (f.position - p).dot(f.tangent)
}

fn run_fixed(track: &Track, mut s: f64, p: Vec3, n: usize) -> Vec<f64> {
    let mut v = Vec::new();
    for _ in 0..n {
        let g = g_at(track, s, p);
        v.push(g);
        s = track.wrap_s(s + (-g).clamp(-4.0, 4.0));
    }
    v.push(g_at(track, s, p));
    v
}

fn run_newton(track: &Track, mut s: f64, p: Vec3, n: usize) -> Vec<f64> {
    let mut v = Vec::new();
    for _ in 0..n {
        let f = track.frame_at(s);
        let g = (f.position - p).dot(f.tangent);
        v.push(g);
        let t = (p - f.position).dot(f.lateral);
        let gp = (1.0 - f.curvature * t).max(0.25);
        s = track.wrap_s(s + (-g / gp).clamp(-4.0, 4.0));
    }
    v.push(g_at(track, s, p));
    v
}

#[test]
#[ignore]
fn diag_projection_synth() {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .unwrap();
    let s0 = 3340.0;
    println!("kappa({s0}) = {:.4}", track.frame_at(s0).curvature);
    for &t in &[
        2.0, 4.0, 6.0, 8.0, 12.0, -7.0, -20.0, -31.0, -37.0, -60.0, -100.0,
    ] {
        let p = track.track_to_world(TrackCoord::new(s0, t));
        // production path: hint = s0 - 0.5 (previous tick), 8 corrections after closest_s
        let c = track.world_to_track(p, Some(s0 - 0.5));
        let g = g_at(&track, c.s, p);
        let fixed = run_fixed(&track, s0 - 0.5, p, 8);
        let newton = run_newton(&track, s0 - 0.5, p, 8);
        println!(
            "t={t:7.1} kt={:6.2} world_to_track -> s={:.4} (err {:+.4}) t={:.3} |g|={:.2e} | fixed(from hint) g-seq {:?} | newton g-seq {:?}",
            track.frame_at(s0).curvature * t,
            c.s,
            c.s - s0,
            c.t,
            g.abs(),
            fixed.iter().map(|x| format!("{x:.1e}")).collect::<Vec<_>>(),
            newton.iter().map(|x| format!("{x:.1e}")).collect::<Vec<_>>()
        );
    }
}
