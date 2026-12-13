//! Diagnosis only: the APP1 race's start (`Pb2Config::app(true, 5)`, arm All) — per car, the tick it
//! first moves and its speed / s at fixed times after green. Optional: per-second leader/stall view.
//!
//! `cargo run --release -p sim-session --example start_probe -- [seed] [seconds] [every_s]`

use sim_session::{Pb2Config, RaceSession, StrategyArm};

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seed: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1_812_594_824);
    let secs: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(20);
    let every: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(2);
    let config = match std::env::var("PROBE_CFG").as_deref() {
        Ok("default") => Pb2Config { mixed: true, total_laps: 5, ..Pb2Config::default() },
        Ok("pb2") => Pb2Config { total_laps: 5, ..Pb2Config::pb2_current(true) },
        Ok("s_only") => Pb2Config { incident_flags: false, ..Pb2Config::app(true, 5) },
        Ok("i_only") => Pb2Config { start_lanes: false, real_grid: false, ..Pb2Config::app(true, 5) },
        Ok("off") => Pb2Config { start_lanes: false, real_grid: false, incident_flags: false, ..Pb2Config::app(true, 5) },
        Ok("rg_sl") => Pb2Config { start_lanes: true, ..Pb2Config::app(true, 5) },
        _ => Pb2Config::app(true, 5),
    };
    let mut race =
        RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &config).expect("race");
    let n = race.car_status().len();
    let mut first_move: Vec<Option<u64>> = vec![None; n];
    let s0: Vec<f64> = race.car_status().iter().map(|c| c.s).collect();
    let mut green = None;
    for _ in 0..(secs * 60 + 1200) {
        race.step(1);
        let tick = race.world().sim_tick();
        if green.is_none() {
            green = race.green_tick();
        }
        let st = race.car_status();
        for (i, c) in st.iter().enumerate() {
            if first_move[i].is_none() && c.speed_mps > 0.5 {
                first_move[i] = Some(tick);
            }
        }
        if let Some(g) = green {
            let dt = tick.saturating_sub(g);
            if dt % (every as u64 * 60) == 0 && dt <= secs as u64 * 60 {
                let mut line = format!("t+{:>3}s", dt / 60);
                for c in &st {
                    line += &format!(" {:>2}:{:>4.1}", c.car, c.speed_mps);
                }
                println!("{line}");
            }
            if dt >= secs as u64 * 60 {
                break;
            }
        }
    }
    let g = green.expect("green");
    println!("green tick {g}");
    let st = race.car_status();
    for i in 0..n {
        println!(
            "car {i:>2} grid_s {:>8.1} first_move t+{:>6.2}s pos {:>2} run_state {} pit {}",
            s0[i],
            first_move[i].map(|t| (t as f64 - g as f64) / 60.0).unwrap_or(f64::NAN),
            st[i].position,
            st[i].run_state,
            st[i].pit_phase
        );
    }
}
