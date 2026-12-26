//! Diagnosis only (APP1 S7 P4): the lateral tracking error |t - t_target| near the line kink
//! (s in [4080, len) or [0, 60]) at 30–42 m/s over t+4..20, per car, for a config.
//! `track_err cfg seed` with cfg = s7 (app + start_lanes) | off.
use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let cfg = match a[1].as_str() {
        "off" => Pb2Config {
            start_lanes: false,
            real_grid: false,
            incident_flags: false,
            ..Pb2Config::app(true, 5)
        },
        _ => Pb2Config {
            start_lanes: true,
            ..Pb2Config::app(true, 5)
        },
    };
    let seed: u64 = a[2].parse().unwrap();
    let mut race =
        RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &cfg).unwrap();
    let mut g = None;
    let len = race.world().track().length();
    let mut worst = [(0.0f64, 0.0f64, 0.0f64); CARS];
    loop {
        race.step(1);
        let tick = race.world().sim_tick();
        if g.is_none() {
            g = race.green_tick();
        }
        let Some(g) = g else { continue };
        let t = (tick - g) as f64 / 60.0;
        if t > 20.0 {
            break;
        }
        if t < 4.0 {
            continue;
        }
        let st = race.car_status();
        for i in 0..CARS {
            let c = &st[i];
            let near = c.s >= 4080.0 && c.s < len || c.s <= 60.0;
            if near && (30.0..=42.0).contains(&c.speed_mps) {
                let d = race.world().driver(VehicleId(i)).unwrap();
                let e = (c.t - d.plan().t_target).abs();
                if e > worst[i].0 {
                    worst[i] = (e, c.s, c.speed_mps);
                }
            }
        }
    }
    let mut v: Vec<(usize, (f64, f64, f64))> = worst
        .iter()
        .cloned()
        .enumerate()
        .filter(|(_, w)| w.0 > 0.0)
        .collect();
    v.sort_by(|a, b| b.1 .0.total_cmp(&a.1 .0));
    let n = v.len().max(1) as f64;
    println!(
        "{} seed {seed}: cars measured {} mean worst |t-t_target| {:.2} m; top: {}",
        a[1],
        v.len(),
        v.iter().map(|x| x.1 .0).sum::<f64>() / n,
        v.iter()
            .take(5)
            .map(|(i, w)| format!("car {i} {:.2} m (s {:.0}, v {:.1})", w.0, w.1, w.2))
            .collect::<Vec<_>>()
            .join("; ")
    );
}
