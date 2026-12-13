//! Evaluation only (APP1 fix S5, Opus 2026-12-09 rows P1–P6): standing start on the real grid.
//! `cargo run --release -p sim-session --example start_eval -- [cfg] [seed_from] [seed_to]`
//! cfg = s5 (app + start_lanes) | control (app).

use sim_core::VehicleId;
use sim_driver::{DriverMode, LateralPath};
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS, RUN_RUNNING};

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
const HZ: u64 = 60;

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
    Obb { c: [st.position.x, st.position.z], f: [f.x / n, f.z / n], hl: 0.5 * d.length, hw: 0.5 * d.width }
}

fn sat_depth(a: &Obb, b: &Obb) -> Option<f64> {
    let ra = [-a.f[1], a.f[0]];
    let rb = [-b.f[1], b.f[0]];
    let dot = |u: [f64; 2], v: [f64; 2]| u[0] * v[0] + u[1] * v[1];
    let radius = |o: &Obb, r: [f64; 2], axis: [f64; 2]| dot(o.f, axis).abs() * o.hl + dot(r, axis).abs() * o.hw;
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

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let cfg = a.get(1).cloned().unwrap_or_else(|| "s5".into());
    let from: u64 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(1_812_594_824);
    let to: u64 = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(1_812_594_828);
    let config = match cfg.as_str() {
        "control" => Pb2Config::app(true, 5),
        "off" => Pb2Config { start_lanes: false, real_grid: false, incident_flags: false, start_yield_crossing: false, ..Pb2Config::app(true, 5) },
        "y1" => Pb2Config::app(true, 5),
        "noshuf" => Pb2Config { start_lanes: true, seeded_field: false, ..Pb2Config::app(true, 5) },
        _ => Pb2Config { start_lanes: true, start_yield_crossing: false, ..Pb2Config::app(true, 5) },
    };
    println!("cfg {cfg}");
    for seed in from..=to {
        eval(seed, &config);
    }
}

fn eval(seed: u64, config: &Pb2Config) {
    let mut race = RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, config).unwrap();
    let mut green = None;
    while green.is_none() {
        race.step(1);
        green = race.green_tick();
    }
    let g = green.unwrap();
    let st0 = race.car_status();
    let t_grid: Vec<f64> = st0.iter().map(|c| c.t).collect();
    let grid_pos: Vec<u32> = st0.iter().map(|c| c.position).collect();
    let pole = grid_pos.iter().position(|p| *p == 1).unwrap();
    let len = race.world().track().length();
    // End of lap 1: one line crossing after the start line (two if the slot is behind it).
    let lap1: Vec<u32> = st0.iter().map(|c| c.laps + if c.s > 0.5 * len { 2 } else { 1 }).collect();

    let mut first_move = [None::<u64>; CARS];
    let mut v3 = [0.0; CARS];
    let mut vmin = [f64::INFINITY; CARS];
    let mut runmax = [0.0f64; CARS];
    let mut drop = [0.0f64; CARS];
    let mut drop_at = [0.0f64; CARS];
    let mut below = [0.0f64; CARS];
    let mut below_s8 = [0.0f64; CARS];
    let mut below_at = [(0.0f64, None::<u32>); CARS];
    let mut min_clear = f64::INFINITY;
    let mut min_clear_pair = (0usize, 0usize, 0.0f64);
    let mut merge_done = [None::<f64>; CARS];
    let mut merge_start = [None::<f64>; CARS];
    let mut lane_dev = [0.0f64; CARS];
    let mut lane_plan_dev = [0.0f64; CARS];
    let mut first_dev: Option<(f64, usize, String)> = None;
    let mut merged_at = [None::<f64>; CARS];
    let mut has_lane = false;
    let mut seen_lane = [false; CARS];
    let mut lap1_pos = [None::<u32>; CARS];
    let mut contact_last = vec![false; CARS * CARS];
    let mut rejoin_last = [false; CARS];
    // Phases: 0 = t+0..30, 1 = rest of lap 1 (until the leader finishes it), 2 = later.
    let mut contacts = [0u32; 3];
    let mut rejoins = [0u32; 3];
    let mut car_laps = [0u32; 3];
    let mut laps_last: Vec<u32> = st0.iter().map(|c| c.laps).collect();
    let mut lap1_done = false;
    let mut start_contacts: Vec<String> = Vec::new();
    let mut lane_dev_grid = [0.0f64; CARS];
    let mut beside_starts = 0u32;
    let mut beside_info: Vec<String> = Vec::new();
    // P8 (report): T1 = first s past the start with |kappa| > 1/100 m; two-wide pairs there.
    let t1_s = (20..2000).map(|k| k as f64 * 2.5).find(|&s| race.world().track().frame_at(s).curvature.abs() > 0.01).unwrap_or(0.0);
    let mut t1_passed = [false; CARS];
    let mut t1_pairs = 0u32;
    let mut t1_seen = vec![false; CARS * CARS];
    let cap = g + 5 * 150 * HZ;
    let retired = loop {
        race.step(1);
        let tick = race.world().sim_tick();
        let tt = (tick - g) as f64 / HZ as f64;
        let st = race.car_status();
        if !lap1_done && (0..CARS).any(|i| st[i].laps >= lap1[i]) {
            lap1_done = true;
        }
        let phase = if tt <= 30.0 { 0 } else if !lap1_done { 1 } else { 2 };
        let mut lane_state = [' '; CARS];
        for i in 0..CARS {
            let c = &st[i];
            if c.laps > laps_last[i] {
                car_laps[phase] += c.laps - laps_last[i];
                laps_last[i] = c.laps;
            }
            if first_move[i].is_none() && c.speed_mps > 0.5 {
                first_move[i] = Some(tick);
            }
            if tick - g == 3 * HZ {
                v3[i] = c.speed_mps;
            }
            let d = race.world().driver(VehicleId(i)).unwrap();
            let mode = d.intent().mode;
            if (3.0..=20.0).contains(&tt) {
                vmin[i] = vmin[i].min(c.speed_mps);
                // P3 (Opus S6 b): a drop counts only while another car is the binding limit.
                let (vf, vg) = d.gap_speeds();
                let (vs, _) = d.safe_bound();
                let bound = matches!(mode, DriverMode::Following | DriverMode::Avoiding) && (vs < vf || vg < vf);
                if bound {
                    below_s8[i] = below_s8[i].max(vf - c.speed_mps);
                    let def = runmax[i].max(c.speed_mps).min(vf) - c.speed_mps;
                    if def > below[i] {
                        below[i] = def;
                        below_at[i] = (tt, d.safe_bound().1);
                    }
                }
                if bound {
                    runmax[i] = runmax[i].max(c.speed_mps);
                    if runmax[i] - c.speed_mps > drop[i] {
                        drop[i] = runmax[i] - c.speed_mps;
                        drop_at[i] = tt;
                    }
                } else {
                    runmax[i] = c.speed_mps;
                }
            }
            let lane = d.plan().offset.map(|o| o.lateral);
            match lane {
                Some(LateralPath::Lane(lp)) if lp.merge.is_none() => {
                    has_lane = true;
                    seen_lane[i] = true;
                    lane_state[i] = 'L';
                    let x = lp.x(race.world().track(), c.s);
                    let dev = (c.t - lp.lane_t(x)).abs();
                    lane_dev[i] = lane_dev[i].max(dev);
                    lane_dev_grid[i] = lane_dev_grid[i].max((c.t - t_grid[i]).abs());
                    lane_plan_dev[i] = lane_plan_dev[i].max((d.plan().t_target - lp.t_lane).abs());
                    if dev > 1.0 && first_dev.is_none() {
                        let (vs, by) = d.safe_bound();
                        let inp = d.last_input();
                        first_dev = Some((tt, i, format!(
                            "t {:.2} lane {:.2} t_target {:.2} mode {:?} vsafe {:.1} by {:?} steer {:.3} v {:.1}",
                            c.t, lp.lane_t(x), d.plan().t_target, mode, vs, by, inp.steer, c.speed_mps
                        )));
                    }
                }
                Some(LateralPath::Lane(lp)) => {
                    lane_state[i] = 'M';
                    if merge_start[i].is_none() {
                        merge_start[i] = Some(tt);
                        // P4b: a car beside (|ds| <= L, between the car and the line +- 2.3 m).
                        let x = lp.x(race.world().track(), c.s);
                        let t_line = lp.lane_t(x) - lp.g(x).0;
                        let (lo, hi) = (c.t.min(t_line) - 2.3, c.t.max(t_line) + 2.3);
                        for j in 0..CARS {
                            if j != i && (st[j].s - c.s).abs() <= 4.6 && st[j].t >= lo && st[j].t <= hi {
                                beside_starts += 1;
                                beside_info.push(format!("{i}@t+{tt:.1} by {j} ds {:.1} dt {:.2}", st[j].s - c.s, st[j].t - c.t));
                            }
                        }
                    }
                }
                _ => {
                    if merged_at[i].is_none() && seen_lane[i] {
                        merged_at[i] = Some(tt);
                    }
                    if merge_done[i].is_none() && seen_lane[i] {
                        merge_done[i] = Some(tt);
                    }
                }
            }
            if lap1_pos[i].is_none() && c.laps >= lap1[i] {
                lap1_pos[i] = Some(c.position);
            }
            let rj = d.rejoin_status().0;
            if rj && !rejoin_last[i] {
                rejoins[phase] += 1;
            }
            rejoin_last[i] = rj;
        }
        for i in 0..CARS {
            if !t1_passed[i] && st[i].laps < lap1[i] && st[i].s >= t1_s && st[i].s < t1_s + 50.0 {
                t1_passed[i] = true;
                for j in 0..CARS {
                    let k = i.min(j) * CARS + i.max(j);
                    if j != i && !t1_seen[k] && (st[j].s - st[i].s).abs() < 4.6 && (st[j].t - st[i].t).abs() >= 2.0 {
                        t1_seen[k] = true;
                        t1_pairs += 1;
                    }
                }
            }
        }
        // P4 (user def.): adjacent-lane pairs overlapping in s, both before their merge trigger,
        // keep >= 0.5 m body-to-body lateral clearance.
        for x in 0..CARS {
            for y in (x + 1)..CARS {
                if lane_state[x] == 'L' && lane_state[y] == 'L' && (st[x].s - st[y].s).abs() < 4.6 {
                    let clear = (st[x].t - st[y].t).abs() - 2.0;
                    if clear < min_clear {
                        min_clear = clear;
                        min_clear_pair = (x, y, tt);
                    }
                }
            }
        }
        let obbs: Vec<Obb> = race.world().vehicles().iter().map(obb_of).collect();
        for x in 0..CARS {
            for y in (x + 1)..CARS {
                let k = x * CARS + y;
                let d2 = (obbs[x].c[0] - obbs[y].c[0]).powi(2) + (obbs[x].c[1] - obbs[y].c[1]).powi(2);
                let hit = d2 <= 64.0 && sat_depth(&obbs[x], &obbs[y]).is_some();
                if hit && !contact_last[k] {
                    contacts[phase] += 1;
                    if phase == 0 {
                        let m = |c: usize| race.world().driver(VehicleId(c)).unwrap().intent().mode;
                        let yl = |c: usize| race.world().driver(VehicleId(c)).unwrap().start_yield_debug().0;
                        start_contacts.push(format!(
                            "t+{tt:.2} {x}[{}{:?} ms {:?} y{}] {y}[{}{:?} ms {:?} y{}] ds {:.1} dt {:.2}",
                            lane_state[x], m(x), merge_start[x], yl(x), lane_state[y], m(y), merge_start[y], yl(y),
                            st[y].s - st[x].s, st[y].t - st[x].t
                        ));
                    }
                }
                contact_last[k] = hit;
            }
        }
        let done = st.iter().all(|c| c.run_state != RUN_RUNNING || c.laps >= 5);
        if done || tick >= cap {
            break st.iter().filter(|c| c.run_state != RUN_RUNNING && c.laps < 5).count() as u32;
        }
    };
    let fm: Vec<f64> = first_move.iter().map(|t| (t.unwrap_or(u64::MAX / 2) as f64 - g as f64) / HZ as f64).collect();
    let spread = fm.iter().cloned().fold(f64::MIN, f64::max) - fm.iter().cloned().fold(f64::MAX, f64::min);
    let v3min = v3.iter().cloned().fold(f64::MAX, f64::min);
    let vminmin = vmin.iter().cloned().fold(f64::MAX, f64::min);
    let dropmax = drop.iter().cloned().fold(0.0, f64::max);
    let devmax = lane_dev.iter().cloned().fold(0.0, f64::max);
    let devgrid = lane_dev_grid.iter().cloned().fold(0.0, f64::max);
    let plan_devmax = lane_plan_dev.iter().cloned().fold(0.0, f64::max);
    let merge_last = merged_at.iter().map(|m| m.unwrap_or(f64::INFINITY)).fold(0.0, f64::max);
    let lap_chg: f64 = (0..CARS)
        .filter_map(|i| lap1_pos[i].map(|p| (p as f64 - grid_pos[i] as f64).abs()))
        .sum::<f64>()
        / lap1_pos.iter().filter(|p| p.is_some()).count().max(1) as f64;
    let pole_p = lap1_pos[pole].unwrap_or(99);
    let p1 = spread <= 1.0 && v3min >= 4.0;
    let p2 = vminmin >= 12.0;
    let belowmax = below.iter().cloned().fold(0.0, f64::max);
    let below_s8max = below_s8.iter().cloned().fold(0.0, f64::max);
    let bc = argmax(&below);
    let p3 = belowmax <= 8.0;
    let p4 = !has_lane || (devmax <= 2.0 && min_clear >= 0.5);
    let mut merge_vmin = f64::INFINITY;
    let mut capped = 0;
    let mut handovers = 0;
    let mut yields = Vec::new();
    let mut gates = Vec::new();
    for i in 0..CARS {
        let d = race.world().driver(VehicleId(i)).unwrap();
        if let (Some((_, v, r)), _) = d.lane_debug() {
            if r == 3 {
                handovers += 1;
            } else {
                merge_vmin = merge_vmin.min(v);
            }
            if r == 4 {
                capped += 1;
            }
        }
        if let (Some((x, v, 4)), held) = d.lane_debug() {
            println!("    capped car {i}: x {x:.0} v {v:.1} held {held}; gate blocked a/b/c, tuck ticks {:?}", d.start_gate_debug());
        }
        let gd = d.start_gate_debug();
        if gd.iter().any(|&n| n > 0) {
            gates.push(format!("{i}:{:?}", gd));
        }
        let (n, tgt) = d.start_yield_debug();
        if n > 0 {
            yields.push(format!("{i}->{:?}:{:.1}s", tgt, n as f64 / HZ as f64));
        }
    }
    let done_last = merge_done.iter().map(|m| m.unwrap_or(f64::INFINITY)).fold(0.0, f64::max);
    // S10 P4b: no forced merge, none started with a car beside, every merge v >= 30, hand-overs <= 2.
    let p4b = !has_lane || (merge_vmin >= 30.0 && capped == 0 && beside_starts == 0 && handovers <= 2);
    let p5 = contacts[0] <= 2 && rejoins[0] == 0;
    let dc = argmax(&drop);
    println!(
        "seed {seed}: P1 {} (spread {spread:.2}s, v@3 min {v3min:.1}) | P2 {} (vmin {vminmin:.1}, car {}) | P3 {} (deficit {belowmax:.1}, S8-def {below_s8max:.1}, car {bc} at t+{:.1} by {:?}; raw drop {dropmax:.1} car {dc} t+{:.1}) | P4 {} (dev vs lane {devmax:.2} m, vs grid t {devgrid:.2}; min lane clearance {min_clear:.2} m {:?}; P4a {plan_devmax:.2}) | P4b {} (merge vmin {merge_vmin:.1}, forced {capped}, beside {beside_starts}, hand-overs {handovers}, all done t+{done_last:.1}) | P5-30s {} | contacts {:?} rejoins {:?} car-laps {:?} retired {retired} | P6 {} ({lap_chg:.2}, pole P{pole_p}) | P8 T1@{t1_s:.0} two-wide pairs {t1_pairs}",
        pf(p1), pf(p2), argmin(&vmin), pf(p3), below_at[bc].0, below_at[bc].1, drop_at[dc], pf(p4), min_clear_pair, pf(p4b), pf(p5), contacts, rejoins, car_laps, pf(lap_chg <= 3.0),
    );
    if let Some((t, c, info)) = first_dev {
        println!("    first lane dev >1 m: t+{t:.2} car {c}: {info}");
    }
    for b in &beside_info {
        println!("    merge started beside: {b}");
    }
    for c in &start_contacts {
        println!("    start contact {c}");
    }
    if has_lane {
        let trig: Vec<String> = (0..CARS)
            .map(|i| {
                let (m, held) = race.world().driver(VehicleId(i)).unwrap().lane_debug();
                match m {
                    Some((x, v, r)) => format!("{i}:x{x:.0}/v{v:.0}/r{r}/h{held}"),
                    None => format!("{i}:-/h{held}"),
                }
            })
            .collect();
        println!("    merges {}", trig.join(" "));
        println!("    yields {}", yields.join(" "));
        println!("    gate-blocked ticks [-,-,beside,-] {}", gates.join(" "));
    }
}

fn pf(b: bool) -> &'static str {
    if b { "PASS" } else { "FAIL" }
}
fn argmin(v: &[f64]) -> usize {
    (0..v.len()).min_by(|&a, &b| v[a].total_cmp(&v[b])).unwrap()
}
fn argmax(v: &[f64]) -> usize {
    (0..v.len()).max_by(|&a, &b| v[a].total_cmp(&v[b])).unwrap()
}
