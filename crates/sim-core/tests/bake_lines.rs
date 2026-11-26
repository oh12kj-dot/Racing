//! Bakes the time-optimal reference lines (`docs/overtaking-v3-s3.md`) into
//! `crates/sim-core/src/baked_lines.rs`, and measures S3's rows.
//!
//! `cargo test --release -p sim-core --test bake_lines -- --ignored --nocapture bake`

use sim_core::{spec_hash, track_hash, DriverModel, LocalOffsets, RacingLine, VehicleId, World};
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
        let line = RacingLine::with_offsets(track, &p, RacingLine::DEFAULT_STEP_M, o, &[]);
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
                        let r = PACES.iter().map(|&p| driven(track, k, RacingLine::with_offsets(track, &params(k), RacingLine::DEFAULT_STEP_M, &off, &[]), p)).collect();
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

/// The polish windows (S3 polish): knots from `.0` to `.1`, driven time from `.2` to `.3` [m].
const ZONES: [(f64, f64, f64, f64); 4] = [
    (950.0, 1180.0, 900.0, 1250.0),
    (1190.0, 1650.0, 1190.0, 1840.0),
    (1650.0, 2120.0, 1580.0, 2240.0),
    (2970.0, 3530.0, 2960.0, 3630.0),
];
const LOCAL_STEP_M: f64 = 10.0;

/// Driven time through a zone, the car placed rolling 400 m before `from`: `(time, largest distance
/// from the line between `from` and `to`, ticks off the track)`.
fn zone_time(k: usize, line: RacingLine, pace: f64, from: f64, to: f64) -> (f64, f64, usize) {
    let mut w = World::new(track());
    w.set_corner_mistakes_enabled(false);
    w.set_flat_out_straights_enabled(true);
    w.set_similarity_tyre_enabled(true);
    w.set_line_tracking_enabled(true);
    let s0 = from - 400.0;
    let (t0, v0) = (line.trajectory().t_at(s0), line.speed_profile().v_at(s0) * 0.95);
    w.attach_racing_line(line);
    let race = Rng::from_seed(0x0E20_5000);
    w.spawn_with_driver_rolling(sim_core::variants::variant_params(k), s0, t0, model(pace), sim_core::rng::driver_rng(&race, VehicleId(0)), v0)
        .expect("spawn");
    let (mut ta, mut dev, mut out) = (None, 0.0f64, 0usize);
    for tick in 0..60 * 60u64 {
        w.step_sim_tick();
        let e = &w.vehicles()[0];
        let s = e.coord.s;
        if s >= from && s <= to {
            ta.get_or_insert(tick);
            let tr = w.racing_line().unwrap().trajectory();
            dev = dev.max((e.coord.t - tr.t_at(s)).abs());
            out += usize::from(!w.track().is_within_limits(e.coord));
        }
        if s > to && ta.is_some() {
            return ((tick - ta.unwrap()) as f64 / 60.0, dev, out);
        }
    }
    (f64::INFINITY, dev, out)
}

#[test]
#[ignore = "S3 polish tool: rewrites the local offsets in crates/sim-core/src/baked_lines.rs"]
fn polish() {
    let track = track();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/baked_lines.rs");
    let mut src = std::fs::read_to_string(&path).unwrap();
    // the global offsets of each spec, in file order
    let globals: Vec<Vec<f64>> = src
        .match_indices("offsets: &[")
        .map(|(i, m)| {
            let body = &src[i + m.len()..];
            body[..body.find(']').unwrap()].split(',').map(|x| x.trim().parse().unwrap()).collect()
        })
        .collect();
    assert_eq!(globals.len(), sim_core::variants::VARIANT_COUNT);
    let mut locals_src = Vec::new();
    for k in 0..sim_core::variants::VARIANT_COUNT {
        let p = params(k);
        let g = &globals[k];
        let mut zones: Vec<Vec<f64>> = ZONES.iter().map(|z| vec![0.0; ((z.1 - z.0) / LOCAL_STEP_M) as usize + 1]).collect();
        let build = |zs: &[Vec<f64>]| {
            let l: Vec<LocalOffsets<'_>> = ZONES.iter().zip(zs).map(|(z, kn)| LocalOffsets { start: z.0, step: LOCAL_STEP_M, knots: kn }).collect();
            RacingLine::with_offsets(&track, &p, RacingLine::DEFAULT_STEP_M, g, &l)
        };
        for zi in 0..ZONES.len() {
            let z = ZONES[zi];
            let eval = |zs: &[Vec<f64>]| -> Option<f64> {
                let r: Vec<(f64, f64, usize)> = std::thread::scope(|sc| {
                    let h: Vec<_> = PACES.iter().map(|&pace| { let line = build(zs); sc.spawn(move || zone_time(k, line, pace, z.2, z.3)) }).collect();
                    h.into_iter().map(|x| x.join().unwrap()).collect()
                });
                if r.iter().any(|x| x.2 > 0 || x.1 > 1.2 || !x.0.is_finite()) {
                    return None;
                }
                Some(r.iter().map(|x| x.0).sum::<f64>() / r.len() as f64)
            };
            let start = eval(&zones);
            let mut best = start.unwrap_or(f64::INFINITY);
            let first = best;
            for block in [7usize, 3, 1] {
                for h in [0.4, 0.2, 0.1] {
                    let n = zones[zi].len();
                    for j in 0..n.saturating_sub(block - 1) {
                        for sgn in [1.0, -1.0] {
                            let old = zones[zi].clone();
                            for x in &mut zones[zi][j..j + block] {
                                *x += sgn * h;
                            }
                            match eval(&zones) {
                                Some(e) if e < best - 1e-6 => {
                                    best = e;
                                    break;
                                }
                                _ => zones[zi] = old,
                            }
                        }
                    }
                }
            }
            println!("POLISH spec {k} zone {zi}: driven {first:.3} -> {best:.3} s (start ok {})", start.is_some());
        }
        locals_src.push(
            ZONES
                .iter()
                .zip(&zones)
                .map(|(z, kn)| format!("({:?}, {LOCAL_STEP_M:?}, &[{}])", z.0, kn.iter().map(|x| format!("{x:?}")).collect::<Vec<_>>().join(", ")))
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    // drop the previous polish
    while let Some(i) = src.find("local: &[(") {
        let end = i + src[i..].find("])],").unwrap() + "])],".len();
        src.replace_range(i..end, "local: &[],");
    }
    let mut it = locals_src.into_iter();
    while let Some(i) = src.find("local: &[],") {
        src.replace_range(i..i + "local: &[],".len(), &format!("local: &[{}],", it.next().unwrap()));
    }
    std::fs::write(&path, src).unwrap();
}

/// S3 rows 3 and 5 on the baked lines: driven laps against the minimum-curvature line, the largest
/// distance from the line, excursions.
#[test]
#[ignore = "S3 rows 3 and 5"]
fn report() {
    let track = track();
    for k in 0..sim_core::variants::VARIANT_COUNT {
        let r: Vec<_> = PACES.iter().map(|&p| driven(&track, k, RacingLine::generate_optimal(&track, &params(k), RacingLine::DEFAULT_STEP_M).unwrap(), p)).collect();
        let b: Vec<_> = PACES.iter().map(|&p| driven(&track, k, RacingLine::generate(&track, &params(k), RacingLine::DEFAULT_STEP_M), p)).collect();
        println!("S3REPORT spec {k}: optimal {:?} | min-curvature {:?}", r.iter().map(|x| (format!("{:.2}", x.0), format!("{:.2}", x.1), x.2)).collect::<Vec<_>>(), b.iter().map(|x| format!("{:.2}", x.0)).collect::<Vec<_>>());
    }
}
