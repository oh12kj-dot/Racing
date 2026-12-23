//! Overtaking v2 6.19 cheap check (measurement only, no behaviour change): the follower placed in
//! the lead's tow at a 2.5 m bumper gap, both rolling at the reference profile speed, attack
//! commits on, 10 placements along the straight before the hairpin, at 1.0 and 1.5 s/lap of
//! pace advantage. Records per placement: attacks, Q reached, completion, contact, excursion.
//!
//! Run: `cargo test --release -p sim-core --test overtaking_placed -- --ignored --nocapture`.

use sim_core::{DriverModel, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_track::load_track;
use std::path::PathBuf;

fn model(pace: f64) -> DriverModel {
    DriverModel {
        pace,
        braking_skill: 1.0,
        cornering_skill: 1.0,
        error_rate: 0.0,
        aggression: 1.0,
        overtaking_skill: 1.0,
        risk_tolerance: 0.5,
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
    w.set_flat_out_straights_enabled(std::env::var("CEIL_FLATOUT").is_ok());
    w.set_similarity_tyre_enabled(std::env::var("TYRE_SIM").is_ok());
    w.set_line_tracking_enabled(std::env::var("TRACK_ON").is_ok());
    w.set_optimal_lines_enabled(std::env::var("OPT_LINES").is_ok());
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    w
}

fn specs() -> Option<(usize, usize)> {
    let v = std::env::var("PLACED_SPECS").ok()?;
    let (a, b) = v.split_once(',')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

fn spec_of(i: usize) -> usize {
    specs().map_or(0, |(a, b)| if i == 0 { a } else { b })
}

fn world(cars: &[(f64, f64, bool)]) -> World {
    let mut w = base();
    let race = Rng::from_seed(0x0E20_5000);
    for (i, &(pace, s, rolling)) in cars.iter().enumerate() {
        let s = w.track().wrap_s(s);
        let line = w.racing_line().unwrap();
        let t = line.trajectory().t_at(s);
        let v = if rolling {
            line.speed_profile().v_at(s) * 0.97
        } else {
            0.0
        };
        let id = w
            .spawn_with_driver_rolling(
                sim_core::variants::variant_params(spec_of(i)),
                s,
                t,
                model(pace),
                sim_core::rng::driver_rng(&race, VehicleId(i)),
                v,
            )
            .expect("spawn");
        assert_eq!(id, VehicleId(i));
    }
    w
}

/// Contract OV1: a single car runs bitwise the same with the overlap-track switch on (no bound,
/// no engagement: the pedal step is a no-op).
#[test]
fn ov1_af1_single_car_is_bitwise() {
    let run = |on: bool| {
        let mut w = base();
        w.set_overlap_track(on);
        w.set_abort_feasible(on);
        let race = Rng::from_seed(0x0E20_5000);
        let s = w.track().wrap_s(w.track().start_finish_s() - 52.0);
        let t = w.racing_line().unwrap().trajectory().t_at(s);
        w.spawn_with_driver(
            sim_core::variants::variant_params(0),
            s,
            t,
            model(0.9),
            sim_core::rng::driver_rng(&race, VehicleId(0)),
        )
        .expect("spawn");
        let mut h = Vec::new();
        for _ in 0..3000 {
            w.step_sim_tick();
            let v = &w.vehicles()[0];
            h.push((
                v.coord.s.to_bits(),
                v.coord.t.to_bits(),
                v.vehicle.state().forward_speed().to_bits(),
            ));
        }
        h
    };
    assert!(run(false) == run(true));
}

/// The third solo lap from a standing start.
fn solo_lap(pace: f64) -> f64 {
    let mut w = base();
    let race = Rng::from_seed(0x0E20_5000);
    let s = w.track().wrap_s(w.track().start_finish_s() - 52.0);
    let t = w.racing_line().unwrap().trajectory().t_at(s);
    w.spawn_with_driver(
        sim_core::variants::variant_params(0),
        s,
        t,
        model(pace),
        sim_core::rng::driver_rng(&race, VehicleId(0)),
    )
    .expect("spawn");
    let mut start = None;
    for tick in 0..60 * 400u64 {
        w.step_sim_tick();
        let l = w.vehicles()[0].laps_completed;
        if l == 3 && start.is_none() {
            start = Some(tick);
        }
        if l == 4 {
            return (tick - start.unwrap()) as f64 / 60.0;
        }
    }
    f64::NAN
}

/// Overtaking v3 step 7, contract step 1 (measurement only): the physics ceiling on the main
/// straight. Both Drivers see no other car (`set_blind_for_tests`): no gap law, no safety bound.
/// Wake and contact stay. The follower is placed at `CEIL_AT` (s, default 300) with the lead a
/// bumper gap ahead, each at its own settled solo speed at its station (the lead and the follower
/// then differ as a pair at a constant time gap does). The follower holds the line and moves
/// `CEIL_OFFSET` m aside (both sides) at a bumper gap of `CEIL_PULL_GAP` or at `CEIL_PULL_S`.
/// Rows: gap and speed difference at the pull-out, overlap (nose past the lead's tail) and speed
/// difference at the lead's brake onset and at its turn-in, contact.
#[test]
#[ignore = "overtaking v3 step 7 ceiling"]
fn ceiling_on_the_straight() {
    let env = |k: &str, d: f64| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let (off, pull_gap, at) = (
        env("CEIL_OFFSET", 3.0),
        env("CEIL_PULL_GAP", 3.0),
        env("CEIL_AT", 300.0),
    );
    let pull_s = env("CEIL_PULL_S", 850.0);
    let lead_pace = env("CEIL_PACE", 0.65);
    let len = sim_core::variants::variant_params(0).dimensions.length;
    let wid = sim_core::variants::variant_params(0).dimensions.width;
    // Settled solo speed, lateral position and throttle by station (each 5 m), from a start 1 100 m back.
    let solo = |pace: f64| {
        let mut w = world(&[(pace, base().track().length() - 1100.0, true)]);
        let mut v: Vec<(f64, f64, f64, f64)> = Vec::new();
        for _ in 0..60 * 90 {
            w.step_sim_tick();
            let e = &w.vehicles()[0];
            let s = e.coord.s;
            if s > 2000.0 {
                continue;
            }
            if v.last().is_none_or(|x| s > x.0 + 5.0) {
                v.push((
                    s,
                    e.vehicle.state().forward_speed(),
                    e.coord.t,
                    w.driver(VehicleId(0)).unwrap().last_input().throttle,
                ));
            }
            if s > 1300.0 {
                break;
            }
        }
        v
    };
    let at_s = |t: &[(f64, f64, f64, f64)], s: f64| *t.iter().find(|x| x.0 >= s).unwrap();
    let lead_lap = solo_lap(lead_pace);
    let cal: Vec<(f64, f64)> = [0.0, 0.2, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0]
        .iter()
        .map(|&p| (p, solo_lap(p)))
        .collect();
    let pace_for = |want: f64| {
        cal.windows(2)
            .find(|c| (want <= c[0].1 && want >= c[1].1) || (want >= c[0].1 && want <= c[1].1))
            .map(|c| c[0].0 + (c[1].0 - c[0].0) * (want - c[0].1) / (c[1].1 - c[0].1))
    };
    for p in [0.4, 0.5, 0.65, 0.8, 0.9] {
        let t = solo(p);
        let r: Vec<_> = t.iter().filter(|x| x.0 > 350.0 && x.0 < 960.0).collect();
        println!(
            "CEIL SOLO pace {p}: lap {:.2}, flat-out share {:.2}, v at 900 {:.2}",
            solo_lap(p),
            r.iter().filter(|x| x.3 >= 0.99).count() as f64 / r.len() as f64,
            at_s(&t, 900.0).1
        );
    }
    let tl = solo(lead_pace);
    println!("CEIL at {at} pull_gap {pull_gap} pull_s {pull_s} off {off} lead pace {lead_pace} lap {lead_lap:.2}; lead v at {at}: {:.1}, at 900: {:.1}", at_s(&tl, at).1, at_s(&tl, 900.0).1);
    for wake in [0.15, 0.30] {
        for adv in [0.0, 0.5, 1.0] {
            let Some(pace) = (if adv == 0.0 {
                Some(lead_pace)
            } else {
                pace_for(lead_lap * (1.0 - adv / 100.0))
            }) else {
                println!("wake {wake} adv {adv}: no such pace");
                continue;
            };
            let tf = solo(pace);
            for gap in [4.0, 6.0, 8.0, 12.0] {
                for side in [off, -off] {
                    let mut w = base();
                    let race = Rng::from_seed(0x0E20_5000);
                    for (i, (p, s, t)) in [(lead_pace, at + len + gap, &tl), (pace, at, &tf)]
                        .into_iter()
                        .enumerate()
                    {
                        let (_, v, t, _) = at_s(t, s);
                        w.spawn_with_driver_rolling(
                            sim_core::variants::variant_params(0),
                            s,
                            t,
                            model(p),
                            sim_core::rng::driver_rng(&race, VehicleId(i)),
                            v,
                        )
                        .expect("spawn");
                    }
                    w.set_attack_commits_enabled(false);
                    w.set_wake_drag_reduction(wake);
                    let (lead, fol) = (VehicleId(0), VehicleId(1));
                    w.set_blind_for_tests(lead, true);
                    w.set_blind_for_tests(fol, true);
                    let (mut pull, mut at_b, mut at_t, mut contact): (
                        Option<(f64, f64, f64)>,
                        Option<(f64, f64, f64)>,
                        Option<(f64, f64, f64)>,
                        bool,
                    ) = (None, None, None, false);
                    let (mut best_dv, mut v_lead_dev) = (-99.0f64, 0.0f64);
                    let mut min_thr = 1.0f64;
                    for tick in 0..60 * 25 {
                        w.step_sim_tick();
                        let (a, b) = (&w.vehicles()[0], &w.vehicles()[1]);
                        let g = w.track().signed_delta_s(b.coord.s, a.coord.s) - len;
                        let va = a.vehicle.state().forward_speed();
                        let dv = b.vehicle.state().forward_speed() - va;
                        let dt = (a.coord.t - b.coord.t).abs();
                        contact |= g < 0.0 && g > -2.0 * len && dt < wid;
                        let (s_a, s_b) = (a.coord.s, b.coord.s);
                        if s_a < 940.0 {
                            v_lead_dev = v_lead_dev.max((va - at_s(&tl, s_a).1).abs());
                        }
                        if at_b.is_none() && tick > 30 {
                            best_dv = best_dv.max(dv);
                            if s_b < 950.0 {
                                min_thr = min_thr.min(w.driver(fol).unwrap().last_input().throttle);
                            }
                        }
                        if std::env::var("CEIL_TRACE")
                            .is_ok_and(|v| v == format!("{wake}:{adv}:{gap}:{side}"))
                            && tick % 15 == 0
                        {
                            println!("    T s_f {s_b:.0} g {g:.2} dv {dv:+.2} dt {dt:.2} thr {:.2}/{:.2} brk {:.2}/{:.2} cd {:.3} parts {:.1?}",
                                w.driver(lead).unwrap().last_input().throttle, w.driver(fol).unwrap().last_input().throttle,
                                w.driver(lead).unwrap().last_input().brake, w.driver(fol).unwrap().last_input().brake,
                                w.aero_wake(fol).unwrap().cd_mult, w.driver(fol).unwrap().free_parts());
                        }
                        let k = w
                            .racing_line()
                            .unwrap()
                            .trajectory()
                            .curvature_at(s_a)
                            .abs();
                        let brk = w.driver(lead).unwrap().last_input().brake;
                        if pull.is_none() && (g <= pull_gap || s_b >= pull_s) {
                            pull = Some((s_b, g, dv));
                            w.set_lateral_offset_target(fol, side);
                        }
                        if at_b.is_none() && s_a > 800.0 && brk > 0.1 {
                            at_b = Some((s_a, -g, dv));
                        }
                        if at_b.is_some() && k >= 0.004 {
                            at_t = Some((s_a, -g, dv));
                            break;
                        }
                    }
                    let f3 = |x: Option<(f64, f64, f64)>| {
                        x.map_or("none".into(), |(a, b, c)| format!("{a:.0} {b:+.1} {c:+.2}"))
                    };
                    println!("  wake {wake:.2} adv {adv:.1} gap {gap:4.1} side {side:+.1} | pull s,gap,dv {} | brake s,overlap,dv {} | turn-in {} | best dv {best_dv:+.2} min thr {min_thr:.2} lead dev {v_lead_dev:.1} contact {contact}", f3(pull), f3(at_b), f3(at_t));
                }
            }
        }
    }
}

/// How much of the tyre limit a car driving alone uses in each braking zone, and how many metres a
/// car braking at the limit to the same turn-in speed gains on it (docs/overtaking-v3-step8.md).
#[test]
#[ignore = "overtaking v3 step 8 measurement"]
fn braking_use() {
    let env_v: Vec<f64> = std::env::var("BRK_PACE")
        .ok()
        .map_or(vec![0.4, 0.65, 0.9], |v| {
            v.split(',').map(|x| x.parse().unwrap()).collect()
        });
    for pace in env_v {
        let mut w = world(&[(pace, 100.0, true)]);
        w.set_corner_mistakes_enabled(false);
        let mut rec: Vec<[f64; 6]> = Vec::new();
        for _ in 0..60 * 260 {
            w.step_sim_tick();
            let e = &w.vehicles()[0];
            if e.laps_completed == 1 {
                let st = e.vehicle.state();
                let inp = w.driver(VehicleId(0)).unwrap().last_input();
                rec.push([
                    e.coord.s,
                    st.forward_speed(),
                    inp.brake,
                    inp.throttle,
                    e.coord.t,
                    st.wheels.iter().map(|x| x.grip_usage).fold(0.0, f64::max),
                ]);
            }
            if e.laps_completed == 2 {
                break;
            }
        }
        let env =
            sim_line::PerformanceEnvelope::from_params(&sim_core::variants::variant_params(0));
        let line = w.racing_line().unwrap();
        let (prof, traj) = (line.speed_profile(), line.trajectory());
        let l = w.track().length();
        let dec =
            |s: f64| prof.v_at(w.track().wrap_s(s + 5.0)) < prof.v_at(w.track().wrap_s(s)) - 1e-6;
        let n = (l / 5.0) as usize;
        println!("BRK pace {pace} lap {:.2}", rec.len() as f64 / 60.0);
        let mut k = 1;
        while k < n {
            let z0 = k as f64 * 5.0;
            if !(dec(z0) && !dec(z0 - 5.0)) {
                k += 1;
                continue;
            }
            let mut z1 = z0;
            while dec(z1) && z1 < l - 10.0 {
                z1 += 5.0;
            }
            k = (z1 / 5.0) as usize + 1;
            let (v0, v1) = (prof.v_at(z0), prof.v_at(z1));
            if v0 - v1 < 8.0 {
                continue;
            }
            let at = |s: f64| {
                rec.iter()
                    .find(|r| r[0] >= s)
                    .copied()
                    .unwrap_or(*rec.last().unwrap())
            };
            // Turn-in: the first station in the zone with curvature >= 0.004.
            let mut ti = z0;
            while traj.curvature_at(ti).abs() < 0.004 && ti < z1 {
                ti += 1.0;
            }
            let on = rec
                .iter()
                .position(|r| r[0] > z0 - 150.0 && r[0] < z1 && r[2] > 0.1);
            let Some(on) = on else {
                println!("  zone {z0:.0}-{z1:.0}: no braking");
                continue;
            };
            let (s_on, v_on) = (rec[on][0], rec[on][1]);
            let ti = ti.max(s_on + 5.0);
            let e = at(ti);
            let t_act = rec.iter().filter(|r| r[0] >= s_on && r[0] < ti).count() as f64 / 60.0;
            let peak = rec
                .iter()
                .filter(|r| r[0] >= s_on && r[0] < ti)
                .map(|r| r[2])
                .fold(0.0, f64::max);
            let usage = {
                let u: Vec<f64> = rec
                    .iter()
                    .filter(|r| r[0] >= s_on && r[0] < ti)
                    .map(|r| r[5])
                    .collect();
                u.iter().sum::<f64>() / u.len().max(1) as f64
            };
            // Limit braking backwards from (ti, v_e) at 1.0 of the tyre limit (and 0.95).
            let lim = |f: f64| {
                let (mut s, mut v, mut t) = (ti, e[1], 0.0);
                let mut d_lim = 0.0;
                while s > s_on - 200.0 && v < v_on {
                    let a = f * env
                        .tyre_brake_decel(
                            v,
                            0.0,
                            1.0,
                            v * v * traj.curvature_at(w.track().wrap_s(s)).abs(),
                        )
                        .min(env.max_brake_decel)
                        + 0.5 * sim_vehicle::AIR_DENSITY * v * v * env.cd_a / env.mass_kg;
                    let dt = 0.002;
                    v += a * dt;
                    s -= v * dt;
                    t += dt;
                    d_lim = ti - s;
                }
                (d_lim, t)
            };
            let mut out = String::new();
            for f in [1.0, 0.95, 0.90] {
                let (d, t) = lim(f);
                let later = (ti - s_on) - d;
                // Coasting at v_on until the limit braking point, then braking: the time saved.
                let dt = t_act - (t + later / v_on);
                out += &format!(
                    " | f {f}: brakes {later:+.1} m later, gains {:.1} m",
                    dt * e[1]
                );
            }
            let a_mean = (v_on * v_on - e[1] * e[1]) / (2.0 * (ti - s_on));
            println!("  zone {z0:.0}-{z1:.0} prof {v0:.1}->{v1:.1} | onset {s_on:.0} ({:+.0} of prof) v {v_on:.1} ({:.2} of prof) turn-in {ti:.0} v {:.1} ({:.2} of prof) mean decel {a_mean:.1} peak brake {peak:.2} grip {usage:.2}{out}",
                s_on - z0, v_on / prof.v_at(s_on), e[1], e[1] / prof.v_at(ti));
        }
    }
}

/// Metres gained against the same car alone on the line, by braking later (the brake plan scaled
/// by f) on the line or on the inside (docs/overtaking-v3-step8.md).
#[test]
#[ignore = "overtaking v3 step 8 measurement"]
fn dive_gain() {
    for (name, start, on, off_s, _inside) in [
        ("T2 1390", 1050.0, 1280.0, 1500.0, 0.0f64),
        ("T3 1795", 1560.0, 1700.0, 1905.0, 0.0),
        ("T5 2810", 2450.0, 2700.0, 2880.0, 0.0),
        ("hairpin 3190", 2900.0, 3080.0, 3315.0, 0.0),
    ] {
        let sign = {
            let w = base();
            let t = w.racing_line().unwrap().trajectory();
            let mut b = 0.0f64;
            let mut x = on;
            while x < off_s + 20.0 {
                let k = t.curvature_at(x);
                if k.abs() > b.abs() {
                    b = k;
                }
                x += 1.0;
            }
            b.signum()
        };
        let run = |off: f64, f: Option<f64>| {
            let mut w = world(&[(0.65, start, true)]);
            w.set_corner_mistakes_enabled(false);
            let mut tr: Vec<(f64, f64, f64, bool)> = Vec::new();
            for tick in 0..60 * 30 {
                let s = w.vehicles()[0].coord.s;
                let id = VehicleId(0);
                w.set_lateral_offset_target(
                    id,
                    if tick > 30 && s < off_s {
                        off * sign
                    } else {
                        0.0
                    },
                );
                if f.is_some() {
                    w.driver_mut_for_tests(id)
                        .unwrap()
                        .set_brake_scale_for_tests(if s > on && s < off_s { f } else { None });
                }
                w.step_sim_tick();
                let e = &w.vehicles()[0];
                let lim = w.track().is_within_limits(e.coord);
                tr.push((
                    w.track().signed_delta_s(start, e.coord.s),
                    e.vehicle.state().forward_speed(),
                    e.coord.t,
                    lim,
                ));
            }
            tr
        };
        let b = run(0.0, None);
        let apex = b
            .iter()
            .filter(|x| x.0 + start > on && x.0 + start < off_s + 40.0)
            .min_by(|a, c| a.1.total_cmp(&c.1))
            .copied()
            .unwrap();
        let ti_s = {
            let w = base();
            let t = w.racing_line().unwrap().trajectory();
            let mut x = on + 60.0;
            while t.curvature_at(x).abs() < 0.004 {
                x += 1.0;
            }
            x
        };
        println!(
            "DIVE {name}: inside sign {sign:+} turn-in {ti_s:.0} apex s {:.0} v {:.1}",
            apex.0 + start,
            apex.1
        );
        for off in [0.0, 2.0, 3.0, 4.0] {
            for f in [1.0, 1.05, 1.1, 1.15, 1.2, 1.3] {
                let r = run(off, Some(f));
                let gain = |s_ref: f64| {
                    let i = b
                        .iter()
                        .position(|x| x.0 + start >= s_ref)
                        .unwrap_or(b.len() - 1);
                    r[i].0 - b[i].0
                };
                let t_at = |t: &[(f64, f64, f64, bool)], s: f64| {
                    t.iter().position(|x| x.0 + start >= s).unwrap_or(t.len()) as f64 / 60.0
                };
                let ti = r
                    .iter()
                    .find(|x| x.0 + start >= ti_s)
                    .copied()
                    .unwrap_or(r[0]);
                let bti = b
                    .iter()
                    .find(|x| x.0 + start >= ti_s)
                    .copied()
                    .unwrap_or(b[0]);
                let out = r
                    .iter()
                    .filter(|x| !x.3 && x.0 + start < off_s + 250.0)
                    .count();
                let dev = r
                    .iter()
                    .zip(0..)
                    .filter(|(x, _)| x.0 + start > ti_s && x.0 + start < off_s + 100.0)
                    .map(|(x, _)| {
                        let w0 = b.iter().find(|y| y.0 >= x.0).map_or(x.2, |y| y.2);
                        (x.2 - w0) * -sign
                    })
                    .fold(-99.0, f64::max);
                println!("  off {off} f {f:.2} | gain at brake {:+.1} turn-in {:+.1} apex {:+.1} +100 {:+.1} +300 {:+.1} m | v turn-in {:.1} (base {:.1}) apex min {:.1} | time +300 {:+.2} s | wide {dev:+.1} out {out}",
                    gain(on + 100.0), gain(ti_s), gain(apex.0 + start), gain(apex.0 + start + 100.0), gain(apex.0 + start + 300.0), ti.1, bti.1,
                    r.iter().filter(|x| x.0 + start > on && x.0 + start < off_s + 60.0).map(|x| x.1).fold(99.0, f64::min),
                    t_at(&r, apex.0 + start + 300.0) - t_at(&b, apex.0 + start + 300.0));
            }
        }
    }
}

#[test]
#[ignore = "overtaking v3 step 8 measurement"]
fn weave() {
    for (name, cons, aware) in [
        ("balanced", None, None),
        ("consistency 1", Some(1.0), None),
        ("cons 1 aware 1", Some(1.0), Some(1.0)),
    ] {
        for (a, start) in [(400.0f64, 3700.0f64), (2980.0, 2300.0)] {
            let mut w = base();
            w.set_corner_mistakes_enabled(false);
            let race = Rng::from_seed(0x0E20_5000);
            let s = w.track().wrap_s(start);
            let t = w.racing_line().unwrap().trajectory().t_at(s);
            let v = w.racing_line().unwrap().speed_profile().v_at(s) * 0.9;
            let mut m = model(0.65);
            if let Some(c) = cons {
                m.consistency = c;
            }
            if let Some(c) = aware {
                m.spatial_awareness = c;
            }
            let id = w
                .spawn_with_driver_rolling(
                    sim_core::variants::variant_params(0),
                    s,
                    t,
                    m,
                    sim_core::rng::driver_rng(&race, VehicleId(0)),
                    v,
                )
                .unwrap();
            let mut xs: Vec<[f64; 6]> = Vec::new();
            for _ in 0..60 * 40 {
                w.step_sim_tick();
                let e = &w.vehicles()[0];
                let sc = e.coord.s;
                if sc > a
                    && sc
                        < a + std::env::var("WV_LEN")
                            .ok()
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(200.0)
                {
                    let tr = w.racing_line().unwrap().trajectory();
                    xs.push([
                        sc,
                        e.coord.t - tr.t_at(sc),
                        e.vehicle.state().angular_velocity.y,
                        e.vehicle.state().forward_speed() * e.vehicle.state().angular_velocity.y,
                        w.driver(id).unwrap().last_input().steer,
                        tr.curvature_at(sc),
                    ]);
                } else if xs.len() > 10 {
                    break;
                }
            }
            if std::env::var("WV_TRACE").is_ok() {
                for x in xs.iter().step_by(6) {
                    println!(
                        "  x {:.1} ey {:+.3} r {:+.3} ay {:+.2} steer {:+.4}",
                        x[0], x[1], x[2], x[3], x[4]
                    );
                }
            }
            let sd = |k: usize| {
                let m = xs.iter().map(|x| x[k]).sum::<f64>() / xs.len() as f64;
                (
                    m,
                    (xs.iter().map(|x| (x[k] - m).powi(2)).sum::<f64>() / xs.len() as f64).sqrt(),
                )
            };
            // the yaw rate beyond what the reference line itself asks for (v kappa)
            let mut r2 = 0.0;
            for x in &xs {
                let v = if x[2].abs() > 1e-9 { x[3] / x[2] } else { 0.0 };
                r2 += (x[2] - v * x[5]).powi(2);
            }
            println!(
                "WV residual yaw rate rms {:.4}",
                (r2 / xs.len() as f64).sqrt()
            );
            println!("WV {name} s {a}: n {} e_y mean/sd {:.2?} yaw rate {:.3?} v*r {:.2?} steer {:.4?} kappa_ref {:.5?} max|v r| {:.1}", xs.len(), sd(1), sd(2), sd(3), sd(4), sd(5), xs.iter().map(|x| x[3].abs()).fold(0.0, f64::max));
        }
    }
}

/// Two cars in a braking zone (docs/overtaking-v3-design.md): both blind to each other, the follower
/// `gap` m (bumper) behind at the start of the straight, 3 m inside from 60 m before the zone to the
/// apex, its brake plan scaled by f there. The lead holds its line, or concedes (2.5 m outside from
/// the moment the follower's front axle is at its mirror, or its nose 1 m past its tail: `con` 1, 2).
/// Rows: the front axle past the mirror `M` [m] at the lead's onset, turn-in and apex, the order 300 m
/// later, the time lost by both against solo, contact, ticks off the track.
#[test]
#[ignore = "overtaking v3 design measurement"]
fn two_car_dive() {
    let par = sim_core::variants::variant_params(0);
    let (len, wid) = (par.dimensions.length, par.dimensions.width);
    let only = std::env::var("TC_CORNER").ok();
    let release_gap = std::env::var("TC_RELEASE_GAP").as_deref() == Ok("1");
    let live_safety = std::env::var("TC_LIVE_SAFETY").as_deref() == Ok("1");
    let only_scale = std::env::var("TC_FACTOR")
        .ok()
        .map(|value| value.parse::<f64>().expect("TC_FACTOR is a number"));
    let near_entry = std::env::var("TC_NEAR_ENTRY").as_deref() == Ok("1");
    let lead_scale = std::env::var("TC_LEAD_BRAKE")
        .ok()
        .map(|value| value.parse::<f64>().expect("TC_LEAD_BRAKE is a number"));
    assert!(lead_scale.is_none_or(|value| value.is_finite() && value > 0.0));
    println!(
        "TC_CONFIG live_safety {live_safety} near_entry {near_entry} lead_brake {lead_scale:?}"
    );
    for (name, start, on, off_s) in [
        ("T2", 650.0, 1230.0, 1500.0),
        ("T3", 1480.0, 1690.0, 1905.0),
        ("T5", 2300.0, 2680.0, 2880.0),
        ("hairpin", 2880.0, 3040.0, 3315.0),
    ] {
        if only.as_deref().is_some_and(|o| o != name) {
            continue;
        }
        let w0 = base();
        let tr = w0.racing_line().unwrap().trajectory();
        let (mut b, mut x) = (0.0f64, on);
        while x < off_s + 20.0 {
            let k = tr.curvature_at(x);
            if k.abs() > b.abs() {
                b = k;
            }
            x += 1.0;
        }
        let sign = b.signum();
        let turn_in = ((on + 60.0) as u32..=(off_s + 40.0) as u32)
            .map(f64::from)
            .find(|&s| tr.curvature_at(s).abs() >= 0.004);
        let Some(ti_s) = turn_in else {
            println!("TC_SKIP {name}: no turn-in in the scripted braking zone");
            continue;
        };
        let solo = |pace: f64| {
            let mut w = world(&[(pace, start - 500.0, true)]);
            w.set_corner_mistakes_enabled(false);
            let mut v: Vec<(f64, f64, f64, f64)> = Vec::new();
            for tick in 0..60 * 70 {
                w.step_sim_tick();
                let e = &w.vehicles()[0];
                let s = e.coord.s;
                if s > start - 100.0 && s < off_s + 700.0 {
                    v.push((
                        s,
                        e.vehicle.state().forward_speed(),
                        e.coord.t,
                        tick as f64 / 60.0,
                    ));
                }
            }
            v
        };
        let at = |t: &[(f64, f64, f64, f64)], s: f64| *t.iter().find(|x| x.0 >= s).unwrap();
        let tl = solo(0.65);
        let apex_s = tl
            .iter()
            .filter(|x| x.0 > on && x.0 < off_s + 40.0)
            .min_by(|a, c| a.1.total_cmp(&c.1))
            .unwrap()
            .0;
        let t_end = apex_s + 300.0;
        println!(
            "TC {name} sign {sign:+} turn-in {ti_s:.0} apex {apex_s:.0} v {:.1}; v at {on}: {:.1}",
            at(&tl, apex_s).1,
            at(&tl, on).1
        );
        for gap in [3.0, 6.0, 9.0, 13.0] {
            for f in [1.0, 1.05, 1.1, 1.15] {
                if only_scale.is_some_and(|value| value != f) {
                    continue;
                }
                for concede in [0, 1, 2] {
                    let mut w = base();
                    let race = Rng::from_seed(0x0E20_5000);
                    let placement = if near_entry { on - 65.0 } else { start };
                    for (i, s) in [placement + len + gap, placement].into_iter().enumerate() {
                        let (_, v, t, _) = at(&tl, s);
                        w.spawn_with_driver_rolling(
                            sim_core::variants::variant_params(0),
                            s,
                            t,
                            model(0.65),
                            sim_core::rng::driver_rng(&race, VehicleId(i)),
                            v,
                        )
                        .expect("spawn");
                    }
                    w.set_attack_commits_enabled(false);
                    w.set_corner_mistakes_enabled(false);
                    let (lead, fol) = (VehicleId(0), VehicleId(1));
                    if !live_safety {
                        w.set_blind_for_tests(lead, true);
                        w.set_blind_for_tests(fol, true);
                    }
                    let (mut m_on, mut m_ti, mut m_ap, mut tg) = (None, None, None, 0.0);
                    let (mut contact, mut out_f, mut out_l) = (None, 0, 0);
                    let mut given = None::<f64>;
                    let (mut te_l, mut te_f, mut t0_l, mut t0_f) = (None, None, None, None);
                    let (mut order, mut min_lat) = (0.0, 99.0f64);
                    let (mut safe_bound_ticks, mut following_bound_ticks) = (0, 0);
                    let (mut approach_safe_ticks, mut approach_follow_ticks) = (0, 0);
                    let (mut real_onset, mut first_conflict, mut lead_apex) = (None, None, None);
                    let (mut brake_ticks, mut side_ticks) = (0, 0);
                    for tick in 0..60 * 40 {
                        let sb = w.vehicles()[1].coord.s;
                        let sa = w.vehicles()[0].coord.s;
                        if lead_scale.is_some() {
                            w.driver_mut_for_tests(lead)
                                .unwrap()
                                .set_brake_scale_for_tests(if sa > on - 60.0 && sa < apex_s {
                                    lead_scale
                                } else {
                                    None
                                });
                        }
                        let in_dive = sb > on - 60.0 && sb < apex_s - 5.0;
                        let separated =
                            sign * (w.vehicles()[1].coord.t - w.vehicles()[0].coord.t) >= wid + 0.3;
                        side_ticks += usize::from(in_dive && separated);
                        if release_gap {
                            w.driver_mut_for_tests(fol)
                                .unwrap()
                                .release_attack_gap_for_tests(in_dive && separated);
                        }
                        w.set_lateral_offset_target(fol, if in_dive { 3.0 * sign } else { 0.0 });
                        let scale = if sb > on - 60.0 && sb < apex_s {
                            Some(f)
                        } else {
                            None
                        };
                        w.driver_mut_for_tests(fol)
                            .unwrap()
                            .set_brake_scale_for_tests(scale);
                        w.step_sim_tick();
                        let (a, b) = (&w.vehicles()[0], &w.vehicles()[1]);
                        let (sa, sb) = (a.coord.s, b.coord.s);
                        let d = w.track().signed_delta_s(sa, sb);
                        let m = d + 0.92;
                        let lat = (a.coord.t - b.coord.t).abs();
                        let t = tick as f64 / 60.0;
                        if sa >= on && sa < apex_s && real_onset.is_none() {
                            let brake = w.driver(lead).unwrap().last_input().brake;
                            brake_ticks = if brake > 0.25 { brake_ticks + 1 } else { 0 };
                            if brake_ticks >= 3 {
                                let speed = a.vehicle.state().forward_speed();
                                real_onset = Some((sa, -d / speed.max(1.0), speed, t));
                            }
                        }
                        if sa >= apex_s && lead_apex.is_none() {
                            lead_apex = Some((a.vehicle.state().forward_speed(), t));
                        }
                        if in_dive
                            && first_conflict.is_none()
                            && d.abs() <= len + 0.5
                            && lat <= wid + 0.3
                        {
                            first_conflict = Some(m);
                        }
                        let vb = b.vehicle.state().forward_speed();
                        if sb < apex_s {
                            let driver = w.driver(fol).unwrap();
                            let (free, gap) = driver.gap_speeds();
                            let (safe, safe_car) = driver.safe_bound();
                            let safe_binds =
                                safe_car == Some(lead.0 as u32) && safe < free.min(gap);
                            let following_binds = gap < free && gap <= safe;
                            if in_dive {
                                safe_bound_ticks += usize::from(safe_binds);
                                following_bound_ticks += usize::from(following_binds);
                            } else {
                                approach_safe_ticks += usize::from(safe_binds);
                                approach_follow_ticks += usize::from(following_binds);
                            }
                        }
                        out_l += usize::from(!w.track().is_within_limits(a.coord));
                        out_f += usize::from(!w.track().is_within_limits(b.coord));
                        if d.abs() < len {
                            min_lat = min_lat.min(lat);
                        }
                        if contact.is_none() && d.abs() < len && lat < wid {
                            contact = Some((sb, m));
                        }
                        if m_on.is_none() && sa >= on {
                            m_on = Some(m);
                            tg = -d / vb;
                        }
                        if m_ti.is_none() && sa >= ti_s {
                            m_ti = Some(m);
                        }
                        if m_ap.is_none() && sa.max(sb) >= apex_s {
                            m_ap = Some(m);
                        }
                        if given.is_none()
                            && sa > on
                            && sa < apex_s
                            && ((concede == 1 && m >= 0.0) || (concede == 2 && d + len >= 1.0))
                        {
                            given = Some(sa);
                        }
                        let yielding = given.is_some() && sa < apex_s + 40.0;
                        w.set_lateral_offset_target(lead, if yielding { -2.5 * sign } else { 0.0 });
                        if t0_l.is_none() && sa >= on - 100.0 {
                            t0_l = Some(t);
                        }
                        if t0_f.is_none() && sb >= on - 100.0 {
                            t0_f = Some(t);
                        }
                        if te_l.is_none() && sa >= t_end {
                            te_l = Some(t);
                        }
                        if te_f.is_none() && sb >= t_end {
                            te_f = Some(t);
                        }
                        if te_l.is_some() && te_f.is_some() {
                            order = d;
                            break;
                        }
                    }
                    let base_t = at(&tl, t_end).3 - at(&tl, on - 100.0).3;
                    let loss = |a: Option<f64>, b: Option<f64>| match (a, b) {
                        (Some(a), Some(b)) => b - a - base_t,
                        _ => f64::NAN,
                    };
                    let onset = real_onset.map_or_else(|| "--".to_owned(), |(s, time_gap, speed, t)| {
                        let mean_decel = lead_apex
                            .filter(|&(_, apex_t)| apex_t > t)
                            .map_or_else(|| "--".to_owned(), |(apex_v, apex_t)| {
                                format!("{:.1}", (speed - apex_v) / (apex_t - t))
                            });
                        format!("s {s:.0} gap {time_gap:.2} speed {speed:.1} mean_decel {mean_decel}")
                    });
                    let f1 = |x: Option<f64>| x.map_or("  -- ".into(), |v| format!("{v:+5.1}"));
                    println!(
                        "  gap {gap:4.1} f {f:.2} con {concede} | tg {tg:.2} s M onset {} turn-in {} apex {} | +300 {order:+.1} m | loss lead {:+.2} fol {:+.2} | given {} min lat {min_lat:.1} contact {} out {out_l}/{out_f} | exit {}/{} approach safe {approach_safe_ticks} follow {approach_follow_ticks} | dive safe {safe_bound_ticks} follow {following_bound_ticks} side_ticks {side_ticks} | actual_onset {onset} | M first_conflict {}",
                        f1(m_on),
                        f1(m_ti),
                        f1(m_ap),
                        loss(t0_l, te_l),
                        loss(t0_f, te_f),
                        given.map_or("--".into(), |v| format!("{v:.0}")),
                        contact.map_or("no".into(), |(s, m): (f64, f64)| format!("s {s:.0} M {m:+.1}")),
                        te_l.is_some(),
                        te_f.is_some(),
                        f1(first_conflict),
                    );
                }
            }
        }
    }
}

/// How far a car alone (no mistakes) runs from its own line, per 50 m (docs/overtaking-v3-design.md).
#[test]
#[ignore = "overtaking v3 design measurement"]
fn line_deviation() {
    for pace in [0.4, 0.65, 0.9] {
        let mut w = base();
        w.set_corner_mistakes_enabled(false);
        w.set_flat_out_straights_enabled(true);
        let race = Rng::from_seed(0x0E20_5000);
        let s = w.track().wrap_s(w.track().start_finish_s() - 52.0);
        let t = w.racing_line().unwrap().trajectory().t_at(s);
        let m = model(pace);
        w.spawn_with_driver(
            sim_core::variants::variant_params(0),
            s,
            t,
            m,
            sim_core::rng::driver_rng(&race, VehicleId(0)),
        )
        .expect("spawn");
        let mut start = None;
        let mut dev = std::collections::BTreeMap::<i64, f64>::new();
        for tick in 0..60 * 500u64 {
            w.step_sim_tick();
            let e = &w.vehicles()[0];
            if e.laps_completed == 3 {
                start.get_or_insert(tick);
                let tr = w.racing_line().unwrap().trajectory();
                // Positive: outside the line.
                let d = -(e.coord.t - tr.t_at(e.coord.s)) * tr.curvature_at(e.coord.s).signum();
                let x = dev.entry((e.coord.s / 50.0) as i64 * 50).or_insert(0.0);
                if d.abs() > x.abs() {
                    *x = d;
                }
            }
            if e.laps_completed == 4 {
                let far: Vec<_> = dev
                    .iter()
                    .filter(|x| x.1.abs() > 0.5)
                    .map(|x| format!("{}:{:+.1}", x.0, x.1))
                    .collect();
                println!(
                    "LINE pace {pace} lap {:.2}: outside(+) {far:?}",
                    (tick - start.unwrap()) as f64 / 60.0
                );
                break;
            }
        }
    }
}

// --------------------------------------------------------------------------------------------
// Overtaking v3 G2 (docs/overtaking-v3-g2.md): the P row and the G2 rows. Corners T2, T3 and the
// hairpin; the follower starts `gap` s behind at `on - 65 m`; 20 seeds per case, the abilities of both
// cars drawn per seed from the ranges of the race's `varied_models`.
// --------------------------------------------------------------------------------------------

const OWN_CORNERS: [(&str, f64, f64); 3] = [
    ("T2", 1230.0, 1500.0),
    ("T3", 1690.0, 1905.0),
    ("hairpin", 3040.0, 3315.0),
];
/// The start of the straight before each corner of [`OWN_CORNERS`] (the G2 rows must not start in a corner).
const OWN_STRAIGHT_START: [f64; 3] = [650.0, 1500.0, 2880.0];
const OWN_GAPS: [f64; 4] = [0.10, 0.20, 0.30, 0.40];

fn own_env(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_owned())
}

fn own_seeds() -> u64 {
    own_env("OWN_SEEDS", "20")
        .parse()
        .expect("OWN_SEEDS is a number")
}

/// The abilities of the race's drivers (`varied_models`), one draw.
fn draw_model(rng: &mut Rng) -> DriverModel {
    DriverModel {
        pace: rng.range_f64(0.4, 0.9),
        braking_skill: rng.range_f64(0.4, 0.9),
        cornering_skill: rng.range_f64(0.4, 0.9),
        racecraft: rng.range_f64(0.1, 0.9),
        aggression: rng.range_f64(0.1, 0.9),
        consistency: rng.range_f64(0.5, 1.0),
        overtaking_skill: rng.range_f64(0.3, 0.8),
        defending_skill: rng.range_f64(0.3, 0.8),
        wet_skill: rng.range_f64(0.3, 0.8),
        tyre_management: rng.range_f64(0.3, 0.8),
        risk_tolerance: rng.range_f64(0.1, 0.9),
        reaction_time: rng.range_f64(0.15, 0.35),
        spatial_awareness: rng.range_f64(0.6, 1.0),
        error_rate: rng.range_f64(0.0, 0.2),
    }
}

/// A world as the races have it: the S1-S4 foundation (`OWN_FOUND=0` for the plain world), the
/// attacks as `attack`, no corner mistakes.
fn own_world(attack: bool) -> World {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads");
    let mut w = World::new(track);
    if own_env("OWN_FOUND", "1") == "1" {
        w.enable_overtaking_foundation();
    }
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    w.set_corner_mistakes_enabled(false);
    w.set_attack_commits_enabled(attack);
    w
}

struct OwnCorner {
    name: &'static str,
    on: f64,
    off_s: f64,
    sign: f64,
    /// The apex: the station where the reference speed stops falling after the braking zone.
    apex_s: f64,
    /// `(s, speed, t)` of a solo lap (pace 0.65) every 5 m from `on - 400` to the apex.
    solo: Vec<(f64, f64, f64)>,
    /// The braking point of the zone (the last station before the apex from which the reference
    /// speed falls to it).
    zone_start: f64,
    /// The baked dive limit of the zone for spec 0 (Amendment 2; 1.00 without the foundation).
    dive_f: f64,
}

impl OwnCorner {
    fn new(name: &'static str, on: f64, off_s: f64) -> OwnCorner {
        let w = own_world(false);
        let line = w.racing_line().unwrap();
        let (tr, prof) = (line.trajectory(), line.speed_profile());
        let (mut b, mut x) = (0.0f64, on);
        while x < off_s + 20.0 {
            let k = tr.curvature_at(x);
            if k.abs() > b.abs() {
                b = k;
            }
            x += 1.0;
        }
        // The apex of the zone ahead of `on - 65` (the driver's own definition).
        let apex_s = sim_driver::apex_station(w.track(), prof, on - 65.0).expect("a braking zone");
        let mut w = own_world(false);
        let race = Rng::from_seed(0x0E20_5000);
        let s0 = on - 400.0;
        let t0 = w.racing_line().unwrap().trajectory().t_at(s0);
        let v0 = w.racing_line().unwrap().speed_profile().v_at(s0) * 0.97;
        w.spawn_with_driver_rolling(
            sim_core::variants::variant_params(0),
            s0,
            t0,
            model(0.65),
            sim_core::rng::driver_rng(&race, VehicleId(0)),
            v0,
        )
        .expect("spawn");
        let mut solo: Vec<(f64, f64, f64)> = Vec::new();
        for _ in 0..60 * 40 {
            w.step_sim_tick();
            let e = &w.vehicles()[0];
            let s = e.coord.s;
            if s > on - 420.0 && s < apex_s + 100.0 && solo.last().is_none_or(|l| s >= l.0 + 5.0) {
                solo.push((s, e.vehicle.state().forward_speed(), e.coord.t));
            }
            if s >= apex_s + 100.0 {
                break;
            }
        }
        let mut zone_start = apex_s;
        while (1..=8).any(|k| {
            prof.v_at(w.track().wrap_s(zone_start - 5.0 * f64::from(k)))
                > prof.v_at(zone_start) + 1e-6
        }) {
            zone_start -= 5.0;
        }
        // The baked limit of the zone: the heavy zone of this apex, spec 0 on its line.
        let dive_f = {
            let spec = sim_core::variants::variant_params(0);
            let zones = sim_driver::heavy_braking_zones(w.track(), prof);
            match (
                sim_core::dive_limits(
                    w.track(),
                    &spec,
                    sim_vehicle::CombinedSlip::Similarity,
                    line,
                ),
                zones.iter().find(|z| (z.apex - apex_s).abs() < 1.0),
            ) {
                (Ok(l), Some(z)) => l.factor(z.key),
                _ => 1.0,
            }
        };
        if own_env("OWN_ZONES", "") == "1" {
            let (v_in, v_a) = (prof.v_at(zone_start), prof.v_at(apex_s));
            println!(
                "PROF {name} {:?}",
                (0..=26)
                    .map(|k| {
                        let x = zone_start + 5.0 * k as f64;
                        format!("{:.0}:{:.1}", x, prof.v_at(w.track().wrap_s(x)))
                    })
                    .collect::<Vec<_>>()
            );
            let zones = sim_driver::heavy_braking_zones(w.track(), prof);
            println!("ZONE {name} apex {apex_s:.0} zone_start {zone_start:.0} v_in {v_in:.1} v_apex {v_a:.1} drop {:.1} heavy_zones_near {:?}", v_in - v_a,
                zones.iter().filter(|z| (z.apex - apex_s).abs() < 60.0).map(|z| (z.start, z.apex)).collect::<Vec<_>>());
        }
        if own_env("OWN_SOLO_DUMP", "") == "1" {
            for p in &solo {
                println!(
                    "SOLO {name} s {:.0} v {:.1} t {:+.2} line_t {:+.2}",
                    p.0,
                    p.1,
                    p.2,
                    line.trajectory().t_at(p.0)
                );
            }
        }
        OwnCorner {
            name,
            on,
            off_s,
            sign: b.signum(),
            apex_s,
            solo,
            zone_start,
            dive_f,
        }
    }

    /// The solo speed and lateral position at `s`.
    fn at(&self, s: f64) -> (f64, f64) {
        let p = self
            .solo
            .iter()
            .find(|x| x.0 >= s)
            .unwrap_or_else(|| self.solo.last().unwrap());
        (p.1, p.2)
    }
}

fn own_corners() -> Vec<OwnCorner> {
    let only = std::env::var("TC_CORNER").ok();
    OWN_CORNERS
        .iter()
        .filter(|c| only.as_deref().is_none_or(|o| o == c.0))
        .map(|&(n, on, off)| OwnCorner::new(n, on, off))
        .collect()
}

/// The two drivers of a case: `(lead, follower)`, drawn from the seed.
fn own_models(seed: u64) -> (DriverModel, DriverModel) {
    let mut rng = Rng::from_seed(0x9707_0000 + seed);
    (draw_model(&mut rng), draw_model(&mut rng))
}

/// Spawns lead (id 0) and follower (id 1): the follower `gap` s behind (bumper) at `on - 65 m`.
fn own_spawn(w: &mut World, c: &OwnCorner, gap: f64, seed: u64) {
    own_spawn_back(w, c, gap, seed, 65.0);
}

/// The realistic two-car case (2026-12-05): the lead starts `lead_dv` slower than its line speed
/// (a slow exit from the corner before: the follower closes on the straight), and with `faster` the
/// follower is the better of the two drawn drivers (pace + braking + cornering).
#[derive(Clone, Copy, Debug, PartialEq)]
struct SpawnCfg {
    lead_dv: f64,
    faster: bool,
    /// Realistic R2: both cars spawn heading along the line (the plain rolling spawn points the car
    /// along the track; in T2's kink the line crosses it at about 10 deg and the lead lifted for 1 s
    /// after the spawn).
    aligned: bool,
}

impl SpawnCfg {
    const DEFAULT: SpawnCfg = SpawnCfg {
        lead_dv: 0.0,
        faster: false,
        aligned: false,
    };
}

/// Realistic R3 harness: with `cfg.aligned` the follower starts 1.5 s further back (a rolling spawn
/// has no drive for about 0.6 s, seen through the perception delay). Not at T3: its straight starts
/// in T2's exit, and 1.5 s further back is inside T2 (66 of 240 runs left the track).
fn warm_start(c: &OwnCorner, s_f: f64, cfg: SpawnCfg) -> f64 {
    if !cfg.aligned || c.name == "T3" {
        return s_f;
    }
    // Realistic R4 harness: at T2 the 1.5 s warm-up put the spawn at about 1000 m, the entry of the
    // kink at 950-1120 m (the line swings from t -6 to +6); a car spawned there with no yaw rate
    // left the line and lifted (the lead lost about 9 m/s and latched as hard braking). Spawn on
    // the straight before the kink (t steady at -6 from 830 to 920 m) and run through it.
    if c.name == "T2" {
        return own_env("OWN_T2_SPAWN", "880")
            .parse()
            .expect("OWN_T2_SPAWN is a number");
    }
    s_f - 1.5 * c.at(s_f).0
}

/// Realistic R2: the line's heading against the track at `s` from the solo trace,
/// `atan(dt/ds)` (central difference over 10 m) [rad], with `cfg.aligned`; else 0.
fn spawn_yaw(c: &OwnCorner, s: f64, cfg: SpawnCfg) -> f64 {
    if cfg.aligned {
        ((c.at(s + 5.0).1 - c.at(s - 5.0).1) / 10.0).atan()
    } else {
        0.0
    }
}

fn cfg_models(seed: u64, cfg: SpawnCfg) -> (DriverModel, DriverModel) {
    let (ml, mf) = own_models(seed);
    let score = |m: &DriverModel| m.pace + m.braking_skill + m.cornering_skill;
    if cfg.faster && score(&mf) < score(&ml) {
        (mf, ml)
    } else {
        (ml, mf)
    }
}

/// [`own_spawn`] with the follower `back` m before the braking point.
fn own_spawn_back(w: &mut World, c: &OwnCorner, gap: f64, seed: u64, back: f64) {
    own_spawn_cfg(w, c, gap, seed, back, SpawnCfg::DEFAULT);
}

fn own_spawn_cfg(w: &mut World, c: &OwnCorner, gap: f64, seed: u64, back: f64, cfg: SpawnCfg) {
    let par = sim_core::variants::variant_params(0);
    let len = par.dimensions.length;
    let (ml, mf) = cfg_models(seed, cfg);
    let race = Rng::from_seed(0x0E20_5000 ^ seed.wrapping_mul(0x9E37_79B9));
    let s_f = warm_start(c, c.on - back, cfg);
    let (v_f, t_f) = c.at(s_f);
    let s_l = s_f + len + gap * v_f;
    let (v_l, t_l) = c.at(s_l);
    let v_l = (v_l - cfg.lead_dv).max(5.0);
    for (i, (m, s, v, t)) in [(ml, s_l, v_l, t_l), (mf, s_f, v_f, t_f)]
        .into_iter()
        .enumerate()
    {
        w.spawn_with_driver_rolling_heading(
            sim_core::variants::variant_params(0),
            s,
            t,
            m,
            sim_core::rng::driver_rng(&race, VehicleId(i)),
            v,
            spawn_yaw(c, s, cfg),
        )
        .expect("spawn");
    }
    // Realistic R4 harness: both cars start in the gear for their spawn speed (a climb from
    // first gear coasted the lead about 10 m/s at T2 and latched it as hard braking at tick 90).
    if cfg.aligned && own_env("OWN_R4_GEAR", "1") == "1" {
        for (i, v) in [(0usize, v_l), (1, v_f)] {
            w.driver_mut_for_tests(VehicleId(i))
                .unwrap()
                .select_gear_for_speed_for_tests(v);
        }
    }
}

/// `M` (the follower's front axle past the lead's mirror) from the true stations.
fn ph_label(st: &sim_driver::EngagementStatus) -> &'static str {
    st.own_phase.map_or("-", |p| p.label())
}

fn own_m(w: &World) -> f64 {
    let (a, b) = (&w.vehicles()[0], &w.vehicles()[1]);
    w.track().signed_delta_s(a.coord.s, b.coord.s) + 0.92
}

struct PRun {
    corner: &'static str,
    gap: f64,
    seed: u64,
    dive: bool,
    pred_apex: f64,
    pred_meet: f64,
    real_apex: f64,
    real_meet: Option<f64>,
    contact: bool,
}

/// The P row: the follower scripted 3 m to the inside from `on - 60`, blind to the lead's safety
/// bounds (its view and lead model stay), braking normally or, `dive`, at the zone's baked limit from its
/// braking onset (brake scale `c.dive_f`; Amendment 2). The lead holds its line and is blind. The prediction taken at the
/// onset against the `M` realised at the apex.
fn p_run(c: &OwnCorner, gap: f64, seed: u64, dive: bool) -> Option<PRun> {
    let par = sim_core::variants::variant_params(0);
    let (len, wid) = (par.dimensions.length, par.dimensions.width);
    let mut w = own_world(false);
    own_spawn(&mut w, c, gap, seed);
    let (lead, fol) = (VehicleId(0), VehicleId(1));
    w.set_blind_for_tests(lead, true);
    let limits = sim_core::dive_limits(
        w.track(),
        &par,
        sim_vehicle::CombinedSlip::Similarity,
        w.racing_line().unwrap(),
    );
    {
        let d = w.driver_mut_for_tests(fol).unwrap();
        d.set_safety_off_for_tests(true);
        d.set_ownership_probe_for_tests(Some(0));
        // The Dive plan and its prediction at the zone's baked limit (Amendment 2).
        if let Ok(l) = &limits {
            d.set_dive_limits(l.clone());
        }
    }
    let (mut real_apex, mut real_meet, mut contact) = (None, None, false);
    let mut tick_n = 0u64;
    let mut prev = (w.vehicles()[0].coord.s, w.vehicles()[1].coord.s, own_m(&w));
    for _ in 0..60 * 30 {
        let sb = w.vehicles()[1].coord.s;
        let in_dive = sb > c.on - 60.0 && sb < c.apex_s - 5.0;
        w.set_lateral_offset_target(fol, if in_dive { 3.0 * c.sign } else { 0.0 });
        let onset = w
            .driver(fol)
            .unwrap()
            .ownership_probe_for_tests()
            .1
            .is_some();
        w.driver_mut_for_tests(fol)
            .unwrap()
            .set_brake_scale_for_tests(if dive && onset { Some(c.dive_f) } else { None });
        w.step_sim_tick();
        let (a, b) = (&w.vehicles()[0], &w.vehicles()[1]);
        let (sa, sb) = (a.coord.s, b.coord.s);
        let m = own_m(&w);
        let d = w.track().signed_delta_s(sa, sb);
        let lat = (a.coord.t - b.coord.t).abs();
        tick_n += 1;
        if own_env("OWN_TRACE", "") == format!("{seed}:{gap}:{dive}") && tick_n % 6 == 0 {
            let dr = w.driver(fol).unwrap();
            let pl = dr.ownership_probe_for_tests().0;
            println!(
                "PTRACE {tick_n} L s {sa:.0} v {:.1} F s {sb:.0} v {:.1} t {:+.1} M {m:+.1} brake_f {:.2} brake_l {:.2} pred normal {:?} dive {:?} gaps {:?} LFP {:?}",
                a.vehicle.state().forward_speed(), b.vehicle.state().forward_speed(), b.coord.t,
                dr.last_input().brake, w.driver(lead).unwrap().last_input().brake,
                pl.and_then(|p| p.normal).map(|o| (o.m_meet as f32, o.m_apex as f32)),
                pl.and_then(|p| p.dive).map(|o| (o.m_meet as f32, o.m_apex as f32)),
                dr.gap_speeds(),
                w.driver(lead).unwrap().free_parts().map(|x| (x * 10.0).round() / 10.0),
            );
        }
        if sb < c.apex_s && d.abs() < len && lat < wid {
            contact = true;
        }
        if real_meet.is_none() && d.abs() < len + 3.0 && lat < wid + 0.6 {
            real_meet = Some(m);
        }
        if real_apex.is_none() && sa.max(sb) >= c.apex_s {
            let frac = |x0: f64, x1: f64| {
                if x1 > x0 {
                    ((c.apex_s - x0) / (x1 - x0)).clamp(0.0, 1.0)
                } else {
                    1.0
                }
            };
            let f = if sa >= c.apex_s && sb >= c.apex_s {
                frac(prev.0, sa).min(frac(prev.1, sb))
            } else if sa >= c.apex_s {
                frac(prev.0, sa)
            } else {
                frac(prev.1, sb)
            };
            real_apex = Some(prev.2 + f * (m - prev.2));
            break;
        }
        prev = (sa, sb, m);
    }
    let onset = w.driver(fol).unwrap().ownership_probe_for_tests().1?;
    let p = if dive { onset.dive } else { onset.normal }?;
    Some(PRun {
        corner: c.name,
        gap,
        seed,
        dive,
        pred_apex: p.m_apex,
        pred_meet: p.m_meet,
        real_apex: real_apex?,
        real_meet,
        contact,
    })
}

/// Runs `f` on every item with the available threads, results in order.
fn parallel<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out: std::sync::Mutex<Vec<(usize, R)>> = std::sync::Mutex::new(Vec::new());
    let n = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(items.len().max(1));
    let n = own_env("OWN_THREADS", "0")
        .parse::<usize>()
        .ok()
        .filter(|&t| t > 0)
        .unwrap_or(n);
    std::thread::scope(|sc| {
        for _ in 0..n {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if i >= items.len() {
                    break;
                }
                let r = f(&items[i]);
                out.lock().unwrap().push((i, r));
            });
        }
    });
    let mut v = out.into_inner().unwrap();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    if v.is_empty() {
        f64::NAN
    } else if v.len() % 2 == 1 {
        v[v.len() / 2]
    } else {
        0.5 * (v[v.len() / 2 - 1] + v[v.len() / 2])
    }
}

fn spread(v: &[f64]) -> (f64, f64) {
    let n = v.len() as f64;
    if v.is_empty() {
        return (f64::NAN, f64::NAN);
    }
    let mean = v.iter().sum::<f64>() / n;
    let var = v.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / n;
    (mean, var.sqrt())
}

/// The P row: `m_apex` predicted at the braking onset against `M` realised at the apex.
#[test]
#[ignore = "overtaking v3 G2 P row"]
fn two_car_ownership_p_row() {
    let corners = own_corners();
    let mut cases = Vec::new();
    for (ci, _) in corners.iter().enumerate() {
        for &gap in &OWN_GAPS {
            for seed in 0..own_seeds() {
                for dive in [false, true] {
                    cases.push((ci, gap, seed, dive));
                }
            }
        }
    }
    let runs = parallel(&cases, |&(ci, gap, seed, dive)| {
        p_run(&corners[ci], gap, seed, dive)
    });
    for r in runs.iter().flatten() {
        println!(
            "PROW {} gap {:.2} seed {} {} pred_apex {:+.2} real_apex {:+.2} err {:+.2} pred_meet {:+.2} real_meet {} contact {}",
            r.corner, r.gap, r.seed, if r.dive { "dive" } else { "normal" }, r.pred_apex, r.real_apex,
            r.pred_apex - r.real_apex, r.pred_meet, r.real_meet.map_or("--".into(), |m| format!("{m:+.2}")), r.contact
        );
    }
    println!(
        "P cases {} runs with a prediction {}",
        cases.len(),
        runs.iter().flatten().count()
    );
    for dive in [false, true] {
        for corner in std::iter::once("all").chain(corners.iter().map(|c| c.name)) {
            for clean in [false, true] {
                let sel: Vec<&PRun> = runs
                    .iter()
                    .flatten()
                    .filter(|r| {
                        r.dive == dive
                            && (corner == "all" || r.corner == corner)
                            && (!clean || !r.contact)
                    })
                    .collect();
                let mut err: Vec<f64> = sel.iter().map(|r| r.pred_apex - r.real_apex).collect();
                let (mean, sd) = spread(&err);
                println!(
                    "P {} {corner:8} {} n {:3} median {:+.2} mean {mean:+.2} sigma {sd:.2}",
                    if dive { "dive  " } else { "normal" },
                    if clean {
                        "contact-free"
                    } else {
                        "all         "
                    },
                    err.len(),
                    median(&mut err)
                );
            }
        }
    }
}

/// The apex of a zone is one station wherever in the zone it is asked from (G2 P row, Opus fix
/// 2026-12-04): every station from 65 m before the zone to 10 m before its apex gives the same apex.
#[test]
fn the_apex_is_the_same_from_anywhere_in_the_zone() {
    let w = own_world(false);
    let prof = w.racing_line().unwrap().speed_profile();
    for &(name, on, _) in &OWN_CORNERS {
        let apex = sim_driver::apex_station(w.track(), prof, on - 65.0).expect("a braking zone");
        let mut s = on - 65.0;
        while s < apex - 10.0 {
            let a = sim_driver::apex_station(w.track(), prof, s).expect("a braking zone");
            assert_eq!(
                a, apex,
                "{name}: asked from {s} gives {a}, from the zone start {apex}"
            );
            s += 1.0;
        }
        let v_apex = prof.v_at(apex);
        let lowest = (0..400)
            .map(|k| prof.v_at(w.track().wrap_s(on + f64::from(k))))
            .fold(f64::INFINITY, f64::min);
        println!("APEX {name} {apex:.0} v {v_apex:.2} lowest within 400 m {lowest:.2}");
        assert!(
            v_apex <= lowest + 0.5,
            "{name}: the apex is not the lowest speed of the zone"
        );
    }
}

// --------------------------------------------------------------------------------------------
// The G2 rows (docs/overtaking-v3-g2.md "Rows"): both drivers real, attacks on, live safety, the
// follower put in Pressure by a test hook; the same cases with the ownership switch on and off.
// --------------------------------------------------------------------------------------------

use sim_math::{Vec2, Vec3};
use sim_track::TrackCoord;

/// Where the follower starts before `on` [m] in the G2 rows: `3.5 v + 40 m` before the braking point
/// (the set-up window of `T_SETUP_S` opens 3.5 s ahead of it), but not before the straight begins. The
/// contract names 65 m before `on`, which is under 1 s from the braking point at these speeds: no set-up
/// attack (2.5-3.5 s ahead, `T_SETUP_MIN_S`, `T_SETUP_S`) can be made from there. `OWN_BACK` overrides.
fn own_back(c: &OwnCorner) -> f64 {
    if let Ok(v) = std::env::var("OWN_BACK") {
        return v.parse().expect("OWN_BACK is a number");
    }
    let idx = OWN_CORNERS
        .iter()
        .position(|o| o.0 == c.name)
        .expect("a corner");
    let v_zone = c.at(c.zone_start).0;
    let start = (c.zone_start - 4.0 * v_zone - 40.0).max(OWN_STRAIGHT_START[idx]);
    c.on - start
}

/// A footprint: centre, unit forward, half length, half width.
struct Foot {
    c: Vec2,
    f: Vec2,
    hl: f64,
    hw: f64,
}

impl Foot {
    fn of(e: &sim_core::VehicleEntry) -> Foot {
        let st = e.vehicle.state();
        let f = (st.orientation * Vec3::X)
            .xz()
            .try_normalize()
            .unwrap_or(Vec2::X);
        let d = e.vehicle.params().dimensions;
        Foot {
            c: st.position.xz(),
            f,
            hl: d.length * 0.5,
            hw: d.width * 0.5,
        }
    }

    fn radius(&self, axis: Vec2) -> f64 {
        let r = Vec2::new(-self.f.y, self.f.x);
        self.hl * self.f.dot(axis).abs() + self.hw * r.dot(axis).abs()
    }
}

/// Whether two footprints overlap (separating axis test).
fn overlap(a: &Foot, b: &Foot) -> bool {
    let d = b.c - a.c;
    [a.f, Vec2::new(-a.f.y, a.f.x), b.f, Vec2::new(-b.f.y, b.f.x)]
        .into_iter()
        .all(|axis| a.radius(axis) + b.radius(axis) - d.dot(axis).abs() > 0.0)
}

/// How far the car's wheel contact points are beyond the track limits [m] (0 inside).
fn beyond_limits(w: &World, i: usize) -> f64 {
    let track = w.track();
    let e = &w.vehicles()[i];
    let st = e.vehicle.state();
    let params = e.vehicle.params();
    let mut worst = 0.0f64;
    for wh in sim_vehicle::WheelIndex::ALL {
        let (centre, _) = e.vehicle.wheel_world_transform(wh);
        let contact = centre - st.up() * params.tyre_radius(wh);
        let (coord, _, _) = track.world_to_track_checked(contact, Some(e.coord.s));
        if track.is_within_limits(coord) {
            continue;
        }
        // The lateral distance back to the limit, by bisection over `is_within_limits`.
        let sign = if coord.t >= 0.0 { 1.0 } else { -1.0 };
        let (mut lo, mut hi) = (0.0f64, coord.t.abs());
        for _ in 0..30 {
            let mid = 0.5 * (lo + hi);
            if track.is_within_limits(TrackCoord::new(coord.s, sign * mid)) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        worst = worst.max(coord.t.abs() - lo);
    }
    worst
}

#[derive(Clone, Debug)]
struct GRun {
    corner: &'static str,
    gap: f64,
    seed: u64,
    ownership: bool,
    /// The follower is ahead of the lead 300 m after the apex.
    ahead: bool,
    /// The run reached the point 300 m after the apex.
    ended: bool,
    /// Contact episodes (runs of consecutive ticks with overlapping bodies).
    contacts: u32,
    /// Any wheel of the car beyond the limits [m]: (follower, lead).
    beyond: (f64, f64),
    attacks: u32,
    setups: u32,
    refused: u32,
    go: u32,
    go_dive: u32,
    no_go: u32,
    give_up: u32,
    give_up_late: u32,
    aborts: u32,
    completions: u32,
    /// The smallest bumper gap [m] over the run.
    min_gap: f64,
    /// Realistic R4 Q2 step 1: ticks from 90 to the lead's braking onset with `v_free >= v`, by the
    /// limit that binds the follower: free, gap law, v_P, v_S (an anomaly latched), other.
    bind: [u32; 5],
    /// Realistic R4: closing commits and their `abort_closing_lost` aborts.
    closing: (u32, u32, u32),
    /// Inventory step 2: corner mistakes over the run (lead, follower).
    mistakes: (u32, u32),
    /// Inventory step 2: the lead's first mistake: (station, gap behind [m]) and the follower's
    /// decisions and anomaly latches over the 2 s after it.
    mis_ev: Option<(f64, f64)>,
    mis_after: std::collections::BTreeMap<String, u32>,
    /// Contract M1 follow-up: in the 4 s after the lead's first mistake, the metres the follower's
    /// target falls below its free speed, by the binding limit [free, gap law, vP, vS anomaly, other].
    mis_bind_m: [f64; 5],
    /// The bumper gap [m] 4 s after the lead's first mistake.
    mis_gap_after: Option<f64>,
    /// The kind of the lead's first mistake (0 over-slowed, 1 late braking) and the follower's
    /// anomaly onsets by reason in the 4 s after it.
    mis_kind: Option<u8>,
    mis_onsets: [u32; 4],
    /// M3b: (ticks from 90 with the loss detector on, ticks from 90).
    loss_ticks: (u32, u32),
    /// M3b: the detector came on within 4 s after the lead's first mistake.
    loss_after_mistake: bool,
    /// M3 attribution: gap-law metres after the mistake by the law's kind [normal, pair, tow,
    /// floor], and the lead-onset gap [s] at the next braking (`onset_gap`) is the outcome.
    mis_law_m: [f64; 5],
    /// The engagement's one-tick events over the whole run (commit, alongside, abort reason,
    /// completion), in order.
    events: Vec<&'static str>,

    /// The Dive plan's `m_apex` of the Position checks: (smallest, largest) over the run.
    position: (f64, f64),
    /// The predictions the Go decision used `(tick, Normal (m_meet, m_apex), Dive (m_meet, m_apex), sigma)`
    /// and its tick, at the first tick the ownership phase left Pending.
    go_pred: Option<(u64, Option<(f64, f64)>, Option<(f64, f64)>, f64)>,
    /// The normal and dive predictions at the Go decision (m_meet, m_apex, entry_in_path).
    go_full: Option<(Option<(f64, f64, bool)>, Option<(f64, f64, bool)>)>,
    /// At the Go decision: lead and follower offset from the reference line, the follower's target offset, bumper ds.
    go_lat: Option<(f64, f64, f64, f64)>,
    /// The largest braking skill the follower's dive planned at (the zone's baked limit; 0 without a dive).
    dive_scale: f64,
    /// The follower's lead-model anomaly onsets by reason (hard braking, too slow, stopped or spun, outside).
    anomalies: [u32; 4],
    /// The follower's decision and set-up decision tokens, with the ticks they held.
    why: std::collections::BTreeMap<String, u32>,
    /// Amendment 3: the bumper gap in seconds of the follower's speed at the lead's braking onset (the
    /// first tick with its brake input above `LEAD_ONSET_BRAKE` from `LEAD_ONSET_BEFORE_M` before the
    /// zone): the bucket of the run. `None` when the lead never braked there.
    onset_gap: Option<f64>,
    /// The follower's speed minus the lead's at the lead's braking onset [m/s].
    onset_closing: Option<f64>,
    /// Realistic R4: the closing at the onset at the same station: the follower's speed minus the
    /// lead's speed when the lead was where the follower is (the plain closing compares two points
    /// of an accelerating straight, about -1 m/s for equal cars).
    onset_closing_same_s: Option<f64>,
    /// G1 (the lead as the defender, counters to 50 m past the apex): concessions made, released, and
    /// follower candidates not given the corner.
    concede: u32,
    concede_released: u32,
    no_concede: u32,
    /// Position and Go refusals for an insufficient offset (the follower's counter).
    offset_insufficient: u32,
    /// Ticks the lead held a conceded obligation (any time in the run).
    conceding_ticks: u32,
    /// The lead's time to the point 300 m after the apex against the same lead alone [s] (`None` if it
    /// did not get there).
    lead_loss: Option<f64>,
}

/// The lead alone, as the run starts it: ticks to the point `end_s` (`None` if not reached in 60 s).
fn lead_solo_ticks(c: &OwnCorner, gap: f64, seed: u64, end_s: f64, cfg: SpawnCfg) -> Option<u64> {
    let mut w = own_world(true);
    w.set_dive_ownership_enabled(true);
    let par = sim_core::variants::variant_params(0);
    let len = par.dimensions.length;
    let (ml, _) = cfg_models(seed, cfg);
    let race = Rng::from_seed(0x0E20_5000 ^ seed.wrapping_mul(0x9E37_79B9));
    let s_f = warm_start(c, c.on - own_back(c), cfg);
    let (v_f, _) = c.at(s_f);
    let s_l = s_f + len + gap * v_f;
    let (v_l, t_l) = c.at(s_l);
    let v_l = (v_l - cfg.lead_dv).max(5.0);
    w.spawn_with_driver_rolling_heading(
        par,
        s_l,
        t_l,
        ml,
        sim_core::rng::driver_rng(&race, VehicleId(0)),
        v_l,
        spawn_yaw(c, s_l, cfg),
    )
    .expect("spawn");
    let mut prog = 0.0;
    let mut prev = w.vehicles()[0].coord.s;
    for tick in 0..60 * 60 {
        w.step_sim_tick();
        let s = w.vehicles()[0].coord.s;
        prog += w.track().signed_delta_s(prev, s);
        prev = s;
        if s_l + prog >= end_s {
            return Some(tick + 1);
        }
    }
    None
}

/// The lead's brake input from which it is braking.
const LEAD_ONSET_BRAKE: f64 = 0.10;
/// The lead's onset is looked for from this far before the zone's braking point [m].
const LEAD_ONSET_BEFORE_M: f64 = 120.0;
/// Upper edges of the realised-gap buckets [s]; the last bucket is open.
const GAP_BUCKETS: [f64; 4] = [0.15, 0.25, 0.35, 0.50];

/// The bucket of a realised gap (`GAP_BUCKETS.len()` is the open one; `None` has no bucket).
fn gap_bucket(g: Option<f64>) -> Option<usize> {
    g.map(|g| {
        GAP_BUCKETS
            .iter()
            .position(|&e| g < e)
            .unwrap_or(GAP_BUCKETS.len())
    })
}

fn bucket_label(b: usize) -> String {
    match b {
        0 => format!("<{:.2}", GAP_BUCKETS[0]),
        b if b == GAP_BUCKETS.len() => format!(">={:.2}", GAP_BUCKETS[b - 1]),
        b => format!("{:.2}-{:.2}", GAP_BUCKETS[b - 1], GAP_BUCKETS[b]),
    }
}

/// `scripted`: the follower never attacks (its attack options are off): it stays behind in the lead's
/// path (the G1-1 row).
fn g_run(c: &OwnCorner, gap: f64, seed: u64, ownership: bool, scripted: bool) -> GRun {
    g_run_cfg(c, gap, seed, ownership, scripted, SpawnCfg::DEFAULT)
}

fn g_run_cfg(
    c: &OwnCorner,
    gap: f64,
    seed: u64,
    ownership: bool,
    scripted: bool,
    cfg: SpawnCfg,
) -> GRun {
    let mut w = own_world(true);
    w.set_dive_ownership_enabled(ownership);
    own_spawn_cfg(&mut w, c, gap, seed, own_back(c), cfg);
    // Realistic R4: the corner mistakes the races have (both cars, by their `error_rate`).
    if cfg.aligned && own_env("OWN_R4_MISTAKES", "1") == "1" {
        w.set_corner_mistakes_enabled(true);
    }
    // Contract M1: a pressed driver's mistakes grow (`OWN_MISTAKE_PSIZE=k`, default 1, the chosen K).
    let k: f64 = own_env("OWN_MISTAKE_PSIZE", "1")
        .parse()
        .expect("OWN_MISTAKE_PSIZE");
    if k > 0.0 {
        w.set_mistake_press_size(k);
    }
    // Contract M2: a slow car ahead is not a breakdown (`OWN_M2=1`; default 1).
    if cfg.aligned && own_env("OWN_M2", "1") == "1" {
        w.set_mistake_not_breakdown(true);
    }
    // Contract M3b: the loss detector / pull-out (`OWN_M3B=0|1|2`, default 1: the detector only).
    // Late-brake LB1: `OWN_LB = 1` the hot-entry late braking (default 0, the A2 late braking).
    let lb: u8 = own_env("OWN_LB", "0").parse().expect("OWN_LB");
    if cfg.aligned && lb > 0 {
        w.set_late_brake_mode(lb);
    }
    // Contract HW1: `OWN_HW = 1` the hot entry runs wide and the follower reads it.
    if cfg.aligned && own_env("OWN_HW", "0") == "1" {
        w.set_hot_wide(true);
    }
    // Contract PL1: `OWN_PLG = 1` a flat-out kink counts as power-limited.
    if cfg.aligned && own_env("OWN_PLG", "0") == "1" {
        w.set_power_limited_by_grip(true);
    }
    // Contract WT1: `OWN_WT = 1` the wake is measured from the lead's path.
    if cfg.aligned && own_env("OWN_WT", "0") == "1" {
        w.set_wake_trail(true);
    }
    // The race's attack contracts (default 0, as before): `OWN_AAF` AA1, `OWN_AO` AO1, `OWN_AAF2`
    // AA2, `OWN_MM` MM1, `OWN_MJ` MJ1 (the `PB2_*` switches of the race runner).
    if cfg.aligned && own_env("OWN_AAF", "0") == "1" {
        w.set_abort_ahead_free(true);
    }
    if cfg.aligned && own_env("OWN_AO", "0") == "1" {
        w.set_attack_ownership(true);
    }
    if cfg.aligned && own_env("OWN_AAF2", "0") == "1" {
        w.set_abort_nose_ahead_free(true);
    }
    if cfg.aligned && own_env("OWN_MM", "0") == "1" {
        w.set_meet_margin(true);
    }
    if cfg.aligned && own_env("OWN_MJ", "0") == "1" {
        w.set_meet_jump_guard(true);
    }
    // Contract OK1: `OWN_KC = <k_b>`, the attacker's ownership prediction of the lead's braking.
    if cfg.aligned {
        if let Ok(kb) = std::env::var("OWN_KC") {
            w.set_own_lead_kb(Some(kb.parse().expect("OWN_KC")));
        }
    }
    // Contract OK2': `OWN_PSF_A = 1` (a') extrapolation, `OWN_PSF_B = 1` (b) pace 1.0.
    if cfg.aligned {
        let (a, b) = (
            own_env("OWN_PSF_A", "0") == "1",
            own_env("OWN_PSF_B", "0") == "1",
        );
        if a || b {
            w.set_own_pred_fix(a, b);
        }
    }
    // Telemetry only: `OWN_CF = 1`, the give-up counterfactual (`GCF` lines).
    if cfg.aligned && own_env("OWN_CF", "0") == "1" {
        w.set_own_cf(true);
    }
    // Go inventory (diagnosis only): `OWN_HS_W = dir` writes the lead's progress per tick,
    // `OWN_HS_R = dir` feeds it back to the follower as the hindsight of the same run.
    let hs_key = format!(
        "{}_{seed}_{gap}_{}_{}_{ownership}",
        c.name, cfg.lead_dv, cfg.faster
    );
    let hs_r = own_env("OWN_HS_R", "");
    if !hs_r.is_empty() {
        if let Ok(txt) = std::fs::read_to_string(format!("{hs_r}/{hs_key}.txt")) {
            let v: Vec<f64> = txt.lines().map(|l| l.parse().expect("hs")).collect();
            w.driver_mut_for_tests(VehicleId(1))
                .unwrap()
                .set_own_hindsight_for_tests(Some(std::sync::Arc::new(v.clone())));
            if let Ok(tv) = std::fs::read_to_string(format!("{hs_r}/{hs_key}_v.txt")) {
                let pv: Vec<(f64, f64)> = v
                    .iter()
                    .zip(tv.lines())
                    .map(|(p, l)| (*p, l.parse().expect("hs v")))
                    .collect();
                w.driver_mut_for_tests(VehicleId(1))
                    .unwrap()
                    .set_safe_hindsight_for_tests(0, std::sync::Arc::new(pv));
            }
        }
    }
    // The gap fields of `SAFE` without a hindsight run: an empty hindsight (its `truev`/`hind`
    // fields are then meaningless; the gap and ds fields are not).
    if hs_r.is_empty() && own_env("OWN_SAFE_TRACE", "") == "1" {
        w.driver_mut_for_tests(VehicleId(1))
            .unwrap()
            .set_safe_hindsight_for_tests(0, std::sync::Arc::new(Vec::new()));
    }
    // Safety bound contract C-d1/C-d2: `FOLLOW_GAP_DR = 1` (delay), `FOLLOW_GAP_GEOM = 1` (geometry).
    if cfg.aligned {
        let (dr, geom) = (
            own_env("FOLLOW_GAP_DR", "0") == "1",
            own_env("FOLLOW_GAP_GEOM", "0") == "1",
        );
        if dr || geom {
            w.set_follow_gap_fix(dr, geom);
        }
    }
    // Contract AF1: `ABORT_FEASIBLE = 1`.
    if cfg.aligned && own_env("ABORT_FEASIBLE", "0") == "1" {
        w.set_abort_feasible(true);
    }
    // Contract F2-T3': `SETUP_LEAD_RELATIVE = 1`.
    if cfg.aligned && own_env("SETUP_LEAD_RELATIVE", "0") == "1" {
        w.set_setup_lead_relative(true);
    }
    // Contract F1: `SETUP_APEX_END = 1`.
    if cfg.aligned && own_env("SETUP_APEX_END", "0") == "1" {
        w.set_setup_apex_end(true);
    }
    // Contract BP1: `BRAKE_WITH_LEAD = 1`.
    if cfg.aligned && own_env("BRAKE_WITH_LEAD", "0") == "1" {
        w.set_brake_with_lead(true);
    }
    // Contract OV1: `OVERLAP_TRACK = 1`.
    if cfg.aligned && own_env("OVERLAP_TRACK", "0") == "1" {
        w.set_overlap_track(true);
    }
    // Contract DI1-B: `OWN_DI = 1`, a dive Go takes the inside line at the window entry.
    if cfg.aligned && own_env("OWN_DI", "0") == "1" {
        w.set_dive_inside_hold(true);
    }
    let m3b: u8 = own_env("OWN_M3B", "1").parse().expect("OWN_M3B");
    if cfg.aligned && m3b > 0 {
        w.set_loss_mode(m3b);
    }
    // Contract M1: a follower placed within the pressure gap (0.6 s) has been there for a while
    // in a race, so the lead starts pressed (`OWN_PRESSURE_WARM=0` starts it at 0).
    if cfg.aligned && gap <= 0.6 && own_env("OWN_PRESSURE_WARM", "1") == "1" {
        w.driver_mut_for_tests(VehicleId(0))
            .unwrap()
            .set_pressure_level_for_tests(1.0);
    }
    // Diagnostic only (R4 Q2): the wake off (`OWN_NOWAKE=1`).
    if own_env("OWN_NOWAKE", "") == "1" {
        w.set_aero_wake_enabled(false);
    }
    if scripted {
        w.driver_mut_for_tests(VehicleId(1))
            .unwrap()
            .set_attack_options(sim_core::AttackOptions::default());
    }
    assert!(
        w.dive_limit_errors().is_empty(),
        "{:?}",
        w.dive_limit_errors()
    );
    let (lead, fol) = (VehicleId(0), VehicleId(1));
    // M3b review (2026-12-06): `OWN_END=next` runs on to 50 m past the apex of the next heavy
    // braking zone (a mistake at this corner's apex is passed at the next zone, not within 300 m).
    let end_s = if own_env("OWN_END", "") == "next" {
        let line = w.racing_line().unwrap();
        let zones = sim_driver::heavy_braking_zones(w.track(), line.speed_profile());
        let len = w.track().length();
        let ahead = |z: f64| (z - c.apex_s).rem_euclid(len);
        let d = zones
            .iter()
            .map(|z| ahead(z.apex))
            .filter(|&d| d > 30.0)
            .fold(f64::INFINITY, f64::min);
        c.apex_s + d + 50.0
    } else {
        c.apex_s + 300.0
    };
    let mut out = GRun {
        corner: c.name,
        gap,
        seed,
        ownership,
        ahead: false,
        ended: false,
        contacts: 0,
        beyond: (0.0, 0.0),
        attacks: 0,
        setups: 0,
        refused: 0,
        go: 0,
        go_dive: 0,
        no_go: 0,
        give_up: 0,
        give_up_late: 0,
        aborts: 0,
        completions: 0,
        min_gap: f64::INFINITY,
        bind: [0; 5],
        closing: (0, 0, 0),
        mistakes: (0, 0),
        mis_ev: None,
        mis_after: Default::default(),
        mis_bind_m: [0.0; 5],
        mis_gap_after: None,
        mis_kind: None,
        mis_onsets: [0; 4],
        loss_ticks: (0, 0),
        loss_after_mistake: false,
        mis_law_m: [0.0; 5],
        events: Vec::new(),

        position: (f64::INFINITY, f64::NEG_INFINITY),
        dive_scale: 0.0,
        go_pred: None,
        go_full: None,
        go_lat: None,
        anomalies: [0; 4],
        why: Default::default(),
        onset_gap: None,
        onset_closing: None,
        onset_closing_same_s: None,
        concede: 0,
        concede_released: 0,
        no_concede: 0,
        offset_insufficient: 0,
        conceding_ticks: 0,
        lead_loss: None,
    };
    let start_s = c.on - own_back(c);
    if own_env("OWN_START_DBG", "") == "1" {
        println!(
            "GSTART {} start_s {start_s:.1} apex_s {:.1} track_len {:.1}",
            c.name,
            c.apex_s,
            w.track().length()
        );
    }
    let lead_s0 = w.vehicles()[0].coord.s;
    let mut lead_ticks = None;
    let mut snap_lead = None;
    let mut prog = [0.0f64; 2];
    let mut prev = [w.vehicles()[0].coord.s, w.vehicles()[1].coord.s];
    let mut in_contact = false;
    let mut snap = None;
    // OWN_PO_TRACE: the set-up pull-out, 0.6 s from its start (start tick, min throttle, max |v r|, max |beta|, base v^2 kappa at start, max v^2 kappa_base over the window, min steer, max steer, dv to lead at start, dv at end).
    let mut po: Option<(u64, f64, f64, f64, f64, f64, f64, f64, f64)> = None;
    let mut po_prev = "";
    // OWN_APX_TRACE: at the lead's apex: (inside room [m], bumper gap [m], follower inside of the lead [m], dv, own phase).
    let mut apx: Option<(f64, f64, f64, f64, &'static str)> = None;
    let mut last_anom = 0u32;
    let len = w.vehicles()[0].vehicle.params().dimensions.length;
    let wid = w.vehicles()[0].vehicle.params().dimensions.width;
    // OWN_DIAG=1: the per-run event log for failure attribution (printed for runs with a Go or a contact).
    let diag = own_env("OWN_DIAG", "") == "1";
    let safe_trace = own_env("OWN_SAFE_TRACE", "") == "1";
    let mut s_ring: std::collections::VecDeque<String> = std::collections::VecDeque::new();
    let mut dlog: Vec<String> = Vec::new();
    let mut d_phase = String::from("-");
    let mut d_go_tick: Option<u64> = None;
    let mut d_meet: Option<f64> = None;
    let mut d_apex: Option<f64> = None;
    let mut d_lead_onset: Option<u64> = None;
    let mut d_fol_onset: Option<u64> = None;
    let mut win_enter: Option<(u64, f64, f64)> = None;
    let mut win_close: Option<(u64, f64, f64, f64)> = None;
    let mut win_done = false;
    // T3 review: the progress of both cars per tick and the Go's prediction (eval tick, dive,
    // predicted ego and lead travel at `DBG_STEPS`, the lead's brake at the Go, the follower's
    // lead model (decel, pace) at the Go) and the give-up tick.
    let mut d_hist: Vec<(f64, f64)> = Vec::new();
    let mut d_vl: Vec<f64> = Vec::new();
    let mut d_cf: [Option<u64>; 3] = [None; 3];
    let (mut d_cfm_go, mut d_cfm_gu) = ([None; 3], [None; 3]);
    let mut d_terms: Option<sim_driver::MirrorTerms> = None;
    let mut d_gopred: Option<(
        u64,
        bool,
        [f64; 5],
        [f64; 5],
        f64,
        Option<(f64, f64)>,
        [[f64; 5]; 4],
        f64,
        f64,
        f64,
    )> = None;
    let mut d_giveup: Option<u64> = None;
    let mut d_decel_on = false;
    let mut prev_t = [w.vehicles()[0].coord.t, w.vehicles()[1].coord.t];
    let mut d_ret: std::collections::BTreeMap<String, u32> = Default::default();
    let mut d_ret_last = String::new();
    let mut lead_hist: Vec<(f64, f64)> = Vec::new();
    let mut mis_tick: Option<u64> = None;
    let mut mis_onsets0 = [0u32; 4];
    let mut forced_lb = false;
    for tick in 0..60 * 60 {
        // The follower is in Pressure on the lead whenever it has no belief and the lead is ahead
        // (the view is empty for the first ticks, which drops a belief at once).
        let ahead_of = w
            .track()
            .signed_delta_s(w.vehicles()[1].coord.s, w.vehicles()[0].coord.s);
        if tick >= 5
            && ahead_of > 0.0
            && ahead_of < 100.0
            && w.driver(fol).unwrap().engagement().is_none()
        {
            w.driver_mut_for_tests(fol)
                .unwrap()
                .force_pressure_for_tests(0);
        }
        // The start-up transient of a rolling spawn latches the lead as stopped for 2 s. Cleared on
        // every tick to 30 (G2 amendment 4): cleared only at tick 30 the follower braked (0.53) on the
        // latch before it and lost 2.4 m/s, which opened every realised gap.
        // Realistic R2: to tick 60 (the stop-or-spin criterion of the spawn transient held to about tick 35).
        if cfg.aligned {
            // Realistic R3 harness: a rolling spawn starts in gear 0 at idle (no drive for about
            // 0.6 s, seen through the perception delay); the detector is suspended for 1.5 s.
            w.driver_mut_for_tests(fol)
                .unwrap()
                .suspend_anomalies_for_tests(tick < 90);
        }
        if tick <= 60 {
            w.driver_mut_for_tests(fol)
                .unwrap()
                .clear_anomalies_for_tests();
        }
        // Forced late braking (2026-12-06, user: "the cars must be close for a passing test"):
        // `OWN_FORCE_LB=1` makes the lead draw the late-braking mistake at this corner's zone entry
        // for sure (the race's own code, `force_corner_mistake_for_tests`), once.
        if own_env("OWN_FORCE_LB", "") == "1" && !forced_lb {
            let s_lead = w.vehicles()[0].coord.s;
            let d = w.track().signed_delta_s(s_lead, c.zone_start);
            if d > 0.0 && d < 150.0 {
                w.driver_mut_for_tests(lead)
                    .unwrap()
                    .force_corner_mistake_for_tests(1);
                forced_lb = true;
            }
        }
        w.step_sim_tick();
        if own_env("OWN_WHY", "") == "3" {
            let a = w.driver(fol).unwrap().predictive_status().anomalous_now;
            if a != last_anom {
                println!("GANOM {} seed {} gap {:.2} dv {} faster {} tick {tick} anomalous_now {a} by {:?} lead s {:.0} v {:.1} ego s {:.0} v {:.1}", c.name, seed, gap, cfg.lead_dv, cfg.faster, w.driver(fol).unwrap().predictive_status().latched_by_reason, w.vehicles()[0].coord.s, w.vehicles()[0].vehicle.state().forward_speed(), w.vehicles()[1].coord.s, w.vehicles()[1].vehicle.state().forward_speed());
                last_anom = a;
            }
        }
        for i in 0..2 {
            let s = w.vehicles()[i].coord.s;
            prog[i] += w.track().signed_delta_s(prev[i], s);
            prev[i] = s;
        }
        if lead_ticks.is_none() && lead_s0 + prog[0] >= end_s {
            lead_ticks = Some(tick + 1);
        }
        if w.driver(lead).unwrap().engagement_status().conceding {
            out.conceding_ticks += 1;
        }
        let touching = overlap(&Foot::of(&w.vehicles()[0]), &Foot::of(&w.vehicles()[1]));
        // OK3 observation: the follower's safety bound over the 2 s before each contact onset.
        if safe_trace {
            let (a, b) = (&w.vehicles()[0], &w.vehicles()[1]);
            let df = w.driver(fol).unwrap();
            let (vfree, vgap) = df.gap_speeds();
            let (vs, car) = df.safe_bound();
            let st = df.engagement_status();
            // True geometry for the gap decomposition (diagnosis only).
            let heading = |s_: f64| {
                let f = w.track().frame_at(w.track().wrap_s(s_));
                (-f.tangent.z).atan2(f.tangent.x)
            };
            let yaw_rel = |e: &sim_core::VehicleEntry| {
                let d = e.vehicle.state().yaw() - heading(e.coord.s);
                d.sin().atan2(d.cos())
            };
            let ds_true = w.track().signed_delta_s(b.coord.s, a.coord.s);
            let s_mid = b.coord.s + 0.5 * ds_true;
            let dth = heading(s_mid + 1.0) - heading(s_mid - 1.0);
            let kappa = dth.sin().atan2(dth.cos()) / 2.0;
            let t_mid = 0.5 * (a.coord.t + b.coord.t);
            let proj = |e: &sim_core::VehicleEntry| {
                let dims = e.vehicle.params().dimensions;
                let y = yaw_rel(e);
                0.5 * dims.length * y.cos().abs() + 0.5 * dims.width * y.sin().abs()
            };
            let hl_ego = 0.5 * b.vehicle.params().dimensions.length;
            let g_true_s = ds_true - hl_ego - proj(a);
            let g_curv = ds_true * (1.0 - kappa * t_mid) - proj(b) - proj(a);
            let geo = format!("{g_true_s:.3}/{g_curv:.3}/{kappa:.5}/{t_mid:.2}");
            let sd = df.safe_diag_for_tests().map_or("-".to_owned(), |x| {
                format!(
                    "{:.2}/{:.2}/{:.2}/{:.2}/{:.2}/{:.2}/{:.2}/{}/{:.3}/{:.3}/{:.3}/{:.3}/{:.3}",
                    x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7], x[8], x[9], x[10], x[11], x[12]
                )
            });
            s_ring.push_back(format!(
                "SAFE {} seed {seed} gap {gap:.2} dv {} faster {} t{tick} rel {:.0} ds {:.2} dt {:+.2} vf {:.2} vl {:.2} bf {:.2} vsafe {vs:.2} vh {:.2} car {} vfree {vfree:.2} vgap {vgap:.2} sd {sd} geo {geo} ph {} dec {}",
                c.name, cfg.lead_dv, cfg.faster, w.track().signed_delta_s(c.apex_s, a.coord.s),
                w.track().signed_delta_s(b.coord.s, a.coord.s), b.coord.t - a.coord.t,
                b.vehicle.state().forward_speed(), a.vehicle.state().forward_speed(), df.last_input().brake, df.hard_bound_for_tests(),
                car.map_or(-1, |c| c as i64), st.own_phase.map_or("-", |p| p.label()), st.decision));
            if s_ring.len() > 120 {
                s_ring.pop_front();
            }
            if touching && !in_contact {
                for l in s_ring.drain(..) {
                    println!("{l}");
                }
                println!(
                    "SAFE_CONTACT {} seed {seed} gap {gap:.2} dv {} faster {} t{tick}",
                    c.name, cfg.lead_dv, cfg.faster
                );
            }
        }
        if touching && !in_contact {
            out.contacts += 1;
        }
        if diag {
            let (a, b) = (&w.vehicles()[0], &w.vehicles()[1]);
            let st = w.driver(fol).unwrap().engagement_status();
            let ph = st.own_phase.map_or("-", |p| p.label()).to_string();
            d_hist.push((prog[0], prog[1]));
            d_vl.push(a.vehicle.state().forward_speed());
            let d = w.track().signed_delta_s(b.coord.s, a.coord.s);
            let lat = (a.coord.t - b.coord.t).abs();
            let rel = w.track().signed_delta_s(c.apex_s, a.coord.s);
            let pr = |o: Option<sim_driver::OwnTelemetry>| {
                let f = |x: Option<sim_driver::Ownership>| {
                    x.map(|x| (x.m_meet as f32, x.m_apex as f32, x.entry_in_path))
                };
                o.map(|o| {
                    format!(
                        "eval@{} N {:?} D {:?} full {:?}",
                        o.tick,
                        f(o.normal),
                        f(o.dive),
                        f(o.full)
                    )
                })
                .unwrap_or_else(|| "none".into())
            };
            // E7: the lead's deceleration onset (accel over 0.1 s < -5 m/s^2) before the apex, with the speeds.
            if !d_decel_on
                && rel < 0.0
                && rel > -(c.apex_s - c.zone_start) - LEAD_ONSET_BEFORE_M
                && d_vl.len() > 6
                && (d_vl[d_vl.len() - 1] - d_vl[d_vl.len() - 7]) / 0.1 < -5.0
            {
                d_decel_on = true;
                dlog.push(format!("  t{tick} LEAD_DECEL_ON lead_rel_apex {rel:.0} bumper {:.2} v_l {:.2} v_f {:.2} lat {lat:.2}",
                    d - len, a.vehicle.state().forward_speed(), b.vehicle.state().forward_speed()));
            }
            // BP1 P0 telemetry: the follower's own brake onset, and the lead-speed estimate against the
            // truth while the decision is pending (every 3rd tick, window open only).
            if d_fol_onset.is_none()
                && rel > -(c.apex_s - c.zone_start) - LEAD_ONSET_BEFORE_M
                && w.driver(fol).unwrap().last_input().brake > LEAD_ONSET_BRAKE
            {
                d_fol_onset = Some(tick);
                dlog.push(format!("  t{tick} FOL_BRAKE_ON lead_rel_apex {rel:.0} bumper {:.2} v_l {:.2} v_f {:.2}",
                    d - len, a.vehicle.state().forward_speed(), b.vehicle.state().forward_speed()));
            }
            {
                let bw = w.driver(fol).unwrap().bwl_for_tests();
                if ph == "pending" && bw[2] > 0.5 && tick % 3 == 0 {
                    dlog.push(format!(
                        "  t{tick} BWL vhat {:.2} v_l {:.2} v_f {:.2} cap {:.2} bumper {:.2}",
                        bw[0],
                        a.vehicle.state().forward_speed(),
                        b.vehicle.state().forward_speed(),
                        bw[1],
                        d - len
                    ));
                }
            }
            if d_lead_onset.is_none()
                && rel > -(c.apex_s - c.zone_start) - LEAD_ONSET_BEFORE_M
                && rel < 0.0
                && w.driver(lead).unwrap().last_input().brake > LEAD_ONSET_BRAKE
            {
                d_lead_onset = Some(tick);
                dlog.push(format!(
                    "  t{tick} LEAD_BRAKE_ON lead_rel_apex {rel:.0} ds {:.1} M {:+.2}",
                    d - len,
                    own_m(&w)
                ));
            }
            if d_go_tick.is_some()
                && (d_giveup.is_none() || ph == "gave_up" && d_phase != "gave_up")
            {
                for (i, f) in st.own_cf_lost.iter().enumerate() {
                    if *f && d_cf[i].is_none() {
                        d_cf[i] = Some(tick);
                    }
                }
            }
            if ph != d_phase {
                if ph.starts_with("go") && d_go_tick.is_none() {
                    d_go_tick = Some(tick);
                    d_cfm_go = st.own_cf_m;
                    let dive = ph == "go_dive";
                    d_gopred = st.ownership.and_then(|o| {
                        let p = if dive { o.dive } else { o.normal }?;
                        d_terms = Some(p.dbg.terms);
                        Some((
                            o.tick,
                            dive,
                            p.dbg.xe_k,
                            p.dbg.xo_k,
                            w.driver(lead).unwrap().last_input().brake,
                            w.driver(fol).unwrap().lead_model_decel_pace_for_tests(0),
                            p.dbg.xo_fix,
                            p.dbg.ext_dds,
                            p.dbg.ds_raw,
                            w.track()
                                .signed_delta_s(w.vehicles()[1].coord.s, w.vehicles()[0].coord.s),
                        ))
                    });
                }
                if ph == "gave_up" && d_giveup.is_none() {
                    d_giveup = Some(tick);
                    d_cfm_gu = st.own_cf_gu;
                }
                dlog.push(format!(
                    "  t{tick} PHASE {d_phase}->{ph} lead_rel_apex {rel:.0} bumper {:.1} lat {lat:.1} M {:+.2} v_l {:.1} v_f {:.1} brake_l {:.2} brake_f {:.2} dec {} a_l {:.2} af {:.2} vtgt {:.2} pred {}",
                    d - len, own_m(&w), a.vehicle.state().forward_speed(), b.vehicle.state().forward_speed(),
                    w.driver(lead).unwrap().last_input().brake, w.driver(fol).unwrap().last_input().brake,
                    st.decision,
                    if d_vl.len() > 6 { (d_vl[d_vl.len() - 1] - d_vl[d_vl.len() - 7]) / 0.1 } else { f64::NAN },
                    w.driver(fol).unwrap().af_cap_for_tests(),
                    w.driver(fol).unwrap().gap_speeds().1.min(w.driver(fol).unwrap().gap_speeds().0),
                    pr(st.ownership)
                ));
                d_phase = ph;
            }
            if d_go_tick.is_some() && d_meet.is_none() && d.abs() < len + 3.0 && lat < wid + 0.6 {
                d_meet = Some(own_m(&w));
                dlog.push(format!(
                    "  t{tick} MEET_REALISED lead_rel_apex {rel:.0} M {:+.2} lat {lat:.1}",
                    own_m(&w)
                ));
            }
            if d_go_tick.is_some()
                && d_apex.is_none()
                && w.track().signed_delta_s(c.apex_s, a.coord.s.max(b.coord.s)) >= 0.0
            {
                d_apex = Some(own_m(&w));
                dlog.push(format!(
                    "  t{tick} APEX_REALISED M {:+.2} t_l {:+.1} t_f {:+.1}",
                    own_m(&w),
                    a.coord.t,
                    b.coord.t
                ));
            }
            if st.decision == "abort_wait_return" {
                let k = format!("{} (ds {:.0})", st.return_decision, (d / 2.0).round() * 2.0);
                *d_ret.entry(st.return_decision.to_string()).or_insert(0) += 1;
                if st.return_decision != d_ret_last {
                    dlog.push(format!(
                        "  t{tick} RETURN {k} lead_rel_apex {rel:.0} lat {lat:.1}"
                    ));
                    d_ret_last = st.return_decision.to_string();
                }
            }
            if touching && !in_contact {
                let dt_l = (a.coord.t - prev_t[0]) * 60.0;
                let dt_f = (b.coord.t - prev_t[1]) * 60.0;
                // Who closes: the lateral closing speed of each car toward the other [m/s].
                let sgn = (b.coord.t - a.coord.t).signum();
                dlog.push(format!(
                    "  t{tick} CONTACT lead_rel_apex {rel:.0} ds {d:.1} t_l {:+.2} t_f {:+.2} closing_l {:+.2} closing_f {:+.2} v_l {:.1} v_f {:.1} brake_l {:.2} brake_f {:.2} fol {}/{} target {:?} lead_conceding {}",
                    a.coord.t, b.coord.t, dt_l * sgn, -dt_f * sgn, a.vehicle.state().forward_speed(), b.vehicle.state().forward_speed(),
                    w.driver(lead).unwrap().last_input().brake, w.driver(fol).unwrap().last_input().brake,
                    st.decision, ph_label(&st), st.target_offset, w.driver(lead).unwrap().engagement_status().conceding
                ));
            }
            prev_t = [a.coord.t, b.coord.t];
        }
        in_contact = touching;
        {
            let st = w.driver(fol).unwrap().engagement_status();
            out.dive_scale = out.dive_scale.max(st.dive_brake_scale.unwrap_or(0.0));
            // Only this corner's decision (to 50 m past its apex, where the counters are taken).
            if snap.is_none()
                && out.go_pred.is_none()
                && st
                    .own_phase
                    .is_some_and(|p| !matches!(p.label(), "off" | "pending"))
            {
                if let Some(o) = st.ownership {
                    let f = |x: Option<sim_driver::Ownership>| x.map(|x| (x.m_meet, x.m_apex));
                    let sg = o.dive.or(o.normal).map_or(f64::NAN, |x| x.sigma);
                    out.go_pred = Some((o.tick, f(o.normal), f(o.dive), sg));
                    let g = |x: Option<sim_driver::Ownership>| {
                        x.map(|x| (x.m_meet, x.m_apex, x.entry_in_path))
                    };
                    out.go_full = Some((g(o.normal), g(o.dive)));
                    let (ea, eb) = (
                        &w.vehicles()[lead.0 as usize],
                        &w.vehicles()[fol.0 as usize],
                    );
                    let tr = w.racing_line().unwrap().trajectory();
                    out.go_lat = Some((
                        ea.coord.t - tr.t_at(ea.coord.s),
                        eb.coord.t - tr.t_at(eb.coord.s),
                        st.target_offset.unwrap_or(f64::NAN),
                        w.track().signed_delta_s(eb.coord.s, ea.coord.s),
                    ));
                }
            }
            if let Some((_, a)) = st.own_position {
                out.position = (out.position.0.min(a), out.position.1.max(a));
            }
            *out.why
                .entry(format!(
                    "{}/{}/{}",
                    st.decision,
                    st.setup_decision,
                    st.own_phase.map_or("-", |p| p.label())
                ))
                .or_insert(0) += 1;
            // D3 telemetry (`OWN_WIN=1`): the set-up window `d_start in [2.5 v, 3.5 v]` of this corner.
            if own_env("OWN_WIN", "") == "1" {
                let (ea, eb) = (&w.vehicles()[0], &w.vehicles()[1]);
                let v = eb.vehicle.state().forward_speed();
                let d_start = w.track().signed_delta_s(eb.coord.s, c.zone_start);
                let bump = w.track().signed_delta_s(eb.coord.s, ea.coord.s) - len;
                if d_start > 0.0 && d_start <= 3.5 * v && win_enter.is_none() {
                    win_enter = Some((tick, v, bump));
                }
                if win_enter.is_some() && win_close.is_none() && bump <= 21.0 {
                    win_close = Some((tick, v, bump, d_start / v.max(1.0)));
                }
                if win_enter.is_some() && !win_done && d_start < 2.5 * v {
                    win_done = true;
                    println!("RWIN {} gap {:.2} dv {} faster {} seed {} enter {:?} ds_le21 {:?} at_close_bumper {:.1} v_close {:.1} setup_dec {}",
                        c.name, gap, cfg.lead_dv, cfg.faster, seed, win_enter, win_close, bump, v, st.setup_decision);
                }
            }
            if own_env("OWN_WHY", "") == "2"
                && (st.decision.starts_with("abort_") && st.decision != "abort_wait_return"
                    || st.decision.starts_with("setup_")
                    || st.decision.starts_with("attack_comm"))
            {
                println!(
                    "GEVT {} seed {} gap {:.2} tick {tick} {} ego s {:.1} v {:.1} lead s {:.1} v {:.1} zone {:.0} apex {:.0} own {:?}",
                    c.name, seed, gap, st.decision, w.vehicles()[1].coord.s, w.vehicles()[1].vehicle.state().forward_speed(),
                    w.vehicles()[0].coord.s, w.vehicles()[0].vehicle.state().forward_speed(), c.zone_start, c.apex_s,
                    st.own_phase
                );
            }
        }
        let key = own_env("OWN_TRACE2", "");
        let key_hit = if cfg == SpawnCfg::DEFAULT {
            key == format!("{seed}:{gap}:{ownership}")
        } else {
            key == format!("{seed}:{gap}:{ownership}:{}:{}", cfg.lead_dv, cfg.faster)
        };
        if key_hit
            && tick % 6 == 0
            && (w.vehicles()[1].coord.s > c.zone_start - 260.0
                || own_env("OWN_TRACE_ALL", "") == "1")
        {
            let st = w.driver(fol).unwrap().engagement_status();
            let (a, b) = (&w.vehicles()[0], &w.vehicles()[1]);
            let dd = w.track().signed_delta_s(b.coord.s, a.coord.s);
            println!(
                "GTRACE {tick} L s {:.0} v {:.1} t {:+.1} F s {:.0} v {:.1} t {:+.1} ds {dd:.1} M {:+.1} thr_f {:.2} brake_f {:.2} brake_l {:.2} thr_l {:.2} {}/{}/{} dive {:?} off {:?} pos {:?} pred normal {:?} dive {:?} free_gap {:?} safe {:?} vt {:.1} sbd {:?} vperc {:.1} ph {:?} mp {} Lvt {:.1} Lgap {:?} Lsafe {:?} dp {:?}",
                a.coord.s, a.vehicle.state().forward_speed(), a.coord.t, b.coord.s, b.vehicle.state().forward_speed(), b.coord.t, own_m(&w),
                w.driver(fol).unwrap().last_input().throttle, w.driver(fol).unwrap().last_input().brake, w.driver(lead).unwrap().last_input().brake, w.driver(lead).unwrap().last_input().throttle,
                st.decision, st.setup_decision, st.own_phase.map_or("-", |p| p.label()), st.dive_brake_scale, st.target_offset.map(|x| (x * 10.0).round() / 10.0),
                st.own_position.map(|p| (p.0 as f32, p.1 as f32)),
                st.ownership.and_then(|o| o.normal).map(|o| (o.m_meet as f32, o.m_apex as f32)),
                st.ownership.and_then(|o| o.dive).map(|o| (o.m_meet as f32, o.m_apex as f32)),
                { let g = w.driver(fol).unwrap().gap_speeds(); ((g.0 * 10.0).round() / 10.0, (g.1 * 10.0).round() / 10.0) },
                { let b = w.driver(fol).unwrap().safe_bound(); ((b.0 * 10.0).round() / 10.0, b.1) },
                w.driver(fol).unwrap().plan().v_target,
                w.driver(fol).unwrap().plan().safe_brake_decel.map(|x| (x * 10.0).round() / 10.0),
                w.driver(fol).unwrap().perceived().speed,
                st.belief.map(|b| b.phase), st.counters.mirror_pair_ticks,
                w.driver(lead).unwrap().plan().v_target, w.driver(lead).unwrap().gap_speeds(), w.driver(lead).unwrap().safe_bound(),
                w.driver(fol).unwrap().lead_model_decel_pace_for_tests(0).map(|(d, p)| ((d * 100.0).round() / 100.0, (p * 1000.0).round() / 1000.0)),
            );
        }
        // Read-only (T3 give-up diagnosis): every tick of the keyed run near the zone, the meet
        // search telemetry of both plans and the cars' actual lateral positions.
        if key_hit
            && own_env("OWN_MEET_DBG", "") == "1"
            && w.vehicles()[1].coord.s > c.zone_start - 150.0
            && w.vehicles()[1].coord.s < c.apex_s
        {
            let st = w.driver(fol).unwrap().engagement_status();
            let (a, b) = (&w.vehicles()[0], &w.vehicles()[1]);
            let f = |o: Option<sim_driver::Ownership>| {
                o.map_or("x".to_owned(), |o| {
                let d = o.dbg;
                format!("m {:.2} {:.2} in {} ke {} km {} ka {} sep {:.2} reach {:.2} xe {:.1} xo {:.1} te {:+.2} to {:+.2} cl {}",
                    o.m_meet, o.m_apex, o.entry_in_path, d.k_entry, d.k_meet, d.k_apex, d.sep, d.reach, d.x_ego, d.x_opp, d.t_e, d.t_o, d.clamped)
            })
            };
            // Contract DI1-B row 6: the follower's path offset, the clamp and the curvature terms.
            let df = w.driver(fol).unwrap();
            let traj = w.racing_line_of(fol).unwrap().trajectory();
            let fs = b.coord.s;
            let (dt, kp) = df.plan().offset.map_or((0.0, traj.curvature_at(fs)), |po| {
                (
                    po.lateral.dt(w.track(), fs),
                    po.lateral.kappa_path(w.track(), traj, fs),
                )
            });
            println!("GKAP {tick} dt {dt:+.2} kref {:.5} kdt {:+.4} kpath {:.5} tpath {:+.2} ttarget {:+.2} vt {:.2} v {:.2} steer {:+.4}",
                traj.curvature_at(fs), traj.curvature_at(fs) * dt, kp, traj.t_at(fs) + dt, df.plan().t_target,
                df.plan().v_target, b.vehicle.state().forward_speed(), df.last_input().steer);
            println!(
                "GMEET {tick} Lt {:+.2} Ft {:+.2} ds {:.1} ph {} dec {} | N {} | D {}",
                a.coord.t,
                b.coord.t,
                w.track().signed_delta_s(b.coord.s, a.coord.s),
                st.own_phase.map_or("-", |p| p.label()),
                st.decision,
                f(st.ownership.and_then(|o| o.normal)),
                f(st.ownership.and_then(|o| o.dive))
            );
        }
        if own_env("OWN_STR_TRACE", "") == "1"
            && out.onset_gap.is_none()
            && seed < 3
            && (gap - 0.1).abs() < 1e-9
            && cfg.lead_dv == 0.0
            && !cfg.faster
            && tick % 15 == 0
        {
            let (a, b) = (&w.vehicles()[0], &w.vehicles()[1]);
            let df = w.driver(fol).unwrap();
            let dl = w.driver(lead).unwrap();
            let g = w.track().signed_delta_s(b.coord.s, a.coord.s)
                - sim_core::variants::variant_params(0).dimensions.length;
            let (vl, vf) = (
                a.vehicle.state().forward_speed(),
                b.vehicle.state().forward_speed(),
            );
            println!("STR {} seed {seed} t {:.2} s_f {:.0} gap {g:.1} m v_l {vl:.2} v_f {vf:.2} thr_l {:.2} thr_f {:.2} brk_f {:.2} vt_f {:.2} free/gap {:.2?} vS {:.2} cd {:.3} dt {:.2} parts {:.1?} dec {} tgt {:?}",
                c.name, tick as f64 / 60.0, b.coord.s, dl.last_input().throttle, df.last_input().throttle, df.last_input().brake,
                df.plan().v_target, df.gap_speeds(), df.safe_bound().0, w.aero_wake(fol).map_or(f64::NAN, |x| x.cd_mult), (a.coord.t - b.coord.t).abs(),
                df.free_parts(), df.engagement_status().decision, df.engagement_status().target_offset.map(|x| (x * 10.0).round() / 10.0));
            {
                let tr = w.racing_line().unwrap().trajectory();
                println!(
                    "STRT {} seed {seed} t {:.2} su {} dref {:.2} off_l {:.2} off_f {:.2}",
                    c.name,
                    tick as f64 / 60.0,
                    df.engagement_status().setup_decision,
                    (tr.t_at(a.coord.s) - tr.t_at(b.coord.s)).abs(),
                    a.coord.t - tr.t_at(a.coord.s),
                    b.coord.t - tr.t_at(b.coord.s)
                );
            }
        }
        if tick >= 90 && out.onset_gap.is_none() {
            let d = w.driver(fol).unwrap();
            let vt = d.plan().v_target;
            let (vf, vg) = d.gap_speeds();
            let (vs, _) = d.safe_bound();
            let v = w.vehicles()[1].vehicle.state().forward_speed();
            if vf >= v {
                let k = if vt >= vf - 0.05 {
                    0
                } else if vg <= vt + 0.05 && vg <= vs {
                    1
                } else if vs <= vt + 0.05 {
                    if d.predictive_status().anomalous_now != 0 {
                        3
                    } else {
                        2
                    }
                } else {
                    4
                };
                out.bind[k] += 1;
            }
        }
        lead_hist.push((
            w.vehicles()[0].coord.s,
            w.vehicles()[0].vehicle.state().forward_speed(),
        ));
        if tick >= 90 {
            let on = w.driver(fol).unwrap().lead_losing_for_tests();
            out.loss_ticks.1 += 1;
            out.loss_ticks.0 += u32::from(on);
            if on && mis_tick.is_some_and(|t0| tick < t0 + 240) {
                out.loss_after_mistake = true;
            }
        }

        if apx.is_none()
            && w.track()
                .signed_delta_s(c.apex_s, w.vehicles()[lead.0 as usize].coord.s)
                >= 0.0
            && w.track()
                .signed_delta_s(c.apex_s, w.vehicles()[lead.0 as usize].coord.s)
                < 30.0
            && own_env("OWN_APX_TRACE", "") == "1"
        {
            let (el, ef) = (
                &w.vehicles()[lead.0 as usize],
                &w.vehicles()[fol.0 as usize],
            );
            let (r, l) = w.racing_line().unwrap().corridor().limit_bounds(el.coord.s);
            let room = if c.sign > 0.0 {
                l - el.coord.t
            } else {
                el.coord.t - r
            } - 1.0;
            let g = w.track().signed_delta_s(ef.coord.s, el.coord.s) - len;
            let inside = c.sign * (ef.coord.t - el.coord.t);
            let dv = ef.vehicle.state().forward_speed() - el.vehicle.state().forward_speed();
            let ph = w
                .driver(fol)
                .unwrap()
                .engagement_status()
                .own_phase
                .map_or("-", |p| p.label());
            apx = Some((room, g, inside, dv, ph));
        }
        if own_env("OWN_PO_TRACE", "") == "1" {
            let dec = w.driver(fol).unwrap().engagement_status().decision;
            let e = &w.vehicles()[fol.0 as usize];
            let st = e.vehicle.state();
            let v = st.forward_speed();
            let r = st.angular_velocity.y;
            let loc = st.orientation.inverse().rotate_vec3(st.velocity);
            let beta = loc.z.atan2(loc.x.max(0.1));
            let thr = w.driver(fol).unwrap().last_input().throttle;
            let steer = w.driver(fol).unwrap().last_input().steer;
            let kb = w
                .racing_line()
                .unwrap()
                .trajectory()
                .curvature_at(e.coord.s)
                * v
                * v;
            let dv = st.forward_speed()
                - w.vehicles()[lead.0 as usize]
                    .vehicle
                    .state()
                    .forward_speed();
            if dec == "setup_committed" && po_prev != "setup_committed" && snap.is_none() {
                po = Some((tick, 1.0, 0.0, 0.0, kb, kb.abs(), steer, steer, dv));
            }
            po_prev = dec;
            if let Some(p) = po.as_mut() {
                let k = tick - p.0;
                if k <= 36 {
                    p.1 = p.1.min(thr);
                    p.2 = p.2.max((v * r).abs());
                    p.3 = p.3.max(beta.abs());
                    p.5 = p.5.max(kb.abs());
                    p.6 = p.6.min(steer);
                    p.7 = p.7.max(steer);
                }
                if k == 36 {
                    println!("POX {} gap {:.1} seed {seed} faster {} t0 {} min_thr {:.2} max_vr {:.1} max_beta {:.3} kb0 {:+.1} kbmax {:.1} steer {:+.3}..{:+.3} dv0 {:+.2} dv36 {:+.2} s36 {:.0}",
                        c.name, gap, cfg.faster, p.0, p.1, p.2, p.3, p.4, p.5, p.6, p.7, p.8, dv, e.coord.s);
                    po = None;
                }
            }
        }
        {
            let dec = w.driver(fol).unwrap().engagement_status().decision;
            if matches!(
                dec,
                "attack_committed"
                    | "loss_committed"
                    | "setup_committed"
                    | "alongside_entered"
                    | "abort_anomalous"
                    | "abort_ownership"
                    | "abort_turn_in"
                    | "abort_conflict"
                    | "pass_completed"
            ) && out.events.last() != Some(&dec)
            {
                out.events.push(dec);
            }
        }
        if out.mis_ev.is_none() && w.driver(lead).unwrap().corner_mistakes() > 0 {
            let gap_m = w
                .track()
                .signed_delta_s(w.vehicles()[1].coord.s, w.vehicles()[0].coord.s)
                - len;
            out.mis_ev = Some((w.vehicles()[0].coord.s, gap_m));
            out.mis_kind = w.driver(lead).unwrap().corner_mistake_kind().map(|m| m.0);
            mis_onsets0 = w.driver(fol).unwrap().predictive_status().onsets_by_reason;
            mis_tick = Some(tick);
        }
        if let Some(t0) = mis_tick {
            if tick < t0 + 240 {
                let d = w.driver(fol).unwrap();
                let st = d.engagement_status();
                let an = d.predictive_status().latched_by_reason;
                let key = format!(
                    "{} setup {} anom{:?} mode {:?}",
                    st.decision,
                    st.setup_decision,
                    an,
                    d.intent().mode
                );
                *out.mis_after.entry(key).or_default() += 1;
            }
            if tick < t0 + 240 {
                let d = w.driver(fol).unwrap();
                let vt = d.plan().v_target;
                let (vf, vg) = d.gap_speeds();
                let (vs, _) = d.safe_bound();
                let k = if vt >= vf - 0.05 {
                    0
                } else if vg <= vt + 0.05 && vg <= vs {
                    1
                } else if vs <= vt + 0.05 {
                    if d.predictive_status().anomalous_now != 0 {
                        3
                    } else {
                        2
                    }
                } else {
                    4
                };
                out.mis_bind_m[k] += (vf - vt).max(0.0) / 60.0;
                if k == 1 {
                    out.mis_law_m[d.gap_law_for_tests().1 as usize] += (vf - vt).max(0.0) / 60.0;
                }
            }
            if tick == t0 + 240 {
                let o = w.driver(fol).unwrap().predictive_status().onsets_by_reason;
                for r in 0..4 {
                    out.mis_onsets[r] = o[r] - mis_onsets0[r];
                }
                out.mis_gap_after = Some(
                    w.track()
                        .signed_delta_s(w.vehicles()[1].coord.s, w.vehicles()[0].coord.s)
                        - len,
                );
            }
        }
        if out.onset_gap.is_none()
            && tick >= 30
            && w.vehicles()[0].coord.s > c.zone_start - LEAD_ONSET_BEFORE_M
            && w.vehicles()[0].coord.s < c.apex_s
            && w.driver(lead).unwrap().last_input().brake > LEAD_ONSET_BRAKE
        {
            let bumper = w
                .track()
                .signed_delta_s(w.vehicles()[1].coord.s, w.vehicles()[0].coord.s)
                - len;
            out.onset_gap = Some(bumper / w.vehicles()[1].vehicle.state().forward_speed().max(1.0));
            out.onset_closing = Some(
                w.vehicles()[1].vehicle.state().forward_speed()
                    - w.vehicles()[0].vehicle.state().forward_speed(),
            );
            let s_f = w.vehicles()[1].coord.s;
            out.onset_closing_same_s = lead_hist
                .iter()
                .rev()
                .find(|h| h.0 <= s_f)
                .map(|h| w.vehicles()[1].vehicle.state().forward_speed() - h.1);
        }
        out.beyond.0 = out.beyond.0.max(beyond_limits(&w, 1));
        let bl0 = beyond_limits(&w, 0);
        if own_env("OWN_HW_TRACE", "") == "3" {
            let d0 = w.driver(VehicleId(0)).unwrap();
            if d0.hot_wide_offset() != 0.0 || d0.corner_mistake_kind().is_some_and(|k| k.0 == 1) {
                println!(
                    "HW3 {} seed {seed} s {:.0} wide {:+.2} mk {:?}",
                    c.name,
                    w.vehicles()[0].coord.s,
                    d0.hot_wide_offset(),
                    d0.corner_mistake_kind()
                );
            }
        }
        if own_env("OWN_HW_TRACE", "") == "2"
            && seed == 1
            && c.name == "hairpin"
            && (gap - 0.8).abs() < 1e-9
            && cfg.lead_dv == 0.0
            && !cfg.faster
        {
            let e0 = &w.vehicles()[0];
            let rel = w.track().signed_delta_s(c.apex_s, e0.coord.s);
            if rel > -120.0 && rel < 90.0 && tick % 6 == 0 {
                let line = w.racing_line().unwrap();
                println!("HWT rel {rel:+.0} t {:+.2} line {:+.2} v {:.1} prof {:.1} wide {:+.2} mk {:?} bl {bl0:.2} brk {:.2} thr {:.2} steer {:+.2}",
                    e0.coord.t, line.trajectory().t_at(e0.coord.s), e0.vehicle.state().forward_speed(), line.speed_profile().v_at(e0.coord.s),
                    w.driver(VehicleId(0)).unwrap().hot_wide_offset(), w.driver(VehicleId(0)).unwrap().corner_mistake_kind(),
                    w.driver(VehicleId(0)).unwrap().last_input().brake, w.driver(VehicleId(0)).unwrap().last_input().throttle, w.driver(VehicleId(0)).unwrap().last_input().steer);
            }
        }
        if bl0 > 1.0 && out.beyond.1 <= 1.0 && own_env("OWN_HW_TRACE", "") == "1" {
            let e0 = &w.vehicles()[0];
            println!("HWX {} gap {:.2} seed {seed} lead beyond 1 m at s {:.0} t {:+.2} v {:.1} wide {:+.2} mistake {:?}",
                c.name, gap, e0.coord.s, e0.coord.t, e0.vehicle.state().forward_speed(),
                w.driver(VehicleId(0)).unwrap().hot_wide_offset(), w.driver(VehicleId(0)).unwrap().corner_mistake_kind());
        }
        out.beyond.1 = out.beyond.1.max(bl0);
        let d = w
            .track()
            .signed_delta_s(w.vehicles()[0].coord.s, w.vehicles()[1].coord.s);
        out.min_gap = out.min_gap.min(d.abs() - len);
        if snap.is_none() && prog[0].max(prog[1]) + start_s >= c.apex_s + 50.0 {
            snap = Some(w.driver(fol).unwrap().engagement_status().counters);
            snap_lead = Some(w.driver(lead).unwrap().engagement_status().counters);
        }
        if prog[0].max(prog[1]) + start_s >= end_s {
            out.ended = true;
            out.ahead = d > 0.0;
            break;
        }
    }
    if let Some(a) = apx {
        println!("APX {} gap {:.1} seed {seed} faster {} room {:.2} bumper {:.1} inside {:+.2} dv {:+.2} phase {} ahead {} contacts {}",
            c.name, gap, cfg.faster, a.0, a.1, a.2, a.3, a.4, out.ahead, out.contacts);
    }
    let hs_w = own_env("OWN_HS_W", "");
    if !hs_w.is_empty() && diag {
        let txt: String = d_hist
            .iter()
            .map(|h| {
                format!(
                    "{}
",
                    h.0
                )
            })
            .collect();
        std::fs::write(format!("{hs_w}/{hs_key}.txt"), txt).expect("hs write");
        let txt: String = d_vl.iter().map(|v| format!("{v}\n")).collect();
        std::fs::write(format!("{hs_w}/{hs_key}_v.txt"), txt).expect("hs write");
    }
    if let Some((te, dive, xe, xo, brake_l, model, xo_fix, ext_dds, ds_raw, ds_true)) = d_gopred {
        // Actual travel from the evaluation tick, step `k` = 6 ticks (`hist[tick]` is after the tick).
        let base = d_hist.get(te as usize).copied();
        let mut line = format!("GOPRED {} seed {} gap {:.2} eval {te} go {:?} giveup {:?} dive {dive} brake_l {brake_l:.2} model {model:?} pos0 {:.3} {:.3} |",
            c.name, seed, gap, d_go_tick, d_giveup, ds_raw - ds_true, ds_raw + ext_dds - ds_true);
        for (j, &k) in sim_driver::DBG_STEPS.iter().enumerate() {
            let tk = te as usize + 6 * k;
            let act = base
                .zip(d_hist.get(tk))
                .map(|(b, h)| (h.0 - b.0, h.1 - b.1));
            let f_ok = d_giveup.is_none_or(|g| (tk as u64) <= g);
            line += &format!(
                " k{k} L {:.2}/{} F {:.2}/{} V {:.2}/{:.2}/{:.2}/{:.2}",
                xo[j],
                act.map_or("na".to_owned(), |a| format!("{:.2}", a.0)),
                xe[j],
                act.filter(|_| f_ok)
                    .map_or("na".to_owned(), |a| format!("{:.2}", a.1)),
                xo_fix[0][j],
                xo_fix[1][j],
                xo_fix[2][j],
                xo_fix[3][j]
            );
        }
        println!("{line}");
        let fm = |m: [Option<(bool, f64, f64)>; 3]| {
            m.map(|x| {
                x.map_or("na".to_owned(), |(g, a, b)| {
                    format!("{}:{a:.2}:{b:.2}", u8::from(g))
                })
            })
            .join(",")
        };
        println!(
            "GCF {} seed {} gap {:.2} go {:?} giveup {:?} off {:?} b {:?} v {:?} mgo {} mgu {}",
            c.name,
            seed,
            gap,
            d_go_tick,
            d_giveup,
            d_cf[0],
            d_cf[1],
            d_cf[2],
            fm(d_cfm_go),
            fm(d_cfm_gu)
        );
        // OK1 diagnosis: the prediction's terms per step against the lead's actual speed (step 6 ticks).
        if let Some(tm) = d_terms {
            let te = te as usize;
            let mut l = format!(
                "GTERM {} seed {} gap {:.2} dive {dive} vtrue0 {}",
                c.name,
                seed,
                gap,
                d_vl.get(te).map_or("na".to_owned(), |v| format!("{v:.3}"))
            );
            for (k, t) in tm.iter().enumerate() {
                let (i0, i1) = (te + 6 * k, te + 6 * (k + 1));
                let vact = d_hist
                    .get(i0)
                    .zip(d_hist.get(i1))
                    .map(|(a, b)| (b.0 - a.0) / 0.1);
                let aact = d_vl.get(i0).zip(d_vl.get(i1)).map(|(a, b)| (b - a) / 0.1);
                l += &format!(
                    " | k{k} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {} {}",
                    t[0],
                    t[1],
                    t[2],
                    t[3],
                    t[4],
                    t[5],
                    t[6],
                    t[7],
                    vact.map_or("na".to_owned(), |v| format!("{v:.3}")),
                    aact.map_or("na".to_owned(), |v| format!("{v:.3}"))
                );
            }
            println!("{l}");
        }
    }
    if diag && (d_go_tick.is_some() || out.contacts > 0 || own_env("OWN_DIAG_ALL", "") == "1") {
        println!(
            "GDIAG {} seed {} gap {:.2} own {} ahead {} contacts {} go_tick {:?} lead_onset {:?} go_minus_onset {:?} meet_M {:?} apex_M {:?}",
            c.name, seed, gap, ownership, out.ahead, out.contacts, d_go_tick, d_lead_onset,
            d_go_tick.zip(d_lead_onset).map(|(g, o)| g as i64 - o as i64), d_meet, d_apex
        );
        for l in &dlog {
            println!("{l}");
        }
        println!("  RETURN_TICKS {d_ret:?}");
    }
    // The counters of the corner (to 50 m past the apex): the run goes on to 300 m, where the next
    // corner's attack may start.
    let cn = snap.unwrap_or_else(|| w.driver(fol).unwrap().engagement_status().counters);
    out.attacks = cn.attack_entries;
    out.setups = cn.setup_entries;
    out.refused = cn.ownership_refused;
    out.go = cn.ownership_go;
    out.go_dive = cn.ownership_go_dive;
    out.no_go = cn.ownership_no_go;
    out.give_up = cn.ownership_give_up;
    out.give_up_late = cn.ownership_give_up_late;
    out.aborts = cn.aborts;
    out.mistakes = (
        w.driver(lead).unwrap().corner_mistakes(),
        w.driver(fol).unwrap().corner_mistakes(),
    );
    out.completions = cn.completions;
    out.anomalies = w.driver(fol).unwrap().predictive_status().onsets_by_reason;
    let cl = snap_lead.unwrap_or_else(|| w.driver(lead).unwrap().engagement_status().counters);
    out.concede = cl.concede;
    out.concede_released = cl.concede_released;
    out.no_concede = cl.no_concede;
    out.offset_insufficient = cn.ownership_offset_insufficient;
    // The lead's loss against the same lead alone, for the runs with a concession (the cost is the
    // cost of the second car, not of a different draw).
    if ownership && out.concede > 0 {
        if let (Some(t), Some(solo)) = (lead_ticks, lead_solo_ticks(c, gap, seed, end_s, cfg)) {
            out.lead_loss = Some((t as f64 - solo as f64) / 60.0);
        }
    }
    out
}

/// The G2 rows. `OWN_ONLY=on|off` runs one mode only.
#[test]
#[ignore = "overtaking v3 G2 rows"]
fn two_car_ownership() {
    let corners = own_corners();
    let modes: Vec<bool> = match own_env("OWN_ONLY", "").as_str() {
        "on" => vec![true],
        "off" => vec![false],
        _ => vec![true, false],
    };
    let mut cases = Vec::new();
    for (ci, _) in corners.iter().enumerate() {
        for &gap in &OWN_GAPS {
            for seed in 0..own_seeds() {
                for &m in &modes {
                    cases.push((ci, gap, seed, m));
                }
            }
        }
    }
    for c in &corners {
        println!(
            "G2START {} on {} zone start {} apex {} start {} (v at the zone start {:.1})",
            c.name,
            c.on,
            c.zone_start,
            c.apex_s,
            c.on - own_back(c),
            c.at(c.zone_start).0
        );
    }
    let runs = parallel(&cases, |&(ci, gap, seed, m)| {
        g_run(&corners[ci], gap, seed, m, false)
    });
    for r in &runs {
        println!(
            "GROW {} gap {:.2} seed {} own {} ended {} ahead {} contacts {} beyond_f {:.2} beyond_l {:.2} attacks {} setups {} refused {} go {} dive {} nogo {} giveup {} late {} aborts {} done {} min_gap {:.2} position_apex [{:.1}, {:.1}] dive_f {:.2} go_pred {:?} anomalies {:?} onset_gap {} concede {} released {} no_concede {} offset_insufficient {} lead_loss {}",
            r.corner, r.gap, r.seed, r.ownership, r.ended, r.ahead, r.contacts, r.beyond.0, r.beyond.1,
            r.attacks, r.setups, r.refused, r.go, r.go_dive, r.no_go, r.give_up, r.give_up_late, r.aborts,
            r.completions, r.min_gap, r.position.0, r.position.1, r.dive_scale, r.go_pred, r.anomalies,
            r.onset_gap.map_or("none".to_owned(), |g| format!("{g:.3}")),
            r.concede, r.concede_released, r.no_concede, r.offset_insufficient,
            r.lead_loss.map_or("-".to_owned(), |l| format!("{l:.3}"))
        );
        if own_env("OWN_WHY", "") == "1" {
            println!(
                "GWHY {} gap {:.2} seed {} {:?}",
                r.corner, r.gap, r.seed, r.why
            );
        }
    }
    for &m in &modes {
        let sel =
            |f: &dyn Fn(&GRun) -> bool| runs.iter().filter(|r| r.ownership == m && f(r)).count();
        let all = sel(&|_| true);
        let ended = sel(&|r| r.ended);
        println!("G2 mode own {m}: runs {all} ended {ended}");
        for corner in std::iter::once("all").chain(corners.iter().map(|c| c.name)) {
            let mut line = format!("G2 own {m} {corner:8}");
            for &gap in &OWN_GAPS {
                let n =
                    sel(&|r| (corner == "all" || r.corner == corner) && r.gap == gap && r.ended);
                let a = sel(&|r| {
                    (corner == "all" || r.corner == corner) && r.gap == gap && r.ended && r.ahead
                });
                line += &format!(" | gap {gap:.2} ahead {a}/{n}");
            }
            println!("{line}");
        }
        // Amendment 3: the passes by the realised gap at the lead's braking onset (the nominal gap is the
        // spawn gap; the follower's gap law and the start-up move it). G2-1: the share ahead falls with
        // the realised gap (pooled, the buckets with at least 10 runs) and is above 0 in the lowest bucket
        // at the hairpin.
        let nb = GAP_BUCKETS.len() + 1;
        for corner in std::iter::once("all").chain(corners.iter().map(|c| c.name)) {
            let mut line = format!("G2B own {m} {corner:8}");
            let mut shares: Vec<(usize, f64)> = Vec::new();
            for b in 0..nb {
                let pick = |r: &&GRun| {
                    r.ownership == m
                        && r.ended
                        && (corner == "all" || r.corner == corner)
                        && gap_bucket(r.onset_gap) == Some(b)
                };
                let n = runs.iter().filter(pick).count();
                let a = runs.iter().filter(pick).filter(|r| r.ahead).count();
                line += &format!(" | {} ahead {a}/{n}", bucket_label(b));
                if n >= 10 {
                    shares.push((b, a as f64 / n as f64));
                }
            }
            let none = runs
                .iter()
                .filter(|r| {
                    r.ownership == m
                        && r.ended
                        && (corner == "all" || r.corner == corner)
                        && r.onset_gap.is_none()
                })
                .count();
            let falls = shares.windows(2).all(|p| p[1].1 <= p[0].1 + 1e-12)
                && shares
                    .first()
                    .zip(shares.last())
                    .is_none_or(|(f, l)| l.1 < f.1);
            line += &format!(
                " | no onset {none} | buckets with >= 10 runs {} falling {falls}",
                shares.len()
            );
            println!("{line}");
        }
        // Why the Position and Go checks refused: the follower's set-up decision and ownership phase,
        // ticks summed over the runs of a corner (the per-run map is `OWN_WHY=1`).
        for corner in corners.iter().map(|c| c.name) {
            let mut setup: std::collections::BTreeMap<&str, u32> = Default::default();
            let mut phase: std::collections::BTreeMap<&str, u32> = Default::default();
            for r in runs
                .iter()
                .filter(|r| r.ownership == m && r.corner == corner)
            {
                for (k, n) in &r.why {
                    let mut it = k.split('/');
                    let (_, su, ph) = (
                        it.next(),
                        it.next().unwrap_or("-"),
                        it.next().unwrap_or("-"),
                    );
                    if su != "-" {
                        *setup.entry(su).or_insert(0) += n;
                    }
                    if ph != "-" {
                        *phase.entry(ph).or_insert(0) += n;
                    }
                }
            }
            println!("G2WHY own {m} {corner:8} set-up decisions (ticks) {setup:?} ownership phases (ticks) {phase:?}");
        }
        if m {
            // G1-2: the lead as the defender in the real-attacker runs.
            for corner in std::iter::once("all").chain(corners.iter().map(|c| c.name)) {
                let pick = |r: &&GRun| r.ownership && (corner == "all" || r.corner == corner);
                let all = runs.iter().filter(pick).count();
                let with: Vec<&GRun> = runs.iter().filter(pick).filter(|r| r.concede > 0).collect();
                let contact_runs = with.iter().filter(|r| r.contacts > 0).count();
                let exc_runs = with
                    .iter()
                    .filter(|r| r.beyond.0 > 0.0 || r.beyond.1 > 0.0)
                    .count();
                let ahead = with.iter().filter(|r| r.ahead).count();
                let mut losses: Vec<f64> = with.iter().filter_map(|r| r.lead_loss).collect();
                let med = if losses.is_empty() {
                    f64::NAN
                } else {
                    median(&mut losses)
                };
                println!(
                    "G1 {corner:8} runs {all} with a concession {} (released {}), candidates not given {}, contact runs among them {contact_runs}, excursion runs {exc_runs}, follower ahead {ahead}, lead loss median {med:.3} s (n {}), conceding ticks {}",
                    with.len(),
                    with.iter().map(|r| r.concede_released).sum::<u32>(),
                    runs.iter().filter(pick).map(|r| r.no_concede).sum::<u32>(),
                    losses.len(),
                    runs.iter().filter(pick).map(|r| r.conceding_ticks).sum::<u32>(),
                );
            }
            let oi: u32 = runs
                .iter()
                .filter(|r| r.ownership)
                .map(|r| r.offset_insufficient)
                .sum();
            println!("G2 offset_insufficient (Position refusals and no-Go decisions) {oi}");
        }
        let passes = sel(&|r| r.ahead);
        let contacts: u32 = runs
            .iter()
            .filter(|r| r.ownership == m)
            .map(|r| r.contacts)
            .sum();
        let runs_with_contact = sel(&|r| r.contacts > 0);
        let go_runs = sel(&|r| r.go > 0);
        let go_exc = sel(&|r| r.go > 0 && (r.beyond.0 > 0.0 || r.beyond.1 > 0.0));
        let exc = sel(&|r| r.beyond.0 > 0.0 || r.beyond.1 > 0.0);
        let deep = sel(&|r| r.beyond.0 > 1.0 || r.beyond.1 > 1.0);
        let tot = |f: &dyn Fn(&GRun) -> u32| {
            runs.iter()
                .filter(|r| r.ownership == m)
                .map(|r| f(r))
                .sum::<u32>()
        };
        println!(
            "G2 own {m}: passes {passes} contact episodes {contacts} (runs {runs_with_contact}) per pass {:.3}; runs with a Go {go_runs}, with an excursion {go_exc}; runs with an excursion {exc} (deep > 1 m: {deep}); attacks {} setups {} refused {} go {} (dive {}) no-go {} give-up {} (late {}) aborts {} completions {}",
            f64::from(contacts) / passes.max(1) as f64,
            tot(&|r| r.attacks), tot(&|r| r.setups), tot(&|r| r.refused), tot(&|r| r.go), tot(&|r| r.go_dive),
            tot(&|r| r.no_go), tot(&|r| r.give_up), tot(&|r| r.give_up_late), tot(&|r| r.aborts), tot(&|r| r.completions)
        );
    }
}

/// G1-1: the follower never attacks (it stays behind in the lead's path); the lead, the defender with the
/// ownership switch on, concedes in no run.
#[test]
#[ignore = "overtaking v3 G1 row G1-1"]
fn two_car_g1_scripted() {
    let corners = own_corners();
    let mut cases = Vec::new();
    for (ci, _) in corners.iter().enumerate() {
        for &gap in &OWN_GAPS {
            for seed in 0..own_seeds() {
                cases.push((ci, gap, seed));
            }
        }
    }
    let runs = parallel(&cases, |&(ci, gap, seed)| {
        g_run(&corners[ci], gap, seed, true, true)
    });
    for corner in std::iter::once("all").chain(corners.iter().map(|c| c.name)) {
        let pick = |r: &&GRun| corner == "all" || r.corner == corner;
        let n = runs.iter().filter(pick).count();
        let conceded = runs.iter().filter(pick).filter(|r| r.concede > 0).count();
        println!(
            "G1-1 {corner:8} runs {n} ended {} with a concession {conceded} (concede {}, candidates not given {}, conceding ticks {}); attacks by the follower {}",
            runs.iter().filter(pick).filter(|r| r.ended).count(),
            runs.iter().filter(pick).map(|r| r.concede).sum::<u32>(),
            runs.iter().filter(pick).map(|r| r.no_concede).sum::<u32>(),
            runs.iter().filter(pick).map(|r| r.conceding_ticks).sum::<u32>(),
            runs.iter().filter(pick).map(|r| r.attacks).sum::<u32>(),
        );
    }
}

/// Diagnostic (amendment 4 check): the racing line and the track limits from 300 m before each braking
/// point to the apex, every 20 m. Prints only.
#[test]
#[ignore = "diagnostic: prints only"]
fn inside_room_at_the_zones() {
    let w = own_world(false);
    let rl = w.racing_line().unwrap();
    let prof = rl.speed_profile();
    for &(name, on, _) in &OWN_CORNERS {
        let apex = sim_driver::apex_station(w.track(), prof, on - 65.0).expect("a braking zone");
        let mut s = on - 300.0;
        while s <= apex + 0.5 {
            let ss = w.track().wrap_s(s);
            let t = rl.trajectory().t_at(ss);
            let (r, l) = rl.corridor().limit_bounds(ss);
            println!("ROOM {name} s {ss:7.1} line {t:6.2} right {r:6.2} left {l:6.2} room_left {:5.2} room_right {:5.2} v {:5.1}", l - t, t - r, prof.v_at(ss));
            s += 20.0;
        }
        println!("ROOM {name} apex {apex:.1}");
        // The reference heading against the centreline where an inside offset of 3 m is clamped at the
        // engagement bound (half width 1.0 m assumed + 0.5 m), from 300 m before `on` to 150 m past the apex.
        let mut s = on - 300.0;
        while s <= apex + 150.0 {
            let ss = w.track().wrap_s(s);
            let t = rl.trajectory().t_at(ss);
            let h = rl.trajectory().heading_offset_at(ss);
            let (r, l) = rl.corridor().limit_bounds(ss);
            let (lo, hi) = (r + 1.5, l - 1.5);
            let side = if name == "T3" || name == "T2" || name == "hairpin" {
                1.0
            } else {
                -1.0
            };
            let raw = t + side * 3.0;
            let clamped = raw > hi || raw < lo;
            if h.abs() > 0.12 {
                println!("HEAD {name} s {ss:7.1} line {t:6.2} h {h:+.3} clamp {clamped}");
            }
            s += 5.0;
        }
    }
}

/// Realistic two-car case (2026-12-05, user: "keep the two-car test, with mistakes and skill"):
/// the lead comes out of the corner before slowly (`lead_dv` below its line speed at the straight's
/// start) so the follower closes on the straight, as in the real passes (the lead loses time, the
/// follower closes to under 0.2 s, the pass comes at the next braking zone); with `faster` the
/// follower is the better driver of the pair. Ownership on (production attack options). The pass
/// shares are reported by the realised gap at the lead's braking onset against the real table
/// (VIR: <0.1 s 45 %, 0.1-0.2 26 %, 0.2-0.3 5.6 %, 0.3-0.4 2.6 %, 0.4-0.5 0.8 %). `OWN_REAL_OFF=1`
/// adds ownership off. `OWN_DIAG=1` prints the per-run event logs.
#[test]
#[ignore = "overtaking: realistic two-car case"]
fn two_car_realistic() {
    let corners = own_corners();
    // `OWN_REAL_GAPS` / `OWN_REAL_DVS` (comma lists) replace the gaps [s] and the lead's speed deficits [m/s].
    let list = |k: &str, d: &[f64]| -> Vec<f64> {
        std::env::var(k).map_or(d.to_vec(), |v| {
            v.split(',').map(|x| x.trim().parse().expect(k)).collect()
        })
    };
    let gaps = list("OWN_REAL_GAPS", &[0.3, 0.5, 0.8]);
    let dvs = list("OWN_REAL_DVS", &[0.0, 3.0, 6.0, 9.0]);
    let modes: Vec<bool> = if own_env("OWN_REAL_OFF", "") == "1" {
        vec![true, false]
    } else {
        vec![true]
    };
    let mut cases = Vec::new();
    for ci in 0..corners.len() {
        for &gap in &gaps {
            for &dv in &dvs {
                for faster in [false, true] {
                    for seed in 0..own_seeds() {
                        for &m in &modes {
                            cases.push((ci, gap, dv, faster, seed, m));
                        }
                    }
                }
            }
        }
    }
    let runs = parallel(&cases, |&(ci, gap, dv, faster, seed, m)| {
        let r = g_run_cfg(
            &corners[ci],
            gap,
            seed,
            m,
            false,
            SpawnCfg {
                lead_dv: dv,
                faster,
                aligned: true,
            },
        );
        (dv, faster, r)
    });
    for (dv, faster, r) in &runs {
        if own_env("OWN_WHY", "") == "1" {
            println!(
                "RWHY {} gap {:.2} dv {:.0} faster {} seed {} {:?}",
                r.corner, r.gap, dv, faster, r.seed, r.why
            );
        }
        println!(
            "RROW {} gap {:.2} dv {dv:.0} faster {faster} seed {} own {} ended {} ahead {} contacts {} beyond_f {:.2} beyond_l {:.2} setups {} go {} nogo {} giveup {} aborts {} onset_gap {} closing {} concede {} closing_commits {:?} go_pred {}",
            r.corner, r.gap, r.seed, r.ownership, r.ended, r.ahead, r.contacts, r.beyond.0, r.beyond.1, r.setups, r.go, r.no_go,
            r.give_up, r.aborts,
            r.onset_gap.map_or("none".to_owned(), |g| format!("{g:.3}")),
            r.onset_closing.map_or("none".to_owned(), |g| format!("{g:+.1}")),
            r.concede,
            r.closing,
            // m_apex of the normal and the dive plan, and sigma, at the Go decision ("x" = no plan).
            r.go_pred.map_or("none".to_owned(), |(_, n, d, sg)| {
                let m = |x: Option<(f64, f64)>| x.map_or("x".to_owned(), |x| format!("{:.2}", x.1));
                format!("{} {} {sg:.2}", m(n), m(d))
            })
        );
        // The full predictions at the Go decision: plan meet/apex/entry_in_path.
        if let Some((n, d)) = r.go_full {
            let m = |x: Option<(f64, f64, bool)>| {
                x.map_or("x x x".to_owned(), |x| {
                    format!("{:.2} {:.2} {}", x.0, x.1, x.2)
                })
            };
            println!("RGO {} gap {:.2} dv {dv:.0} seed {} go {} ahead {} onset_gap {} normal {} dive {} sigma {} lat {}",
                r.corner, r.gap, r.seed, r.go, r.ahead,
                r.onset_gap.map_or("none".to_owned(), |g| format!("{g:.3}")),
                m(n), m(d), r.go_pred.map_or(f64::NAN, |p| p.3),
                r.go_lat.map_or("none".to_owned(), |x| format!("{:+.2} {:+.2} {:+.2} {:.1}", x.0, x.1, x.2, x.3)));
        }
    }
    let edges = [0.1, 0.2, 0.3, 0.4, 0.5];
    let real = ["45 %", "26 %", "5.6 %", "2.6 %", "0.8 %", "-"];
    for &m in &modes {
        for corner in std::iter::once("all").chain(corners.iter().map(|c| c.name)) {
            for pairing in ["any", "random", "faster"] {
                let sel: Vec<&GRun> = runs
                    .iter()
                    .filter(|(_, f, r)| {
                        r.ownership == m
                            && r.ended
                            && (corner == "all" || r.corner == corner)
                            && (pairing == "any" || (pairing == "faster") == *f)
                    })
                    .map(|x| &x.2)
                    .collect();
                let mut line = format!("REAL own {m} {corner:8} {pairing:7}");
                for b in 0..=edges.len() {
                    let in_b = |r: &&&GRun| {
                        r.onset_gap.is_some_and(|g| {
                            (b == 0 || g >= edges[b - 1]) && (b == edges.len() || g < edges[b])
                        })
                    };
                    let n = sel.iter().filter(in_b).count();
                    let a = sel.iter().filter(in_b).filter(|r| r.ahead).count();
                    let lab = if b == edges.len() {
                        ">=0.5".to_owned()
                    } else if b == 0 {
                        "<0.1".to_owned()
                    } else {
                        format!("{:.1}-{:.1}", edges[b - 1], edges[b])
                    };
                    line += &format!(" | {lab} {a}/{n} (real {})", real[b]);
                }
                let passes = sel.iter().filter(|r| r.ahead).count();
                let contacts: u32 = sel.iter().map(|r| r.contacts).sum();
                let exc = sel
                    .iter()
                    .filter(|r| r.beyond.0 > 1.0 || r.beyond.1 > 1.0)
                    .count();
                let go: u32 = sel.iter().map(|r| r.go).sum();
                let gu: u32 = sel.iter().map(|r| r.give_up).sum();
                line += &format!(
                    " || runs {} passes {passes} contacts {contacts} per pass {:.2} excursion runs {exc} go {go} give-up {gu}",
                    sel.len(),
                    if passes > 0 { f64::from(contacts) / passes as f64 } else { f64::NAN }
                );
                println!("{line}");
            }
        }
        for &dv in &dvs {
            let sel: Vec<&GRun> = runs
                .iter()
                .filter(|(d, _, r)| r.ownership == m && *d == dv && r.ended)
                .map(|x| &x.2)
                .collect();
            let mut g: Vec<f64> = sel.iter().filter_map(|r| r.onset_gap).collect();
            let mut cl: Vec<f64> = sel.iter().filter_map(|r| r.onset_closing).collect();
            println!(
                "REALDV own {m} dv {dv:.0}: runs {} passes {} median onset gap {:.3} s median closing {:+.2} m/s",
                sel.len(),
                sel.iter().filter(|r| r.ahead).count(),
                median(&mut g),
                median(&mut cl)
            );
        }
        // Inventory step 2: what the follower does in the 2 s after the lead's first mistake.
        for corner in corners.iter().map(|c| c.name) {
            let sel: Vec<&GRun> = runs
                .iter()
                .filter(|(_, _, r)| r.ownership == m && r.corner == corner && r.mis_ev.is_some())
                .map(|x| &x.2)
                .collect();
            let near = sel
                .iter()
                .filter(|r| r.mis_ev.is_some_and(|e| e.1 < 30.0))
                .count();
            let mut agg: std::collections::BTreeMap<String, u32> = Default::default();
            for r in &sel {
                for (k, v) in &r.mis_after {
                    *agg.entry(k.clone()).or_default() += v;
                }
            }
            let mut v: Vec<(String, u32)> = agg.into_iter().collect();
            v.sort_by(|a, b| b.1.cmp(&a.1));
            let mut ss: Vec<f64> = sel.iter().filter_map(|r| r.mis_ev.map(|e| e.0)).collect();
            ss.sort_by(|a, b| a.partial_cmp(b).unwrap());
            println!("REALMISEV own {m} {corner}: runs with a lead mistake {} (gap < 30 m at it: {near}); mistake s p10/p50/p90 {:.0}/{:.0}/{:.0}; follower in the 4 s after (ticks): {:?}",
                sel.len(), ss.get(ss.len() / 10).copied().unwrap_or(f64::NAN), ss.get(ss.len() / 2).copied().unwrap_or(f64::NAN), ss.get(ss.len() * 9 / 10).copied().unwrap_or(f64::NAN), &v[..v.len().min(8)]);
        }
        // M1 follow-up: what slows the follower in the 4 s after the lead's first mistake.
        for corner in corners.iter().map(|c| c.name) {
            for kind in [0u8, 1] {
                let sel: Vec<&GRun> = runs
                    .iter()
                    .filter(|(_, _, r)| {
                        r.ownership == m
                            && r.corner == corner
                            && r.mis_kind == Some(kind)
                            && r.mis_gap_after.is_some()
                    })
                    .map(|x| &x.2)
                    .collect();
                let mut on = [0u32; 4];
                for r in &sel {
                    for k in 0..4 {
                        on[k] += r.mis_onsets[k];
                    }
                }
                let mut lw = [0.0; 5];
                for r in &sel {
                    for k in 0..5 {
                        lw[k] += r.mis_law_m[k] / sel.len().max(1) as f64;
                    }
                }
                let mut og: Vec<f64> = sel.iter().filter_map(|r| r.onset_gap).collect();
                let mut b = [0.0; 5];
                for r in &sel {
                    for k in 0..5 {
                        b[k] += r.mis_bind_m[k];
                    }
                }
                let n = sel.len().max(1) as f64;
                let mut g0: Vec<f64> = sel.iter().map(|r| r.mis_ev.unwrap().1).collect();
                let mut g1: Vec<f64> = sel.iter().map(|r| r.mis_gap_after.unwrap()).collect();
                let mut dg: Vec<f64> = sel
                    .iter()
                    .map(|r| r.mis_gap_after.unwrap() - r.mis_ev.unwrap().1)
                    .collect();
                println!("REALMISBIND own {m} {corner} kind {}: gap-law metres by law [normal, pair, tow, floor, loss] [{:.2}, {:.2}, {:.2}, {:.2}, {:.2}], onset gap median {:.3} s; anomaly onsets by reason {on:?}; runs {} gap at the mistake {:.1} m, 4 s later {:.1} m (change median {:+.1} m); metres below free speed per run [free, gap law, vP, vS anomaly, other] [{:.2}, {:.2}, {:.2}, {:.2}, {:.2}]",
                if kind == 0 { "overslow" } else { "late_brake" }, lw[0], lw[1], lw[2], lw[3], lw[4], median(&mut og), sel.len(), median(&mut g0), median(&mut g1), median(&mut dg), b[0] / n, b[1] / n, b[2] / n, b[3] / n, b[4] / n);
            }
        }
        // Contract M3b rows 1 and 2: the loss detector.
        for &dv in &dvs {
            for lead_err in [false, true] {
                let sel: Vec<&GRun> = runs
                    .iter()
                    .filter(|(d, _, r)| {
                        r.ownership == m && *d == dv && r.ended && (r.mistakes.0 > 0) == lead_err
                    })
                    .map(|x| &x.2)
                    .collect();
                let on: u32 = sel.iter().map(|r| r.loss_ticks.0).sum();
                let all: u32 = sel.iter().map(|r| r.loss_ticks.1).sum();
                let det = sel.iter().filter(|r| r.loss_after_mistake).count();
                let runs_on = sel.iter().filter(|r| r.loss_ticks.0 > 0).count();
                println!("REALLOSS own {m} dv {dv:.0} lead_mistake {lead_err:5}: runs {} detector ticks {on}/{all} ({:.1} %), runs with it on {runs_on}, on within 4 s after the mistake {det}",
                    sel.len(), 100.0 * f64::from(on) / f64::from(all.max(1)));
            }
        }
        // M3b row 2 evidence: detected or not, by the closing in the 4 s after the mistake and its kind.
        for det in [true, false] {
            for kind in [0u8, 1] {
                let sel: Vec<&GRun> = runs
                    .iter()
                    .filter(|(_, _, r)| {
                        r.ownership == m
                            && r.mis_kind == Some(kind)
                            && r.mis_gap_after.is_some()
                            && r.loss_after_mistake == det
                    })
                    .map(|x| &x.2)
                    .collect();
                let mut dg: Vec<f64> = sel
                    .iter()
                    .map(|r| r.mis_gap_after.unwrap() - r.mis_ev.unwrap().1)
                    .collect();
                dg.sort_by(|a, b| a.partial_cmp(b).unwrap());
                let q = |f: f64| {
                    dg.get(((dg.len() as f64 - 1.0) * f) as usize)
                        .copied()
                        .unwrap_or(f64::NAN)
                };
                let mut g0: Vec<f64> = sel.iter().map(|r| r.mis_ev.unwrap().1).collect();
                println!("REALLOSSWHO own {m} detected {det} kind {}: runs {} gap change 4 s after p10/p50/p90 {:+.1}/{:+.1}/{:+.1} m, gap at the mistake median {:.1} m, passes {}",
                    if kind == 0 { "overslow" } else { "late_brake" }, sel.len(), q(0.1), q(0.5), q(0.9), median(&mut g0), sel.iter().filter(|r| r.ahead).count());
            }
        }
        // M3 attribution: the engagement events of the runs with a lead mistake, by corner.
        for corner in corners.iter().map(|c| c.name) {
            for lead_err in [true, false] {
                let sel: Vec<&GRun> = runs
                    .iter()
                    .filter(|(_, _, r)| {
                        r.ownership == m
                            && r.corner == corner
                            && r.ended
                            && (r.mistakes.0 > 0) == lead_err
                    })
                    .map(|x| &x.2)
                    .collect();
                let mut ev: std::collections::BTreeMap<&str, u32> = Default::default();
                let mut seqs: std::collections::BTreeMap<String, u32> = Default::default();
                for r in &sel {
                    for e in &r.events {
                        *ev.entry(e).or_default() += 1;
                    }
                    *seqs.entry(r.events.join(">")).or_default() += 1;
                }
                let mut sv: Vec<(String, u32)> = seqs.into_iter().collect();
                sv.sort_by(|a, b| b.1.cmp(&a.1));
                println!("REALEV own {m} {corner} lead_mistake {lead_err}: runs {} events {ev:?} top sequences {:?}", sel.len(), &sv[..sv.len().min(6)]);
            }
        }
        // Inventory step 2: pass share with and without a lead mistake, by corner and onset gap.
        for corner in std::iter::once("all").chain(corners.iter().map(|c| c.name)) {
            for lead_err in [false, true] {
                let sel: Vec<&GRun> = runs
                    .iter()
                    .filter(|(_, _, r)| {
                        r.ownership == m
                            && r.ended
                            && (corner == "all" || r.corner == corner)
                            && (r.mistakes.0 > 0) == lead_err
                    })
                    .map(|x| &x.2)
                    .collect();
                let mut line = format!(
                    "REALMIS own {m} {corner:8} lead_mistake {lead_err:5}: runs {} passes {}",
                    sel.len(),
                    sel.iter().filter(|r| r.ahead).count()
                );
                for b in 0..=edges.len() {
                    let in_b = |r: &&&GRun| {
                        r.onset_gap.is_some_and(|g| {
                            (b == 0 || g >= edges[b - 1]) && (b == edges.len() || g < edges[b])
                        })
                    };
                    line += &format!(
                        " | {} {}/{}",
                        if b == edges.len() {
                            ">=0.5".to_owned()
                        } else if b == 0 {
                            "<0.1".to_owned()
                        } else {
                            format!("{:.1}-{:.1}", edges[b - 1], edges[b])
                        },
                        sel.iter().filter(in_b).filter(|r| r.ahead).count(),
                        sel.iter().filter(in_b).count()
                    );
                }
                println!("{line}");
            }
        }
        for corner in corners.iter().map(|c| c.name) {
            for &dv in &dvs {
                for faster in [false, true] {
                    let sel: Vec<&GRun> = runs
                        .iter()
                        .filter(|(d, f, r)| {
                            r.ownership == m
                                && *d == dv
                                && *f == faster
                                && r.corner == corner
                                && r.ended
                        })
                        .map(|x| &x.2)
                        .collect();
                    let mut b = [0u32; 5];
                    for r in &sel {
                        for k in 0..5 {
                            b[k] += r.bind[k];
                        }
                    }
                    let n: u32 = b.iter().sum::<u32>().max(1);
                    let mut cl: Vec<f64> =
                        sel.iter().filter_map(|r| r.onset_closing_same_s).collect();
                    println!(
                        "REALBIND own {m} {corner:8} dv {dv:.0} faster {faster:5}: free {:.0} % gap {:.0} % vP {:.0} % vS {:.0} % other {:.0} % | median closing at the same s {:+.2} m/s passes {}/{}",
                        100.0 * b[0] as f64 / n as f64, 100.0 * b[1] as f64 / n as f64, 100.0 * b[2] as f64 / n as f64,
                        100.0 * b[3] as f64 / n as f64, 100.0 * b[4] as f64 / n as f64, median(&mut cl),
                        sel.iter().filter(|r| r.ahead).count(), sel.len()
                    );
                }
            }
        }
    }
}

// --------------------------------------------------------------------------------------------
// Realistic R4 Q1 (docs/overtaking-v3-realistic.md): `broken_lead`. The lead loses power (its
// throttle output capped at 30 %, a cause) on the straight before T2; the follower should go round
// it. Acceptance (a) ahead within 600 m of the failure in >= 90 % of runs, (b) no contact,
// (c) no follower track-limit exit.
// --------------------------------------------------------------------------------------------

struct BrokenRun {
    gap: f64,
    seed: u64,
    ahead_at: Option<f64>,
    contacts: u32,
    beyond_f: f64,
    decisions: std::collections::BTreeMap<String, u32>,
    modes: [u32; 3],
}

fn broken_run(c: &OwnCorner, gap: f64, seed: u64) -> BrokenRun {
    let mut w = own_world(true);
    w.set_dive_ownership_enabled(own_env("BROKEN_OWN", "1") == "1");
    let cfg = SpawnCfg {
        lead_dv: 0.0,
        faster: false,
        aligned: true,
    };
    own_spawn_cfg(&mut w, c, gap, seed, own_back(c), cfg);
    w.set_corner_mistakes_enabled(true);
    let (lead, fol) = (VehicleId(0), VehicleId(1));
    let fail_tick: u64 = own_env("BROKEN_TICK", "90").parse().unwrap();
    let cap: f64 = own_env("BROKEN_CAP", "0.3").parse().unwrap();
    let mut out = BrokenRun {
        gap,
        seed,
        ahead_at: None,
        contacts: 0,
        beyond_f: 0.0,
        decisions: Default::default(),
        modes: [0; 3],
    };
    let mut fail_prog: Option<f64> = None;
    let mut prog = [0.0f64; 2];
    let mut prev = [w.vehicles()[0].coord.s, w.vehicles()[1].coord.s];
    let lead_off0 = w.track().signed_delta_s(prev[1], prev[0]);
    let mut in_contact = false;
    let trace = own_env("BROKEN_TRACE", "") == format!("{seed}:{gap}");
    for tick in 0..60 * 40u64 {
        w.driver_mut_for_tests(fol)
            .unwrap()
            .suspend_anomalies_for_tests(tick < 90);
        if tick == fail_tick {
            w.driver_mut_for_tests(lead)
                .unwrap()
                .set_throttle_cap_for_tests(Some(cap));
            fail_prog = Some(prog[0] + lead_off0);
        }
        w.step_sim_tick();
        for i in 0..2 {
            let s = w.vehicles()[i].coord.s;
            prog[i] += w.track().signed_delta_s(prev[i], s);
            prev[i] = s;
        }
        let touching = overlap(&Foot::of(&w.vehicles()[0]), &Foot::of(&w.vehicles()[1]));
        if touching && !in_contact {
            out.contacts += 1;
        }
        in_contact = touching;
        out.beyond_f = out.beyond_f.max(beyond_limits(&w, 1));
        if let Some(f) = fail_prog {
            let d = w.driver(fol).unwrap();
            *out.decisions
                .entry(d.engagement_status().decision.to_owned())
                .or_default() += 1;
            let m = match d.intent().mode {
                sim_driver::DriverMode::Avoiding => 2,
                sim_driver::DriverMode::Following => 1,
                _ => 0,
            };
            out.modes[m] += 1;
            // The follower's front ahead of the lead's front.
            let lead_rel = lead_off0 + prog[0] - prog[1];
            if out.ahead_at.is_none() && lead_rel < 0.0 {
                out.ahead_at = Some(prog[1] - f);
            }
            if trace && tick % 12 == 0 {
                let (a, b) = (&w.vehicles()[0], &w.vehicles()[1]);
                println!(
                    "BTRACE {tick} L s {:.0} v {:.1} t {:+.1} F s {:.0} v {:.1} t {:+.1} rel {lead_rel:.1} thr_f {:.2} brk_f {:.2} mode {:?} dec {} safe {:?} anom {}",
                    a.coord.s, a.vehicle.state().forward_speed(), a.coord.t, b.coord.s, b.vehicle.state().forward_speed(), b.coord.t,
                    d.last_input().throttle, d.last_input().brake, d.intent().mode, d.engagement_status().decision, d.safe_bound(),
                    d.predictive_status().anomalous_now
                );
            }
            if prog[1] - f > 900.0 {
                break;
            }
        }
    }
    out
}

#[test]
#[ignore = "overtaking: realistic R4 broken lead"]
fn broken_lead() {
    let corners = own_corners();
    let c = corners.iter().find(|c| c.name == "T2").expect("T2");
    let mut cases = Vec::new();
    for &gap in &[0.3, 0.5, 0.8] {
        for seed in 0..own_seeds() {
            cases.push((gap, seed));
        }
    }
    let runs = parallel(&cases, |&(gap, seed)| broken_run(c, gap, seed));
    let mut dec: std::collections::BTreeMap<String, u32> = Default::default();
    let mut modes = [0u32; 3];
    for r in &runs {
        println!(
            "BROW gap {:.1} seed {} ahead_at {} contacts {} beyond_f {:.2} modes {:?}",
            r.gap,
            r.seed,
            r.ahead_at.map_or("none".into(), |a| format!("{a:.0}")),
            r.contacts,
            r.beyond_f,
            r.modes
        );
        for (k, v) in &r.decisions {
            *dec.entry(k.clone()).or_default() += v;
        }
        for k in 0..3 {
            modes[k] += r.modes[k];
        }
    }
    let n = runs.len();
    let a = runs
        .iter()
        .filter(|r| r.ahead_at.is_some_and(|x| x <= 600.0))
        .count();
    let contacts: u32 = runs.iter().map(|r| r.contacts).sum();
    let exits = runs.iter().filter(|r| r.beyond_f > 0.0).count();
    println!("BROKEN (a) ahead within 600 m {a}/{n} (>= 90 %) | (b) contacts {contacts} (0) | (c) follower exits {exits} (0)");
    println!("BROKEN modes free/following/avoiding {modes:?}; decisions {dec:?}");
}

// --------------------------------------------------------------------------------------------
// Late-brake probe (2026-12-06, measurement only): one car alone through each corner, once with
// a late-braking mistake forced over the braking zone (the size the race draws: `1 + U(0.12,
// 0.25) * lerp(1.3, 1.0, braking_skill) * min(1, 80 / zone length)`) and once without. Same
// driver, same spawn. Reports the time at stations after the corner, speeds and line.
// --------------------------------------------------------------------------------------------

struct LbTrace {
    /// `(s along from spawn, tick, speed, t)` every tick.
    pts: Vec<(f64, f64, f64, f64)>,
    /// HW1: the largest outward offset target, the station where it was first set, and the
    /// largest beyond-limits excursion [m].
    wide: (f64, f64, f64),
}

impl LbTrace {
    fn at(&self, x: f64) -> Option<(f64, f64, f64)> {
        let i = self.pts.iter().position(|p| p.0 >= x)?;
        if i == 0 {
            return None;
        }
        let (a, b) = (self.pts[i - 1], self.pts[i]);
        let k = (x - a.0) / (b.0 - a.0).max(1e-9);
        Some((
            a.1 + k * (b.1 - a.1),
            a.2 + k * (b.2 - a.2),
            a.3 + k * (b.3 - a.3),
        ))
    }
}

fn lb_run(c: &OwnCorner, seed: u64, f: Option<f64>, end_s: f64) -> LbTrace {
    lb_run_k(c, seed, f, end_s, false)
}

/// LB1: the race's own mistake code, the late-braking kind forced at the corner's zone entry
/// (`mode` the late-brake mode; the base run has no mistake).
fn lb_run_forced(c: &OwnCorner, seed: u64, mode: Option<u8>, end_s: f64) -> LbTrace {
    let cfg = SpawnCfg {
        lead_dv: 0.0,
        faster: false,
        aligned: true,
    };
    let mut w = own_world(false);
    if let Some(m) = mode {
        w.set_corner_mistakes_enabled(true);
        w.set_late_brake_mode(m);
        if own_env("OWN_HW", "0") == "1" {
            w.set_hot_wide(true);
        }
    }
    let par = sim_core::variants::variant_params(0);
    let (ml, _) = cfg_models(seed, cfg);
    let race = Rng::from_seed(0x0E20_5000 ^ seed.wrapping_mul(0x9E37_79B9));
    let s_l = warm_start(c, c.on - 65.0, cfg) + 40.0;
    let (v_l, t_l) = c.at(s_l);
    w.spawn_with_driver_rolling_heading(
        par,
        s_l,
        t_l,
        ml,
        sim_core::rng::driver_rng(&race, VehicleId(0)),
        v_l,
        spawn_yaw(c, s_l, cfg),
    )
    .expect("spawn");
    w.driver_mut_for_tests(VehicleId(0))
        .unwrap()
        .select_gear_for_speed_for_tests(v_l);
    let mut pts = Vec::new();
    let mut prog = 0.0;
    let mut prev = w.vehicles()[0].coord.s;
    let mut forced = false;
    let mut wide = (0.0f64, f64::NAN, 0.0f64);
    for tick in 0..60 * 40 {
        let s_now = s_l + prog;
        // Force once, shortly before the zone (the driver draws at its own zone entry).
        if mode.is_some() && !forced && s_now > c.zone_start - 150.0 {
            w.driver_mut_for_tests(VehicleId(0))
                .unwrap()
                .force_corner_mistake_for_tests(1);
            forced = true;
        }
        // Only this corner's mistake: no new draw after the apex.
        if mode.is_some()
            && s_now > c.apex_s + 60.0
            && w.driver(VehicleId(0))
                .unwrap()
                .corner_mistake_kind()
                .is_none()
        {
            w.driver_mut_for_tests(VehicleId(0))
                .unwrap()
                .set_corner_mistakes_enabled(false);
        }
        w.step_sim_tick();
        let e = &w.vehicles()[0];
        prog += w.track().signed_delta_s(prev, e.coord.s);
        prev = e.coord.s;
        pts.push((
            s_l + prog,
            (tick + 1) as f64,
            e.vehicle.state().forward_speed(),
            e.coord.t,
        ));
        let off = w.driver(VehicleId(0)).unwrap().hot_wide_offset();
        if off != 0.0 && wide.1.is_nan() {
            wide.1 = s_l + prog - c.apex_s;
        }
        wide.0 = wide.0.max(off.abs());
        let bl = beyond_limits(&w, 0);
        if bl > wide.2 {
            wide.2 = bl;
            if std::env::var("LB_TRACE").is_ok() && bl > 1.0 && bl < 1.2 {
                println!("LBX {} first beyond 1 m at {:+.0} from apex, t {:+.2}, line t {:+.2}, v {:.1}, offset {:+.2}", c.name, s_l + prog - c.apex_s, e.coord.t, c.at(s_l + prog).1, e.vehicle.state().forward_speed(), off);
            }
        }
        if s_l + prog >= end_s {
            break;
        }
    }
    LbTrace { pts, wide }
}

/// `entry`: `f` is the entry overspeed scale (LB1) instead of the brake scale.
fn lb_run_k(c: &OwnCorner, seed: u64, f: Option<f64>, end_s: f64, entry: bool) -> LbTrace {
    let cfg = SpawnCfg {
        lead_dv: 0.0,
        faster: false,
        aligned: true,
    };
    let mut w = own_world(false);
    let par = sim_core::variants::variant_params(0);
    let (ml, _) = cfg_models(seed, cfg);
    let race = Rng::from_seed(0x0E20_5000 ^ seed.wrapping_mul(0x9E37_79B9));
    let s_l = warm_start(c, c.on - 65.0, cfg) + 40.0;
    let (v_l, t_l) = c.at(s_l);
    w.spawn_with_driver_rolling_heading(
        par,
        s_l,
        t_l,
        ml,
        sim_core::rng::driver_rng(&race, VehicleId(0)),
        v_l,
        spawn_yaw(c, s_l, cfg),
    )
    .expect("spawn");
    w.driver_mut_for_tests(VehicleId(0))
        .unwrap()
        .select_gear_for_speed_for_tests(v_l);
    let mut pts = Vec::new();
    let mut prog = 0.0;
    let mut prev = w.vehicles()[0].coord.s;
    for tick in 0..60 * 40 {
        let s_now = s_l + prog;
        let in_zone = s_now >= c.zone_start && s_now < c.apex_s;
        let d = w.driver_mut_for_tests(VehicleId(0)).unwrap();
        if entry {
            d.set_entry_scale_for_tests(if in_zone { f } else { None });
        } else {
            d.set_brake_scale_for_tests(if in_zone { f } else { None });
        }
        w.step_sim_tick();
        let e = &w.vehicles()[0];
        prog += w.track().signed_delta_s(prev, e.coord.s);
        prev = e.coord.s;
        pts.push((
            s_l + prog,
            (tick + 1) as f64,
            e.vehicle.state().forward_speed(),
            e.coord.t,
        ));
        if s_l + prog >= end_s {
            break;
        }
    }
    LbTrace {
        pts,
        wide: (0.0, f64::NAN, 0.0),
    }
}

#[test]
#[ignore = "late-brake probe"]
fn late_brake_probe() {
    let corners = own_corners();
    let mut cases = Vec::new();
    for ci in 0..corners.len() {
        for seed in 0..own_seeds() {
            cases.push((ci, seed));
        }
    }
    let rows = parallel(&cases, |&(ci, seed)| {
        let c = &corners[ci];
        let (ml, _) = cfg_models(
            seed,
            SpawnCfg {
                lead_dv: 0.0,
                faster: false,
                aligned: true,
            },
        );
        let size = 1.3 + (1.0 - 1.3) * ml.braking_skill.clamp(0.0, 1.0);
        let len = c.apex_s - c.zone_start;
        let shorten = (80.0 / len.max(80.0)).min(1.0);
        let mut r = Rng::from_seed(0x1B0B_0000 + seed);
        let mut f = 1.0 + r.range_f64(0.12, 0.25) * size * shorten;
        let end = c.apex_s + 250.0;
        let a = lb_run(c, seed, None, end);
        let entry: Option<f64> = std::env::var("LB_ENTRY")
            .ok()
            .map(|x| x.parse().expect("LB_ENTRY"));
        if let Some(e) = entry {
            f = e;
        }
        let forced: Option<u8> = std::env::var("LB_MODE")
            .ok()
            .map(|x| x.parse().expect("LB_MODE"));
        let b = match forced {
            Some(m) => lb_run_forced(c, seed, Some(m), end),
            None => lb_run_k(c, seed, Some(f), end, entry.is_some()),
        };
        let mut out = format!(
            "LB {} seed {seed} bskill {:.2} f {f:.3} zone {:.0}-{:.0}",
            c.name, ml.braking_skill, c.zone_start, c.apex_s
        );
        for x in [
            c.zone_start,
            c.apex_s - 40.0,
            c.apex_s,
            c.apex_s + 40.0,
            c.apex_s + 100.0,
            c.apex_s + 250.0 - 1.0,
        ] {
            match (a.at(x), b.at(x)) {
                (Some(p), Some(q)) => {
                    out += &format!(
                        " | {:+.0}: dt {:+.3} v {:.1}/{:.1} t {:+.1}/{:+.1}",
                        x - c.apex_s,
                        (q.0 - p.0) / 60.0,
                        p.1,
                        q.1,
                        p.2,
                        q.2
                    )
                }
                _ => out += &format!(" | {:+.0}: none", x - c.apex_s),
            }
        }
        let win = |t: &LbTrace| {
            let mut vmin = f64::INFINITY;
            let mut tdev: f64 = 0.0;
            let mut tmax: f64 = 0.0;
            for p in &t.pts {
                if p.0 > c.zone_start && p.0 < c.apex_s + 100.0 {
                    vmin = vmin.min(p.2);
                    tdev = tdev.max((p.3 - c.at(p.0).1).abs());
                    tmax = tmax.max(p.3.abs());
                }
            }
            (vmin, tdev, tmax)
        };
        let (wa, wb) = (win(&a), win(&b));
        out += &format!(
            " | vmin {:.1}/{:.1} line_dev {:.1}/{:.1} |t|max {:.1}/{:.1}",
            wa.0, wb.0, wa.1, wb.1, wa.2, wb.2
        );
        out += &format!(
            " | wide {:.2} from {:+.0} beyond {:.2}",
            b.wide.0, b.wide.1, b.wide.2
        );
        out
    });
    for r in rows {
        println!("{r}");
    }
}
