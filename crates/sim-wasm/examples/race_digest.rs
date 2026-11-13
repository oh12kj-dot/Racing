//! Native `RaceView::state_digest` at a tick, to compare with the browser's
//! `__engview.digestCheck(t)` (Phase 6D-3: is the native record the same race as the WASM one?).
//!
//! `cargo run --release -p sim-wasm --example race_digest -- <tick> [seed hex] [arm]`

use sim_wasm::RaceView;

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let tick: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(3600);
    let seed = args
        .get(2)
        .and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok())
        .unwrap_or(0x6C0A_0051);
    let arm: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1);
    let mut r = RaceView::from_json(TRACK, SPEC, PIT, seed, arm).expect("race");
    while r.sim_tick() < tick {
        r.step_sim((tick - r.sim_tick()).min(1024) as u32);
    }
    println!("tick {} digest {}", r.sim_tick(), r.state_digest());
}
