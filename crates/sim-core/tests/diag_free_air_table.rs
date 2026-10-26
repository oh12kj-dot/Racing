//! Diagnostic (read-only, ignored): the free-air table of `docs/phase-5-car-variation-results.md`
//! section 2, reproduced for `docs/controller-throttle-law-results.md`. For each spec A..D and
//! pace 0/1: one car alone on Aoyama from rest 5 m before the start/finish line, run to the 4th
//! crossing; best lap of the 3 crossing-to-crossing laps; peak speed on the longest straight
//! (continuous |kappa| < 5e-4), fraction of ticks with throttle >= 0.99 on all such straight
//! ticks of the 3 timed laps, and the minimum speed within s 3310 +-100 m (hairpin) on the best
//! lap. No behaviour is changed.
//!
//! Run: `cargo test --release -p sim-core --test diag_free_air_table -- --ignored --nocapture`

use sim_core::{DriverModel, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_track::load_track;
use std::path::PathBuf;

const SEED: u64 = 0x5100_0002;
const KAPPA_STRAIGHT: f64 = 5e-4;

fn model(pace: f64) -> DriverModel {
    let (aggr, ot) = if pace < 0.5 { (0.5, 0.5) } else { (1.0, 1.0) };
    DriverModel {
        pace,
        braking_skill: 1.0,
        cornering_skill: 1.0,
        error_rate: 0.0,
        aggression: aggr,
        overtaking_skill: ot,
        ..DriverModel::balanced()
    }
}

fn track() -> sim_track::Track {
    load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads")
}

struct Lap {
    time: f64,
    ticks: Vec<(f64, f64, f64)>, // (s wrapped, v, throttle)
}

fn run(variant: usize, pace: f64) -> Vec<Lap> {
    let p = sim_core::variants::variant_params(variant);
    let mut world = World::new(track());
    world.attach_racing_line(RacingLine::generate(
        world.track(),
        &p,
        RacingLine::DEFAULT_STEP_M,
    ));
    let sf = world.track().start_finish_s();
    let len = world.track().length();
    let s0 = world.track().wrap_s(sf - 5.0);
    let t0 = world.racing_line().unwrap().trajectory().t_at(s0);
    let race = Rng::from_seed(SEED);
    world
        .spawn_with_driver(
            p,
            s0,
            t0,
            model(pace),
            sim_core::rng::driver_rng(&race, VehicleId(0)),
        )
        .expect("spawn");
    let none: Vec<Option<sim_core::ControlInput>> = vec![None];
    let mut unw = -5.0_f64;
    let mut prev = world.vehicles()[0].coord.s;
    let mut next_cross = 0u32; // crossing k happens when unw >= k*len
    let mut cross_tick: Vec<u64> = Vec::new();
    let mut laps: Vec<Lap> = Vec::new();
    let mut cur: Vec<(f64, f64, f64)> = Vec::new();
    loop {
        world.step_sim_tick_with_overrides(&none);
        let e = &world.vehicles()[0];
        unw += world.track().signed_delta_s(prev, e.coord.s);
        prev = e.coord.s;
        let v = e.vehicle.state().forward_speed();
        let thr = world
            .driver(VehicleId(0))
            .expect("driver")
            .last_input()
            .throttle;
        cur.push((e.coord.s, v, thr));
        if unw >= f64::from(next_cross) * len {
            cross_tick.push(world.sim_tick());
            if cross_tick.len() >= 2 {
                let dt = (cross_tick[cross_tick.len() - 1] - cross_tick[cross_tick.len() - 2])
                    as f64
                    / 60.0;
                laps.push(Lap {
                    time: dt,
                    ticks: std::mem::take(&mut cur),
                });
            } else {
                cur.clear();
            }
            next_cross += 1;
            if cross_tick.len() == 4 {
                break;
            }
        }
        assert!(world.sim_tick() < 60 * 900, "did not finish 4 crossings");
    }
    laps
}

#[test]
#[ignore = "diagnostic: prints the free-air table"]
fn free_air_table() {
    let tr = track();
    let len = tr.length();
    // Straight mask at 1 m resolution.
    let n = len.ceil() as usize + 1;
    let straight: Vec<bool> = (0..n)
        .map(|k| tr.frame_at(k as f64).curvature.abs() < KAPPA_STRAIGHT)
        .collect();
    let is_straight = |s: f64| straight[(tr.wrap_s(s)).floor() as usize % n];
    // Longest continuous straight (no wrap across s=0 handling: scan twice around).
    let (mut best_len, mut best_start, mut run_len, mut run_start) =
        (0usize, 0usize, 0usize, 0usize);
    for k in 0..2 * n {
        if straight[k % n] {
            if run_len == 0 {
                run_start = k;
            }
            run_len += 1;
            if run_len > best_len && run_len <= n {
                best_len = run_len;
                best_start = run_start;
            }
        } else {
            run_len = 0;
        }
    }
    let (ls0, ls1) = (
        best_start as f64 % len,
        (best_start + best_len) as f64 % len,
    );
    println!("longest straight: s {ls0:.0} .. {ls1:.0} ({best_len} m)");
    let in_longest = |s: f64| {
        let rel = (tr.wrap_s(s) - ls0).rem_euclid(len);
        rel <= best_len as f64
    };
    println!("spec pace best_lap[s] straight_peak[m/s] thr>=.99(straight) hairpin_min[m/s] laps");
    for variant in 0..4 {
        for pace in [0.0, 1.0] {
            let laps = run(variant, pace);
            let (bi, best) = laps
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.time.partial_cmp(&b.1.time).unwrap())
                .unwrap();
            let peak = best
                .ticks
                .iter()
                .filter(|t| in_longest(t.0))
                .map(|t| t.1)
                .fold(0.0_f64, f64::max);
            let hairpin = best
                .ticks
                .iter()
                .filter(|t| (t.0 - 3310.0).abs() <= 100.0)
                .map(|t| t.1)
                .fold(f64::INFINITY, f64::min);
            let (mut ns, mut nf) = (0u64, 0u64);
            for l in &laps {
                for t in &l.ticks {
                    if is_straight(t.0) {
                        ns += 1;
                        if t.2 >= 0.99 {
                            nf += 1;
                        }
                    }
                }
            }
            println!(
                "{} {} {:.3} {:.2} {:.3} {:.2} [{}] (best #{bi})",
                ["A", "B", "C", "D"][variant],
                pace,
                best.time,
                peak,
                nf as f64 / ns as f64,
                hairpin,
                laps.iter()
                    .map(|l| format!("{:.3}", l.time))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
        }
    }
}
