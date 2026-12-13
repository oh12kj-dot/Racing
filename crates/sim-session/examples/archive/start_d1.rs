//! Diagnosis only (APP1 S3 D1): for a car pair at the launch, per tick: each car's t and t_ref,
//! the side clearance's wanted / clamped t and final target offset, the plan's offset path
//! (owner, start offset -> target) and t_target. `-- seed ego other to_s every_ticks`

use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm};

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p = |i: usize, d: u64| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let (seed, e, o, to, every) = (p(1, 1_812_594_824), p(2, 14) as usize, p(3, 13) as usize, p(4, 4), p(5, 6));
    let mut race =
        RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &Pb2Config::app(true, 5)).unwrap();
    let mut green = None;
    loop {
        race.step(1);
        let tick = race.world().sim_tick();
        if green.is_none() {
            green = race.green_tick();
        }
        let Some(g) = green else { continue };
        if tick - g > to * 60 {
            break;
        }
        if (tick - g) % every != 0 {
            continue;
        }
        let st = race.car_status();
        let line = race.world().racing_line().unwrap();
        let mut out = format!("t+{:5.2}", (tick - g) as f64 / 60.0);
        for c in [e, o] {
            let d = race.world().driver(VehicleId(c)).unwrap();
            let tref = line.trajectory().t_at(st[c].s);
            let (w, cl, off) = d.side_clearance_debug();
            let plan = d.plan();
            let po = plan
                .offset
                .map(|x| format!("{:?} {:.2}->{:.2} L{:.0}", x.owner, x.path.start_offset, x.path.target, x.path.l_trans))
                .unwrap_or_else(|| "-".into());
            out += &format!(
                " | car{c} s{:.1} t{:.2} tref{:.2} v{:.1} want{:.2} clamp{:.2} off{:.2} tt{:.2} [{po}]",
                st[c].s, st[c].t, tref, st[c].speed_mps, w, cl, off, plan.t_target
            );
        }
        out += &format!(" | dt {:.2} ds {:.2}", st[e].t - st[o].t, st[o].s - st[e].s);
        println!("{out}");
    }
}
