//! Bakes the time-optimal reference lines (`docs/overtaking-v3-s3.md`) into
//! `crates/sim-core/src/baked_lines.rs`, and measures S3's rows.
//!
//! `cargo test --release -p sim-core --test bake_lines -- --ignored --nocapture bake`

use sim_core::{spec_hash, track_hash, DriverModel, RacingLine, VehicleId, World};
use sim_line::{SpeedProfile, Trajectory};
use sim_math::Rng;
use sim_track::{load_track, Track};
use std::path::PathBuf;

/// 25 m knots were measured (2026-11-26) and give lines the car does not follow (7-9 m off).
const KNOTS: [f64; 1] = [40.0];
const WEIGHTS: [f64; 3] = [0.003, 0.01, 0.02];
const PACES: [f64; 3] = [0.4, 0.65, 0.9];
/// The grid straight keeps the reference line: 180 m before the line to 20 m after it.
const GRID_BEFORE_M: f64 = 180.0;
const GRID_AFTER_M: f64 = 20.0;

fn track() -> Track {
    load_track(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/tracks/aoyama_ring.track.json"))
        .expect("Aoyama loads")
}

fn params(k: usize) -> sim_vehicle::VehicleParams {
    let mut p = sim_core::variants::variant_params(k);
    p.tyre.combined_slip = sim_vehicle::CombinedSlip::Similarity;
    p
}

fn model(pace: f64) -> DriverModel {
    DriverModel {
        pace,
        braking_skill: 1.0,
        cornering_skill: 1.0,
        error_rate: 0.0,
        aggression: 1.0,
        overtaking_skill: 1.0,
        risk_tolerance: 0.5,
        ..DriverModel::balanced()
    }
}

/// Profile lap time along `tr` plus `lam` times the curvature-rate cost (the S0 experiment).
fn cost(tr: &Trajectory, sp: &SpeedProfile, track: &Track, lam: f64) -> f64 {
    let l = track.length();
    let (mut t, mut dk, mut s) = (0.0, 0.0, 0.0);
    while s < l {
        let k = track.frame_at(s).curvature;
        let x = tr.t_at(s);
        let ds = (1.0 - k * x) / tr.heading_offset_at(s).cos();
        let v = sp.v_at(s);
        t += ds / sp.v_at(track.wrap_s(s + 0.5));
        let d = (tr.curvature_at(track.wrap_s(s + 2.0)) - tr.curvature_at(track.wrap_s(s - 2.0))) / 4.0 * v * v * v;
        dk += (d.abs() - 25.0).max(0.0) * ds / v;
        s += 1.0;
    }
    t + lam * dk
}

fn optimise(track: &Track, k: usize, knot: f64, lam: f64) -> Vec<f64> {
    let p = params(k);
    let l = track.length();
    let n = (l / knot) as usize;
    let frozen = |j: usize| {
        let s = j as f64 * l / n as f64;
        s >= l - GRID_BEFORE_M || s <= GRID_AFTER_M
    };
    let mut off = vec![0.0f64; n];
    let eval = |o: &[f64]| {
        let line = RacingLine::with_offsets(track, &p, RacingLine::DEFAULT_STEP_M, o);
        cost(line.trajectory(), line.speed_profile(), track, lam)
    };
    let mut best = eval(&off);
    for pass in 0..9 {
        let h = [0.8, 0.8, 0.4, 0.4, 0.4, 0.2, 0.2, 0.1, 0.1][pass];
        for j in 0..n {
            if frozen(j) {
                continue;
            }
            for sgn in [1.0, -1.0] {
                let old = off[j];
                off[j] = old + sgn * h;
                let e = eval(&off);
                if e < best - 1e-5 {
                    best = e;
                    break;
                }
                off[j] = old;
            }
        }
    }
    off
}

/// The third lap alone from a standing start with the S1 tyre and the S2 law: lap time, the largest
/// distance from the line and the ticks outside the limits.
fn driven(track: &Track, k: usize, line: RacingLine, pace: f64) -> (f64, f64, usize) {
    let _ = track;
    let mut w = World::new(self::track());
    w.set_corner_mistakes_enabled(false);
    w.set_flat_out_straights_enabled(true);
    w.set_similarity_tyre_enabled(true);
    w.set_line_tracking_enabled(true);
    w.attach_racing_line(line);
    let race = Rng::from_seed(0x0E20_5000);
    let s = w.track().wrap_s(w.track().start_finish_s() - 52.0);
    let t = w.racing_line().unwrap().trajectory().t_at(s);
    w.spawn_with_driver(sim_core::variants::variant_params(k), s, t, model(pace), sim_core::rng::driver_rng(&race, VehicleId(0)))
        .expect("spawn");
    let (mut start, mut dev, mut out) = (None, 0.0f64, 0usize);
    for tick in 0..60 * 500u64 {
        w.step_sim_tick();
        let e = &w.vehicles()[0];
        if e.laps_completed == 3 {
            start.get_or_insert(tick);
            let tr = w.racing_line().unwrap().trajectory();
            dev = dev.max((e.coord.t - tr.t_at(e.coord.s)).abs());
            out += usize::from(!w.track().is_within_limits(e.coord));
        }
        if e.laps_completed == 4 {
            return ((tick - start.unwrap()) as f64 / 60.0, dev, out);
        }
    }
    (f64::NAN, dev, out)
}

#[test]
#[ignore = "S3 bake tool: writes crates/sim-core/src/baked_lines.rs"]
fn bake() {
    let track = track();
    let th = track_hash(&track);
    let specs = sim_core::variants::VARIANT_COUNT;
    let mut out = String::new();
    for k in 0..specs {
        let base: Vec<(f64, f64, usize)> = PACES.iter().map(|&p| driven(&track, k, RacingLine::generate(&track, &params(k), RacingLine::DEFAULT_STEP_M), p)).collect();
        let configs: Vec<(f64, f64)> = KNOTS.iter().flat_map(|&a| WEIGHTS.iter().map(move |&b| (a, b))).collect();
        let res: Vec<(f64, f64, Vec<f64>, Vec<(f64, f64, usize)>)> = std::thread::scope(|sc| {
            let h: Vec<_> = configs
                .iter()
                .map(|&(knot, lam)| {
                    let track = &track;
                    sc.spawn(move || {
                        let off = optimise(track, k, knot, lam);
                        let r = PACES.iter().map(|&p| driven(track, k, RacingLine::with_offsets(track, &params(k), RacingLine::DEFAULT_STEP_M, &off), p)).collect();
                        (knot, lam, off, r)
                    })
                })
                .collect();
            h.into_iter().map(|x| x.join().unwrap()).collect()
        });
        let mean = |r: &[(f64, f64, usize)]| r.iter().map(|x| x.0).sum::<f64>() / r.len() as f64;
        println!("BAKE spec {k} {}: min-curvature laps {:?}", params(k).name, base);
        for r in &res {
            println!("  knot {} weight {}: laps {:?} mean {:.3}", r.0, r.1, r.3, mean(&r.3));
        }
        // The fastest config the car follows (row 5: within 1.3 m, no excursion); when none does, the one
        // it follows best (row 5 then fails and is reported).
        let clean: Vec<_> = res.iter().filter(|r| r.3.iter().all(|x| x.2 == 0 && x.0.is_finite())).collect();
        let dev = |r: &[(f64, f64, usize)]| r.iter().map(|x| x.1).fold(0.0, f64::max);
        let best = clean
            .iter()
            .filter(|r| dev(&r.3) <= 1.3)
            .min_by(|a, b| mean(&a.3).total_cmp(&mean(&b.3)))
            .or_else(|| clean.iter().min_by(|a, b| dev(&a.3).total_cmp(&dev(&b.3))))
            .expect("a config without excursions");
        println!("  chosen knot {} weight {} mean {:.3} (min-curvature {:.3}) largest distance {:.2}", best.0, best.1, mean(&best.3), mean(&base), dev(&best.3));
        out += &format!(
            "    // {}: knot {} m, weight {}, driven mean {:.3} s (min-curvature {:.3} s)\n    BakedLine {{\n        track: {th:#018x},\n        spec: {:#018x},\n        offsets: &[{}],\n    }},\n",
            params(k).name,
            best.0,
            best.1,
            mean(&best.3),
            mean(&base),
            spec_hash(&params(k)),
            best.2.iter().map(|x| format!("{x:?}")).collect::<Vec<_>>().join(", ")
        );
    }
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/baked_lines.rs");
    let src = std::fs::read_to_string(&path).unwrap();
    let head = &src[..src.find("pub(crate) const LINES").unwrap()];
    std::fs::write(&path, format!("{head}pub(crate) const LINES: &[BakedLine] = &[\n{out}];\n")).unwrap();
}
