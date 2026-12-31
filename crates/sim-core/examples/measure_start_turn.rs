//! Measures the end of the first corner of a course, the value of `sim-core/src/start_turn.rs`: the
//! place after the corner where the racing line runs widest. Read-only.
//! `cargo run --release -p sim-core --example measure_start_turn -- assets/tracks/NAME.track.json`
use sim_core::{track_hash, variants::variant_params, RacingLine};

/// A bend: radius below 500 m. A corner is this long at least, and over after `STRAIGHT_M` without.
const BEND: f64 = 0.002;
const CORNER_M: f64 = 10.0;
const STRAIGHT_M: f64 = 30.0;
/// How far after the corner the widest place is looked for [m].
const RUN_OUT_M: f64 = 120.0;
const STEP_M: f64 = 0.5;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("a track file")?;
    let track = sim_track::load_track(path)?;
    let car = variant_params(0);
    let step = RacingLine::DEFAULT_STEP_M;
    let (line, kind) = match RacingLine::from_baked_geometry(&track, &car, &car, step) {
        Ok(line) => (line, "baked"),
        Err(_) => (RacingLine::generate(&track, &car, step), "generated"),
    };
    let at = |x: f64| track.wrap_s(track.start_finish_s() + x);
    let bend = |x: f64| track.frame_at(at(x)).curvature;
    let steps = |from: f64, to: f64| {
        (0..=((to - from) / STEP_M) as usize).map(move |i| from + i as f64 * STEP_M)
    };
    let half = 0.5 * track.length();
    let begin = steps(0.0, half)
        .find(|&x| {
            let side = bend(x).signum();
            steps(x, x + CORNER_M).all(|x| bend(x) * side >= BEND)
        })
        .ok_or("no corner")?;
    let side = bend(begin).signum();
    let end = steps(begin, half)
        .find(|&x| steps(x, x + STRAIGHT_M).all(|x| bend(x) * side < BEND))
        .ok_or("the corner does not end")?;
    let outside = |x: f64| -side * line.trajectory().t_at(at(x));
    let widest = steps(end, end + RUN_OUT_M)
        .max_by(|a, b| outside(*a).total_cmp(&outside(*b)))
        .unwrap();
    println!(
        "{} hash {:#018x} corner {begin} to {end} m, line ({kind}) widest at {widest} m",
        track.name(),
        track_hash(&track)
    );
    Ok(())
}
