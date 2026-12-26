//! Native tick rate of the race session (Phase 6D-2 measurement), one thread unless
//! `SIM_THREADS` is set (`SIM_POOL_SPIN` sets the pool's spin iterations before a waiting
//! thread sleeps; default `sim_core::pool::SPIN_DEFAULT`). Prints ticks/s.
//!
//! `cargo run --release -p sim-session --example tickrate -- [ticks] [seed]`

use sim_session::{RaceSession, StrategyArm};

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let ticks: u32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(6000);
    let seed: u64 = args
        .get(2)
        .and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok())
        .unwrap_or(0x6C0A_0051);
    let mut race = RaceSession::new(TRACK, SPEC, PIT, seed, StrategyArm::All).expect("race");
    if let Some(n) = std::env::var("SIM_THREADS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
    {
        if n > 1 {
            let spin = std::env::var("SIM_POOL_SPIN")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(sim_core::pool::SPIN_DEFAULT);
            race.set_step_pool(Some(std::sync::Arc::new(
                sim_core::pool::StepPool::with_spin(n, spin),
            )));
        }
    }
    let t0 = std::time::Instant::now();
    race.step(ticks);
    let dt = t0.elapsed().as_secs_f64();
    println!(
        "ticks {ticks} seconds {dt:.2} tick_per_s {:.0}",
        ticks as f64 / dt
    );
}
