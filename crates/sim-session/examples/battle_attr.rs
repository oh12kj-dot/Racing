//! Diagnosis only (contract docs/attack-defence-contract.md section 4, B0): the pre-registered
//! battle measurements with per-event attribution. No behaviour change.
//! `battle_attr from to [end_s]`  (races run in parallel threads; green+20 s .. green+end_s, default 300)
use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
use std::sync::mpsc;

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

#[derive(Clone, Copy)]
struct Obb { c: [f64; 2], f: [f64; 2], hl: f64, hw: f64 }
fn obb_of(e: &sim_core::VehicleEntry) -> Obb {
    let st = e.vehicle.state();
    let f = st.forward();
    let n = (f.x * f.x + f.z * f.z).sqrt().max(1e-9);
    let d = e.vehicle.params().dimensions;
    Obb { c: [st.position.x, st.position.z], f: [f.x / n, f.z / n], hl: 0.5 * d.length, hw: 0.5 * d.width }
}
fn overlap(a: &Obb, b: &Obb) -> bool {
    let ra = [-a.f[1], a.f[0]];
    let rb = [-b.f[1], b.f[0]];
    let dot = |u: [f64; 2], v: [f64; 2]| u[0] * v[0] + u[1] * v[1];
    let radius = |o: &Obb, r: [f64; 2], axis: [f64; 2]| dot(o.f, axis).abs() * o.hl + dot(r, axis).abs() * o.hw;
    let delta = [b.c[0] - a.c[0], b.c[1] - a.c[1]];
    for axis in [a.f, ra, b.f, rb] {
        let o = radius(a, ra, axis) + radius(b, rb, axis) - dot(delta, axis).abs();
        if o.is_nan() || o <= 0.0 { return false; }
    }
    true
}

#[derive(Default, Clone)]
struct Res {
    seed: u64,
    car_laps: f64,
    close_s: f64,
    side_s: f64,
    passes: usize,
    contacts: u32,
    offtrack: u32,
    mistakes: u32,
    moves_followed: f64, time_followed: f64,
    moves_free: f64, time_free: f64,
    funnel: [u64; 14],
    events: Vec<String>,
}

const FUNNEL: [&str; 14] = ["assess", "pressure", "attack", "straight", "braking", "dive", "setup", "alongside", "complete", "abort", "ref_geom", "ref_traffic", "ref_notow", "ref_noadv"];

fn run(seed: u64, end_s: f64) -> Res {
    let cfg = Pb2Config::app(true, 5);
    let mut race = RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &cfg).unwrap();
    let len = race.world().track().length();
    let mut g = None;
    let mut r = Res { seed, ..Default::default() };
    let mut last_hit = vec![false; CARS * CARS];
    let mut last_onset = vec![-100.0f64; CARS * CARS];
    let mut off_state = vec![false; CARS];
    // per car history of (offset from line) every 0.5 s for the 2 s window
    let mut hist: Vec<Vec<f64>> = vec![vec![]; CARS];
    let mut hist_follow: Vec<Vec<bool>> = vec![vec![]; CARS];
    let mut last_move_t = vec![-100.0f64; CARS];
    let mut lap0 = vec![f64::NAN; CARS];
    let mut lap1 = vec![0.0f64; CARS];
    let mut st = race.car_status();
    loop {
        race.step(1);
        let tick = race.world().sim_tick();
        if g.is_none() { g = race.green_tick(); }
        let Some(g) = g else { continue };
        let t = (tick - g) as f64 / 60.0;
        if t > end_s { break; }
        if t < 20.0 { continue; }
        // contacts every tick
        let obbs: Vec<Obb> = race.world().vehicles().iter().map(obb_of).collect();
        for x in 0..CARS { for y in (x + 1)..CARS {
            let k = x * CARS + y;
            let d2 = (obbs[x].c[0] - obbs[y].c[0]).powi(2) + (obbs[x].c[1] - obbs[y].c[1]).powi(2);
            let hit = d2 <= 64.0 && overlap(&obbs[x], &obbs[y]);
            if hit && !last_hit[k] && t - last_onset[k] >= 3.0 {
                r.contacts += 1;
                let sx = st[x].s;
                r.events.push(format!("CONTACT seed {seed} t+{t:.1} cars {x},{y} s{sx:.0} v {:.0}/{:.0} dt {:+.1}", st[x].speed_mps, st[y].speed_mps, st[x].t - st[y].t));
            }
            if hit { last_onset[k] = t; }
            last_hit[k] = hit;
        } }
        if tick % 6 != 0 { continue; }
        st = race.car_status();
        let tr = race.world().track();
        let tj = race.world().racing_line().unwrap().trajectory();
        for i in 0..CARS {
            let c = &st[i];
            if lap0[i].is_nan() { lap0[i] = c.laps as f64 + c.s / len; }
            lap1[i] = c.laps as f64 + c.s / len;
            let fr = tr.frame_at(c.s);
            let lim = if c.t > 0.0 { fr.width_left } else { fr.width_right };
            let off = c.t.abs() > lim;
            if off && !off_state[i] { r.offtrack += 1; r.events.push(format!("OFFTRACK seed {seed} t+{t:.1} car {i} s{:.0} t{:+.1}", c.s, c.t)); }
            off_state[i] = off;
            if c.speed_mps < 20.0 { continue; }
            let mut followed = false; let mut side = false;
            for j in 0..CARS {
                if j == i || st[j].speed_mps < 20.0 { continue; }
                let mut d = c.s - st[j].s;
                if d > len / 2.0 { d -= len; } else if d < -len / 2.0 { d += len; }
                let dt = (c.t - st[j].t).abs();
                if d > 0.0 && d < 0.6 * c.speed_mps && dt < 3.0 { followed = true; }
                if d.abs() < 5.0 && dt < 3.2 { side = true; }
                if d > 0.0 && d < 0.5 * c.speed_mps && dt < 3.0 { r.close_s += 0.1; }
            }
            if side { r.side_s += 0.05; }
            // 2 s window moves, sampled at 0.1 s: keep 21 samples
            let o = c.t - tj.t_at(c.s);
            hist[i].push(o); hist_follow[i].push(followed);
            if hist[i].len() > 21 { hist[i].remove(0); hist_follow[i].remove(0); }
            if hist[i].len() == 21 {
                let f0 = hist_follow[i][0];
                if f0 { r.time_followed += 0.1 } else { r.time_free += 0.1 }
                if (o - hist[i][0]).abs() >= 0.5 && t - last_move_t[i] >= 2.0 {
                    last_move_t[i] = t;
                    if f0 { r.moves_followed += 1.0 } else { r.moves_free += 1.0 }
                }
            }
        }
    }
    r.car_laps = (0..CARS).map(|i| lap1[i] - lap0[i]).filter(|x| x.is_finite()).sum();
    r.passes = race.passes().len();
    for p in race.passes() { r.events.push(format!("PASS seed {seed} tick {} car {} opp {:?}", p.tick, p.car, p.opponent)); }
    for i in 0..CARS {
        let d = race.world().driver(VehicleId(i)).unwrap();
        r.mistakes += d.corner_mistakes();
        let c = d.engagement_status().counters;
        let v = [c.assess_entries, c.pressure_entries, c.attack_entries, c.attack_straight_entries, c.attack_braking_entries, c.dive_entries, c.setup_entries, c.alongside_entries, c.completions, c.aborts, c.side_blocked_geometry, c.side_blocked_traffic, c.refused_not_in_tow, c.refused_no_advantage];
        for (k, x) in v.iter().enumerate() { r.funnel[k] += *x as u64; }
    }
    r
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (from, to): (u64, u64) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    let end_s: f64 = a.get(3).map(|s| s.parse().unwrap()).unwrap_or(300.0);
    let (tx, rx) = mpsc::channel();
    let mut hs = vec![];
    for seed in from..=to {
        let tx = tx.clone();
        hs.push(std::thread::spawn(move || { tx.send(run(seed, end_s)).unwrap(); }));
    }
    drop(tx);
    let mut all: Vec<Res> = rx.iter().collect();
    for h in hs { h.join().unwrap(); }
    all.sort_by_key(|r| r.seed);
    let mut tot = Res::default();
    for r in &all {
        println!("seed {}: car-laps {:.1} close {:.0} side {:.0} passes {} contacts {} offtrack {} mistakes {} moves/min followed {:.2} free {:.2}", r.seed, r.car_laps, r.close_s, r.side_s, r.passes, r.contacts, r.offtrack, r.mistakes, 60.0 * r.moves_followed / r.time_followed.max(1e-9), 60.0 * r.moves_free / r.time_free.max(1e-9));
        tot.car_laps += r.car_laps; tot.close_s += r.close_s; tot.side_s += r.side_s; tot.passes += r.passes; tot.contacts += r.contacts; tot.offtrack += r.offtrack; tot.mistakes += r.mistakes;
        tot.moves_followed += r.moves_followed; tot.time_followed += r.time_followed; tot.moves_free += r.moves_free; tot.time_free += r.time_free;
        for k in 0..14 { tot.funnel[k] += r.funnel[k]; }
    }
    let per100 = |x: f64| 100.0 * x / tot.car_laps.max(1e-9);
    println!("TOTAL races {} car-laps {:.1} | close {:.0} side {:.0} | passes {} ({:.2}/100cl) contacts {} ({:.2}) offtrack {} ({:.2}) mistakes {} ({:.2})", all.len(), tot.car_laps, tot.close_s, tot.side_s, tot.passes, per100(tot.passes as f64), tot.contacts, per100(tot.contacts as f64), tot.offtrack, per100(tot.offtrack as f64), tot.mistakes, per100(tot.mistakes as f64));
    let mf = 60.0 * tot.moves_followed / tot.time_followed.max(1e-9); let mr = 60.0 * tot.moves_free / tot.time_free.max(1e-9);
    println!("moves/min followed {:.2} free {:.2} ratio {:.2}", mf, mr, mf / mr.max(1e-9));
    let f: Vec<String> = FUNNEL.iter().zip(tot.funnel.iter()).map(|(n, v)| format!("{n} {v}")).collect();
    println!("FUNNEL {}", f.join(" | "));
    if std::env::var("EVENTS").is_ok() { for r in &all { for e in &r.events { println!("{e}"); } } }
}
