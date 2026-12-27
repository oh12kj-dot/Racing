//! Per-tick state hash and the cars in off-track recovery, to find where two builds first differ.
//! Usage: digest_trace CASE TICKS > file; compare two files line by line.
use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Write;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let ticks: u64 = a[2].parse().unwrap();
    let mut cfg = match a[1].as_str() {
        "legacy" => Pb2Config::default(),
        "app5" => Pb2Config::app(true, 5).with_desktop_pits(),
        "gt3_5" | "gt3_5_rain" => Pb2Config::app_gt3(true, 5).with_desktop_pits(),
        "gt3_8" => Pb2Config::app_gt3(true, 8).with_desktop_pits(),
        "road" | "road_rain" => Pb2Config::app_road(),
        c => panic!("unknown case {c}"),
    };
    if a[1].ends_with("rain") {
        cfg.surface_condition = sim_track::surface::SurfaceCondition::LightRainWithWets;
    }
    let mut race = RaceSession::new_with_config(
        include_str!("../../../assets/tracks/aoyama_ring.track.json"),
        include_str!("../../../assets/vehicles/gt_proto_a.spec.json"),
        include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
        0x6C0A_0051,
        StrategyArm::All,
        &cfg,
    )
    .expect("race");
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for tick in 1..=ticks {
        race.step(1);
        let mut h = DefaultHasher::new();
        let mut off = Vec::new();
        for i in 0..CARS {
            let p = race.world().vehicles()[i].vehicle.state();
            for x in [p.position.x, p.position.z, p.velocity.x, p.velocity.z] {
                x.to_bits().hash(&mut h);
            }
            if race
                .world()
                .driver(VehicleId(i))
                .is_some_and(|d| d.rejoin_status().0)
            {
                off.push(i + 1);
            }
        }
        writeln!(out, "{tick} {:016x} {off:?}", h.finish()).unwrap();
    }
}
