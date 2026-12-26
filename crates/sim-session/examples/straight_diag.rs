//! Diagnosis only: lateral wander on straights. (a) the baked line's own sideways reversals;
//! (b) per-car |t - line t| and its high-pass part on straights. `straight_diag seed seconds`
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let seed: u64 = a[1].parse().unwrap();
    let secs: f64 = a[2].parse().unwrap();
    let cfg = Pb2Config {
        start_lanes: true,
        ..Pb2Config::app(true, 5)
    };
    let mut race =
        RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &cfg).unwrap();
    let len = race.world().track().length();
    {
        let tr = race.world().track();
        let line = race.world().racing_line().unwrap();
        let tj = line.trajectory();
        // straights: |curvature| < 1/2500 for >= 150 m
        let mut s = 0.0;
        println!("== baked line on straights (t at each 25 m)");
        while s < len {
            if tr.frame_at(s).curvature.abs() < 1.0 / 2500.0 {
                let s0 = s;
                while s < len && tr.frame_at(s).curvature.abs() < 1.0 / 2500.0 {
                    s += 1.0;
                }
                if s - s0 >= 150.0 {
                    let ts: Vec<f64> = (0..)
                        .map(|k| s0 + 25.0 * k as f64)
                        .take_while(|x| *x < s)
                        .map(|x| tj.t_at(x))
                        .collect();
                    // reversals of direction with amplitude > 0.2 m
                    let mut rev = 0;
                    let mut dir = 0.0;
                    let mut ext = ts[0];
                    for &t in &ts[1..] {
                        let d = t - ext;
                        if dir == 0.0 {
                            if d.abs() > 0.2 {
                                dir = d.signum();
                                ext = t;
                            }
                        } else if (t - ext) * dir > 0.0 {
                            ext = t;
                        } else if (t - ext).abs() > 0.2 {
                            rev += 1;
                            dir = -dir;
                            ext = t;
                        }
                    }
                    println!(
                        "s {:.0}-{:.0} ({:.0} m): t {:?} reversals {}",
                        s0,
                        s,
                        s - s0,
                        ts.iter()
                            .map(|t| (t * 10.0).round() / 10.0)
                            .collect::<Vec<_>>(),
                        rev
                    );
                }
            }
            s += 1.0;
        }
    }
    let mut g = None;
    let mut err: Vec<Vec<f64>> = vec![vec![]; CARS];
    let mut hist: Vec<Vec<(f64, f64, bool)>> = vec![vec![]; CARS];
    loop {
        race.step(1);
        let tick = race.world().sim_tick();
        if g.is_none() {
            g = race.green_tick();
        }
        let Some(g) = g else { continue };
        let t = (tick - g) as f64 / 60.0;
        if t > secs {
            break;
        }
        if t < 15.0 || tick % 6 != 0 {
            continue;
        }
        let st = race.car_status();
        let tr = race.world().track();
        let tj = race.world().racing_line().unwrap().trajectory();
        for i in 0..CARS {
            let c = &st[i];
            if tr.frame_at(c.s).curvature.abs() > 1.0 / 2500.0 || c.speed_mps < 45.0 {
                continue;
            }
            err[i].push(c.t - tj.t_at(c.s));
            let near = (0..CARS).any(|j| {
                j != i && {
                    let mut d = (st[j].s - c.s).abs();
                    if d > len / 2.0 {
                        d = len - d;
                    }
                    d < 60.0
                }
            });
            hist[i].push((c.s, c.t - tj.t_at(c.s), !near));
        }
    }
    let mut all: Vec<f64> = vec![];
    let mut solo: Vec<f64> = vec![];
    let mut lat: Vec<f64> = vec![];
    for i in 0..CARS {
        for w in hist[i].windows(3) {
            if w.iter().all(|x| x.2) && (w[2].0 - w[0].0).abs() < 20.0 {
                let d2 = (w[2].1 - 2.0 * w[1].1 + w[0].1) / 0.01;
                lat.push(d2.abs());
                solo.push(w[1].1.abs());
            }
        }
    }
    for i in 0..CARS {
        all.extend(err[i].iter().map(|e| e.abs()));
    }
    all.sort_by(|a, b| a.total_cmp(b));
    let q = |p: f64| all[((all.len() as f64 - 1.0) * p) as usize];
    println!(
        "== |t - line| on straights, all cars: n {} p50 {:.2} p90 {:.2} p99 {:.2} max {:.2}",
        all.len(),
        q(0.5),
        q(0.9),
        q(0.99),
        q(1.0)
    );
    {
        let tj = race.world().racing_line().unwrap().trajectory();
        let mut flat: Vec<f64> = vec![];
        let mut diag: Vec<f64> = vec![];
        let mut signed_flat: Vec<f64> = vec![];
        for i in 0..CARS {
            for w in hist[i].windows(3) {
                if w.iter().all(|x| x.2) && (w[2].0 - w[0].0).abs() < 20.0 {
                    let sl = (tj.t_at(w[1].0 + 5.0) - tj.t_at(w[1].0 - 5.0)).abs() / 10.0;
                    if sl < 0.003 {
                        flat.push(w[1].1.abs());
                        signed_flat.push(w[1].1);
                    } else {
                        diag.push(w[1].1.abs());
                    }
                }
            }
        }
        flat.sort_by(|a, b| a.total_cmp(b));
        diag.sort_by(|a, b| a.total_cmp(b));
        let q3 = |v: &Vec<f64>, p: f64| {
            if v.is_empty() {
                0.0
            } else {
                v[((v.len() as f64 - 1.0) * p) as usize]
            }
        };
        let mean = signed_flat.iter().sum::<f64>() / signed_flat.len().max(1) as f64;
        println!("== solo, flat line (|dt/ds|<0.003): n {} p50 {:.2} p90 {:.2} p99 {:.2} mean signed {:.2}; diagonal: n {} p50 {:.2} p90 {:.2} p99 {:.2}", flat.len(), q3(&flat, 0.5), q3(&flat, 0.9), q3(&flat, 0.99), mean, diag.len(), q3(&diag, 0.5), q3(&diag, 0.9), q3(&diag, 0.99));
    }
    solo.sort_by(|a, b| a.total_cmp(b));
    lat.sort_by(|a, b| a.total_cmp(b));
    if !solo.is_empty() {
        let q2 = |v: &Vec<f64>, p: f64| v[((v.len() as f64 - 1.0) * p) as usize];
        println!("== solo cars (no car within 60 m): n {} |t-line| p50 {:.2} p90 {:.2} p99 {:.2} max {:.2}; lateral accel of t p50 {:.2} p90 {:.2} p99 {:.2} m/s^2", solo.len(), q2(&solo, 0.5), q2(&solo, 0.9), q2(&solo, 0.99), q2(&solo, 1.0), q2(&lat, 0.5), q2(&lat, 0.9), q2(&lat, 0.99));
    }
}
