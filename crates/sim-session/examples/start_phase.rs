//! Diagnosis only: APP1 fix S2 launch state per car (latched ids, first update tick).
use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm};
const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
fn main() {
    let mut race = RaceSession::new_with_config(TRACK, SPEC, PIT, 1_812_594_824, StrategyArm::All, &Pb2Config::app(true, 5)).unwrap();
    race.step(200);
    for i in 0..24 {
        println!("car {i} {:?}", race.world().driver(VehicleId(i)).unwrap().start_phase());
    }
}
