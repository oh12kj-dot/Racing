//! Native `RaceView::state_digest`, to compare with the browser (WASM) build of the same race
//! (Phase 6D-4: native and WASM must give the same bits).
//!
//! `cargo run --release -p sim-wasm --example race_digest -- <tick> [seed hex] [arm] [every]`
//!
//! Prints `tick <t> digest <hex>` at `tick`, and, with `every > 0`, also at tick 0 and every
//! `every` ticks before it (for finding the first tick where two builds part).
//! `tools/race_digest_wasm.mjs` prints the same lines from the WASM package.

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
    let every: u64 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut r = RaceView::from_json(TRACK, SPEC, PIT, seed, arm).expect("race");
    if std::env::var("RACE_DUMP").is_ok() {
        // Every value of the digest at tick 0, as bits (for finding the first value that differs).
        // Same three columns as tools/race_digest_wasm.mjs, so the two dumps diff line by line.
        for (name, v) in [
            ("body", r.body_poses()),
            ("wheel", r.wheel_poses()),
            ("tele", r.telemetry()),
            ("status", r.car_status()),
            ("line", r.sample_racing_line(2.0)),
            ("vtarget", r.sample_target_speed(2.0)),
        ] {
            for (i, x) in v.iter().enumerate() {
                println!("{name} {i} {:016x}", x.to_bits());
            }
        }
        return;
    }
    if every > 0 {
        println!("tick {} digest {}", r.sim_tick(), r.state_digest());
    }
    while r.sim_tick() < tick {
        let step = if every > 0 {
            every.min(tick - r.sim_tick())
        } else {
            (tick - r.sim_tick()).min(1024)
        };
        r.step_sim(step as u32);
        if every > 0 || r.sim_tick() == tick {
            println!("tick {} digest {}", r.sim_tick(), r.state_digest());
        }
    }
}
