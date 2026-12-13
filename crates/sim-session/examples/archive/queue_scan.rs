//! Diagnosis only: the APP1 race (5 laps). After green+20 s, every 30 ticks, list cars slower than
//! 3 m/s (with run state, hazard flag, intent, rejoin) and the cars within 60 m behind them.
//! `cargo run --release -p sim-session --example queue_scan -- [seed] [retire_car] [retire_tick]`

use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm, RUN_WITHDRAWN};

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let seed: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(1_812_594_824);
    let mut race = RaceSession::new_with_config(
        TRACK, SPEC, PIT, seed, StrategyArm::All, &Pb2Config::app(true, 5),
    )
    .unwrap();
    if let (Some(c), Some(t)) = (
        a.get(2).and_then(|s| s.parse::<usize>().ok()),
        a.get(3).and_then(|s| s.parse::<u64>().ok()),
    ) {
        race.schedule_retire(c, t);
    }
    let until: u64 = a.get(4).and_then(|s| s.parse().ok()).unwrap_or(40_000);
    let mut green = None;
    while race.world().sim_tick() < until {
        race.step(1);
        let tick = race.world().sim_tick();
        green = green.or(race.green_tick());
        let Some(g) = green else { continue };
        if tick < g + 1200 || tick % 30 != 0 {
            continue;
        }
        let st = race.car_status();
        let track = race.world().track();
        let hz = race.track_hazards().to_vec();
        for c in &st {
            if c.run_state == RUN_WITHDRAWN || c.speed_mps >= 3.0 || c.pit_phase != 0 {
                continue;
            }
            let d = race.world().driver(VehicleId(c.car as usize)).unwrap();
            let mut line = format!(
                "tick {tick} (t+{:.1}s) SLOW car {} s{:.1} t{:.2} v{:.2} run{} hz{} mode{:?} rejoin{:?} beached{} | behind:",
                (tick - g) as f64 / 60.0,
                c.car, c.s, c.t, c.speed_mps, c.run_state, hz[c.car as usize],
                d.intent().mode, d.rejoin_status(), d.beached().is_some()
            );
            for f in &st {
                if f.car == c.car || f.run_state == RUN_WITHDRAWN {
                    continue;
                }
                let ds = track.signed_delta_s(f.s, c.s);
                if (0.0..60.0).contains(&ds) {
                    let fd = race.world().driver(VehicleId(f.car as usize)).unwrap();
                    let (k, vl, _) = fd.limiter_debug();
                    line += &format!(
                        " [{} ds{:.1} t{:.2} v{:.1} {:?} lim{} {:.1} eye{:?}]",
                        f.car, ds, f.t, f.speed_mps, fd.intent().mode, k, vl, fd.eye_status()
                    );
                }
            }
            println!("{line}");
        }
    }
}
