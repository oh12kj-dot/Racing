//! Diagnosis only (APP1 fix I): in a tick window, per car within 200 m behind the incident car,
//! the time below 0.5 m/s and whether it got past; and the incident car's flags.
//! `cargo run --release -p sim-session --example queue_probe -- seed incident_car from to`
//! env PROBE_CFG = off | i_only (default) | app.

use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm};

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p = |i: usize| a[i].parse::<u64>().unwrap();
    let (seed, h, from, to) = (p(1), p(2) as usize, p(3), p(4));
    let config = match std::env::var("PROBE_CFG").as_deref() {
        Ok("off") => Pb2Config { start_lanes: false, real_grid: false, incident_flags: false, ..Pb2Config::app(true, 5) },
        Ok("app") => Pb2Config::app(true, 5),
        _ => Pb2Config { start_lanes: false, real_grid: false, ..Pb2Config::app(true, 5) },
    };
    let mut race =
        RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &config).unwrap();
    race.step(from as u32);
    let n = race.car_status().len();
    let mut slow = vec![0u32; n];
    let mut near = vec![false; n];
    let mut past = vec![false; n];
    let mut flagged_ticks = 0;
    let len = race.world().track().length();
    for _ in from..to {
        race.step(1);
        let st = race.car_status();
        if race.track_incidents()[h] {
            flagged_ticks += 1;
        }
        let hs = st[h].s + st[h].laps as f64 * len;
        for c in 0..n {
            if c == h {
                continue;
            }
            let cs = st[c].s + st[c].laps as f64 * len;
            let d = hs - cs;
            if (0.0..200.0).contains(&d) {
                near[c] = true;
                if d < 100.0 && st[c].speed_mps < 0.5 {
                    slow[c] += 1;
                }
            }
            if near[c] && d < -10.0 {
                past[c] = true;
            }
        }
    }
    let st = race.car_status();
    println!(
        "incident car {h}: flagged {:.1} s of {:.1} s; end s {:.1} t {:.2} v {:.1} rejoin {:?}",
        flagged_ticks as f64 / 60.0,
        (to - from) as f64 / 60.0,
        st[h].s,
        st[h].t,
        st[h].speed_mps,
        race.world().driver(VehicleId(h)).unwrap().rejoin_status()
    );
    let mut total = 0;
    for c in 0..n {
        if near[c] {
            total += slow[c];
            println!("  car {c:>2}: below 0.5 m/s within 100 m {:5.1} s, past {}", slow[c] as f64 / 60.0, past[c]);
        }
    }
    println!("  total below 0.5 m/s: {:.1} s", total as f64 / 60.0);
}
