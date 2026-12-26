//! Contract F1 (`SETUP_APEX_END`): the drop of a braking zone is measured to its apex, so a small rise
//! in the baked speed profile inside a zone (Aoyama T3, s 1855..1865 after the 2026-12-10 rebake) does
//! not make a heavy zone light. Regression for "T3 never sets up an attack".

use sim_core::{RacingLine, World};
use sim_driver::{heavy_braking_zones, heavy_measure_end};
use sim_track::load_track;
use std::path::PathBuf;

const HEAVY_DROP: f64 = 25.0;

fn world() -> World {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads");
    let mut w = World::new(track);
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    w
}

/// The end of the falling run that starts at `start` (the set-up's own zone end), and the drop to it.
fn run_end_drop(w: &World, start: f64) -> (f64, f64) {
    let p = w.racing_line().unwrap().speed_profile();
    let t = w.track();
    let falls = |x: f64| p.v_at(t.wrap_s(x + 5.0)) < p.v_at(t.wrap_s(x)) - 1.0e-6;
    let mut e = 5.0;
    while e < 1200.0 && falls(start + e) {
        e += 5.0;
    }
    let v_in = p.v_at(t.wrap_s(start));
    let v_min = (0..=(e / 5.0) as usize)
        .map(|k| p.v_at(t.wrap_s(start + 5.0 * k as f64)))
        .fold(v_in, f64::min);
    (e, v_in - v_min)
}

fn apex_drop(w: &World, start: f64, d1: f64) -> f64 {
    let p = w.racing_line().unwrap().speed_profile();
    let t = w.track();
    let end = heavy_measure_end(t, p, t.wrap_s(start - 100.0), 100.0, d1);
    let v_in = p.v_at(t.wrap_s(start));
    let n = ((end - 100.0) / 5.0) as usize;
    let v_min = (0..=n)
        .map(|k| p.v_at(t.wrap_s(start + 5.0 * k as f64)))
        .fold(v_in, f64::min);
    v_in - v_min
}

#[test]
fn heavy_zone_drop_to_apex_is_never_smaller_and_never_passes_the_apex() {
    let w = world();
    let (t, p) = (w.track(), w.racing_line().unwrap().speed_profile());
    for z in heavy_braking_zones(t, p) {
        let (d1, run_drop) = run_end_drop(&w, z.start);
        assert!(
            apex_drop(&w, z.start, d1) >= run_drop - 1e-9,
            "zone at {}",
            z.start
        );
        // The measured range reaches the zone's apex, not the next corner's.
        let end = heavy_measure_end(t, p, t.wrap_s(z.start - 100.0), 100.0, d1 + 100.0);
        let apex_off = 100.0 + t.signed_delta_s(z.start, z.apex).rem_euclid(t.length());
        assert!(
            end <= apex_off.max(d1 + 100.0) + 1e-9,
            "zone at {} extends past its apex",
            z.start
        );
    }
}

#[test]
fn every_heavy_zone_is_heavy_for_the_setup_with_f1() {
    // The apex-based definition (dive limits) and the set-up's measured drop with F1 agree on every
    // zone. The T3 rise that cut the run in the placed-race harness (22.8 < 25; recorded at the time
    // in `gf/dbg_head.txt`, a local output never committed) depends on the harness's own line and is
    // pinned by the F1 rows (then `gf/f1_T3.stdout`, also never committed), not here.
    let w = world();
    let (t, p) = (w.track(), w.racing_line().unwrap().speed_profile());
    for z in heavy_braking_zones(t, p) {
        let (d1, _) = run_end_drop(&w, z.start);
        assert!(
            apex_drop(&w, z.start, d1) >= HEAVY_DROP,
            "zone at {} not heavy with F1",
            z.start
        );
    }
}

#[test]
#[ignore = "diagnostic: prints only"]
fn dump_zones() {
    let w = world();
    let (t, p) = (w.track(), w.racing_line().unwrap().speed_profile());
    for z in heavy_braking_zones(t, p) {
        let (e, d) = run_end_drop(&w, z.start);
        println!(
            "ZONE start {} apex {} run_end {e} run_drop {d:.1} apex_drop {:.1}",
            z.start,
            z.apex,
            apex_drop(&w, z.start, e)
        );
    }
}
