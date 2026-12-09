//! Diagnosis only (lap-1 pack task, Opus 2026-12-09): the binding chain behind the P3 drop, and
//! braking below the speed-target layer.
//! `diag_lap1_p3 seed root_car t_from t_to every [below]`
use sim_core::VehicleId;
use sim_driver::LateralPath;
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
use sim_track::TrackCoord;

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let seed: u64 = a[1].parse().unwrap();
    let root: usize = a[2].parse().unwrap();
    let (from, to): (f64, f64) = (a[3].parse().unwrap(), a[4].parse().unwrap());
    let every: u64 = a[5].parse().unwrap();
    let below_mode = a.get(6).is_some();
    let y1 = std::env::var("Y1").map_or(false, |v| v == "1");
    let cfg = Pb2Config { start_lanes: true, start_yield_crossing: y1, ..Pb2Config::app(true, 5) };
    let mut race = RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &cfg).unwrap();
    let mut g = None;
    let mut below_n = [0u32; CARS];
    let mut yield_last = [0u32; CARS];
    let mut prev_t = [f64::NAN; CARS];
    let mut prev_s = [f64::NAN; CARS];
    let mut rootd = [0.0f64; 2];
    let mut root_max = (0.0f64, String::new());
    let mut pbins = [0.0f64; 80];
    let mut ee = [0u32; 7]; // closing (w_p>=0.5): geo, tracking, mixed; geo cases by edge (none, i, j, both)
    let mut sbins = [0u32; 40];
    let mut esamp: Vec<String> = Vec::new();
    let mut dh = [0u32; 2]; // lane-held targets: w_p < 0.5, >= 0.5
    let mut wh = [0u32; 4];
    let mut wsamp: Vec<String> = Vec::new();
    let mut tally = [0u32; 8];
    let mut yw = (0.0f64, String::new());
    let mut other: Vec<String> = Vec::new();
    let mut below_worst: Vec<(f64, f64, f64, String)> = vec![(0.0, 0.0, 0.0, String::new()); CARS];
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
        if t < from {
            continue;
        }
        let st = race.car_status();
        let tr = race.world().track();
        let limits = |s: f64| {
            let mut l = 0.0;
            while tr.is_within_limits(TrackCoord { s, t: l + 0.05 }) && l < 30.0 {
                l += 0.05;
            }
            let mut r = 0.0;
            while tr.is_within_limits(TrackCoord { s, t: r - 0.05 }) && r > -30.0 {
                r -= 0.05;
            }
            (r, l)
        };
        let desc = |i: usize| {
            let d = race.world().driver(VehicleId(i)).unwrap();
            let lane = match d.plan().offset.map(|o| o.lateral) {
                Some(LateralPath::Lane(lp)) => {
                    let x = lp.x(tr, st[i].s);
                    format!("{}{:.2}", if lp.merge.is_some() { "M" } else { "L" }, lp.lane_t(x))
                }
                _ => "-".into(),
            };
            let (kind, vlim, vfree) = d.limiter_debug();
            let (vs, by) = d.safe_bound();
            let (_, vg) = d.gap_speeds();
            let fp = d.free_parts();
            let inp = d.last_input();
            let (r, l) = limits(st[i].s);
            let kap = tr.frame_at(st[i].s).curvature;
            format!(
                "car {i:2} s{:6.1} t{:+.2} lane {lane} lim[{r:+.1},{l:+.1}] kap{kap:+.4} v{:5.1} vtgt{:5.1} lim{kind}({vlim:.1}) vfree{vfree:.1} vgap{vg:.1} vsafe{vs:.1}by{by:?} parts[cap{:.1} hor{:.1} pace{:.1} path{:.1}] thr{:.2} brk{:.2} lead{:?}",
                st[i].s, st[i].t, st[i].speed_mps, d.plan().v_target, fp[0], fp[2], fp[3], fp[4], inp.throttle, inp.brake, d.p_debug().3
            )
        };
        if below_mode {
            for i in 0..CARS {
                let d = race.world().driver(VehicleId(i)).unwrap();
                let vt = d.plan().v_target;
                let v = st[i].speed_mps;
                let brk = d.last_input().brake;
                let (_, vlim, _) = d.limiter_debug();
                let (yn, yid) = d.start_yield_debug();
                let fired = yn > yield_last[i];
                // Opus F: root deficits (t+3..20) — the lane path cap vs the start yield [m/s*s].
                if (3.0..=20.0).contains(&t) {
                    let fp = d.free_parts();
                    let base = fp[0].min(fp[1]).min(fp[2]).min(fp[3]);
                    let (kind, _, _) = d.limiter_debug();
                    if fp[4] < base && kind == 0 {
                        let def = base - fp[4];
                        rootd[0] += def / 60.0;
                        if def > root_max.0 { root_max = (def, format!("t+{t:.2} car {i} s{:.0} t{:+.2} path cap {:.1} vs free {:.1}", st[i].s, st[i].t, fp[4], base)); }
                        let b = ((st[i].s / 25.0) as usize).min(79);
                        pbins[b] += def / 60.0;
                    }
                    if fired && vt < vlim - 1.0 {
                        rootd[1] += (vlim - vt) / 60.0;
                    }
                }
                yield_last[i] = yn;
                if vt < vlim - 1.0 {
                    // Below the limiter layer: is it the start yield, and to whom?
                    tally[0] += 1;
                    if fired {
                        tally[1] += 1;
                        let j = yid.unwrap() as usize;
                        let dj = race.world().driver(VehicleId(j)).unwrap();
                        let lj = match dj.plan().offset.map(|o| o.lateral) {
                            Some(LateralPath::Lane(lp)) if lp.merge.is_none() => 0,
                            Some(LateralPath::Lane(_)) => 1,
                            _ => 2,
                        };
                        tally[2 + lj] += 1;
                        let dtt = (st[j].t - st[i].t).abs();
                        let tdi = (st[i].t - prev_t[i]) * 60.0;
                        let tdj = (st[j].t - prev_t[j]) * 60.0;
                        let w = (tdj - tdi) * (st[i].t - st[j].t).signum();
                        if lj == 0 {
                            let w_ = race.world();
                            let traj = w_.racing_line_of(VehicleId(i)).unwrap().trajectory();
                            let off = race.world().driver(VehicleId(i)).unwrap().plan().offset.map(|o| o.lateral);
                            let tp = |s: f64| traj.t_at(tr.wrap_s(s)) + off.as_ref().map_or(0.0, |l| l.dt(tr, tr.wrap_s(s)));
                            let sj = st[j].s;
                            let e = st[j].t - tp(sj);
                            let slope = tp(sj + 0.5) - tp(sj - 0.5);
                            let sdj = { let d = st[j].s - prev_s[j]; (if d < -1000.0 { d + tr.length() } else { d }) * 60.0 };
                            let edot = tdj - sdj * slope;
                            let wp = -edot * e.signum();
                            dh[if wp < 0.5 { 0 } else { 1 }] += 1;
                            // Opus E: split the closing into j's lane geometry vs j's tracking error.
                            let trj = w_.racing_line_of(VehicleId(j)).unwrap().trajectory();
                            let offj = dj.plan().offset.map(|o| o.lateral);
                            let lj_t = |s: f64| trj.t_at(tr.wrap_s(s)) + offj.as_ref().map_or(0.0, |l| l.dt(tr, tr.wrap_s(s)));
                            let slope_j = lj_t(sj + 0.5) - lj_t(sj - 0.5);
                            let sg = e.signum();
                            let geo = -sdj * (slope_j - slope) * sg;
                            let trk = -(tdj - sdj * slope_j) * sg;
                            let (r, l) = limits(sj);
                            let at_edge = |t: f64| (t - r) < 1.35 || (l - t) < 1.35;
                            let ei = at_edge(tp(sj));
                            let ej = at_edge(lj_t(sj));
                            let gap_lanes = (lj_t(sj) - tp(sj)).abs();
                            if wp >= 0.5 {
                                let k = if geo >= 0.5 { 0 } else if trk >= 0.5 { 1 } else { 2 };
                                ee[k] += 1;
                                if k == 0 {
                                    ee[3 + (ei as usize) + 2 * (ej as usize)] += 1;
                                    let b = ((sj / 50.0) as usize).min(39);
                                    sbins[b] += 1;
                                }
                                if esamp.len() < 8 && k == 0 {
                                    esamp.push(format!("t+{t:.2} {i}->{j} sj{sj:.0} lim[{r:+.1},{l:+.1}] path_i{:+.2} lane_j{:+.2} sep{gap_lanes:.2} slope_i{slope:+.3} slope_j{slope_j:+.3} geo{geo:.2} trk{trk:.2} edge i{} j{}", tp(sj), lj_t(sj), ei as u8, ej as u8));
                                }
                            }
                        }
                        wh[if w < 0.0 { 0 } else if w < 0.5 { 1 } else if w < 1.5 { 2 } else { 3 }] += 1;
                        if w < 0.5 && wsamp.len() < 6 {
                            wsamp.push(format!("t+{t:.2} car {i} -> {j} w{w:.2} tdi{tdi:.2} tdj{tdj:.2} dt{:.2} ds{:.1}", st[j].t - st[i].t, st[j].s - st[i].s));
                        }
                        if dtt > 3.0 {
                            tally[5] += 1;
                        }
                        if brk > 0.05 {
                            tally[6] += 1;
                        }
                        let ds = st[j].s - st[i].s;
                        if vlim - vt > yw.0 {
                            yw = (vlim - vt, format!("t+{t:.2} car {i} v{v:.1} vtgt{vt:.1} vlim{vlim:.1} yields to {j} (lane state {lj}) ds{ds:.1} dt{:.2} v_j{:.1}", st[j].t - st[i].t, st[j].speed_mps));
                        }
                    } else if brk > 0.05 {
                        tally[7] += 1;
                        if other.len() < 6 {
                            other.push(desc(i));
                        }
                    }
                }
                if brk > 0.05 && v < vt - 1.0 {
                    below_n[i] += 1;
                    if vt - v > below_worst[i].0 {
                        below_worst[i] = (vt - v, t, st[i].s, desc(i));
                    }
                }
            }
        }
        for i in 0..CARS { prev_t[i] = st[i].t; prev_s[i] = st[i].s; }
        if (tick - g) % every != 0 {
            continue;
        }
        if !below_mode {
            // Chain from the root car through its binding cars.
            let mut c = root;
            let mut seen = vec![];
            println!("t+{t:.2}");
            while !seen.contains(&c) && seen.len() < 8 {
                seen.push(c);
                println!("   {}", desc(c));
                let d = race.world().driver(VehicleId(c)).unwrap();
                let (kind, _, _) = d.limiter_debug();
                let next = match kind {
                    2 => d.safe_bound().1,
                    1 | 3 => d.p_debug().3,
                    _ => None,
                };
                match next {
                    Some(n) => c = n as usize,
                    None => break,
                }
            }
        }
    }
    if below_mode {
        println!(
            "seed {seed}: car-ticks v_target < v_lim-1: {} | start yield fired {} (target lane-held {}, merging {}, merged {}; |dt|>3 m {}; braking {}) | not yield & braking {}",
            tally[0], tally[1], tally[2], tally[3], tally[4], tally[5], tally[6], tally[7]
        );
        println!("  worst yield cut {:.1}: {}", yw.0, yw.1);
        println!("  truth w at fire: <0 {} | 0-0.5 {} | 0.5-1.5 {} | >1.5 {}", wh[0], wh[1], wh[2], wh[3]);
        for w in &wsamp { println!("  low-w: {w}"); }
        let pb: Vec<String> = pbins.iter().enumerate().filter(|(_, x)| **x > 1.0).map(|(k, x)| format!("{}:{:.0}", k * 25, x)).collect();
        println!("  check F (t+3..20 root deficit, m/s*s): lane path cap {:.0} | start yield {:.0}; worst path cut {:.1}: {}; path-cap s bins {}", rootd[0], rootd[1], root_max.0, root_max.1, pb.join(" "));
        println!("  check E (closing w_p>=0.5): lane geometry {} | j tracking error {} | neither alone {}; geometry cases by edge-clamp: none {} | ego path at edge {} | target lane at edge {} | both {}", ee[0], ee[1], ee[2], ee[3], ee[4], ee[5], ee[6]);
        let bins: Vec<String> = sbins.iter().enumerate().filter(|(_, n)| **n > 0).map(|(k, n)| format!("{}-{}:{}", k * 50, k * 50 + 50, n)).collect();
        println!("  geometry-closing s bins {}", bins.join(" "));
        for e in &esamp {
            println!("  E {e}");
        }
        println!("  check D (lane-held targets): w_p<0.5 {} | >=0.5 {} | share {:.1}%", dh[0], dh[1], 100.0 * dh[0] as f64 / (dh[0] + dh[1]).max(1) as f64);
        for o in &other {
            println!("  other: {o}");
        }
        for i in 0..CARS {
            if below_n[i] > 0 {
                println!("below car {i}: ticks {} worst {:.1} at t+{:.2} s{:.0}\n    {}", below_n[i], below_worst[i].0, below_worst[i].1, below_worst[i].2, below_worst[i].3);
            }
        }
    }
}
