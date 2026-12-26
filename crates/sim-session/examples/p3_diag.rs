//! Diagnosis only (APP1 S10b P3): which bound holds a rear-pack car through T1 in lap 1.
//! `p3_diag seed car[,car..] t_from t_to every_ticks`
use sim_core::VehicleId;
use sim_driver::LateralPath;
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let seed: u64 = a[1].parse().unwrap();
    let cars: Vec<usize> = a[2].split(',').map(|c| c.parse().unwrap()).collect();
    let (from, to): (f64, f64) = (a[3].parse().unwrap(), a[4].parse().unwrap());
    let every: u64 = a[5].parse().unwrap();
    let cfg = Pb2Config {
        start_lanes: true,
        ..Pb2Config::app(true, 5)
    };
    let mut race =
        RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &cfg).unwrap();
    let mut g = None;
    loop {
        race.step(1);
        let tick = race.world().sim_tick();
        if g.is_none() {
            g = race.green_tick();
        }
        let Some(g) = g else { continue };
        let t = (tick - g) as f64 / 60.0;
        if t > to {
            break;
        }
        if t < from || (tick - g) % every != 0 {
            continue;
        }
        let st = race.car_status();
        let tr = race.world().track();
        let lane_t = |i: usize| -> Option<f64> {
            match race
                .world()
                .driver(VehicleId(i))
                .unwrap()
                .plan()
                .offset
                .map(|o| o.lateral)
            {
                Some(LateralPath::Lane(lp)) => Some(lp.lane_t(lp.x(tr, st[i].s))),
                _ => None,
            }
        };
        for &c in &cars {
            let d = race.world().driver(VehicleId(c)).unwrap();
            let (vf, vg) = d.gap_speeds();
            let (vs, by) = d.safe_bound();
            let fp = d.free_parts();
            let av = d.avoid_gap_speed();
            let p = d.p_debug();
            let it = d.intent();
            let inp = d.last_input();
            let lim = d.limiter_debug();
            let mut line = format!(
                "t+{t:.2} car {c} s{:.1} t{:.2} lane {:?} v{:.1} | vfree {vf:.1} vgap {vg:.1} vsafe {vs:.1} by {by:?} avoidgap {av:?} lead {:?} free[cap {:.1} corner {:.1} hor {:.1} pace {:.1} offcap {:.1}] mode {:?} avoid {:?} thr {:.2} brk {:.2} steer {:.3} lim {} limiter {:?}",
                st[c].s, st[c].t, lane_t(c).map(|x| (x * 100.0).round() / 100.0), st[c].speed_mps, p.3, fp[0], fp[1], fp[2], fp[3], fp[4], it.mode, it.avoidance, inp.throttle, inp.brake, inp.steer, race.world().track().is_within_limits(sim_track::TrackCoord { s: st[c].s, t: st[c].t }), lim
            );
            for j in 0..CARS {
                let ds = st[j].s - st[c].s;
                if j != c && ds > -6.0 && ds < 40.0 && (st[j].t - st[c].t).abs() < 6.0 {
                    line.push_str(&format!(
                        "\n      [{j} ds {ds:.1} dt {:.2} v {:.1} lane_t {:?}]",
                        st[j].t - st[c].t,
                        st[j].speed_mps,
                        lane_t(j)
                            .map(|x| (x - st[c].t * 0.0 - st[j].t) * 100.0)
                            .map(|x| x.round() / 100.0)
                    ));
                }
            }
            println!("{line}");
        }
    }
}
