//! Read-only diagnostic for Phase 5 Amendment 3 item 6: can the attacker physically reach
//! `g_setup` behind the P5-1d lead, and what limits it? Ignored; run with
//! `cargo test --release -p sim-core --test diag_p5_reachability -- --ignored --nocapture`.
//! No production code is touched. The counterfactual "attacker without a Following term"
//! drives the attacker with a *shadow* `Driver` (same model, same rng) that is shown only
//! its own car (no neighbours); the physical aero wake is still applied by the World.

use sim_core::{ControlInput, Driver, DriverMode, DriverModel, RacingLine, VehicleId, World};
use sim_driver::{DriverObservation, NeighbourTruth};
use sim_math::{wrap_angle, Rng, Vec2, Vec3};
use sim_track::load_track;
use sim_vehicle::VehicleParams;
use std::path::PathBuf;

const SEED: u64 = 0x5100_0002;
static ATT_START_BITS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
fn att_start() -> f64 {
    let b = ATT_START_BITS.load(std::sync::atomic::Ordering::Relaxed);
    if b == 0 {
        ATT.s_from_sf
    } else {
        f64::from_bits(b)
    }
}

#[derive(Clone, Copy)]
struct Spec {
    s_from_sf: f64,
    pace: f64,
    aggression: f64,
    overtaking: f64,
}
const LEAD: Spec = Spec {
    s_from_sf: -52.0,
    pace: 0.0,
    aggression: 0.5,
    overtaking: 0.5,
};
const ATT: Spec = Spec {
    s_from_sf: -60.0,
    pace: 1.0,
    aggression: 1.0,
    overtaking: 1.0,
};
const SPECS: [Spec; 2] = [LEAD, ATT];

fn params() -> VehicleParams {
    VehicleParams::from_json_str(include_str!(
        "../../../assets/vehicles/gt_proto_a.spec.json"
    ))
    .unwrap()
}
fn model_of(c: &Spec) -> DriverModel {
    DriverModel {
        pace: c.pace,
        braking_skill: 1.0,
        cornering_skill: 1.0,
        error_rate: 0.0,
        aggression: c.aggression,
        overtaking_skill: c.overtaking,
        ..DriverModel::balanced()
    }
}

fn build(cars: &[usize], wake: bool) -> World {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .unwrap();
    let p = params();
    let mut w = World::new(track);
    w.attach_racing_line(RacingLine::generate(
        w.track(),
        &p,
        RacingLine::DEFAULT_STEP_M,
    ));
    w.set_aero_wake_enabled(wake);
    let race = Rng::from_seed(SEED);
    for &k in cars {
        let c = SPECS[k];
        let sfs = if k == 1 { att_start() } else { c.s_from_sf };
        let s = w.track().wrap_s(w.track().start_finish_s() + sfs);
        let t = w.racing_line().unwrap().trajectory().t_at(s);
        w.spawn_with_driver(
            p.clone(),
            s,
            t,
            model_of(&c),
            sim_core::rng::driver_rng(&race, VehicleId(k)),
        )
        .unwrap();
    }
    w
}

#[derive(Clone, Copy, Default)]
struct CarRec {
    s_unw: f64,
    s: f64,
    v: f64,
    thr: f64,
    brk: f64,
    v_free: f64,
    v_used: f64,
    cd: f64,
    clf: f64,
    clr: f64,
    following: bool,
    corner: bool,
    rel: f64,
    #[allow(dead_code)]
    has_gap: bool,
}

struct Trace {
    /// per tick, per car in the order of `cars`
    ticks: Vec<Vec<CarRec>>,
    contact_tick: Option<usize>,
}

fn is_corner(w: &World, s: f64) -> bool {
    let p = w.racing_line().unwrap().speed_profile();
    p.v_at(w.track().wrap_s(s + 5.0)) < p.v_at(s) - 1e-6
}

fn obb_overlap(w: &World) -> bool {
    struct O {
        c: Vec2,
        f: Vec2,
        r: Vec2,
        hl: f64,
        hw: f64,
    }
    let os: Vec<O> = w
        .vehicles()
        .iter()
        .map(|e| {
            let st = e.vehicle.state();
            let f = (st.orientation * Vec3::X)
                .xz()
                .try_normalize()
                .unwrap_or(Vec2::X);
            let d = e.vehicle.params().dimensions;
            O {
                c: st.position.xz(),
                f,
                r: f.perp(),
                hl: d.length * 0.5,
                hw: d.width * 0.5,
            }
        })
        .collect();
    if os.len() < 2 {
        return false;
    }
    let (a, b) = (&os[0], &os[1]);
    let rad = |o: &O, ax: Vec2| o.f.dot(ax).abs() * o.hl + o.r.dot(ax).abs() * o.hw;
    let d = b.c - a.c;
    [a.f, a.r, b.f, b.r]
        .iter()
        .all(|&ax| rad(a, ax) + rad(b, ax) - d.dot(ax).abs() > 0.0)
}

/// `shadow_idx`: index (into `cars`) of the car driven by a shadow free-air driver.
fn run(
    cars: &[usize],
    wake: bool,
    shadow: Option<usize>,
    hold: bool,
    max_ticks: usize,
    stop_laps: Option<f64>,
) -> Trace {
    let mut w = build(cars, wake);
    let p = params();
    let race = Rng::from_seed(SEED);
    let mut shadow_drv: Option<Driver> = shadow.map(|i| {
        Driver::new(
            model_of(&SPECS[cars[i]]),
            &p,
            sim_core::rng::driver_rng(&race, VehicleId(cars[i])),
        )
        .unwrap()
    });
    let n = cars.len();
    let mut prev_s: Vec<f64> = w.vehicles().iter().map(|e| e.coord.s).collect();
    let mut unw: Vec<f64> = prev_s.clone();
    let len = w.track().length();
    let mut ticks = Vec::new();
    let mut contact_tick = None;
    let mut last_in: Vec<ControlInput> = vec![ControlInput::default(); n];
    for k in 0..max_ticks {
        let mut ov: Vec<Option<ControlInput>> = vec![None; n];
        if let (Some(i), Some(d)) = (shadow, shadow_drv.as_mut()) {
            let e = &w.vehicles()[i];
            let s = w.track().wrap_s(e.coord.s);
            let frame = w.track().frame_at(s);
            let v = e.vehicle.state().velocity;
            let dims = e.vehicle.params().dimensions;
            let nt = [NeighbourTruth {
                id: i as u32,
                s,
                t: e.coord.t,
                speed: e.vehicle.state().forward_speed(),
                s_dot: v.dot(frame.tangent),
                t_dot: v.dot(frame.lateral),
                yaw_rel: wrap_angle(
                    e.vehicle.state().yaw() - (-frame.tangent.z).atan2(frame.tangent.x),
                ),
                half_length: dims.length * 0.5,
                half_width: dims.width * 0.5,
            }];
            let line = w.racing_line().unwrap();
            let obs = DriverObservation {
                sim_tick: w.sim_tick(),
                blue_flag: None,
                track: w.track(),
                corridor: line.corridor(),
                trajectory: line.trajectory(),
                speed_profile: line.speed_profile(),
                state: e.vehicle.state(),
                coord: e.coord,
                neighbours: &nt,
                ego_id: i as u32,
                race_car_count: n as u32,
                target_offset_m: 0.0,
                traffic_candidates: &[],
                ego_half_length: dims.length * 0.5,
                ego_half_width: dims.width * 0.5,
                own_aero_wake: w
                    .aero_wake(VehicleId(i))
                    .unwrap_or(sim_vehicle::AeroWake::NEUTRAL),
                laps_completed: &[],
            };
            let mut inp = d.update(&obs);
            if hold && n == 2 {
                // test-only emulation of 'target gap fixed at g_setup': once the true centre gap
                // to the other car (index 0) is within g_setup + 3 m, lift; within g_setup - 2 m, brake.
                let gap_true = w.track().signed_delta_s(e.coord.s, w.vehicles()[0].coord.s);
                let g_set = 6.0 + 0.30 * e.vehicle.state().forward_speed();
                if gap_true > 0.0 && gap_true <= g_set + 3.0 {
                    inp.throttle = 0.0;
                    inp.brake = if gap_true < g_set - 2.0 { 0.4 } else { 0.0 };
                }
            }
            ov[i] = Some(inp);
            last_in[i] = inp;
        }
        w.step_sim_tick_with_overrides(&ov);
        let mut row = Vec::with_capacity(n);
        for i in 0..n {
            let e = &w.vehicles()[i];
            unw[i] += w.track().signed_delta_s(prev_s[i], e.coord.s);
            prev_s[i] = e.coord.s;
            let wk = w
                .aero_wake(VehicleId(i))
                .unwrap_or(sim_vehicle::AeroWake::NEUTRAL);
            let (inp, vf, vu, fol) = if shadow == Some(i) {
                let d = shadow_drv.as_ref().unwrap();
                let (a, b) = d.target_speeds();
                (last_in[i], a, b, false)
            } else {
                let d = w.driver(VehicleId(i)).unwrap();
                let (a, b) = d.target_speeds();
                (
                    d.last_input(),
                    a,
                    b,
                    d.intent().mode == DriverMode::Following,
                )
            };
            let s = w.track().wrap_s(e.coord.s);
            row.push(CarRec {
                s_unw: unw[i],
                s,
                v: e.vehicle.state().forward_speed(),
                thr: inp.throttle,
                brk: inp.brake,
                v_free: vf,
                v_used: vu,
                cd: wk.cd_mult,
                clf: wk.cl_front_mult,
                clr: wk.cl_rear_mult,
                following: fol,
                corner: is_corner(&w, s),
                rel: if shadow == Some(i) {
                    0.0
                } else {
                    w.driver(VehicleId(i))
                        .unwrap()
                        .gap()
                        .map(|g| g.relative_speed)
                        .unwrap_or(0.0)
                },
                has_gap: shadow != Some(i) && w.driver(VehicleId(i)).unwrap().gap().is_some(),
            });
        }
        if contact_tick.is_none() && n == 2 && obb_overlap(&w) {
            contact_tick = Some(k);
        }
        ticks.push(row);
        if let Some(l) = stop_laps {
            if unw[0] >= w.track().start_finish_s() + l * len {
                break;
            }
        }
    }
    Trace {
        ticks,
        contact_tick,
    }
}

fn t_of(k: usize) -> f64 {
    (k + 1) as f64 / 60.0
}

#[test]
#[ignore]
fn p5_reachability_diag() {
    let w0 = build(&[0], true);
    let len = w0.track().length();
    let sf = w0.track().start_finish_s();
    println!("track length {len:.1} m, sf {sf:.1}");
    let prof = w0.racing_line().unwrap().speed_profile();
    // profile corners: local minima below 45 m/s (5 m scan)
    let mut minima = Vec::new();
    let mut s = 0.0;
    while s < len {
        let v = prof.v_at(s);
        if v < 45.0
            && v <= prof.v_at(w0.track().wrap_s(s - 5.0))
            && v < prof.v_at(w0.track().wrap_s(s + 5.0))
        {
            minima.push((s, v));
        }
        s += 5.0;
    }

    // ---- Check 1: free air, each car alone, 3 laps ----
    let lead = run(&[0], true, None, false, 60 * 600, Some(3.0));
    let att = run(&[1], true, None, false, 60 * 600, Some(3.0));
    println!("== CHECK 1 free-air ==");
    let lap_times = |tr: &Trace| -> Vec<f64> {
        let mut out = Vec::new();
        let mut k0 = None;
        let mut next = 0;
        for (k, r) in tr.ticks.iter().enumerate() {
            while r[0].s_unw >= sf + next as f64 * len {
                if let Some(a) = k0 {
                    out.push(t_of(k) - t_of(a));
                }
                k0 = Some(k);
                next += 1;
            }
        }
        out
    };
    let lt_l = lap_times(&lead);
    let lt_a = lap_times(&att);
    println!(
        "lap times (crossing-to-crossing) lead {:?}",
        lt_l.iter()
            .map(|x| (x * 100.0).round() / 100.0)
            .collect::<Vec<_>>()
    );
    println!(
        "lap times attacker {:?}",
        lt_a.iter()
            .map(|x| (x * 100.0).round() / 100.0)
            .collect::<Vec<_>>()
    );
    // speed at s on the last full lap (unwrapped s in [sf+len, sf+2len))
    let speed_at = |tr: &Trace, s_target: f64, lap: f64| -> f64 {
        let target = sf + lap * len + ((s_target - sf).rem_euclid(len));
        for r in &tr.ticks {
            if r[0].s_unw >= target {
                return r[0].v;
            }
        }
        f64::NAN
    };
    for st in [3640.0, 3700.0, 330.0, 1900.0, 3310.0] {
        println!(
            "speed @s={st}: lead {:.2} att {:.2} (lap2) | profile {:.2}",
            speed_at(&lead, st, 1.0),
            speed_at(&att, st, 1.0),
            prof.v_at(st)
        );
    }
    println!("profile corners (s, v_profile) -> free-air min speed in +-30 m, lap 2: lead / att");
    for (s, vp) in &minima {
        let mn = |tr: &Trace| -> f64 {
            let mut m = f64::INFINITY;
            for r in &tr.ticks {
                let rel = (r[0].s_unw - sf - len).rem_euclid(len);
                let d = ((rel - (s - sf).rem_euclid(len)) + len * 1.5).rem_euclid(len) - len * 0.5;
                if r[0].s_unw >= sf + len && r[0].s_unw < sf + 2.0 * len && d.abs() <= 30.0 {
                    m = m.min(r[0].v);
                }
            }
            m
        };
        println!(
            "  s={s:6.0} vprof {vp:5.1}  lead {:5.1} att {:5.1}  ratio {:.3}",
            mn(&lead),
            mn(&att),
            mn(&att) / mn(&lead)
        );
    }
    // 10 equal sectors, lap 2
    let sect = |tr: &Trace| -> Vec<f64> {
        let mut t_at = [f64::NAN; 11];
        for (k, r) in tr.ticks.iter().enumerate() {
            for (j, slot) in t_at.iter_mut().enumerate() {
                if slot.is_nan() && r[0].s_unw >= sf + len + j as f64 * len / 10.0 {
                    *slot = t_of(k);
                }
            }
        }
        (0..10).map(|j| t_at[j + 1] - t_at[j]).collect()
    };
    let (sl, sa) = (sect(&lead), sect(&att));
    println!(
        "sector times lap 2 (s from sf in {:.0} m steps) lead / att / delta:",
        len / 10.0
    );
    for j in 0..10 {
        println!("  sec{j} {:.2} {:.2} {:+.2}", sl[j], sa[j], sa[j] - sl[j]);
    }
    // free-air potential gap: lead_unw(t) - att_unw(t)
    println!("free-air gap (lead ahead of att, centre) by time:");
    let mut line = String::new();
    for sec in (0..=120).step_by(10) {
        let k = (sec * 60).max(1) as usize - 1;
        if k < lead.ticks.len() && k < att.ticks.len() {
            line += &format!(
                " t{sec}:{:.0}",
                lead.ticks[k][0].s_unw - att.ticks[k][0].s_unw
            );
        }
    }
    println!("{line}");
    // throttle full fraction in free-air for att: on straights
    let frac = |tr: &Trace, corner: bool| -> (f64, f64, f64) {
        let (mut n, mut tf, mut bf) = (0.0, 0.0, 0.0);
        for r in &tr.ticks {
            if r[0].corner == corner {
                n += 1.0;
                if r[0].thr >= 0.99 {
                    tf += 1.0;
                }
                if r[0].brk > 0.05 {
                    bf += 1.0;
                }
            }
        }
        (n, tf / n, bf / n)
    };
    for (nm, tr) in [("lead", &lead), ("att", &att)] {
        let (a, b, c) = frac(tr, false);
        let (d, e, f) = frac(tr, true);
        println!("{nm} free-air: straight n={a} thr>=.99 {b:.2} brk {c:.2} | corner n={d} thr>=.99 {e:.2} brk {f:.2}");
    }

    // ---- Check 2: two cars as fixture ----
    println!("== CHECK 2 two cars (fixture config) ==");
    let two = run(&[0, 1], true, None, false, 7200, None);
    report_two("fixture", &two, &lead, &att);

    // ---- Check 3 ----
    println!("== CHECK 3 counterfactuals ==");
    let nw = run(&[0, 1], false, None, false, 7200, None);
    report_two("wake OFF (default drivers)", &nw, &lead, &att);
    let sh = run(&[0, 1], true, Some(1), false, 7200, None);
    report_two("att = shadow free-air driver, wake ON", &sh, &lead, &att);
    let shn = run(&[0, 1], false, Some(1), false, 7200, None);
    report_two("att = shadow free-air driver, wake OFF", &shn, &lead, &att);
    let hd = run(&[0, 1], true, Some(1), true, 7200, None);
    report_two(
        "att = shadow free-air + hold at g_setup (wake ON)",
        &hd,
        &lead,
        &att,
    );
    let hdn = run(&[0, 1], false, Some(1), true, 7200, None);
    report_two(
        "att = shadow free-air + hold at g_setup (wake OFF)",
        &hdn,
        &lead,
        &att,
    );
}

fn gaps(tr: &Trace) -> Vec<f64> {
    tr.ticks.iter().map(|r| r[0].s_unw - r[1].s_unw).collect()
}

fn bins(tr: &Trace, sf: f64, len: f64) -> Vec<f64> {
    let mut b = vec![f64::NAN; (len / 10.0).ceil() as usize + 1];
    for r in &tr.ticks {
        if r[0].s_unw >= sf + len && r[0].s_unw < sf + 2.0 * len {
            let k = (r[0].s / 10.0) as usize;
            if b[k].is_nan() {
                b[k] = r[0].v;
            }
        }
    }
    b
}

fn report_two(name: &str, tr: &Trace, lead_free: &Trace, att_free: &Trace) {
    let len = 4139.1;
    let (bl, ba) = (bins(lead_free, 0.0, len), bins(att_free, 0.0, len));
    let g = gaps(tr);
    let (mut mn, mut mnk) = (f64::INFINITY, 0);
    for (k, x) in g.iter().enumerate() {
        if k > 600 && *x < mn {
            mn = *x;
            mnk = k;
        }
    }
    let mn_all = g.iter().cloned().fold(f64::INFINITY, f64::min);
    println!("-- {name}: min gap (t>10s) {mn:.1} m @t={:.1}s (v_att {:.1} v_lead {:.1}); overall min {mn_all:.1}; contact {:?}",
        t_of(mnk), tr.ticks[mnk][1].v, tr.ticks[mnk][0].v, tr.contact_tick.map(|k| (k, t_of(k))));
    let mut line = String::new();
    for sec in (0..=120).step_by(10) {
        let k = (sec * 60).max(1) as usize - 1;
        if k < g.len() {
            line += &format!(" t{sec}:{:.0}", g[k]);
        }
    }
    println!("   gap by time:{line}");
    for (label, filt) in [("gap<60 all", 0), ("att Following", 1)] {
        for corner in [false, true] {
            // sums: n, dv, dgap, held, held_mag, thr_a, thr_l, brk_a, e_a, acc_a, acc_l, ratio_a, ratio_l, v_a, v_l, cd, clf, clr, rel
            let mut x = [0.0f64; 19];
            for k in 1..tr.ticks.len() {
                let (l, a) = (&tr.ticks[k][0], &tr.ticks[k][1]);
                let gp = l.s_unw - a.s_unw;
                if !(0.0..=60.0).contains(&gp) {
                    continue;
                }
                if filt == 1 && !a.following {
                    continue;
                }
                if a.corner != corner {
                    continue;
                }
                let (pl, pa) = (&tr.ticks[k - 1][0], &tr.ticks[k - 1][1]);
                x[0] += 1.0;
                x[1] += a.v - l.v;
                x[2] += gp - (pl.s_unw - pa.s_unw);
                if a.v_used < a.v_free - 0.01 {
                    x[3] += 1.0;
                    x[4] += a.v_free - a.v_used;
                }
                x[5] += a.thr;
                x[6] += l.thr;
                x[7] += a.brk;
                x[8] += a.v_used - a.v;
                x[9] += (a.v - pa.v) * 60.0;
                x[10] += (l.v - pl.v) * 60.0;
                let (fa, fl) = (ba[(a.s / 10.0) as usize], bl[(l.s / 10.0) as usize]);
                if fa.is_finite() {
                    x[11] += a.v / fa;
                } else {
                    x[11] += 1.0;
                }
                if fl.is_finite() {
                    x[12] += l.v / fl;
                } else {
                    x[12] += 1.0;
                }
                x[13] += a.v;
                x[14] += l.v;
                x[15] += a.cd;
                x[16] += a.clf;
                x[17] += a.clr;
                x[18] += a.rel;
            }
            let n = x[0];
            let nm = if corner { "corner" } else { "straight" };
            if n == 0.0 {
                println!("   [{label}] {nm} n=0");
                continue;
            }
            println!(
                "   [{label}] {nm:8} {:.0}s v_a {:.1} v_l {:.1} dv {:+.2} | gap chg {:+.1} m | held {:.0}% (mean {:.1}) | thr a {:.2} l {:.2}, brk a {:.2} | (vused-v)_a {:+.1} | acc a {:+.2} l {:+.2} | v/v_freeair_at_s a {:.3} l {:.3} | cd {:.3} clF {:.3} clR {:.3} | perceived rel {:+.2}",
                n / 60.0, x[13] / n, x[14] / n, x[1] / n, x[2], 100.0 * x[3] / n, if x[3] > 0.0 { x[4] / x[3] } else { 0.0 },
                x[5] / n, x[6] / n, x[7] / n, x[8] / n, x[9] / n, x[10] / n, x[11] / n, x[12] / n, x[15] / n, x[16] / n, x[17] / n, x[18] / n
            );
        }
    }
}

/// Gap and speeds at each section transition of the attacker (straight->corner = brake onset,
/// corner->straight = exit), for ticks where the lead is within 80 m ahead.
fn cycles(name: &str, tr: &Trace, from_s: f64, to_s: f64) {
    println!("-- cycles {name}: [t s_att kind gap v_att v_lead vused_a-v_a e_lead thr_a]");
    let mut prev_corner = tr.ticks[0][1].corner;
    for k in 1..tr.ticks.len() {
        let (l, a) = (&tr.ticks[k][0], &tr.ticks[k][1]);
        let t = t_of(k);
        if t < from_s || t > to_s {
            prev_corner = a.corner;
            continue;
        }
        if a.corner != prev_corner {
            let kind = if a.corner { "BRAKE" } else { "EXIT " };
            println!("   t={t:6.1} s={:6.0} {kind} gap {:5.1} v_a {:5.1} v_l {:5.1} (vu-v)_a {:+5.1} (vu-v)_l {:+5.1} thr_a {:.2} thr_l {:.2} fol {}",
                a.s, l.s_unw - a.s_unw, a.v, l.v, a.v_used - a.v, l.v_used - l.v, a.thr, l.thr, a.following);
        }
        prev_corner = a.corner;
    }
}

#[test]
#[ignore]
fn p5_reachability_cycles() {
    let two = run(&[0, 1], true, None, false, 7200, None);
    cycles("fixture", &two, 20.0, 70.0);
    let hd = run(&[0, 1], true, Some(1), true, 7200, None);
    cycles("hold", &hd, 0.0, 60.0);
    println!("hold run time series (every 2 s): t gap v_a v_l thr_a brk_a corner");
    for sec in (0..=60).step_by(2) {
        let k = (sec * 60).max(1) as usize - 1;
        let (l, a) = (&hd.ticks[k][0], &hd.ticks[k][1]);
        println!(
            "   t={sec:3} gap {:7.1} v_a {:5.1} v_l {:5.1} thr {:.2} brk {:.2} corner {} s_a {:.0}",
            l.s_unw - a.s_unw,
            a.v,
            l.v,
            a.thr,
            a.brk,
            a.corner,
            a.s
        );
    }
}

#[test]
#[ignore]
fn p5_reachability_far_start() {
    // attacker starts 48 m behind the lead instead of 8 m (removes launch contact)
    ATT_START_BITS.store((-100.0f64).to_bits(), std::sync::atomic::Ordering::Relaxed);
    let (lf, af) = (
        run(&[0], true, None, false, 10, None),
        run(&[1], true, None, false, 10, None),
    );
    for (nm, tr) in [
        (
            "production attacker, start -100",
            run(&[0, 1], true, None, false, 7200, None),
        ),
        (
            "shadow free-air attacker (no Following, no hold), start -100",
            run(&[0, 1], true, Some(1), false, 7200, None),
        ),
    ] {
        report_two(nm, &tr, &lf, &af);
        let g = gaps(&tr);
        // first tick with gap <= g_setup (6 + 0.3 v) and gap>0, and <= 20 m; closing speed there
        let mut first_gs = None;
        let mut first20 = None;
        for (k, &gk) in g.iter().enumerate().skip(300) {
            let a = &tr.ticks[k][1];
            if gk > 0.0 {
                if first_gs.is_none() && gk <= 6.0 + 0.3 * a.v {
                    first_gs = Some(k);
                }
                if first20.is_none() && gk <= 20.0 {
                    first20 = Some(k);
                }
            }
        }
        for (lbl, f) in [("gap<=g_setup", first_gs), ("gap<=20m", first20)] {
            match f {
                Some(k) => println!(
                    "   first {lbl}: t={:.1}s gap {:.1} v_a {:.1} v_l {:.1} s_a {:.0} corner {}",
                    t_of(k),
                    g[k],
                    tr.ticks[k][1].v,
                    tr.ticks[k][0].v,
                    tr.ticks[k][1].s,
                    tr.ticks[k][1].corner
                ),
                None => println!("   first {lbl}: never"),
            }
        }
        let mn = g
            .iter()
            .enumerate()
            .skip(300)
            .filter(|(_, x)| **x > 0.0)
            .fold(
                (f64::INFINITY, 0),
                |m, (k, x)| if *x < m.0 { (*x, k) } else { m },
            );
        println!(
            "   min positive gap after 5s: {:.1} m at t={:.1}",
            mn.0,
            t_of(mn.1)
        );
    }
    if false {
        let _ = cycles;
    }
}
