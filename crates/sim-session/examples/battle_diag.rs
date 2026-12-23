//! Diagnosis only (no behaviour change): how much do cars actually fight? `battle_diag from to seconds`
//! Per seed, from green: close-following time (gap < 0.5 s behind), the leader's lateral
//! moves while a car is close behind (defence), side-by-side time (|ds| < 5 m, |dt| < 3.2 m),
//! and the passes. The "on rails" check is the leader's |dt| per second while followed.
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (from, to): (u64, u64) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    let secs: f64 = a[3].parse().unwrap();
    let cfg = Pb2Config::app(true, 5);
    let (mut tot_close, mut tot_side, mut tot_passes) = (0.0f64, 0.0f64, 0usize);
    let (mut lead_move, mut lead_time, mut free_move, mut free_time) =
        (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for seed in from..=to {
        let mut race =
            RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &cfg).unwrap();
        let len = race.world().track().length();
        let mut g = None;
        let mut prev_t = vec![f64::NAN; CARS];
        let (mut close, mut side) = (0.0f64, 0.0f64);
        let (mut lm, mut lt, mut fm, mut ft) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        loop {
            race.step(6);
            let tick = race.world().sim_tick();
            if g.is_none() {
                g = race.green_tick();
            }
            let Some(g) = g else { continue };
            let t = (tick - g) as f64 / 60.0;
            if t > secs {
                break;
            }
            if t < 20.0 {
                for (i, c) in race.car_status().iter().enumerate() {
                    prev_t[i] = c.t;
                }
                continue;
            }
            let st = race.car_status();
            let dt = 0.1;
            for i in 0..CARS {
                let c = &st[i];
                if c.speed_mps < 20.0 {
                    prev_t[i] = c.t;
                    continue;
                }
                // is a car close behind i (0-0.5 s, same line corridor)?
                let mut followed = false;
                let mut sidebyside = false;
                for j in 0..CARS {
                    if j == i || st[j].speed_mps < 20.0 {
                        continue;
                    }
                    let mut d = c.s - st[j].s; // + : j behind i
                    if d > len / 2.0 {
                        d -= len;
                    } else if d < -len / 2.0 {
                        d += len;
                    }
                    let dtt = (c.t - st[j].t).abs();
                    if d > 0.0 && d < 0.5 * c.speed_mps && dtt < 3.0 {
                        followed = true;
                    }
                    if d.abs() < 5.0 && dtt < 3.2 {
                        sidebyside = true;
                    }
                }
                let mv = if prev_t[i].is_nan() {
                    0.0
                } else {
                    (c.t - prev_t[i]).abs()
                };
                if followed {
                    close += dt;
                    lm += mv;
                    lt += dt;
                } else {
                    fm += mv;
                    ft += dt;
                }
                if sidebyside {
                    side += dt / 2.0;
                }
                prev_t[i] = c.t;
            }
        }
        let n = race.passes().len();
        println!("seed {seed}: close-follow {:.0} car-s, side-by-side {:.0} pair-s, passes {n}, lateral move/s followed {:.3} m free {:.3} m", close, side, lm / lt.max(1e-9), fm / ft.max(1e-9));
        tot_close += close;
        tot_side += side;
        tot_passes += n;
        lead_move += lm;
        lead_time += lt;
        free_move += fm;
        free_time += ft;
    }
    println!("TOTAL close {:.0} side {:.0} passes {tot_passes} | lat move/s followed {:.3} free {:.3} (ratio {:.2})", tot_close, tot_side, lead_move / lead_time.max(1e-9), free_move / free_time.max(1e-9), (lead_move / lead_time.max(1e-9)) / (free_move / free_time.max(1e-9)).max(1e-9));
}
