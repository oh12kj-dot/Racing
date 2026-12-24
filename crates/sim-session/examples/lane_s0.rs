//! Diagnosis only (APP1 S10d): each car's lane start (s0, t_lane) and its lane t at given s.
use sim_core::VehicleId;
use sim_driver::LateralPath;
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
fn main() {
    let seed: u64 = std::env::args().nth(1).unwrap().parse().unwrap();
    let cfg = Pb2Config {
        start_lanes: true,
        ..Pb2Config::app(true, 5)
    };
    let mut race =
        RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &cfg).unwrap();
    while race.green_tick().is_none() {
        race.step(1);
    }
    race.step(30);
    for i in 0..CARS {
        if let Some(LateralPath::Lane(lp)) = race
            .world()
            .driver(VehicleId(i))
            .unwrap()
            .plan()
            .offset
            .map(|o| o.lateral)
        {
            let g0 = lp.g(0.0).0;
            println!(
                "car {i}: s0 {:.2} t_lane {:.3} g0 {:.3} t_ref0 {:.3}",
                lp.s0,
                lp.t_lane,
                g0,
                lp.lane_t(0.0) - g0
            );
        }
    }
}
