//! Diagnosis only (APP1 S5): one car's lateral path state per N ticks in a window after green.
//! `lane_dbg seed car t_from t_to every`
use sim_core::VehicleId;
use sim_driver::LateralPath;
use sim_session::{Pb2Config, RaceSession, StrategyArm};
const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p = |i: usize| a[i].parse::<f64>().unwrap();
    let (seed, car, from, to, every) = (p(1) as u64, p(2) as usize, p(3), p(4), p(5) as u64);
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
        let st = &race.car_status()[car];
        let d = race.world().driver(VehicleId(car)).unwrap();
        let plan = d.plan();
        let tr = race.world().track();
        let desc = match plan.offset.map(|o| (o.owner, o.lateral)) {
            Some((ow, LateralPath::Lane(lp))) => {
                let x = lp.x(tr, st.s);
                format!(
                    "{ow:?} Lane x{x:.1} g{:.2} tlane{:.2} merge{:?} dt{:.2}",
                    lp.g(x).0,
                    lp.t_lane,
                    lp.merge,
                    LateralPath::Lane(lp).dt(tr, st.s)
                )
            }
            Some((ow, l)) => format!("{ow:?} {:?} dt{:.2}", l.as_offset_path(), l.dt(tr, st.s)),
            None => "none".into(),
        };
        let all = race.car_status();
        let near: String = all
            .iter()
            .filter(|c| {
                c.car as usize != car && (c.s - st.s).abs() < 8.0 && (c.t - st.t).abs() < 4.0
            })
            .map(|c| format!("[{} ds{:.1} dt{:.1}]", c.car, c.s - st.s, c.t - st.t))
            .collect();
        println!(
            "t+{t:5.2} s{:.1} t{:.2} v{:.1} t_target{:.2} mode{:?} | {desc} {near}",
            st.s,
            st.t,
            st.speed_mps,
            plan.t_target,
            d.intent().mode
        );
    }
}
