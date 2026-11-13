//! Looks for a seed whose race has a retirement (Phase 6D-2: a seed to show the DNF display).
//! Runs one seed for `ticks` (default the 60-minute race) and prints every car whose
//! `run_state` leaves Running, with the tick, once.
//!
//! `cargo run --release -p sim-session --example scan_dnf -- <seed hex> [ticks] [arm 0-3]`

use sim_session::{RaceSession, StrategyArm};

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seed = u64::from_str_radix(args[1].trim_start_matches("0x"), 16).expect("seed hex");
    let ticks: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(216_120);
    let arm = args
        .get(3)
        .and_then(|s| s.parse::<u32>().ok())
        .and_then(StrategyArm::from_code)
        .unwrap_or(StrategyArm::All);
    let mut race = RaceSession::new(TRACK, SPEC, PIT, seed, arm).expect("race");
    let mut seen = [false; 64];
    let mut done = 0u64;
    while done < ticks {
        race.step(600);
        done += 600;
        for st in race.car_status() {
            let c = st.car as usize;
            if st.run_state != 0 && !seen[c] {
                seen[c] = true;
                println!(
                    "seed {seed:#x} car {} run_state {} dnf_reason {} near tick {}",
                    st.car,
                    st.run_state,
                    st.dnf_reason,
                    race.sim_tick()
                );
            }
        }
    }
    println!("seed {seed:#x} done {} retired {}", race.sim_tick(), seen.iter().filter(|&&s| s).count());
}
