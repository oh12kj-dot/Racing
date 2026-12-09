//! Diagnosis only: trace followers `f..` of a slow car `h` over a tick window in the APP1 race.
//! `cargo run --release -p sim-session --example queue_trace -- seed h from to every f1 f2 ... [-- retire car tick]`

use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm};

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p = |i: usize| a[i].parse::<u64>().unwrap();
    let (seed, h, from, to, every) = (p(1), p(2) as usize, p(3), p(4), p(5));
    let mut fs: Vec<usize> = Vec::new();
    let mut retire = None;
    let mut i = 6;
    while i < a.len() {
        if a[i] == "R" {
            retire = Some((p(i + 1) as usize, p(i + 2)));
            break;
        }
        fs.push(p(i) as usize);
        i += 1;
    }
    let mut race = RaceSession::new_with_config(
        TRACK, SPEC, PIT, seed, StrategyArm::All, &Pb2Config::app(true, 5),
    )
    .unwrap();
    if let Some((c, t)) = retire {
        race.schedule_retire(c, t);
    }
    while race.world().sim_tick() < to {
        race.step(1);
        let tick = race.world().sim_tick();
        if tick < from || tick % every != 0 {
            continue;
        }
        let st = race.car_status();
        let w = race.world();
        let line = w.racing_line().unwrap();
        let (r, l) = line.corridor().limit_bounds(w.track().wrap_s(st[h].s));
        let hd = w.driver(VehicleId(h)).unwrap();
        println!(
            "tick {tick} H{h} s{:.1} t{:.2} v{:.2} lim[{r:.2},{l:.2}] line_t{:.2} hz{} mode{:?}",
            st[h].s, st[h].t, st[h].speed_mps, line.trajectory().t_at(st[h].s),
            race.track_hazards()[h], hd.intent().mode
        );
        for &f in &fs {
            let d = w.driver(VehicleId(f)).unwrap();
            let (k, vl, vfree) = d.limiter_debug();
            let (vs, vsc) = d.safe_bound();
            let inp = d.last_input();
            println!(
                "    car {f} ds{:.1} t{:.2} v{:.2} thr{:.2} brk{:.2} mode{:?} avoid_tgt{:?} off{:?} tt{:.2} lim k{k} {vl:.1}/{vfree:.1} vsafe{vs:.1} by{vsc:?} eye{:?} pred{:?}",
                w.track().signed_delta_s(st[f].s, st[h].s), st[f].t, st[f].speed_mps,
                inp.throttle, inp.brake, d.intent().mode,
                d.intent().avoidance.as_ref().map(|x| x.lateral_target),
                d.plan().offset.as_ref().map(|o| o.owner), d.plan().t_target,
                d.eye_status(), d.predictive_status().anomalous_now
            );
        }
    }
}
