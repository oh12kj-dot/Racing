//! Diagnosis only (lap-1 pack task, Opus 2026-12-09): attribute every contact onset from the
//! green flag until the leader completes lap 1 to a mechanism.
//! `diag_lap1_contacts [s10b|off] seed_from seed_to`
use sim_core::VehicleId;
use sim_driver::{DriverMode, LateralPath};
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
const HZ: u64 = 60;
const HIST: usize = 61;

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

#[derive(Clone, Copy, Default)]
struct H {
    prog: f64,
    t: f64,
    v: f64,
    brk: f64,
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let cfg = a.get(1).cloned().unwrap_or_else(|| "s10b".into());
    let from: u64 = a
        .get(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(1_812_594_824);
    let to: u64 = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(from);
    let config = match cfg.as_str() {
        "off" => Pb2Config {
            start_lanes: false,
            real_grid: false,
            incident_flags: false,
            ..Pb2Config::app(true, 5)
        },
        "grid" => Pb2Config {
            start_lanes: false,
            ..Pb2Config::app(true, 5)
        },
        _ => Pb2Config {
            start_lanes: true,
            ..Pb2Config::app(true, 5)
        },
    };
    for seed in from..=to {
        run(seed, &cfg, &config);
    }
}

fn run(seed: u64, cfg: &str, config: &Pb2Config) {
    let mut race =
        RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, config).unwrap();
    let mut g = None;
    while g.is_none() {
        race.step(1);
        g = race.green_tick();
    }
    let g = g.unwrap();
    let len = race.world().track().length();
    let st0 = race.car_status();
    let lap1: Vec<u32> = st0
        .iter()
        .map(|c| c.laps + if c.s > 0.5 * len { 2 } else { 1 })
        .collect();
    let mut hist = vec![[H::default(); HIST]; CARS];
    let mut last = vec![false; CARS * CARS];
    let mut last_onset = vec![-100.0f64; CARS * CARS];
    let mut n_raw = 0;
    let mut p2b = [0u32; 2];
    let full = std::env::var("FULL").is_ok();
    let mut n_inc = 0;
    loop {
        race.step(1);
        let tick = race.world().sim_tick();
        let tt = (tick - g) as f64 / HZ as f64;
        let st = race.car_status();
        let p2 = (0..CARS).any(|i| st[i].laps >= lap1[i]);
        if p2 && !full {
            break;
        }
        if tt > 600.0 || st.iter().all(|c| c.laps >= 5) {
            break;
        }
        let slot = (tick as usize) % HIST;
        let tr = race.world().track();
        for i in 0..CARS {
            let d = race.world().driver(VehicleId(i)).unwrap();
            hist[i][slot] = H {
                prog: st[i].laps as f64 * len + st[i].s,
                t: st[i].t,
                v: st[i].speed_mps,
                brk: d.last_input().brake,
            };
        }
        let obbs: Vec<Obb> = race.world().vehicles().iter().map(obb_of).collect();
        for x in 0..CARS {
            for y in (x + 1)..CARS {
                let k = x * CARS + y;
                let d2 =
                    (obbs[x].c[0] - obbs[y].c[0]).powi(2) + (obbs[x].c[1] - obbs[y].c[1]).powi(2);
                let hit = d2 <= 64.0 && sat_depth(&obbs[x], &obbs[y]).is_some();
                if hit && !last[k] {
                    if !p2 {
                        n_raw += 1;
                    }
                    let repeat = tt - last_onset[k] < 3.0;
                    last_onset[k] = tt;
                    if p2 {
                        let sf = st[x].s;
                        let b = if (3150.0..3550.0).contains(&sf) { 0 } else { 1 };
                        p2b[b] += 1;
                    } else if !repeat {
                        n_inc += 1;
                        let px = hist[x][slot].prog;
                        let py = hist[y][slot].prog;
                        let (r, f) = if px < py { (x, y) } else { (y, x) };
                        let back = |i: usize, n: usize| hist[i][(slot + HIST - n) % HIST];
                        let info = |i: usize| {
                            let d = race.world().driver(VehicleId(i)).unwrap();
                            let e = &race.world().vehicles()[i];
                            let fw = e.vehicle.state().forward();
                            let fr = tr.frame_at(st[i].s);
                            let hd = (fw.x * fr.tangent.z - fw.z * fr.tangent.x)
                                .atan2(fw.x * fr.tangent.x + fw.z * fr.tangent.z);
                            let lane = match d.plan().offset.map(|o| o.lateral) {
                                Some(LateralPath::Lane(lp)) if lp.merge.is_none() => 'L',
                                Some(LateralPath::Lane(_)) => 'M',
                                _ => '-',
                            };
                            let m = match d.intent().mode {
                                DriverMode::FreeAir => "Free",
                                DriverMode::Following => "Fol",
                                DriverMode::Avoiding => "Avo",
                                DriverMode::Recovering => "Rec",
                            };
                            let (vs, by) = d.safe_bound();
                            let (vf, vg) = d.gap_speeds();
                            let inp = d.last_input();
                            let tdot = (hist[i][slot].t - back(i, 30).t) * 2.0;
                            let dv = (hist[i][slot].v - back(i, 30).v) * 2.0;
                            let brk_max = (0..HIST).map(|n| back(i, n).brk).fold(0.0, f64::max);
                            (
                                format!(
                                    "{i}[{m}{} lane{lane} rj{} v{:.1} a{dv:.1} thr{:.2} brk{:.2}(1s max {brk_max:.2}) tdot{tdot:+.2} hd{hd:+.2} t{:.2} tgt{:.2} vfree{vf:.1} vgap{vg:.1} vsafe{vs:.1}by{by:?}]",
                                    if d.intent().avoidance.is_some() { "*" } else { "" },
                                    d.rejoin_status().0 as u8,
                                    st[i].speed_mps,
                                    inp.throttle,
                                    inp.brake,
                                    st[i].t,
                                    d.plan().t_target,
                                ),
                                lane,
                                d.rejoin_status().0 || hd.abs() > 0.35 || d.intent().mode == DriverMode::Recovering,
                                tdot,
                                brk_max,
                            )
                        };
                        let (ir, lr, sr, tdr, br) = info(r);
                        let (if_, lf, sf, tdf, _bf) = info(f);
                        let dprog = hist[f][slot].prog - hist[r][slot].prog;
                        let dt = st[f].t - st[r].t;
                        let kap = tr.frame_at(st[f].s).curvature;
                        // 1 s before: lateral and longitudinal relation.
                        let dprog1 = back(f, 60).prog - back(r, 60).prog;
                        let dt1 = back(f, 60).t - back(r, 60).t;
                        let class = if sr || sf {
                            "SPIN/REJOIN"
                        } else if dprog >= 3.0 && dt.abs() < 1.6 {
                            if br > 0.2 {
                                "REAR-END(brake zone)"
                            } else {
                                "REAR-END(no brake)"
                            }
                        } else {
                            // Side: who closed the lateral gap (toward the other car).
                            let toward_r = tdr * dt.signum();
                            let toward_f = -tdf * dt.signum();
                            if toward_r > toward_f {
                                "SIDE(rear moved)"
                            } else {
                                "SIDE(front moved)"
                            }
                        };
                        let lanes = if lr != '-' || lf != '-' { "LANE" } else { "-" };
                        println!(
                            "{cfg} seed {seed} t+{tt:.2} {} {class} {lanes} s{:.0} kap{kap:+.4} dprog{dprog:.1} dt{dt:+.2} (1s ago dprog{dprog1:.1} dt{dt1:+.2}) closing{:.1}\n    R {ir}\n    F {if_}",
                            if tt <= 30.0 { "P0" } else { "P1" },
                            st[f].s,
                            st[r].speed_mps - st[f].speed_mps
                        );
                    }
                }
                last[k] = hit;
            }
        }
    }
    println!("{cfg} seed {seed} SUMMARY raw onsets {n_raw}, incidents (pair dedup 3 s) {n_inc}; later laps raw onsets hairpin-complex {} elsewhere {}", p2b[0], p2b[1]);
}
