//! Diagnosis only: lateral acceleration on straights, the baked line's own vs the cars'.
//! `wobble_diag seed seconds`
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
fn pct(v: &mut Vec<f64>, p: f64) -> f64 { v.sort_by(|a, b| a.total_cmp(b)); if v.is_empty() { 0.0 } else { v[((v.len() as f64 - 1.0) * p) as usize] } }
fn deep(tr: &sim_track::Track, s: f64, m: f64) -> bool { let len = tr.length(); let mut d = -m; while d <= m { if tr.frame_at((s + d).rem_euclid(len)).curvature.abs() > 1.0 / 2500.0 { return false; } d += 10.0; } true }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let seed: u64 = a[1].parse().unwrap(); let secs: f64 = a[2].parse().unwrap();
    let cfg = Pb2Config::app(true, 5);
    let mut race = RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &cfg).unwrap();
    let len = race.world().track().length();
    // (a) the line alone: a_lat = v^2 * d2t/ds2 on straights (1 m grid, 5 m central difference)
    let mut line_a: Vec<f64> = vec![]; let mut lb = vec![(0.0f64, 0.0f64); 100]; let mut cb = vec![(0.0f64, 0.0f64); 100];
    {
        let tr = race.world().track(); let line = race.world().racing_line().unwrap();
        let (tj, sp) = (line.trajectory(), line.speed_profile());
        let mut s = 5.0;
        while s < len - 5.0 {
            if deep(tr, s, 100.0) {
                let d2 = (tj.t_at(s + 5.0) - 2.0 * tj.t_at(s) + tj.t_at(s - 5.0)) / 25.0;
                let v = sp.v_at(s); line_a.push((v * v * d2).abs()); let b = (s / 50.0) as usize; lb[b].0 += (v * v * d2).abs(); lb[b].1 += 1.0;
            }
            s += 1.0;
        }
    }
    // (b) the cars: lateral acceleration from the lateral velocity over 0.5 s, solo cars on straights
    let mut g = None;
    let mut vlat: Vec<Vec<(f64, f64, bool, f64)>> = vec![vec![]; CARS]; // (time, v_lat, solo&straight, s)
    loop {
        race.step(1);
        let tick = race.world().sim_tick();
        if g.is_none() { g = race.green_tick(); }
        let Some(g) = g else { continue };
        let t = (tick - g) as f64 / 60.0;
        if t > secs { break; }
        if t < 15.0 || tick % 6 != 0 { continue; }
        let st = race.car_status(); let tr = race.world().track();
        for i in 0..CARS {
            let c = &st[i]; let fr = tr.frame_at(c.s);
            let straight = deep(tr, c.s, 100.0) && c.speed_mps > 45.0;
            let near = (0..CARS).any(|j| j != i && { let mut d = (st[j].s - c.s).abs(); if d > len / 2.0 { d = len - d; } d < 60.0 });
            let v = race.world().vehicles()[i].vehicle.state().velocity;
            vlat[i].push((t, v.dot(fr.lateral), straight && !near, c.s));
        }
    }
    let mut car_a: Vec<f64> = vec![]; let mut heading_rate: Vec<f64> = vec![];
    for i in 0..CARS { for w in vlat[i].windows(6) { if w.iter().all(|x| x.2) && (w[5].3 - w[0].3).abs() < 40.0 {
        let aa = ((w[5].1 - w[0].1) / (w[5].0 - w[0].0)).abs(); car_a.push(aa); let b = (w[0].3 / 50.0) as usize; cb[b].0 += aa; cb[b].1 += 1.0;
        heading_rate.push((w[5].1 - w[0].1).abs());
    } } }
    println!("line alone on straights: n {} |a_lat| p50 {:.2} p90 {:.2} p99 {:.2} max {:.2} m/s^2", line_a.len(), pct(&mut line_a.clone(), 0.5), pct(&mut line_a.clone(), 0.9), pct(&mut line_a.clone(), 0.99), pct(&mut line_a, 1.0));
    println!("solo cars on straights:  n {} |a_lat| p50 {:.2} p90 {:.2} p99 {:.2} max {:.2} m/s^2", car_a.len(), pct(&mut car_a.clone(), 0.5), pct(&mut car_a.clone(), 0.9), pct(&mut car_a.clone(), 0.99), pct(&mut car_a, 1.0));
    let _ = heading_rate;
    for b in 0..100 { if lb[b].1 > 0.0 || cb[b].1 > 0.0 { println!("s {:4}-{:4}: line mean |a| {:5.2} (n {:3.0})  cars mean |a| {:5.2} (n {:3.0})", b * 50, b * 50 + 50, lb[b].0 / lb[b].1.max(1.0), lb[b].1, cb[b].0 / cb[b].1.max(1.0), cb[b].1); } }
}
