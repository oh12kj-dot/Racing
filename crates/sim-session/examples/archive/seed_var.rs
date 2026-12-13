//! Diagnosis only: does the seed change grid order and the order after 180 s?
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
fn main() {
    let cfg = Pb2Config { start_lanes: true, ..Pb2Config::app(true, 5) };
    for seed in [1u64, 2, 3, 1812594824] {
        let mut race = RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &cfg).unwrap();
        let grid: Vec<u32> = { let mut v: Vec<_> = race.car_status().iter().map(|c| (c.position, c.car)).collect(); v.sort(); v.iter().map(|x| x.1).collect() };
        race.step(60 * 180);
        let mut v: Vec<_> = race.car_status().iter().map(|c| (c.position, c.car)).collect(); v.sort();
        let now: Vec<u32> = v.iter().map(|x| x.1).collect();
        println!("seed {seed}\n grid {:?}\n t180 {:?}", &grid[..CARS.min(12)], &now[..CARS.min(12)]);
    }
}
