//! Diagnosis only: when does each lap's leader pass s 2400, and how fast are cars through the banked corner
//! (s 2370..2450) against the line's reference speed? `bank_speed seed`
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
fn main() {
    let seed: u64 = std::env::args().nth(1).unwrap().parse().unwrap();
    let cfg = Pb2Config::app(true, 1);
    let mut race =
        RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &cfg).unwrap();
    let mut g = None;
    let mut leader_at = None;
    let mut ratio: Vec<f64> = vec![];
    let mut dv: Vec<f64> = vec![];
    for tick in 0..60 * 150 {
        race.step(1);
        if g.is_none() {
            g = race.green_tick();
        }
        let st = race.car_status();
        let tr = race.world().track();
        let sp = race.world().racing_line().unwrap().speed_profile();
        let lead = (0..CARS).map(|i| st[i].s).fold(0.0, f64::max);
        if leader_at.is_none() && lead >= 2400.0 && lead < 3000.0 {
            leader_at = Some(tick as f64 / 60.0 - g.map_or(0.0, |x| x as f64 / 60.0));
        }
        if tick % 6 == 0 {
            for c in &st {
                if c.s > 2370.0 && c.s < 2450.0 {
                    let v = sp.v_at(c.s);
                    ratio.push(c.speed_mps / v);
                    dv.push(c.speed_mps - v);
                }
            }
        }
        let _ = tr;
    }
    ratio.sort_by(|a, b| a.total_cmp(b));
    let q = |p: f64| ratio[((ratio.len() as f64 - 1.0) * p) as usize];
    println!("seed {seed}: leader reaches s2400 at green+{:?} s; speed/line-speed in s2370..2450: n {} p05 {:.3} p50 {:.3} p95 {:.3} max {:.3}", leader_at, ratio.len(), q(0.05), q(0.5), q(0.95), q(1.0));
}
