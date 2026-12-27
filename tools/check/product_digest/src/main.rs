//! Digests of the product race presets: the same seven as docs/audit/2026-12-21 (audit_digest.rs.txt).
//! Run by tools/check/run_checks.py. A package of its own, so that crates/ keeps no measuring code.
use sim_session::{Pb2Config, RaceSession, StrategyArm};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

const TRACK: &str = include_str!("../../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../../assets/tracks/aoyama_ring.pit.json");

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let case = a.get(1).map(String::as_str).unwrap_or("app5");
    let ticks: u64 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(9000);
    let seed = 0x6C0A_0051u64;
    let mut cfg = match case {
        "legacy" => Pb2Config::default(),
        "app5" => Pb2Config::app(true, 5).with_desktop_pits(),
        "gt3_5" => Pb2Config::app_gt3(true, 5).with_desktop_pits(),
        "gt3_8" => Pb2Config::app_gt3(true, 8).with_desktop_pits(),
        "gt3_5_rain" => Pb2Config::app_gt3(true, 5).with_desktop_pits(),
        "road" => Pb2Config::app_road(),
        "road_rain" => Pb2Config::app_road(),
        c => panic!("unknown case {c}"),
    };
    if case.ends_with("rain") {
        cfg.surface_condition = sim_track::surface::SurfaceCondition::LightRainWithWets;
    }
    let mut race =
        RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &cfg).expect("race");
    let mut h = DefaultHasher::new();
    let mut done = 0u64;
    while done < ticks {
        race.step(300);
        done += 300;
        format!("{:?}", race.car_status()).hash(&mut h);
    }
    format!("{:?}", race.passes()).hash(&mut h);
    println!("case {case} ticks {ticks} digest {:016x} passes {}", h.finish(), race.passes().len());
}
