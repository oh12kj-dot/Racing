//! What holds a faster follower at its distance (docs/overtaking-v3-gap.md): two cars, the follower
//! faster by ability, several laps. Per 100 m of track: the time gap and the limiter of the
//! follower's target speed (its own pace, the gap law, the safety bound).
//!
//! `cargo test --release -p sim-core --test overtaking_follow -- --ignored --nocapture`
//! Switches of the world under test: FOLLOW_TOW=x, FOLLOW_FLAT=0; FOLLOW_SEEDS, FOLLOW_FULL.
//! (There is no FOLLOW_WAKE switch: the wake is always on here.)

use sim_core::{DriverModel, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_track::load_track;
use std::path::PathBuf;

const DT: f64 = 1.0 / 60.0;
const LAPS: usize = 6;

fn model(pace: f64, rt: f64) -> DriverModel {
    DriverModel {
        pace,
        braking_skill: pace,
        cornering_skill: pace,
        racecraft: 0.5,
        aggression: 0.5,
        risk_tolerance: 0.5,
        consistency: 0.9,
        spatial_awareness: 0.9,
        reaction_time: rt,
        error_rate: 0.0,
        ..DriverModel::balanced()
    }
}

fn base() -> World {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads");
    let mut w = World::new(track);
    w.set_attack_commits_enabled(true);
    w.set_corner_mistakes_enabled(false);
    w.set_flat_out_straights_enabled(std::env::var("FOLLOW_FLAT").as_deref() != Ok("0"));
    if let Ok(x) = std::env::var("FOLLOW_TOW") {
        w.set_wake_drag_reduction(x.parse().unwrap());
    }
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    w
}

struct Row {
    lap: usize,
    s: f64,
    gap: f64,
    /// follower speed minus the lead's at the same station is not needed: the gap derivative shows it
    lim: usize,
    phase: &'static str,
    anom: bool,
    onsets: u32,
    v: f64,
    vs: f64,
    vg: f64,
    vf: f64,
    ds: f64,
}

/// `lead`, `fol`: pace; start the follower `g0` s behind (by the lead's solo time).
fn pair(lead: f64, fol: f64, g0: f64, seed: u64, alone: bool) -> (Vec<Row>, f64) {
    let mut w = base();
    let race = Rng::from_seed(0xF0110 ^ seed.wrapping_mul(0x9E37_79B9));
    let cars: &[f64] = if alone { &[fol] } else { &[lead, fol] };
    let line = w.racing_line().unwrap();
    let (s0, v0) = (600.0, line.speed_profile().v_at(600.0) * 0.97);
    let t0 = line.trajectory().t_at(600.0);
    let ahead = line.speed_profile().v_at(600.0) * 0.97 * g0;
    let starts = if alone {
        vec![s0]
    } else {
        vec![s0 + ahead, s0]
    };
    for (i, &m) in cars.iter().enumerate() {
        w.spawn_with_driver_rolling(
            sim_core::variants::variant_params(0),
            starts[i],
            t0,
            model(m, 0.22),
            sim_core::rng::driver_rng(&race, VehicleId(i)),
            v0,
        )
        .expect("spawn");
    }
    for i in 0..cars.len() {
        w.driver_mut_for_tests(VehicleId(i))
            .unwrap()
            .pause_attack_commits_for_tests(true);
    }
    let len = w.track().length();
    let mut prog = starts.clone();
    let mut last = starts.clone();
    // lead passage times per metre of unwrapped progress
    let mut lead_t: Vec<f64> = Vec::new();
    let mut rows = Vec::new();
    let mut last_rec = i64::MIN;
    let (mut lap_start, mut t_lap) = (None, f64::NAN);
    let fi = cars.len() - 1;
    for tick in 0..(60.0 * 95.0 * (LAPS + 1) as f64) as usize {
        w.step_sim_tick();
        for i in 0..cars.len() {
            let s = w.vehicles()[i].coord.s;
            prog[i] += w.track().signed_delta_s(last[i], s);
            last[i] = s;
        }
        if alone {
            let base = s0 + len * 2.0;
            if prog[0] >= base && lap_start.is_none() {
                lap_start = Some(tick);
            }
            if prog[0] >= base + len {
                t_lap = (tick - lap_start.unwrap()) as f64 * DT;
                break;
            }
            continue;
        }
        while (lead_t.len() as f64) < prog[0] {
            lead_t.push(tick as f64 * DT);
        }
        if prog[1] > prog[0] {
            break; // passed
        }
        let m = prog[1] as usize;
        if prog[1] - s0 < 1.0 || m >= lead_t.len() {
            continue;
        }
        let gap = tick as f64 * DT - lead_t[m];
        let bin = (prog[1] / 100.0) as i64;
        if bin != last_rec {
            last_rec = bin;
            let d = w.driver(VehicleId(1)).unwrap();
            let (vf, vg) = d.gap_speeds();
            let (vs, _) = d.safe_bound();
            let v = w.vehicles()[1].vehicle.state().forward_speed();
            // the limiter: the smallest of the three (free = own speed plan)
            let lim = if vg < vf && vg <= vs {
                1
            } else if vs < vf {
                2
            } else {
                0
            };
            let phase = d
                .engagement()
                .map_or("-", |b| match format!("{:?}", b.phase).as_str() {
                    "Pressure" => "P",
                    "Assess" => "A",
                    _ => "o",
                });
            let st = d.predictive_status();
            rows.push(Row {
                anom: st.anomalous_now > 0,
                onsets: st.anomaly_onsets as u32,
                v,
                vs,
                vg,
                vf,
                ds: prog[0] - prog[1],
                lap: ((prog[1] - s0) / len) as usize,
                s: (prog[1] % len),
                gap,
                lim,
                phase,
            });
        }
        if (prog[1] - s0) / len >= LAPS as f64 {
            break;
        }
    }
    let _ = fi;
    (rows, t_lap)
}

#[test]
#[ignore = "overtaking v3: what holds the follower (measurement)"]
fn follow() {
    let seeds: u64 = std::env::var("FOLLOW_SEEDS").map_or(8, |x| x.parse().unwrap());
    for (lead, fol) in [(0.65, 0.65), (0.55, 0.75), (0.45, 0.85)] {
        let (_, ll) = pair(lead, lead, 0.0, 1, true);
        let (_, lf) = pair(fol, fol, 0.0, 1, true);
        let runs: Vec<Vec<Row>> = std::thread::scope(|sc| {
            let h: Vec<_> = (0..seeds)
                .map(|s| sc.spawn(move || pair(lead, fol, 1.0, s, false).0))
                .collect();
            h.into_iter().map(|x| x.join().unwrap()).collect()
        });
        println!(
            "FOLLOW pace {lead} vs {fol}: solo laps {ll:.2} / {lf:.2} (advantage {:+.2} s)",
            ll - lf
        );
        // gap at S/F-like stations over laps
        for lap in [0, 1, 2, 3, 4, 5] {
            let mut g: Vec<f64> = runs
                .iter()
                .flatten()
                .filter(|r| r.lap == lap && (1200.0..1300.0).contains(&r.s))
                .map(|r| r.gap)
                .collect();
            g.sort_by(f64::total_cmp);
            if !g.is_empty() {
                println!(
                    "  lap {lap} at s 1250: gap median {:.2} min {:.2}",
                    g[g.len() / 2],
                    g[0]
                );
            }
        }
        let all = std::env::var("FOLLOW_FULL").is_ok();
        // gap growth and recovery per settled lap, by 100 m bin medians
        let mut med = Vec::new();
        for bin in 0..43 {
            let a = bin as f64 * 100.0;
            let mut v: Vec<f64> = runs
                .iter()
                .flatten()
                .filter(|r| r.lap >= 3 && r.s >= a && r.s < a + 100.0 && r.gap < 1.6)
                .map(|r| r.gap)
                .collect();
            v.sort_by(f64::total_cmp);
            med.push((
                a,
                if v.is_empty() {
                    f64::NAN
                } else {
                    v[v.len() / 2]
                },
            ));
        }
        let g = |a: f64| med.iter().find(|x| x.0 == a).map_or(f64::NAN, |x| x.1);
        let up = |a: f64, b: f64| {
            let (mut lo, mut best) = (f64::NAN, 0.0f64);
            for (_, v) in med.iter().filter(|x| x.0 >= a && x.0 <= b) {
                if !v.is_nan() {
                    lo = if lo.is_nan() { *v } else { lo.min(*v) };
                    best = best.max(v - lo);
                }
            }
            best
        };
        println!("SUM {lead} vs {fol}: adv {:+.2} | gap at 1200 {:.2}, 3000 {:.2} | growth T2 {:.2} T3 {:.2} hairpin {:.2} | runs to lap 3: {} of {}, gaps behind {:.2}..{:.2}",
            ll - lf, g(1200.0), g(3000.0), up(1200.0, 1600.0), up(1700.0, 2100.0), up(3000.0, 3500.0),
            runs.iter().filter(|r| r.iter().any(|x| x.lap >= 3)).count(), runs.len(), 0.0, 0.0);
        let last_on: Vec<u32> = runs
            .iter()
            .filter_map(|r| r.iter().filter(|x| x.lap >= 3).map(|x| x.onsets).max())
            .collect();
        let first_on: Vec<u32> = runs
            .iter()
            .filter_map(|r| r.iter().filter(|x| x.lap >= 3).map(|x| x.onsets).min())
            .collect();
        println!(
            "ANOM {lead} vs {fol}: onsets per 3 laps {:?}",
            last_on
                .iter()
                .zip(&first_on)
                .map(|(a, b)| a - b)
                .collect::<Vec<_>>()
        );
        for bin in 10..36 {
            let a = bin as f64 * 100.0;
            let v: Vec<&Row> = runs
                .iter()
                .flatten()
                .filter(|r| r.lap >= 3 && r.s >= a && r.s < a + 100.0 && r.gap < 1.0)
                .collect();
            if v.is_empty() || !all {
                continue;
            }
            let m = |f: fn(&Row) -> f64| {
                let mut x: Vec<f64> = v.iter().map(|r| f(r)).filter(|x| x.is_finite()).collect();
                x.sort_by(f64::total_cmp);
                if x.is_empty() {
                    f64::NAN
                } else {
                    x[x.len() / 2]
                }
            };
            println!("  s {a:4.0} gap {:.2} ds {:5.1} v {:5.1} own {:5.1} law {:5.1} safe {:5.1} anomalous {:.2}", m(|r| r.gap), m(|r| r.ds), m(|r| r.v), m(|r| r.vf), m(|r| r.vg), m(|r| r.vs), v.iter().filter(|r| r.anom).count() as f64 / v.len() as f64);
        }
        if !all {
            continue;
        }
        // the profile over the lap once settled (laps 3-5)
        for bin in 0..44 {
            let a = bin as f64 * 100.0;
            let v: Vec<&Row> = runs
                .iter()
                .flatten()
                .filter(|r| r.lap >= 3 && r.s >= a && r.s < a + 100.0 && r.gap < 1.2)
                .collect();
            if v.is_empty() {
                continue;
            }
            let n = v.len() as f64;
            let mean = v.iter().map(|r| r.gap).sum::<f64>() / n;
            let sh = |k: usize| v.iter().filter(|r| r.lim == k).count() as f64 / n;
            let pr = v.iter().filter(|r| r.phase == "P").count() as f64 / n;
            println!("  s {a:4.0}: n {:3.0} gap {mean:.2} | own {:.2} gaplaw {:.2} safety {:.2} | pressure {pr:.2}", n, sh(0), sh(1), sh(2));
        }
    }
}
