//! Diagnosis only: how much do races differ between seeds? `variety from to seconds`
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (from, to): (u64, u64) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    let secs: u64 = a[3].parse().unwrap();
    let cfg = Pb2Config::app(true, 5);
    let mut finals: Vec<Vec<usize>> = vec![];
    for seed in from..=to {
        let mut race =
            RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &cfg).unwrap();
        let mut leader = usize::MAX;
        let mut changes = 0;
        for _ in 0..secs {
            race.step(60);
            let c = race.classification();
            if c[0] != leader {
                if leader != usize::MAX {
                    changes += 1;
                }
                leader = c[0];
            }
        }
        let c = race.classification();
        let laps = race.car_status()[c[0]].laps;
        println!(
            "seed {seed}: top5 {:?} leader laps {} lead changes {} passes {}",
            &c[..5],
            laps,
            changes,
            race.passes().len()
        );
        let mut pos = vec![0usize; CARS];
        for (r, &i) in c.iter().enumerate() {
            pos[i] = r + 1;
        }
        finals.push(pos);
    }
    println!(
        "per-car final place (min..max, sd) across {} seeds:",
        finals.len()
    );
    let mut sds = vec![];
    for i in 0..CARS {
        let v: Vec<f64> = finals.iter().map(|p| p[i] as f64).collect();
        let m = v.iter().sum::<f64>() / v.len() as f64;
        let sd = (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len() as f64).sqrt();
        sds.push(sd);
        println!(
            " car {i:2}: mean {:.1} range {}..{} sd {:.1}",
            m,
            v.iter().cloned().fold(99.0, f64::min),
            v.iter().cloned().fold(0.0, f64::max),
            sd
        );
    }
    println!(
        "mean sd {:.2} (random order would be ~6.9; fixed order 0)",
        sds.iter().sum::<f64>() / CARS as f64
    );
}
