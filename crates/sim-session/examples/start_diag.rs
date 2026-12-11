//! Diagnosis only: per-tick limiter trace of one car at the start of the APP1 race.
//! `cargo run --release -p sim-session --example start_diag -- [seed] [car] [from_s] [to_s] [every_ticks]`

use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm};

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let seed: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(1_812_594_824);
    let car: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(4);
    let from: f64 = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let to: f64 = a.get(4).and_then(|s| s.parse().ok()).unwrap_or(5.0);
    let every: u64 = a.get(5).and_then(|s| s.parse().ok()).unwrap_or(6);
    let config = match std::env::var("PROBE_CFG").as_deref() {
        Ok("default") => Pb2Config { mixed: true, total_laps: 5, ..Pb2Config::default() },
        Ok("rg_sl") => Pb2Config { start_lanes: true, ..Pb2Config::app(true, 5) },
        _ => Pb2Config::app(true, 5),
    };
    let mut race =
        RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &config).unwrap();
    let safety_off = std::env::var("SAFETY_OFF").is_ok();
    let mut green = None;
    loop {
        race.step(1);
        let tick = race.world().sim_tick();
        if green.is_none() {
            green = race.green_tick();
        }
        let Some(g) = green else { continue };
        let t = (tick - g) as f64 / 60.0;
        if safety_off && tick == g + 1 {
            // not used by default
        }
        if t > to {
            break;
        }
        if t < from || (tick - g) % every != 0 {
            continue;
        }
        let st = race.car_status();
        let d = race.world().driver(VehicleId(car)).unwrap();
        let (kind, vlim, vfree) = d.limiter_debug();
        let (vf, vg) = d.gap_speeds();
        let (vs, vs_car) = d.safe_bound();
        let fp = d.free_parts();
        let inp = d.last_input();
        let (h, lk) = d.gap_law_for_tests();
        let gap = d.gap();
        let ahead: String = st
            .iter()
            .filter(|c| c.car as usize != car && c.s > st[car].s && c.s - st[car].s < 40.0)
            .map(|c| format!("[{} ds{:.1} t{:.2} v{:.1}]", c.car, c.s - st[car].s, c.t, c.speed_mps))
            .collect();
        println!(
            "t+{t:5.2} et{:.2} tt{:.2} off{} mode{:?} v{:5.2} thr{:.2} brk{:.2} g{} | lim k{kind} vlim{vlim:6.2} vfree{vfree:6.2} | vf{vf:6.2} vgap{vg:6.2} h{h:.2}/{lk} | vsafe{vs:7.2} by{:?} | fp {:.1} {:.1} {:.1} {:.1} {:.1} | hard{:.2} | gap {:?} | {}",
            st[car].t, d.plan().t_target, d.plan().offset.is_some(), d.intent().mode, st[car].speed_mps, inp.throttle, inp.brake, inp.gear, vs_car, fp[0], fp[1], fp[2], fp[3], fp[4],
            d.hard_bound_for_tests(),
            gap.map(|p| ((p.gap_s * 10.0).round() / 10.0, (p.relative_speed*10.0).round()/10.0)),
            ahead
        );
    }
}
