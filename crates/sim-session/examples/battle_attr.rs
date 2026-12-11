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
    def: [u32; 5],
    def_refused: [u32; 9],
    samples: Vec<sim_driver::CoverSample>,
    drifts: Vec<(f32, f32)>,
    t_apex: Vec<f32>,
    drift_none: [u32; 4],
    cover_hits: [u32; 2],
    cont: Vec<(f64, usize, usize, [f64; 6])>,
    offs: Vec<(f64, usize)>,
    expected: Vec<u32>,
    look: [u32; 4],
    look_refused: [u32; 9],
    look_races: u32,
    str_t: f64, str_off: f64,
    cross: Vec<(f64, usize, f64, f64)>,
    steps: Vec<(f64, usize)>,
    step_n: u32, step_matched: u32,
}

const FUNNEL: [&str; 14] = ["assess", "pressure", "attack", "straight", "braking", "dive", "setup", "alongside", "complete", "abort", "ref_geom", "ref_traffic", "ref_notow", "ref_noadv"];

fn run(seed: u64, end_s: f64) -> Res {
    let mut cfg = Pb2Config::app(true, 5);
    cfg.a2_gap_law = std::env::var("A2_GAP_LAW").is_ok();
    cfg.a2_dive_run = std::env::var("A2_DIVE_RUN").is_ok();
    cfg.tow_look = std::env::var("TOWLOOK").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    cfg.defence_cover = std::env::var("DEFENCE").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut race = RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &cfg).unwrap();
    let len = race.world().track().length();
    let mut g: Option<u64> = None;
    let mut r = Res { seed, ..Default::default() };
    let mut last_hit = vec![false; CARS * CARS];
    let mut last_onset = vec![-100.0f64; CARS * CARS];
    let mut off_state = vec![false; CARS];
    // per car history of (offset from line) every 0.5 s for the 2 s window
    let mut hist: Vec<Vec<f64>> = vec![vec![]; CARS];
    let mut hist_follow: Vec<Vec<bool>> = vec![vec![]; CARS];
    let mut last_move_t = vec![-100.0f64; CARS];
    let trace_on = std::env::var("TRACE").is_ok();
    let refusals_on = std::env::var("REFUSALS").is_ok();
    let mut trace: Vec<Vec<[f64; 7]>> = vec![vec![]; CARS];
    let mut prev_s = vec![f64::NAN; CARS];
    let mut ser: Vec<Vec<(f64, f64, bool)>> = vec![vec![]; CARS];
    let mut last_step = vec![-100.0f64; CARS];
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
                let lastoff = |i: usize| hist[i].last().cloned().unwrap_or(f64::NAN);
                let vlat = |i: usize| if hist[i].len() >= 2 { (hist[i][hist[i].len() - 1] - hist[i][hist[i].len() - 2]) / 0.1 } else { f64::NAN };
                r.cont.push((t, x, y, [lastoff(x), lastoff(y), vlat(x), vlat(y), st[x].t, st[y].t]));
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
            if refusals_on {
                let d = race.world().driver(VehicleId(i)).unwrap();
                if let Some(x) = d.commit_refusals().last() {
                    if tick.abs_diff(x.tick) <= 1 && x.kind == 0 {
                        let (h, lk) = d.gap_law_for_tests();
                        let drop = c.speed_mps - race.world().racing_line().unwrap().speed_profile().v_at(tr.wrap_s(c.s + 2.0 * c.speed_mps));
                        r.events.push(format!("REFLAW seed {seed} car {i} tick {tick} gap {:.1} limit {:.1} h {:.2} law {lk} closing {:.2} drop2s {:.1} v {:.1}", x.gap, x.gap_limit, h, x.closing, drop, c.speed_mps));
                    }
                }
            }
            let fr = tr.frame_at(c.s);
            let lim = if c.t > 0.0 { fr.width_left } else { fr.width_right };
            let off = c.t.abs() > lim;
            if off && !off_state[i] { r.offtrack += 1; r.offs.push((t, i)); r.events.push(format!("OFFTRACK seed {seed} t+{t:.1} car {i} s{:.0} t{:+.1}", c.s, c.t)); }
            off_state[i] = off;
            if trace_on && c.s > 2650.0 && c.s < 3400.0 {
                let vp = race.world().racing_line().unwrap().speed_profile().v_at(c.s);
                let fr2 = tr.frame_at(c.s);
                let lim2 = if c.t > 0.0 { fr2.width_left } else { fr2.width_right };
                trace[i].push([t, c.s, c.t, c.t - tj.t_at(c.s), c.speed_mps, vp, lim2]);
            }
            if c.speed_mps < 20.0 { continue; }
            let mut followed = false; let mut side = false; let mut lead_dt: Option<f64> = None; let mut lead_t = f64::NAN;
            for j in 0..CARS {
                if j == i || st[j].speed_mps < 20.0 { continue; }
                let mut d = c.s - st[j].s;
                if d > len / 2.0 { d -= len; } else if d < -len / 2.0 { d += len; }
                let dt = (c.t - st[j].t).abs();
                if d > 0.0 && d < 0.6 * c.speed_mps && dt < 3.0 { followed = true; lead_dt = Some(dt); lead_t = st[j].t; }
                if d.abs() < 5.0 && dt < 3.2 { side = true; }
                if d > 0.0 && d < 0.5 * c.speed_mps && dt < 3.0 { r.close_s += 0.1; }
            }
            if side { r.side_s += 0.05; }
            if followed && c.s > 2060.0 && c.s < 3170.0 {
                r.str_t += 0.1;
                if lead_dt.is_some_and(|d| d >= 0.35) { r.str_off += 0.1; }
            }
            if prev_s[i] < 3170.0 && c.s >= 3170.0 && followed { r.cross.push((t, i, lead_dt.unwrap_or(f64::NAN), c.t - tj.t_at(c.s))); }
            // A1-4''' series: own offset from the line (inside positive) on the straight, with the tow flag.
            if c.s > 2060.0 && c.s < 3170.0 { let in_pressure = race.world().driver(VehicleId(i)).and_then(|d| d.engagement_status().belief).is_some_and(|b| b.phase == sim_driver::EngagementPhase::Pressure);
                ser[i].push((t, c.t - tj.t_at(c.s), in_pressure)); }
            prev_s[i] = c.s;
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
    // cover windows [start, release + 3 s] per car, in seconds from green
    let gt = g.unwrap();
    let mut wins: Vec<(usize, f64, f64)> = vec![];
    for i in 0..CARS {
        let d = race.world().driver(VehicleId(i)).unwrap();
        let mut open: Option<f64> = None;
        for e in &d.defence_counters().events {
            let te = (e.tick as f64 - gt as f64) / 60.0;
            if e.kind == 0 { open = Some(te); } else if e.kind >= 2 { if let Some(t0) = open.take() { wins.push((i, t0, te + 3.0)); } }
        }
        if let Some(t0) = open { wins.push((i, t0, end_s)); }
    }
    // A1-1: at the leader's braking point (s 3170) a follower with a look this zone and a partial lateral overlap.
    let mut a11 = 0u32;
    for &(ts, ci) in &r.steps.clone() {
        let d = race.world().driver(VehicleId(ci)).unwrap();
        let _ = (ts, d);
    }
    for &(tc, ci, dtv, own_off) in &r.cross.clone() {
        let mut t0 = None;
        let d = race.world().driver(VehicleId(ci)).unwrap();
        for e in &d.look_counters().events {
            let te = (e.tick as f64 - gt as f64) / 60.0;
            if e.kind == 0 && te <= tc && tc - te < 15.0 { t0 = Some(te); }
        }
        if let Some(t0) = t0 {
            let _ = t0;
        }
        if t0.is_some() && own_off.abs() > 0.3 { r.look[3] += 0; r.events.push(format!("LOOK_NOT_BACK seed {seed} car {ci} t+{tc:.1} own_off {own_off:+.2}")); }
        if t0.is_some() && dtv > 0.3 && dtv < 1.9 { a11 += 1; r.events.push(format!("A11 seed {seed} car {ci} t+{tc:.1} dt {dtv:.2}")); }
    }
    r.look_races = a11;
    // A1-4''': an out-and-back excursion of the 1 s mean offset: y - y0 >= 0.3 m for >= 1.0 s (y0 = median of y over
    // [t-6, t-3] s), back to <= 0.2 m within 5 s of its end; counted in the tow only.
    if let Ok(v) = std::env::var("OSERIES") {
        let mut it = v.split(',');
        let (sd, ci): (u64, usize) = (it.next().unwrap().parse().unwrap(), it.next().unwrap().parse().unwrap());
        if sd == seed {
            let line: Vec<String> = ser[ci].iter().filter(|x| ((x.0 * 10.0).round() as i64) % 5 == 0).map(|x| format!("{:.1}:{:+.2}{}", x.0, x.1, if x.2 { "f" } else { "" })).collect();
            r.events.push(format!("OSERIES {}", line.join(" ")));
        }
    }
    for i in 0..CARS {
        let sv = &ser[i];
        let mut k0 = 0;
        while k0 < sv.len() {
            let mut k1 = k0 + 1;
            while k1 < sv.len() && sv[k1].0 - sv[k1 - 1].0 < 0.15 { k1 += 1; }
            let run = &sv[k0..k1];
            let n = run.len();
            if n >= 80 {
                let y: Vec<f64> = (0..n).map(|k| if k >= 9 { run[k - 9..=k].iter().map(|x| x.1).sum::<f64>() / 10.0 } else { f64::NAN }).collect();
                let d: Vec<f64> = (0..n).map(|k| {
                    if k < 69 { return f64::NAN; }
                    let mut w: Vec<f64> = y[k - 60..=k - 30].to_vec();
                    w.sort_by(|p, q| p.total_cmp(q));
                    y[k] - w[w.len() / 2]
                }).collect();
                let mut k = 0;
                while k < n {
                    if d[k].is_finite() && d[k] >= 0.3 {
                        let st = k;
                        while k < n && d[k].is_finite() && d[k] >= 0.3 { k += 1; }
                        let e = k;
                        if e - st >= 10 && (st..e).filter(|&q| run[q].2).count() * 2 >= e - st {
                            if (e..(e + 50).min(n)).any(|q| d[q].is_finite() && d[q] <= 0.2) {
                                r.steps.push((run[st].0, i));
                                r.step_n += 1;
                            }
                        }
                    } else { k += 1; }
                }
            }
            k0 = k1;
        }
    }
    for i in 0..CARS {
        let d = race.world().driver(VehicleId(i)).unwrap();
        for e in &d.look_counters().events {
            if e.kind != 0 { continue; }
            let te = (e.tick as f64 - gt as f64) / 60.0;
            if r.steps.iter().any(|&(ts, k)| k == i && ts >= te - 0.5 && ts <= te + 6.0) { r.step_matched += 1; }
        }
    }
    for &(t, a, b, d) in &r.cont.clone() {
        for &(c, t0, t1) in &wins { if (c == a || c == b) && t >= t0 && t <= t1 {
            r.cover_hits[1] += 1;
            // l = covering car, f = the other; offsets from the line, lateral speed of l toward f (+), released?
            let (ol, of, vl, tl, tf) = if c == a { (d[0], d[1], d[2], d[4], d[5]) } else { (d[1], d[0], d[3], d[5], d[4]) };
            let toward = vl * (tf - tl).signum();
            let rel = t >= t1 - 3.0; // released = after the hold ended
            r.events.push(format!("CONTACT_IN_COVER seed {seed} t+{t:.1} cars {a},{b} cover car {c} window {t0:.1}..{t1:.1} released {rel} off_L {ol:+.1} off_F {of:+.1} vlat_L_toward_F {toward:+.2} L_left_of_F {}", tl > tf));
        } }
    }
    if trace_on {
        for c in 0..CARS {
            for w in trace[c].windows(2) {
                if w[0][1] < 3280.0 && w[1][1] >= 3280.0 {
                    let incov = wins.iter().any(|&(k, t0, t1)| k == c && w[1][0] >= t0 && w[1][0] <= t1);
                    let p = w[1];
                    // the minimum margin to the inside limit in the next 40 m is not recorded here; report the sample
                    let offtr = r.offs.iter().any(|&(to, k)| k == c && (to - p[0]).abs() < 3.0);
                    r.events.push(format!("PASSAGE seed {seed} car {c} cover {incov} t{:.1} v {:.1} vp {:.1} pos {:+.2} off {:+.2} offtrack {offtr}", p[0], p[4], p[5], p[2], p[3]));
                }
            }
        }
        for &(c, t0, t1) in &wins {
            let mut line = format!("TRACE seed {seed} car {c} win {t0:.1}..{t1:.1}:");
            for p in trace[c].iter().filter(|p| p[0] >= t0 && p[0] <= t1 && p[1] > 3100.0) {
                line += &format!(" [t{:.1} s{:.0} t{:+.2} off{:+.2} v{:.1}/{:.1} lim{:.1}]", p[0], p[1], p[2], p[3], p[4], p[5], p[6]);
            }
            r.events.push(line);
        }
    }
    for &(t, a) in &r.offs.clone() {
        for &(c, t0, t1) in &wins { if c == a && t >= t0 && t <= t1 { r.cover_hits[0] += 1; r.events.push(format!("OFFTRACK_IN_COVER seed {seed} t+{t:.1} car {a} window {t0:.1}..{t1:.1}")); } }
    }
    for p in race.passes() { r.events.push(format!("PASS seed {seed} tick {} car {} opp {:?}", p.tick, p.car, p.opponent)); }
    for i in 0..CARS {
        let d = race.world().driver(VehicleId(i)).unwrap();
        r.mistakes += d.corner_mistakes();
        let c = d.engagement_status().counters;
        let v = [c.assess_entries, c.pressure_entries, c.attack_entries, c.attack_straight_entries, c.attack_braking_entries, c.dive_entries, c.setup_entries, c.alongside_entries, c.completions, c.aborts, c.side_blocked_geometry, c.side_blocked_traffic, c.refused_not_in_tow, c.refused_no_advantage];
        for (k, x) in v.iter().enumerate() { r.funnel[k] += *x as u64; }
        if std::env::var("REFUSALS").is_ok() {
            for x in d.commit_refusals().iter().filter(|x| x.tick % 6 == 0) {
                r.events.push(format!("REF seed {seed} car {i} opp {} tick {} s {:.0} v {:.1} kind {} gap {:.1} limit {:.1} drive {:.2} closing {:.2} d_brake {:.0} dive {}", x.opponent, x.tick, x.s, x.v, x.kind, x.gap, x.gap_limit, x.drive, x.closing, x.d_brake, x.dive));
            }
        }
        let lc = d.look_counters();
        r.look[0] += lc.started; r.look[1] += lc.returned; r.look[2] += lc.released_early; r.look[3] += lc.late_return;
        for k in 0..9 { r.look_refused[k] += lc.refused[k]; }
        for e in &lc.events { r.events.push(format!("LOOK seed {seed} car {i} kind {} tick {} opp {} s{:.0} v{:.0} off {:+.2} d_brake {:.0}", e.kind, e.tick, e.opponent, e.s, e.v, e.offset, e.d_brake)); }
        let dc = d.defence_counters();
        r.def[0] += dc.decisions; r.def[1] += dc.started; r.def[2] += dc.released_brake; r.def[3] += dc.released_early;
        for k in 0..9 { r.def_refused[k] += dc.refused[k]; }
        r.samples.extend(dc.samples.iter().cloned());
        r.t_apex.extend(dc.no_pred_t_apex.iter().cloned());
        r.drifts.extend(dc.drifts.iter().cloned());
        for k in 0..4 { r.drift_none[k] += dc.drift_none[k]; }
        for e in &dc.events { r.events.push(format!("COVER seed {seed} car {i} kind {} tick {} opp {} s{:.0} v{:.0} off {:+.1} m_apex {:+.2}s m_meet {:+.2}s d_brake {:.0}", e.kind, e.tick, e.opponent, e.s, e.v, e.offset, e.m_apex_sigma, e.m_meet_sigma, e.d_brake)); }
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
    let mut looks_per_race: Vec<u32> = vec![];
    for r in &all {
        println!("seed {}: car-laps {:.1} close {:.0} side {:.0} passes {} contacts {} offtrack {} mistakes {} moves/min followed {:.2} free {:.2}", r.seed, r.car_laps, r.close_s, r.side_s, r.passes, r.contacts, r.offtrack, r.mistakes, 60.0 * r.moves_followed / r.time_followed.max(1e-9), 60.0 * r.moves_free / r.time_free.max(1e-9));
        tot.car_laps += r.car_laps; tot.close_s += r.close_s; tot.side_s += r.side_s; tot.passes += r.passes; tot.contacts += r.contacts; tot.offtrack += r.offtrack; tot.mistakes += r.mistakes;
        tot.moves_followed += r.moves_followed; tot.time_followed += r.time_followed; tot.moves_free += r.moves_free; tot.time_free += r.time_free;
        for k in 0..14 { tot.funnel[k] += r.funnel[k]; }
        for k in 0..4 { tot.look[k] += r.look[k]; }
        for k in 0..9 { tot.look_refused[k] += r.look_refused[k]; }
        tot.step_n += r.step_n; tot.step_matched += r.step_matched;
        tot.look_races += r.look_races; tot.str_t += r.str_t; tot.str_off += r.str_off;
        tot.expected.push(0); tot.expected.pop();
        looks_per_race.push(r.look[0]);
        for k in 0..5 { tot.def[k] += r.def[k]; }
        for k in 0..9 { tot.def_refused[k] += r.def_refused[k]; }
        tot.samples.extend(r.samples.iter().cloned());
        tot.t_apex.extend(r.t_apex.iter().cloned());
        tot.drifts.extend(r.drifts.iter().cloned());
        for k in 0..4 { tot.drift_none[k] += r.drift_none[k]; }
        for k in 0..2 { tot.cover_hits[k] += r.cover_hits[k]; }
        let exp = r.samples.iter().filter(|x| {
            let sa = (x.sigma * x.sigma + sim_driver::COVER_DRIFT_SIGMA_APEX_M.powi(2)).sqrt();
            let sm = (x.sigma * x.sigma + sim_driver::COVER_DRIFT_SIGMA_MEET_M.powi(2)).sqrt();
            !x.entry_in_path && x.m_apex - sim_driver::COVER_DRIFT_BIAS_APEX_M >= (1.0 - 3.0 * x.skill) * sa && x.m_meet - sim_driver::COVER_DRIFT_BIAS_MEET_M >= (1.0 - 3.0 * x.skill) * sm
        }).count() as u32;
        tot.expected.push(exp);
    }
    let per100 = |x: f64| 100.0 * x / tot.car_laps.max(1e-9);
    println!("TOTAL races {} car-laps {:.1} | close {:.0} side {:.0} | passes {} ({:.2}/100cl) contacts {} ({:.2}) offtrack {} ({:.2}) mistakes {} ({:.2})", all.len(), tot.car_laps, tot.close_s, tot.side_s, tot.passes, per100(tot.passes as f64), tot.contacts, per100(tot.contacts as f64), tot.offtrack, per100(tot.offtrack as f64), tot.mistakes, per100(tot.mistakes as f64));
    let mf = 60.0 * tot.moves_followed / tot.time_followed.max(1e-9); let mr = 60.0 * tot.moves_free / tot.time_free.max(1e-9);
    println!("moves/min followed {:.2} free {:.2} ratio {:.2}", mf, mr, mf / mr.max(1e-9));
    let f: Vec<String> = FUNNEL.iter().zip(tot.funnel.iter()).map(|(n, v)| format!("{n} {v}")).collect();
    println!("FUNNEL {}", f.join(" | "));
    println!("DEFENCE decisions {} started {} held_at_brake {} released_early {} | refused [blocked/lap1 {}, no_zone {}, no_follower {}, no_pred {}, below_theta {}, no_room {}, traffic {}, window_missed {}, gate_g {}]", tot.def[0], tot.def[1], tot.def[2], tot.def[3], tot.def_refused[0], tot.def_refused[1], tot.def_refused[2], tot.def_refused[3], tot.def_refused[4], tot.def_refused[5], tot.def_refused[6], tot.def_refused[7], tot.def_refused[8]);
    if !tot.t_apex.is_empty() {
        let mut m: Vec<f32> = tot.t_apex.iter().cloned().filter(|x| x.is_finite()).collect(); m.sort_by(|a, b| a.total_cmp(b));
        let q = |p: f64| m[((m.len() as f64 - 1.0) * p) as usize];
        println!("no_pred follower time-to-apex over {} ticks: p10 {:.1} p50 {:.1} p90 {:.1} s; share > 6 s {:.2}", m.len(), q(0.1), q(0.5), q(0.9), m.iter().filter(|x| **x > 6.0).count() as f64 / m.len() as f64);
    }
    if !tot.samples.is_empty() {
        let n = tot.samples.len();
        let mut ka: Vec<i32> = tot.samples.iter().map(|x| x.k_apex).collect(); ka.sort();
        let none_apex = ka.iter().filter(|k| **k < 0).count();
        let mut ma: Vec<f64> = tot.samples.iter().map(|x| (x.m_apex - sim_driver::COVER_DRIFT_BIAS_APEX_M) / (x.sigma * x.sigma + sim_driver::COVER_DRIFT_SIGMA_APEX_M.powi(2)).sqrt()).collect(); ma.sort_by(|a, b| a.total_cmp(b));
        let mut mm: Vec<f64> = tot.samples.iter().map(|x| (x.m_meet - sim_driver::COVER_DRIFT_BIAS_MEET_M) / (x.sigma * x.sigma + sim_driver::COVER_DRIFT_SIGMA_MEET_M.powi(2)).sqrt()).collect(); mm.sort_by(|a, b| a.total_cmp(b));
        let q = |v: &Vec<f64>, p: f64| v[((v.len() as f64 - 1.0) * p) as usize];
        println!("DECISIONS {n}: k_apex p50 {} p90 {} p99 {} (no apex step {none_apex}); M_c/sigma_c apex p10 {:.2} p50 {:.2} p90 {:.2}; meet p10 {:.2} p50 {:.2} p90 {:.2}; entry_in_path {:.2}", ka[n / 2], ka[n * 9 / 10], ka[(n as f64 * 0.99) as usize], q(&ma, 0.1), q(&ma, 0.5), q(&ma, 0.9), q(&mm, 0.1), q(&mm, 0.5), q(&mm, 0.9), tot.samples.iter().filter(|x| x.entry_in_path).count() as f64 / n as f64);
        let mut ex = tot.expected.clone(); ex.sort();
        println!("EXPECTED covers per race (theta from actual skill): {:?} median {}", ex, ex[ex.len() / 2]);
    }
    { let mut lp = looks_per_race.clone(); lp.sort(); println!("LOOK started {} returned {} released_early {} late_return {} | refused [not_pressure {}, not_straight {}, no_zone {}, no_leader {}, no_wake {}, no_room {}, traffic {}, too_late {}, not_yet {}] | per race {:?} median {}", tot.look[0], tot.look[1], tot.look[2], tot.look[3], tot.look_refused[0], tot.look_refused[1], tot.look_refused[2], tot.look_refused[3], tot.look_refused[4], tot.look_refused[5], tot.look_refused[6], tot.look_refused[7], tot.look_refused[8], lp, lp[lp.len() / 2]);
      println!("A1-4' follower-in-tow on the straight (s 2060..3170): time {:.0} s, offset >= 0.35 m from the leader {:.0} s = {:.1} % ; A1-1 partial-overlap crossings with a look: {} | A1-4'' steps {} ({:.2}/race) matched looks {}", tot.str_t, tot.str_off, 100.0 * tot.str_off / tot.str_t.max(1e-9), tot.look_races, tot.step_n, tot.step_n as f64 / all.len() as f64, tot.step_matched); }
    println!("IN_COVER offtrack {} contacts {} (window: cover start .. release + 3 s)", tot.cover_hits[0], tot.cover_hits[1]);
    println!("DRIFT lost [window None, zone gone, follower gone, zone changed]: {:?}", tot.drift_none);
    if !tot.drifts.is_empty() {
        for (name, sel) in [("apex", 0usize), ("meet", 1usize)] {
            let mut d: Vec<f64> = tot.drifts.iter().map(|x| if sel == 0 { x.0 as f64 } else { x.1 as f64 }).collect(); d.sort_by(|a, b| a.total_cmp(b));
            let med = d[d.len() / 2];
            let mut dev: Vec<f64> = d.iter().map(|x| (x - med).abs()).collect(); dev.sort_by(|a, b| a.total_cmp(b));
            let mad = dev[dev.len() / 2];
            println!("DRIFT {name}: pairs {} median {:.2} MAD {:.2} (sigma {:.2}) p10 {:.2} p90 {:.2}", d.len(), med, mad, 1.4826 * mad, d[d.len() / 10], d[d.len() * 9 / 10]);
        }
    }
    if std::env::var("EVENTS").is_ok() { for r in &all { for e in &r.events { println!("{e}"); } } }
}
