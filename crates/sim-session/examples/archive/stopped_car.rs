//! Acceptance harness of `docs/stopped-car-on-track.md` (a car race control has retired on the
//! track). Read-only observation of a `RaceSession`; it changes nothing.
//!
//! - `scan [k_from k_to]`: for `T = 7200 + 60 k` retire car 5 at tick `T`, run until it stops and
//!   print where (section 5.1). It reads nothing about the followers except how many running cars
//!   are within 400 m behind the stop.
//! - `run <T> [trace]`: one fixture, rows R1-R6 of section 5.2 over the window W (retirement tick
//!   to 30 s after the recovery), with the evidence per car.
//! - `control <T>`: the same window without the retirement, to attribute events that are not the
//!   hazard's.
//!
//! `cargo run --release -p sim-session --example stopped_car -- scan`

#![allow(clippy::needless_range_loop)]

use sim_session::{RaceSession, StrategyArm, CARS, RECOVERY_TICKS, RUN_RUNNING, RUN_WITHDRAWN};
use sim_vehicle::WheelIndex;
use std::sync::atomic::{AtomicUsize, Ordering};

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

const SEED: u64 = 0x6C0A_0051;
const HAZARD: usize = 5;
const A_RETIRE: f64 = 4.0;
const STOP_MPS: f64 = 0.5;
const PASS_WINDOW_TICKS: u64 = 1800;
const AFTER_RECOVERY_TICKS: u64 = 1800;
const YELLOW_BEHIND_M: f64 = 50.0;
const YELLOW_AHEAD_M: f64 = 200.0;
const RANGE_BEHIND_M: f64 = 200.0;

fn new_race() -> RaceSession {
    RaceSession::new(TRACK, SPEC, PIT, SEED, StrategyArm::All).expect("race")
}

struct Car {
    s: f64,
    t: f64,
    speed: f64,
    hl: f64,
    hw: f64,
    running: bool,
    withdrawn: bool,
}

fn cars(race: &RaceSession) -> Vec<Car> {
    let status = race.car_status();
    race.world()
        .vehicles()
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let d = e.vehicle.params().dimensions;
            Car {
                s: e.coord.s,
                t: e.coord.t,
                speed: e.vehicle.state().forward_speed(),
                hl: 0.5 * d.length,
                hw: 0.5 * d.width,
                running: status[i].run_state == RUN_RUNNING,
                withdrawn: status[i].run_state == RUN_WITHDRAWN,
            }
        })
        .collect()
}

fn t_line(race: &RaceSession, s: f64) -> f64 {
    race.world().racing_line().expect("line").trajectory().t_at(s)
}

fn kappa(race: &RaceSession, s: f64) -> f64 {
    race.world().track().frame_at(s).curvature
}

// ---------------------------------------------------------------------------------------
// Scan
// ---------------------------------------------------------------------------------------

struct ScanRow {
    k: u32,
    t_retire: u64,
    stop_tick: Option<u64>,
    v0: f64,
    s0: f64,
    s_h: f64,
    t_h: f64,
    t_line: f64,
    kappa: f64,
    behind: Vec<(usize, f64)>,
}

fn scan_one(k: u32) -> ScanRow {
    let t_retire = 7200 + 60 * k as u64;
    let mut race = new_race();
    race.schedule_retire(HAZARD, t_retire);
    race.step(t_retire as u32);
    let c0 = cars(&race);
    let (s0, v0) = (c0[HAZARD].s, c0[HAZARD].speed);
    let mut stop_tick = None;
    for _ in 0..3000 {
        race.step(1);
        let h = &cars(&race)[HAZARD];
        if !h.running && h.speed.abs() < STOP_MPS {
            stop_tick = Some(race.sim_tick());
            break;
        }
    }
    let c = cars(&race);
    let h = &c[HAZARD];
    let track = race.world().track();
    let behind = (0..CARS)
        .filter(|&i| i != HAZARD && c[i].running)
        .filter_map(|i| {
            let d = track.signed_delta_s(c[i].s, h.s);
            (d > 0.0 && d <= 400.0).then_some((i, d))
        })
        .collect();
    ScanRow {
        k,
        t_retire,
        stop_tick,
        v0,
        s0,
        s_h: h.s,
        t_h: h.t,
        t_line: t_line(&race, h.s),
        kappa: kappa(&race, h.s),
        behind,
    }
}

fn class_of(r: &ScanRow) -> &'static str {
    let off = (r.t_h - r.t_line).abs();
    if off <= 1.5 && r.kappa.abs() <= 0.002 {
        "FA"
    } else if r.kappa.abs() >= 0.004 && r.t_h * r.kappa.signum() > 0.0 && off <= 1.5 {
        "FB"
    } else if off >= 3.5 {
        "FC"
    } else {
        "-"
    }
}

fn scan(from: u32, to: u32) {
    let next = AtomicUsize::new(from as usize);
    let rows = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for _ in 0..14 {
            sc.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::SeqCst);
                if k > to as usize {
                    break;
                }
                let r = scan_one(k as u32);
                rows.lock().unwrap().push(r);
            });
        }
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort_by_key(|r| r.k);
    println!("k T v0 s0 stop_tick s_H t_H t_line kappa behind400 class");
    for r in &rows {
        println!(
            "{} {} {:.2} {:.1} {} {:.1} {:.2} {:.2} {:+.4} {} {}",
            r.k,
            r.t_retire,
            r.v0,
            r.s0,
            r.stop_tick.map_or("none".to_string(), |t| t.to_string()),
            r.s_h,
            r.t_h,
            r.t_line,
            r.kappa,
            r.behind.len(),
            class_of(r)
        );
    }
    for class in ["FA", "FB", "FC"] {
        let pick = rows
            .iter()
            .find(|r| class_of(r) == class && r.stop_tick.is_some() && r.behind.len() >= 3);
        match pick {
            Some(r) => println!("{class}: first T = {} (k {})", r.t_retire, r.k),
            None => println!("{class}: none in the scan"),
        }
    }
}

// ---------------------------------------------------------------------------------------
// Geometry helpers for the rows
// ---------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Obb {
    c: [f64; 2],
    f: [f64; 2],
    hl: f64,
    hw: f64,
}

fn obb_of(e: &sim_core::VehicleEntry) -> Obb {
    let st = e.vehicle.state();
    let f = st.forward();
    let n = (f.x * f.x + f.z * f.z).sqrt().max(1e-9);
    let d = e.vehicle.params().dimensions;
    Obb {
        c: [st.position.x, st.position.z],
        f: [f.x / n, f.z / n],
        hl: 0.5 * d.length,
        hw: 0.5 * d.width,
    }
}

/// SAT penetration depth of two footprints (`None`: apart).
fn sat_depth(a: &Obb, b: &Obb) -> Option<f64> {
    let ra = [-a.f[1], a.f[0]];
    let rb = [-b.f[1], b.f[0]];
    let dot = |u: [f64; 2], v: [f64; 2]| u[0] * v[0] + u[1] * v[1];
    let radius = |o: &Obb, r: [f64; 2], axis: [f64; 2]| {
        dot(o.f, axis).abs() * o.hl + dot(r, axis).abs() * o.hw
    };
    let delta = [b.c[0] - a.c[0], b.c[1] - a.c[1]];
    let mut best = f64::INFINITY;
    for axis in [a.f, ra, b.f, rb] {
        let o = radius(a, ra, axis) + radius(b, rb, axis) - dot(delta, axis).abs();
        if o.is_nan() || o <= 0.0 {
            return None;
        }
        best = best.min(o);
    }
    Some(best)
}

/// Distance of a wheel contact point beyond the track limits (0 inside) [m].
fn beyond_limits(track: &sim_track::Track, c: sim_track::TrackCoord) -> f64 {
    if track.is_within_limits(c) {
        return 0.0;
    }
    let sign = if c.t >= 0.0 { 1.0 } else { -1.0 };
    let mut lo = 0.0;
    let mut hi = c.t.abs();
    for _ in 0..30 {
        let mid = 0.5 * (lo + hi);
        if track.is_within_limits(sim_track::TrackCoord::new(c.s, sign * mid)) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    c.t.abs() - lo
}

// ---------------------------------------------------------------------------------------
// One fixture
// ---------------------------------------------------------------------------------------

#[derive(Default)]
struct Episode {
    start: u64,
    min_clear: f64,
    peak_speed: f64,
}

struct PassRec {
    car: usize,
    start: u64,
    pass: Option<u64>,
    deadline: u64,
    min_clear: f64,
    peak_speed: f64,
}

fn run(t_retire: u64, retire: bool, trace: bool) {
    let mut race = new_race();
    if retire {
        race.schedule_retire(HAZARD, t_retire);
    }
    race.step(t_retire as u32);
    let c0 = cars(&race);
    let (s0, v0) = (c0[HAZARD].s, c0[HAZARD].speed);
    let t0 = c0[HAZARD].t;
    let (limit_r, limit_l) = race
        .world()
        .racing_line()
        .expect("line")
        .corridor()
        .limit_bounds(s0);
    let park_left = (limit_l - t0) < (t0 - limit_r);
    println!(
        "fixture T {t_retire}: retirement point s {s0:.1} t {t0:.2} v0 {v0:.2} (limits {limit_r:.2}..{limit_l:.2}, park side {})",
        if park_left { "left" } else { "right" }
    );

    let mut stop_tick: Option<u64> = None;
    let mut end_tick: Option<u64> = None;
    let mut withdraw_tick: Option<u64> = None;
    let mut episodes: Vec<Option<Episode>> = (0..CARS).map(|_| None).collect();
    let mut passes: Vec<PassRec> = Vec::new();
    let mut prev_ds: Vec<Option<f64>> = vec![None; CARS];
    let mut v_cross_viol: Vec<(u64, usize, f64, f64)> = Vec::new();
    let mut crossings = 0u32;
    let mut contact_last = [false; CARS * CARS];
    let mut contacts: Vec<(u64, usize, usize, f64)> = Vec::new();
    let mut out_ticks = [0u64; CARS];
    let mut out_max = [0.0f64; CARS];
    let mut first_out: Vec<Option<u64>> = vec![None; CARS];
    let mut other_retired: Vec<(u64, usize)> = Vec::new();
    let mut seen_other = [false; CARS];
    let mut prev_rank: Vec<usize> = Vec::new();
    let mut order_changes: Vec<(u64, usize, usize)> = Vec::new();
    let mut peak_zone_speed = 0.0f64;
    let mut hazard_stop: Option<(f64, f64, f64)> = None;
    let mut mean_decel_t: Option<f64> = None;
    let flag_start = t_retire;

    loop {
        race.step(1);
        let tick = race.sim_tick();
        let c = cars(&race);
        let flagged = race.track_hazards()[HAZARD];
        let h = &c[HAZARD];
        let track = race.world().track();
        let profile = race.world().racing_line().expect("line").speed_profile();
        // Hazard stop and recovery.
        if retire && stop_tick.is_none() && !h.running && h.speed.abs() < STOP_MPS {
            stop_tick = Some(tick);
            hazard_stop = Some((h.s, h.t, h.speed));
            mean_decel_t = Some((tick - flag_start) as f64 / 60.0);
        }
        if retire && withdraw_tick.is_none() && h.withdrawn {
            withdraw_tick = Some(tick);
            end_tick = Some(tick + AFTER_RECOVERY_TICKS);
        }

        // R4: nothing else retired.
        for i in 0..CARS {
            if i != HAZARD && !c[i].running && !seen_other[i] {
                seen_other[i] = true;
                other_retired.push((tick, i));
            }
        }

        // R2 contacts and R3 limits.
        let obbs: Vec<Obb> = race.world().vehicles().iter().map(obb_of).collect();
        for a in 0..CARS {
            if c[a].withdrawn {
                continue;
            }
            for b in (a + 1)..CARS {
                if c[b].withdrawn {
                    continue;
                }
                let d2 = (obbs[a].c[0] - obbs[b].c[0]).powi(2) + (obbs[a].c[1] - obbs[b].c[1]).powi(2);
                let k = a * CARS + b;
                if d2 > 64.0 {
                    contact_last[k] = false;
                    continue;
                }
                match sat_depth(&obbs[a], &obbs[b]) {
                    Some(depth) => {
                        if !contact_last[k] {
                            contacts.push((tick, a, b, depth));
                        }
                        contact_last[k] = true;
                    }
                    None => contact_last[k] = false,
                }
            }
        }
        for (i, e) in race.world().vehicles().iter().enumerate() {
            if c[i].withdrawn {
                continue;
            }
            let st = e.vehicle.state();
            let params = e.vehicle.params();
            let mut worst = 0.0f64;
            for w in WheelIndex::ALL {
                let (centre, _) = e.vehicle.wheel_world_transform(w);
                let contact = centre - st.up() * params.tyre_radius(w);
                let (coord, _, _) = track.world_to_track_checked(contact, Some(e.coord.s));
                worst = worst.max(beyond_limits(track, coord));
            }
            if worst > 0.0 {
                out_ticks[i] += 1;
                out_max[i] = out_max[i].max(worst);
                first_out[i].get_or_insert(tick);
            }
        }

        // R1 / R5 over the cars behind the flagged hazard.
        if retire && flagged {
            let hl_h = h.hl;
            for i in 0..CARS {
                if i == HAZARD || !c[i].running {
                    prev_ds[i] = None;
                    continue;
                }
                let ds = track.signed_delta_s(c[i].s, h.s);
                let hl_sum = c[i].hl + hl_h;
                if (-YELLOW_BEHIND_M..=YELLOW_AHEAD_M).contains(&ds) {
                    peak_zone_speed = peak_zone_speed.max(c[i].speed);
                    if let Some(ep) = episodes[i].as_mut() {
                        ep.peak_speed = ep.peak_speed.max(c[i].speed);
                    }
                }
                // Episode start: within 200 m behind.
                if episodes[i].is_none() && ds > 0.0 && ds <= RANGE_BEHIND_M {
                    episodes[i] = Some(Episode {
                        start: tick,
                        min_clear: f64::INFINITY,
                        peak_speed: c[i].speed,
                    });
                }
                if let Some(ep) = episodes[i].as_mut() {
                    if ds.abs() < hl_sum + 1.0 {
                        let clear = (c[i].t - h.t).abs() - c[i].hw - h.hw;
                        ep.min_clear = ep.min_clear.min(clear);
                    }
                }
                // Crossing the hazard's station (R5a).
                if let Some(p) = prev_ds[i] {
                    if p > 0.0 && ds <= 0.0 {
                        crossings += 1;
                        let limit = 0.85 * profile.v_at(h.s) + 1.0;
                        if c[i].speed > limit {
                            v_cross_viol.push((tick, i, c[i].speed, limit));
                        }
                        if let Some(ep) = episodes[i].as_ref() {
                            let _ = ep;
                        }
                    }
                }
                prev_ds[i] = Some(ds);
                // Entirely past (R1).
                if ds < -hl_sum {
                    if let Some(ep) = episodes[i].take() {
                        let stop = stop_tick.unwrap_or(u64::MAX / 2);
                        passes.push(PassRec {
                            car: i,
                            start: ep.start,
                            pass: Some(tick),
                            deadline: stop.max(ep.start) + PASS_WINDOW_TICKS,
                            min_clear: ep.min_clear,
                            peak_speed: ep.peak_speed,
                        });
                    }
                }
            }
            // Unresolved episodes past their deadline are R1 failures (recorded once).
            for i in 0..CARS {
                if let Some(ep) = episodes[i].as_ref() {
                    if let Some(stop) = stop_tick {
                        let deadline = stop.max(ep.start) + PASS_WINDOW_TICKS;
                        if tick > deadline {
                            let ep = episodes[i].take().unwrap();
                            passes.push(PassRec {
                                car: i,
                                start: ep.start,
                                pass: None,
                                deadline,
                                min_clear: ep.min_clear,
                                peak_speed: ep.peak_speed,
                            });
                        }
                    }
                }
            }
        } else if retire {
            for e in episodes.iter_mut() {
                *e = None;
            }
            for p in prev_ds.iter_mut() {
                *p = None;
            }
        }

        // R5b: order changes among running cars while either is in the yellow zone.
        let order = race.world().standings();
        let mut rank = vec![0usize; CARS];
        for (r, id) in order.iter().enumerate() {
            rank[id.0] = r;
        }
        if retire && flagged && !prev_rank.is_empty() {
            let in_zone = |i: usize| {
                let ds = track.signed_delta_s(c[i].s, h.s);
                (-YELLOW_BEHIND_M..=YELLOW_AHEAD_M).contains(&ds)
            };
            for a in 0..CARS {
                for b in (a + 1)..CARS {
                    if a == HAZARD || b == HAZARD || !c[a].running || !c[b].running {
                        continue;
                    }
                    if (rank[a] < rank[b]) != (prev_rank[a] < prev_rank[b])
                        && (in_zone(a) || in_zone(b))
                    {
                        order_changes.push((tick, a, b));
                    }
                }
            }
        }
        prev_rank = rank;

        if trace && retire && flagged && tick % 15 == 0 {
            let mut line = format!("tr {tick} H s{:.0} t{:.1} v{:.1} |", h.s, h.t, h.speed);
            for i in 0..CARS {
                if i == HAZARD || !c[i].running {
                    continue;
                }
                let ds = track.signed_delta_s(c[i].s, h.s);
                if (-60.0..=450.0).contains(&ds) {
                    line.push_str(&format!(" #{i} ds{ds:.0} t{:.1} v{:.1}", c[i].t, c[i].speed));
                }
            }
            println!("{line}");
        }

        let limit_tick = t_retire + 3000 + RECOVERY_TICKS + AFTER_RECOVERY_TICKS + 1000;
        if tick > limit_tick || end_tick.is_some_and(|e| tick >= e) {
            break;
        }
        if !retire && tick >= t_retire + 3000 + RECOVERY_TICKS + AFTER_RECOVERY_TICKS {
            break;
        }
    }

    // ------------------------------------------------------------- rows
    let mut fails: Vec<String> = Vec::new();
    println!("--- R1 pass");
    passes.sort_by_key(|p| (p.car, p.start));
    for p in &passes {
        match p.pass {
            Some(t) => {
                let ok = t <= p.deadline;
                if !ok {
                    fails.push(format!("R1 car {} passed late", p.car));
                }
                println!(
                    "  car {:2} within 200 m at {} passed at {} ({:.1} s after) deadline {} min lateral clearance {:.2} m peak zone speed {:.1} {}",
                    p.car,
                    p.start,
                    t,
                    (t - p.start) as f64 / 60.0,
                    p.deadline,
                    p.min_clear,
                    p.peak_speed,
                    if ok { "OK" } else { "LATE" }
                );
            }
            None => {
                fails.push(format!("R1 car {} did not pass", p.car));
                println!(
                    "  car {:2} within 200 m at {} NOT PAST by {} FAIL (min lateral clearance {:.2} m)",
                    p.car, p.start, p.deadline, p.min_clear
                );
            }
        }
    }
    let r1_ok = !fails.iter().any(|f| f.starts_with("R1"));
    println!("R1 {} ({} approaches)", verdict(r1_ok), passes.len());

    println!("--- R2 contacts (SAT, new overlap runs, any pair, W)");
    for (tick, a, b, d) in &contacts {
        if *tick >= t_retire {
            println!("  tick {tick} cars {a}-{b} depth {d:.3} m");
        }
    }
    let n_contacts = contacts.iter().filter(|c| c.0 >= t_retire).count();
    println!("R2 {} ({n_contacts} events)", verdict(n_contacts == 0));
    if n_contacts > 0 {
        fails.push(format!("R2 {n_contacts} contact events"));
    }

    println!("--- R3 wheel contact points outside the track limits (car-ticks, max depth)");
    let mut n_out = 0;
    for i in 0..CARS {
        if out_ticks[i] > 0 {
            n_out += 1;
            println!(
                "  car {i}: {} ticks, max {:.3} m beyond, first at {:?}",
                out_ticks[i], out_max[i], first_out[i]
            );
        }
    }
    println!("R3 {} ({n_out} cars)", verdict(n_out == 0));
    if n_out > 0 {
        fails.push(format!("R3 {n_out} cars outside the limits"));
    }

    println!("--- R4 other retirements");
    for (tick, i) in &other_retired {
        println!("  tick {tick}: car {i} not running");
    }
    let r4_ok = !retire || other_retired.is_empty();
    println!("R4 {}", verdict(r4_ok));
    if !r4_ok {
        fails.push("R4 other cars retired".into());
    }

    println!("--- R5 yellow");
    println!("  crossings of the hazard station: {crossings}");
    for (tick, i, v, lim) in &v_cross_viol {
        println!("  tick {tick} car {i} crossed at {v:.2} m/s > limit {lim:.2}");
    }
    println!("R5a {} (peak speed in the zone {:.1} m/s)", verdict(v_cross_viol.is_empty()), peak_zone_speed);
    for (tick, a, b) in &order_changes {
        println!("  tick {tick} order change {a}-{b}");
    }
    println!("R5b {} ({} order changes)", verdict(order_changes.is_empty()), order_changes.len());
    if !v_cross_viol.is_empty() {
        fails.push("R5a".into());
    }
    if !order_changes.is_empty() {
        fails.push("R5b".into());
    }

    println!("--- R6 retiring car");
    if let (Some(stop), Some((sh, th, _))) = (stop_tick, hazard_stop) {
        let track = race.world().track();
        let dist = track.signed_delta_s(s0, sh);
        let budget = v0 * v0 / (2.0 * A_RETIRE) + 20.0;
        let decel = v0 / mean_decel_t.unwrap_or(f64::NAN);
        let (lr, ll) = race.world().racing_line().expect("line").corridor().limit_bounds(sh);
        let mid = 0.5 * (lr + ll);
        let on_side = if park_left { th > mid } else { th < mid };
        let wd = withdraw_tick.map(|w| w as i64 - stop as i64);
        let ok_stop = dist <= budget;
        let ok_decel = (3.0..=5.0).contains(&decel);
        let ok_wd = wd.is_some_and(|d| (7200..=7202).contains(&d));
        println!(
            "  stopped at tick {stop} s {sh:.1} t {th:.2}: distance {dist:.1} m (budget {budget:.1}), mean decel {decel:.2} m/s^2, side {} (limits {lr:.2}..{ll:.2}), withdrawn {wd:?} ticks after the stop",
            if on_side { "park side" } else { "WRONG SIDE" }
        );
        println!(
            "R6 {} (stop {} decel {} side {} withdrawn {})",
            verdict(ok_stop && ok_decel && on_side && ok_wd),
            verdict(ok_stop),
            verdict(ok_decel),
            verdict(on_side),
            verdict(ok_wd)
        );
        if !(ok_stop && ok_decel && on_side && ok_wd) {
            fails.push("R6".into());
        }
    } else if retire {
        println!("R6 FAIL (the car never stopped)");
        fails.push("R6 never stopped".into());
    }
    println!("=== fixture T {t_retire}: {}", if fails.is_empty() { "ALL PASS" } else { "FAIL" });
    for f in &fails {
        println!("  fail: {f}");
    }
}

/// Driver internals of some cars every `every` ticks in `[from, to)`.
fn diag(t_retire: u64, from: u64, to: u64, every: u64, watch: &[usize]) {
    let mut race = new_race();
    race.schedule_retire(HAZARD, t_retire);
    race.step(from as u32);
    while race.sim_tick() < to {
        race.step(1);
        let tick = race.sim_tick();
        if tick % every != 0 {
            continue;
        }
        let c = cars(&race);
        let track = race.world().track();
        let h = &c[HAZARD];
        println!(
            "t{tick} H s{:.1} t{:.2} v{:.1} flag {}",
            h.s,
            h.t,
            h.speed,
            race.track_hazards()[HAZARD]
        );
        for &i in watch {
            let d = race.world().driver(sim_core::VehicleId(i)).expect("driver");
            let ds = track.signed_delta_s(c[i].s, h.s);
            let intent = d.intent();
            let plan = d.plan();
            let (v_safe, v_safe_car) = d.safe_bound();
            let (v_free, v_gap) = d.gap_speeds();
            println!(
                "  #{i} ds{ds:.1} t{:.2} v{:.1} psi {:.3} in(st {:.2} th {:.2} br {:.2}) rejoin {:?} mode {:?} avoid {:?} v_tgt {:.1} off {:?} v_safe {:.1}/{:?} v_free {:.1} v_gap {:.1} eye {} trk {} run {}",
                c[i].t,
                c[i].speed,
                d.perceived().heading_error,
                d.last_input().steer,
                d.last_input().throttle,
                d.last_input().brake,
                d.rejoin_status(),
                intent.mode,
                intent.avoidance.map(|a| a.lateral_target),
                plan.v_target,
                plan.offset.map(|o| (o.path.start_s as i64, o.path.start_offset, o.path.target, o.path.l_trans)),
                v_safe,
                v_safe_car,
                v_free,
                v_gap,
                d.eye_status().0,
                d.eye_status().1,
                c[i].running
            );
        }
    }
}

fn verdict(ok: bool) -> &'static str {
    if ok {
        "PASS"
    } else {
        "FAIL"
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("scan") => {
            let from = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
            let to = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(59);
            scan(from, to);
        }
        Some("run") => {
            let t: u64 = args.get(2).and_then(|s| s.parse().ok()).expect("T");
            run(t, true, args.get(3).is_some_and(|a| a == "trace"));
        }
        Some("diag") => {
            let t: u64 = args.get(2).and_then(|s| s.parse().ok()).expect("T");
            let from: u64 = args.get(3).and_then(|s| s.parse().ok()).expect("from");
            let to: u64 = args.get(4).and_then(|s| s.parse().ok()).expect("to");
            let every: u64 = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(30);
            let watch: Vec<usize> = args[6..].iter().filter_map(|s| s.parse().ok()).collect();
            diag(t, from, to, every, &watch);
        }
        Some("control") => {
            let t: u64 = args.get(2).and_then(|s| s.parse().ok()).expect("T");
            run(t, false, false);
        }
        _ => eprintln!("usage: stopped_car scan [from to] | run <T> [trace] | control <T>"),
    }
}
