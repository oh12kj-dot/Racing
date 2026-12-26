use sim_session::{Pb2Config, RaceSession, StrategyArm};
const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
fn main() {
    let a: Vec<f64> = std::env::args()
        .skip(1)
        .map(|x| x.parse().unwrap())
        .collect();
    let race = RaceSession::new_with_config(
        TRACK,
        SPEC,
        PIT,
        1,
        StrategyArm::All,
        &Pb2Config::app(true, 1),
    )
    .unwrap();
    let tr = race.world().track();
    let tj = race.world().racing_line().unwrap().trajectory();
    println!("len {}", tr.length());
    let mut s = a[0];
    while s <= a[1] {
        println!(
            "s {:6.0} t {:6.2} curv {:+.5}",
            s,
            tj.t_at(s),
            tr.frame_at(s).curvature
        );
        s += a[2];
    }
}
