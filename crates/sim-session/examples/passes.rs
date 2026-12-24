//! Lists the completed passes of a 6C race with the present PB2 setup (`Pb2Config::pb2_current`)
//! in the format of the runner's `PB2_ATK_TRACE` lines, to compare with `target/gp/race_mj/r<n>.stdout`
//! (`grep pass_completed`). `SIM_THREADS = n` for speed (same bits).
//!
//! `cargo run --release -p sim-session --example passes -- [race n] [ticks] [default|pb2]`

use sim_session::{Pb2Config, RaceSession, StrategyArm};

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let n: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(12);
    let ticks: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(93_600);
    let (seed, mixed) = Pb2Config::race_6c(n);
    let config = match args.get(3).map(String::as_str) {
        Some("default") => Pb2Config {
            mixed,
            ..Pb2Config::default()
        },
        _ => Pb2Config::pb2_current(mixed),
    };
    let mut race = RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &config)
        .expect("race");
    if let Some(k) = std::env::var("SIM_THREADS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
    {
        if k > 1 {
            race.set_step_pool(Some(std::sync::Arc::new(sim_core::pool::StepPool::new(k))));
        }
    }
    let t0 = std::time::Instant::now();
    race.step(ticks);
    for p in race.passes() {
        println!(
            "ATK {} car {} pass_completed opp {:?}",
            p.tick, p.car, p.opponent
        );
    }
    println!(
        "race {n} seed {seed:#x} mixed {mixed} ticks {ticks} passes {} ({:.0} s)",
        race.passes().len(),
        t0.elapsed().as_secs_f64()
    );
}
