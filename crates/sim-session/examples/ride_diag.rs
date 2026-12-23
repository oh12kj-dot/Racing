//! Diagnosis only: body heave / airborne wheels and lateral wander on straights.
//! `ride_diag seed seconds`
use sim_core::VehicleId;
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
    let mut g = None;
    // per car: heave samples, airborne ticks, ticks, max |vy|, t-target error samples, yaw-rate samples
    let mut heave: Vec<Vec<f64>> = vec![vec![]; CARS];
    let mut air = [0u64; CARS];
    let mut n = [0u64; CARS];
    let mut vymax = [0.0f64; CARS];
    let mut terr: Vec<Vec<f64>> = vec![vec![]; CARS];
    let mut yaw: Vec<Vec<f64>> = vec![vec![]; CARS];
    let mut worst_air: Vec<(u64, usize, f64)> = vec![];
    let mut bins = vec![0u32; 90];
    let mut tot = vec![0u32; 90];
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
        if t < 15.0 {
            continue;
        }
        let st = race.car_status();
        let tr = race.world().track();
        for i in 0..CARS {
            let c = &st[i];
            let fr = tr.frame_at(c.s);
            if fr.curvature.abs() > 1.0 / 3000.0 || c.speed_mps < 40.0 {
                continue;
            }
            let v = race.world().vehicles()[i].vehicle.state();
            let rel = v.position - fr.position;
            let h = rel.dot(fr.normal);
            heave[i].push(h);
            let b = ((c.s / 50.0) as usize).min(89);
            tot[b] += 1;
            if (h - 0.42).abs() > 0.08 {
                bins[b] += 1;
            }
            n[i] += 1;
            if std::env::var("TRACE")
                .ok()
                .and_then(|x| x.parse::<usize>().ok())
                == Some(i)
                && c.s > 380.0
                && c.s < 440.0
            {
                let fwd = v
                    .orientation
                    .rotate_vec3(sim_math::Vec3::new(1.0, 0.0, 0.0));
                let rgt = v
                    .orientation
                    .rotate_vec3(sim_math::Vec3::new(0.0, 0.0, 1.0));
                let hdg = fwd.dot(fr.lateral).atan2(fwd.dot(fr.tangent));
                let pitch = fwd.dot(fr.normal).asin();
                let roll = rgt.dot(fr.normal).asin();
                println!(
                    "tr s {:.2} hdg {:.4} pitch {:.4} roll {:.4} h {:.4}",
                    c.s, hdg, pitch, roll, h
                );
            }
            let grounded = v.wheels.iter().filter(|w| w.grounded).count();
            if grounded < 4 {
                air[i] += 1;
                if grounded == 0 {
                    worst_air.push((tick, i, c.s));
                }
            }
            let vy = v.velocity.dot(fr.normal).abs();
            if vy > vymax[i] {
                vymax[i] = vy;
            }
            let d = race.world().driver(VehicleId(i)).unwrap();
            terr[i].push(c.t - d.plan().t_target);
            yaw[i].push(v.angular_velocity.dot(fr.normal));
        }
    }
    let sd = |x: &Vec<f64>| {
        let m = x.iter().sum::<f64>() / x.len().max(1) as f64;
        (x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt()
    };
    let sign_changes = |x: &Vec<f64>| {
        x.windows(2)
            .filter(|w| w[0].signum() != w[1].signum())
            .count()
    };
    println!("seed {seed}: straight samples per car");
    for i in 0..CARS {
        if n[i] < 100 {
            continue;
        }
        println!("car {i:2}: n {:5} heave sd {:.4} m  range [{:.3},{:.3}]  |v_normal| max {:.2} m/s  not-4-grounded {:.2}%  t-target sd {:.3} m max {:.2}  yaw sd {:.4} rad/s",
            n[i], sd(&heave[i]),
            heave[i].iter().cloned().fold(f64::MAX, f64::min), heave[i].iter().cloned().fold(f64::MIN, f64::max),
            vymax[i], 100.0 * air[i] as f64 / n[i] as f64, sd(&terr[i]),
            terr[i].iter().cloned().fold(0.0, |a: f64, b| a.max(b.abs())), sd(&yaw[i]));
        let _ = sign_changes(&yaw[i]);
    }
    println!("all-wheels-off ticks: {}", worst_air.len());
    let mut v: Vec<(usize, u32, u32)> = (0..90)
        .map(|b| (b * 50, bins[b], tot[b]))
        .filter(|x| x.2 > 0)
        .collect();
    v.sort_by(|a, b| b.1.cmp(&a.1));
    for x in v.iter().take(14) {
        println!(
            "s {:4}-{:4}: {:4} heave>8cm of {:4} samples",
            x.0,
            x.0 + 50,
            x.1,
            x.2
        );
    }
}
