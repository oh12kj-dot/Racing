//! Diagnosis only: replicates `PathCtx::relation`'s predicted term (true states, finite-difference
//! `t_dot`, ego tracking error ignored) for ego `e` against car `c` at the APP1 start.
//! `cargo run --release -p sim-session --example start_rel -- [seed] [e] [c] [to_s]`

use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm};

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let seed: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(1_812_594_824);
    let e: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    let c: usize = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(0);
    let to: f64 = a.get(4).and_then(|s| s.parse().ok()).unwrap_or(2.0);
    let mut race = RaceSession::new_with_config(
        TRACK, SPEC, PIT, seed, StrategyArm::All, &Pb2Config::app(true, 5),
    )
    .unwrap();
    let mut prev_t: Option<f64> = None;
    let mut green = None;
    loop {
        race.step(1);
        let tick = race.world().sim_tick();
        green = green.or(race.green_tick());
        let st = race.car_status();
        let tc_dot = prev_t.map_or(0.0, |p| (st[c].t - p) * 60.0);
        prev_t = Some(st[c].t);
        let Some(g) = green else { continue };
        let tt = (tick - g) as f64 / 60.0;
        if tt > to {
            break;
        }
        if (tick - g) % 6 != 0 {
            continue;
        }
        let w = race.world();
        let track = w.track();
        let line = w.racing_line_of(VehicleId(e)).unwrap().trajectory();
        let d = w.driver(VehicleId(e)).unwrap();
        let off = d.plan().offset.as_ref().map(|o| o.lateral.clone());
        let planned = |s: f64| line.t_at(s) + off.as_ref().map_or(0.0, |p| p.dt(track, s));
        let (se, sc) = (st[e].s, st[c].s);
        let ds = track.signed_delta_s(se, sc);
        let (ve, vc) = (st[e].speed_mps, st[c].speed_mps);
        let dt = (ds / (ve - vc).max(1.0)).clamp(0.0, 2.0);
        let ds_m = ds + vc.max(0.0) * dt;
        let s_m = track.wrap_s(se + ds_m);
        let e_track = st[e].t - planned(se);
        let t_e = planned(s_m); // + e_track * remaining (ignored; printed)
        let d_line = line.t_at(s_m) - line.t_at(sc);
        let slope = (line.t_at(track.wrap_s(sc + 1.0)) - line.t_at(track.wrap_s(sc - 1.0))) / 2.0;
        let e_dot = tc_dot - slope * vc.max(0.0);
        let drift = (d_line + e_dot * dt).clamp(d_line.min(0.0) - 1.0, d_line.max(0.0) + 1.0);
        let t_c = st[c].t + drift;
        println!(
            "t+{tt:4.2} ds{ds:5.2} ve{ve:4.2} vc{vc:4.2} dt{dt:4.2} ds_m{ds_m:5.2} | ego t{:5.2} e_track{e_track:5.2} t_e(pred){t_e:5.2} | car t{:5.2} tdot{tc_dot:5.2} lineD{d_line:5.2} drift{drift:5.2} t_c(pred){t_c:5.2} | sep_pred{:5.2} sep_now{:5.2} (reach 2.2) line_t(se){:5.2}",
            st[e].t, st[c].t, (t_c - t_e).abs(), (st[c].t - st[e].t).abs(), line.t_at(se)
        );
    }
}
