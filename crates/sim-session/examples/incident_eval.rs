//! Diagnosis only (APP1 fix I with the S10b app config): every incident span (a car flagged by
//! `track_incidents`) in a 5-lap app race; for the first incident, the same window replayed with
//! incident flags off (the control: identical history up to the first flag).
//! Per span: I1 time below 0.5 m/s of cars within 100 m behind the incident car while it is flagged
//! (and the longest continuous stop), I2 cars arriving within 200 m that are past it within 20 s,
//! I3 contacts with the incident car (OBB circle proxy: centres within 2.2 m laterally and 4.6 m
//! along).
//! `incident_eval seed`
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS, RUN_RUNNING};
const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

struct Span {
    car: usize,
    from: u64,
    to: u64,
}

struct Stats {
    stopped_s: f64,
    longest_s: f64,
    arrivals: u32,
    past_in_20: u32,
    contacts: u32,
}

fn measure(seed: u64, cfg: &Pb2Config, h: usize, from: u64, to: u64) -> Stats {
    let mut race =
        RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, cfg).unwrap();
    let start = race.world().sim_tick();
    race.step((from - start) as u32);
    let len = race.world().track().length();
    let mut st_ticks = 0u32;
    let mut run = [0u32; CARS];
    let mut longest = 0u32;
    let mut arrive = [None::<u64>; CARS];
    let mut past = [false; CARS];
    let mut contact_last = [false; CARS];
    let mut contacts = 0;
    // Follow arrivals up to 20 s after the span ends.
    let end = to + 20 * 60;
    for tick in from..end {
        race.step(1);
        let st = race.car_status();
        let hs = st[h].s + st[h].laps as f64 * len;
        for c in 0..CARS {
            if c == h || st[c].run_state != RUN_RUNNING {
                continue;
            }
            let d = hs - (st[c].s + st[c].laps as f64 * len);
            if tick < to {
                if (0.0..100.0).contains(&d) && st[c].speed_mps < 0.5 {
                    st_ticks += 1;
                    run[c] += 1;
                    longest = longest.max(run[c]);
                } else {
                    run[c] = 0;
                }
                if (0.0..200.0).contains(&d) && arrive[c].is_none() {
                    arrive[c] = Some(tick);
                }
            }
            if let Some(a) = arrive[c] {
                if !past[c] && d < -5.0 && tick <= a + 20 * 60 {
                    past[c] = true;
                }
            }
            let hit = d.abs() < 4.6 && (st[c].t - st[h].t).abs() < 2.2;
            if hit && !contact_last[c] && tick < to {
                contacts += 1;
            }
            contact_last[c] = hit;
        }
    }
    Stats {
        stopped_s: st_ticks as f64 / 60.0,
        longest_s: longest as f64 / 60.0,
        arrivals: arrive.iter().filter(|a| a.is_some()).count() as u32,
        past_in_20: past.iter().filter(|p| **p).count() as u32,
        contacts,
    }
}

fn main() {
    let seed: u64 = std::env::args().nth(1).unwrap().parse().unwrap();
    let app = Pb2Config::app(true, 5);
    let control = Pb2Config {
        incident_flags: false,
        ..Pb2Config::app(true, 5)
    };
    // Find the spans.
    let mut race =
        RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &app).unwrap();
    let mut open = [None::<u64>; CARS];
    let mut spans = Vec::new();
    let cap = race.world().sim_tick() + 5 * 150 * 60;
    loop {
        race.step(1);
        let tick = race.world().sim_tick();
        let inc = race.track_incidents();
        for c in 0..CARS {
            match (inc[c], open[c]) {
                (true, None) => open[c] = Some(tick),
                (false, Some(f)) => {
                    spans.push(Span {
                        car: c,
                        from: f,
                        to: tick,
                    });
                    open[c] = None;
                }
                _ => {}
            }
        }
        let st = race.car_status();
        if tick >= cap || st.iter().all(|c| c.run_state != RUN_RUNNING || c.laps >= 5) {
            for c in 0..CARS {
                if let Some(f) = open[c] {
                    spans.push(Span {
                        car: c,
                        from: f,
                        to: tick,
                    });
                }
            }
            break;
        }
    }
    spans.sort_by_key(|s| s.from);
    println!("seed {seed}: {} incident spans", spans.len());
    for (k, sp) in spans.iter().enumerate() {
        let a = measure(seed, &app, sp.car, sp.from, sp.to);
        let mut line = format!(
            "  #{k} car {} ticks {}..{} ({:.1} s) | app: stopped {:.1} s, longest {:.1} s, past-in-20 {}/{}, contacts {}",
            sp.car,
            sp.from,
            sp.to,
            (sp.to - sp.from) as f64 / 60.0,
            a.stopped_s,
            a.longest_s,
            a.past_in_20,
            a.arrivals,
            a.contacts
        );
        if k == 0 {
            let c = measure(seed, &control, sp.car, sp.from, sp.to);
            line.push_str(&format!(
                " | control: stopped {:.1} s, longest {:.1} s, past-in-20 {}/{}, contacts {} | I1 ratio {:.2}",
                c.stopped_s,
                c.longest_s,
                c.past_in_20,
                c.arrivals,
                c.contacts,
                if c.stopped_s > 0.0 { a.stopped_s / c.stopped_s } else { f64::NAN }
            ));
        }
        println!("{line}");
    }
}
