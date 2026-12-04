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
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/tracks/aoyama_ring.track.json"),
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
        let v = if rolling { line.speed_profile().v_at(s) * 0.97 } else { 0.0 };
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

/// The third solo lap from a standing start.
fn solo_lap(pace: f64) -> f64 {
    let mut w = base();
    let race = Rng::from_seed(0x0E20_5000);
    let s = w.track().wrap_s(w.track().start_finish_s() - 52.0);
    let t = w.racing_line().unwrap().trajectory().t_at(s);
    w.spawn_with_driver(sim_core::variants::variant_params(0), s, t, model(pace), sim_core::rng::driver_rng(&race, VehicleId(0)))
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
    let env = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (off, pull_gap, at) = (env("CEIL_OFFSET", 3.0), env("CEIL_PULL_GAP", 3.0), env("CEIL_AT", 300.0));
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
                v.push((s, e.vehicle.state().forward_speed(), e.coord.t, w.driver(VehicleId(0)).unwrap().last_input().throttle));
            }
            if s > 1300.0 {
                break;
            }
        }
        v
    };
    let at_s = |t: &[(f64, f64, f64, f64)], s: f64| *t.iter().find(|x| x.0 >= s).unwrap();
    let lead_lap = solo_lap(lead_pace);
    let cal: Vec<(f64, f64)> = [0.0, 0.2, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0].iter().map(|&p| (p, solo_lap(p))).collect();
    let pace_for = |want: f64| {
        cal.windows(2)
            .find(|c| (want <= c[0].1 && want >= c[1].1) || (want >= c[0].1 && want <= c[1].1))
            .map(|c| c[0].0 + (c[1].0 - c[0].0) * (want - c[0].1) / (c[1].1 - c[0].1))
    };
    for p in [0.4, 0.5, 0.65, 0.8, 0.9] {
        let t = solo(p);
        let r: Vec<_> = t.iter().filter(|x| x.0 > 350.0 && x.0 < 960.0).collect();
        println!("CEIL SOLO pace {p}: lap {:.2}, flat-out share {:.2}, v at 900 {:.2}", solo_lap(p), r.iter().filter(|x| x.3 >= 0.99).count() as f64 / r.len() as f64, at_s(&t, 900.0).1);
    }
    let tl = solo(lead_pace);
    println!("CEIL at {at} pull_gap {pull_gap} pull_s {pull_s} off {off} lead pace {lead_pace} lap {lead_lap:.2}; lead v at {at}: {:.1}, at 900: {:.1}", at_s(&tl, at).1, at_s(&tl, 900.0).1);
    for wake in [0.15, 0.30] {
        for adv in [0.0, 0.5, 1.0] {
            let Some(pace) = (if adv == 0.0 { Some(lead_pace) } else { pace_for(lead_lap * (1.0 - adv / 100.0)) }) else {
                println!("wake {wake} adv {adv}: no such pace");
                continue;
            };
            let tf = solo(pace);
            for gap in [4.0, 6.0, 8.0, 12.0] {
                for side in [off, -off] {
                    let mut w = base();
                    let race = Rng::from_seed(0x0E20_5000);
                    for (i, (p, s, t)) in [(lead_pace, at + len + gap, &tl), (pace, at, &tf)].into_iter().enumerate() {
                        let (_, v, t, _) = at_s(t, s);
                        w.spawn_with_driver_rolling(sim_core::variants::variant_params(0), s, t, model(p), sim_core::rng::driver_rng(&race, VehicleId(i)), v)
                            .expect("spawn");
                    }
                    w.set_attack_commits_enabled(false);
                    w.set_wake_drag_reduction(wake);
                    let (lead, fol) = (VehicleId(0), VehicleId(1));
                    w.set_blind_for_tests(lead, true);
                    w.set_blind_for_tests(fol, true);
                    let (mut pull, mut at_b, mut at_t, mut contact): (Option<(f64, f64, f64)>, Option<(f64, f64, f64)>, Option<(f64, f64, f64)>, bool) = (None, None, None, false);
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
                        if std::env::var("CEIL_TRACE").is_ok_and(|v| v == format!("{wake}:{adv}:{gap}:{side}")) && tick % 15 == 0 {
                            println!("    T s_f {s_b:.0} g {g:.2} dv {dv:+.2} dt {dt:.2} thr {:.2}/{:.2} brk {:.2}/{:.2} cd {:.3} parts {:.1?}",
                                w.driver(lead).unwrap().last_input().throttle, w.driver(fol).unwrap().last_input().throttle,
                                w.driver(lead).unwrap().last_input().brake, w.driver(fol).unwrap().last_input().brake,
                                w.aero_wake(fol).unwrap().cd_mult, w.driver(fol).unwrap().free_parts());
                        }
                        let k = w.racing_line().unwrap().trajectory().curvature_at(s_a).abs();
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
                    let f3 = |x: Option<(f64, f64, f64)>| x.map_or("none".into(), |(a, b, c)| format!("{a:.0} {b:+.1} {c:+.2}"));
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
    let env_v: Vec<f64> = std::env::var("BRK_PACE").ok().map_or(vec![0.4, 0.65, 0.9], |v| v.split(',').map(|x| x.parse().unwrap()).collect());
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
                rec.push([e.coord.s, st.forward_speed(), inp.brake, inp.throttle, e.coord.t,
                    st.wheels.iter().map(|x| x.grip_usage).fold(0.0, f64::max)]);
            }
            if e.laps_completed == 2 {
                break;
            }
        }
        let env = sim_line::PerformanceEnvelope::from_params(&sim_core::variants::variant_params(0));
        let line = w.racing_line().unwrap();
        let (prof, traj) = (line.speed_profile(), line.trajectory());
        let l = w.track().length();
        let dec = |s: f64| prof.v_at(w.track().wrap_s(s + 5.0)) < prof.v_at(w.track().wrap_s(s)) - 1e-6;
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
            let at = |s: f64| rec.iter().find(|r| r[0] >= s).copied().unwrap_or(*rec.last().unwrap());
            // Turn-in: the first station in the zone with curvature >= 0.004.
            let mut ti = z0;
            while traj.curvature_at(ti).abs() < 0.004 && ti < z1 {
                ti += 1.0;
            }
            let on = rec.iter().position(|r| r[0] > z0 - 150.0 && r[0] < z1 && r[2] > 0.1);
            let Some(on) = on else { println!("  zone {z0:.0}-{z1:.0}: no braking"); continue };
            let (s_on, v_on) = (rec[on][0], rec[on][1]);
            let ti = ti.max(s_on + 5.0);
            let e = at(ti);
            let t_act = rec.iter().filter(|r| r[0] >= s_on && r[0] < ti).count() as f64 / 60.0;
            let peak = rec.iter().filter(|r| r[0] >= s_on && r[0] < ti).map(|r| r[2]).fold(0.0, f64::max);
            let usage = {
                let u: Vec<f64> = rec.iter().filter(|r| r[0] >= s_on && r[0] < ti).map(|r| r[5]).collect();
                u.iter().sum::<f64>() / u.len().max(1) as f64
            };
            // Limit braking backwards from (ti, v_e) at 1.0 of the tyre limit (and 0.95).
            let lim = |f: f64| {
                let (mut s, mut v, mut t) = (ti, e[1], 0.0);
                let mut d_lim = 0.0;
                while s > s_on - 200.0 && v < v_on {
                    let a = f * env.tyre_brake_decel(v, 0.0, 1.0, v * v * traj.curvature_at(w.track().wrap_s(s)).abs()).min(env.max_brake_decel)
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
                out += &format!(" | f {f}: brakes {later:+.1} m later, gains {:.1} m", dt * e[1]);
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
    let lap = base().track().length();
    for (name, start, on, off_s, inside) in [
        ("T2 1390", 1050.0, 1280.0, 1500.0, 0.0f64),
        ("T3 1795", 1560.0, 1700.0, 1905.0, 0.0),
        ("T5 2810", 2450.0, 2700.0, 2880.0, 0.0),
        ("hairpin 3190", 2900.0, 3080.0, 3315.0, 0.0),
    ] {
        let _ = inside;
        let sign = { let w = base(); let t = w.racing_line().unwrap().trajectory(); let mut b = 0.0f64; let mut x = on; while x < off_s + 20.0 { let k = t.curvature_at(x); if k.abs() > b.abs() { b = k; } x += 1.0; } b.signum() };
        let run = |off: f64, f: Option<f64>| {
            let mut w = world(&[(0.65, start, true)]);
            w.set_corner_mistakes_enabled(false);
            let mut tr: Vec<(f64, f64, f64, bool)> = Vec::new();
            for tick in 0..60 * 30 {
                let s = w.vehicles()[0].coord.s;
                let id = VehicleId(0);
                w.set_lateral_offset_target(id, if tick > 30 && s < off_s { off * sign } else { 0.0 });
                if f.is_some() {
                    w.driver_mut_for_tests(id).unwrap().set_brake_scale_for_tests(if s > on && s < off_s { f } else { None });
                }
                w.step_sim_tick();
                let e = &w.vehicles()[0];
                let lim = w.track().is_within_limits(e.coord);
                tr.push((w.track().signed_delta_s(start, e.coord.s), e.vehicle.state().forward_speed(), e.coord.t, lim));
            }
            tr
        };
        let b = run(0.0, None);
        let apex = b.iter().filter(|x| x.0 + start > on && x.0 + start < off_s + 40.0).min_by(|a, c| a.1.total_cmp(&c.1)).copied().unwrap();
        let ti_s = { let w = base(); let t = w.racing_line().unwrap().trajectory(); let mut x = on + 60.0; while t.curvature_at(x).abs() < 0.004 { x += 1.0; } x };
        println!("DIVE {name}: inside sign {sign:+} turn-in {ti_s:.0} apex s {:.0} v {:.1}", apex.0 + start, apex.1);
        for off in [0.0, 2.0, 3.0, 4.0] {
            for f in [1.0, 1.05, 1.1, 1.15, 1.2, 1.3] {
                let r = run(off, Some(f));
                let gain = |s_ref: f64| { let i = b.iter().position(|x| x.0 + start >= s_ref).unwrap_or(b.len() - 1); r[i].0 - b[i].0 };
                let t_at = |t: &[(f64, f64, f64, bool)], s: f64| t.iter().position(|x| x.0 + start >= s).unwrap_or(t.len()) as f64 / 60.0;
                let ti = r.iter().find(|x| x.0 + start >= ti_s).copied().unwrap_or(r[0]);
                let bti = b.iter().find(|x| x.0 + start >= ti_s).copied().unwrap_or(b[0]);
                let out = r.iter().filter(|x| !x.3 && x.0 + start < off_s + 250.0).count();
                let dev = r.iter().zip(0..).filter(|(x, _)| x.0 + start > ti_s && x.0 + start < off_s + 100.0).map(|(x, _)| { let w0 = b.iter().find(|y| y.0 >= x.0).map_or(x.2, |y| y.2); (x.2 - w0) * -sign }).fold(-99.0, f64::max);
                println!("  off {off} f {f:.2} | gain at brake {:+.1} turn-in {:+.1} apex {:+.1} +100 {:+.1} +300 {:+.1} m | v turn-in {:.1} (base {:.1}) apex min {:.1} | time +300 {:+.2} s | wide {dev:+.1} out {out}",
                    gain(on + 100.0), gain(ti_s), gain(apex.0 + start), gain(apex.0 + start + 100.0), gain(apex.0 + start + 300.0), ti.1, bti.1,
                    r.iter().filter(|x| x.0 + start > on && x.0 + start < off_s + 60.0).map(|x| x.1).fold(99.0, f64::min),
                    t_at(&r, apex.0 + start + 300.0) - t_at(&b, apex.0 + start + 300.0));
            }
        }
        let _ = lap;
    }
}

#[test]
#[ignore = "overtaking v3 step 8 measurement"]
fn weave() {
    for (name, cons, aware) in [("balanced", None, None), ("consistency 1", Some(1.0), None), ("cons 1 aware 1", Some(1.0), Some(1.0))] {
        for (a, start) in [(400.0f64, 3700.0f64), (2980.0, 2300.0)] {
            let mut w = base();
            w.set_corner_mistakes_enabled(false);
            let race = Rng::from_seed(0x0E20_5000);
            let s = w.track().wrap_s(start);
            let t = w.racing_line().unwrap().trajectory().t_at(s);
            let v = w.racing_line().unwrap().speed_profile().v_at(s) * 0.9;
            let mut m = model(0.65);
            if let Some(c) = cons { m.consistency = c; }
            if let Some(c) = aware { m.spatial_awareness = c; }
            let id = w.spawn_with_driver_rolling(sim_core::variants::variant_params(0), s, t, m, sim_core::rng::driver_rng(&race, VehicleId(0)), v).unwrap();
            let mut xs: Vec<[f64; 6]> = Vec::new();
            for _ in 0..60 * 40 {
                w.step_sim_tick();
                let e = &w.vehicles()[0];
                let sc = e.coord.s;
                if sc > a && sc < a + std::env::var("WV_LEN").ok().and_then(|v| v.parse().ok()).unwrap_or(200.0) {
                    let tr = w.racing_line().unwrap().trajectory();
                    xs.push([sc, e.coord.t - tr.t_at(sc), e.vehicle.state().angular_velocity.y, e.vehicle.state().forward_speed() * e.vehicle.state().angular_velocity.y, w.driver(id).unwrap().last_input().steer, tr.curvature_at(sc)]);
                } else if xs.len() > 10 { break; }
            }
            if std::env::var("WV_TRACE").is_ok() { for x in xs.iter().step_by(6) { println!("  x {:.1} ey {:+.3} r {:+.3} ay {:+.2} steer {:+.4}", x[0], x[1], x[2], x[3], x[4]); } }
            let sd = |k: usize| { let m = xs.iter().map(|x| x[k]).sum::<f64>() / xs.len() as f64; (m, (xs.iter().map(|x| (x[k] - m).powi(2)).sum::<f64>() / xs.len() as f64).sqrt()) };
            // the yaw rate beyond what the reference line itself asks for (v kappa)
            let mut r2 = 0.0;
            for x in &xs { let v = if x[2].abs() > 1e-9 { x[3] / x[2] } else { 0.0 }; r2 += (x[2] - v * x[5]).powi(2); }
            println!("WV residual yaw rate rms {:.4}", (r2 / xs.len() as f64).sqrt());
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
    let only_scale = std::env::var("TC_FACTOR").ok()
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
                    v.push((s, e.vehicle.state().forward_speed(), e.coord.t, tick as f64 / 60.0));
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
                        let separated = sign * (w.vehicles()[1].coord.t - w.vehicles()[0].coord.t)
                            >= wid + 0.3;
                        side_ticks += usize::from(in_dive && separated);
                        if release_gap {
                            w.driver_mut_for_tests(fol).unwrap().release_attack_gap_for_tests(in_dive && separated);
                        }
                        w.set_lateral_offset_target(fol, if in_dive { 3.0 * sign } else { 0.0 });
                        let scale = if sb > on - 60.0 && sb < apex_s { Some(f) } else { None };
                        w.driver_mut_for_tests(fol).unwrap().set_brake_scale_for_tests(scale);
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
                        if in_dive && first_conflict.is_none() && d.abs() <= len + 0.5 && lat <= wid + 0.3 {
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
        w.spawn_with_driver(sim_core::variants::variant_params(0), s, t, m, sim_core::rng::driver_rng(&race, VehicleId(0)))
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
                let far: Vec<_> = dev.iter().filter(|x| x.1.abs() > 0.5).map(|x| format!("{}:{:+.1}", x.0, x.1)).collect();
                println!("LINE pace {pace} lap {:.2}: outside(+) {far:?}", (tick - start.unwrap()) as f64 / 60.0);
                break;
            }
        }
    }
}
