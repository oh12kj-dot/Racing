//! Overtaking v2 Stage 0 (docs/overtaking-v2.md 6.12): the passing threshold `delta*`.
//!
//! Measurement only (no behaviour change). The same car (`gt_proto_a`) twice; the lead at pace
//! `LEAD_PACE`, the follower behind at a pace whose solo lap is faster by 0.3 / 0.6 / 1.0 / 1.5 /
//! 2.5 s. Each duel runs about 7 laps with the attack commits on. Reported per difference: the
//! lap of the first lasting pass, the settled Pressure time gap, the speed ratio to the
//! follower's own solo speed at the same station, and confidence in corners.
//!
//! Run: `cargo test --release -p sim-core --test overtaking_stage0 -- --ignored --nocapture`.

use sim_core::{DriverModel, EngagementPhase, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_track::load_track;
use std::path::PathBuf;

const LEAD_PACE: f64 = 0.3;
const DELTAS_S: [f64; 5] = [0.3, 0.6, 1.0, 1.5, 2.5];
const PACE_GRID: [f64; 8] = [0.0, 0.15, 0.3, 0.45, 0.6, 0.75, 0.9, 1.0];
const BIN_M: f64 = 5.0;
/// The follower starts this far behind the lead (centre, along the track) [m].
const START_BEHIND_M: f64 = 60.0;
const DUEL_LAPS: u32 = 7;
/// A pass lasts when the follower stays ahead this long [ticks] (10 s).
const PASS_HOLD_TICKS: u64 = 600;
const CORNER_KAPPA: f64 = 0.01;

/// Braking skills of the lead and the follower (`STAGE0_BRAKING = "lead,follower"`; default 1,1).
fn braking() -> (f64, f64) {
    std::env::var("STAGE0_BRAKING")
        .ok()
        .and_then(|v| {
            let (a, b) = v.split_once(',')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        })
        .unwrap_or((1.0, 1.0))
}

fn model(pace: f64, braking_skill: f64) -> DriverModel {
    DriverModel {
        pace,
        braking_skill,
        cornering_skill: 1.0,
        error_rate: 0.0,
        aggression: 1.0,
        overtaking_skill: 1.0,
        risk_tolerance: 0.5,
        ..DriverModel::balanced()
    }
}

fn world(cars: &[(f64, f64, f64)]) -> World {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads");
    let mut w = World::new(track);
    w.set_attack_commits_enabled(true);
    if std::env::var("STAGE0_PMISTAKE").as_deref() == Ok("1") {
        w.set_pressure_mistakes_enabled(true);
    }
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    let race = Rng::from_seed(0x0E20_5000);
    for (i, &(pace, back, braking_skill)) in cars.iter().enumerate() {
        let s = w.track().wrap_s(w.track().start_finish_s() - 52.0 - back);
        let t = w.racing_line().unwrap().trajectory().t_at(s);
        let id = w
            .spawn_with_driver(
                sim_core::variants::variant_params(0),
                s,
                t,
                model(pace, braking_skill),
                sim_core::rng::driver_rng(&race, VehicleId(i)),
            )
            .expect("spawn");
        assert_eq!(id, VehicleId(i));
    }
    w
}

/// Solo run: the third lap's time and the speed by station bin of that lap.
fn solo(pace: f64, braking_skill: f64) -> (f64, Vec<f64>) {
    let mut w = world(&[(pace, 0.0, braking_skill)]);
    let len = w.track().length();
    let nb = (len / BIN_M).ceil() as usize;
    let mut bins = vec![0.0; nb];
    let mut cnt = vec![0u32; nb];
    let mut lap_start = None;
    let mut lap_time = f64::NAN;
    for tick in 0..60 * 400u64 {
        w.step_sim_tick();
        let e = &w.vehicles()[0];
        if e.laps_completed == 3 && lap_start.is_none() {
            lap_start = Some(tick);
        }
        if e.laps_completed == 3 {
            let b = ((e.coord.s.rem_euclid(len)) / BIN_M) as usize % nb;
            bins[b] += e.vehicle.state().forward_speed();
            cnt[b] += 1;
        }
        if e.laps_completed == 4 {
            lap_time = (tick - lap_start.unwrap()) as f64 / 60.0;
            break;
        }
    }
    let v: Vec<f64> = bins
        .iter()
        .zip(&cnt)
        .map(|(s, &c)| if c > 0 { s / c as f64 } else { f64::NAN })
        .collect();
    (lap_time, v)
}

/// 6.41 CUE2: the braking onset in the hairpin approach from a solo lap: from s 2900 the running
/// maximum speed, onset = first station where the speed is 2 m/s below it (third lap).
fn solo_onset(pace: f64, braking_skill: f64) -> f64 {
    let mut w = world(&[(pace, 0.0, braking_skill)]);
    let mut vmax = f64::NEG_INFINITY;
    for _ in 0..60 * 400u64 {
        w.step_sim_tick();
        let e = &w.vehicles()[0];
        if e.laps_completed != 3 {
            continue;
        }
        let (x, v) = (e.coord.s, e.vehicle.state().forward_speed());
        if (2900.0..=3270.0).contains(&x) {
            vmax = vmax.max(v);
            if v <= vmax - 2.0 {
                return x;
            }
        }
    }
    f64::NAN
}

fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

#[test]
#[ignore = "overtaking v2 Stage 0 measurement"]
fn stage0_passing_threshold() {
    let (b_lead, b_fol) = braking();
    println!("BRAKING lead {b_lead} follower {b_fol}");
    // Calibrated with the follower's braking skill; the lead's own solo lap is printed below.
    let cal: Vec<(f64, f64)> = PACE_GRID.iter().map(|&p| (p, solo(p, b_fol).0)).collect();
    for (p, t) in &cal {
        println!("SOLO pace {p:.2} lap {t:.2} s");
    }
    let lap_of = |p: f64| -> f64 {
        for k in 0..cal.len() - 1 {
            let (p0, t0) = cal[k];
            let (p1, t1) = cal[k + 1];
            if p >= p0 && p <= p1 {
                return t0 + (t1 - t0) * (p - p0) / (p1 - p0);
            }
        }
        f64::NAN
    };
    let lead_lap = solo(LEAD_PACE, b_lead).0;
    println!("LEAD solo lap {lead_lap:.2} s (follower calibration at that pace {:.2} s)", lap_of(LEAD_PACE));
    let only: Option<f64> = std::env::var("STAGE0_DELTA").ok().and_then(|v| v.parse().ok());
    let list: Vec<f64> = only.map_or(DELTAS_S.to_vec(), |o| vec![o]);
    for &delta in &list {
        if only.is_some_and(|o| (o - delta).abs() > 1e-9) {
            continue;
        }
        // The pace whose solo lap is `delta` faster (linear between grid points).
        let want = lead_lap - delta;
        let mut pace = f64::NAN;
        for k in 0..cal.len() - 1 {
            let (p0, t0) = cal[k];
            let (p1, t1) = cal[k + 1];
            if (want <= t0 && want >= t1) || (want >= t0 && want <= t1) {
                pace = p0 + (p1 - p0) * (want - t0) / (t1 - t0);
                break;
            }
        }
        if !pace.is_finite() {
            println!("DELTA {delta:.1} s/lap: no pace reaches it (fastest solo {:.2} s)", cal.last().unwrap().1);
            continue;
        }
        let (_, v_solo) = solo(pace, b_fol);
        let mut w = world(&[(LEAD_PACE, 0.0, b_lead), (pace, START_BEHIND_M, b_fol)]);
        // 6.39 step M: `STAGE0_PAUSE=1` pauses the follower's commits (switch on otherwise);
        // `STAGE0_LAPS` duel laps; at the lead's crossing of each station of `STAGE0_STATIONS`
        // the follower's phase, centre gap, speeds, offset and held-up fraction are printed.
        if std::env::var("STAGE0_PAUSE").is_ok() {
            w.driver_mut_for_tests(VehicleId(1)).unwrap().pause_attack_commits_for_tests(true);
        }
        let duel_laps: u32 = std::env::var("STAGE0_LAPS").ok().and_then(|v| v.parse().ok()).unwrap_or(DUEL_LAPS);
        let stations: Vec<f64> = std::env::var("STAGE0_STATIONS")
            .ok()
            .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
            .unwrap_or_default();
        let mut prev_lead_s = w.vehicles()[0].coord.s;
        // 6.40 step 2 (measurement): per lap, the peak of `v_free - v` of the follower in the
        // hairpin braking zone (s 3188-3266) on ticks in Pressure bound by the lead.
        let mut cue_peak = f64::NEG_INFINITY;
        let mut cue_lap = 0u32;
        let s_own = solo_onset(pace, b_fol);
        let (mut l_vmax, mut l_onset_done, mut l_lap) = (f64::NEG_INFINITY, false, u32::MAX);
        if !stations.is_empty() {
            let line = w.racing_line().unwrap();
            let mut x = 2760.0;
            while x <= 3000.0 {
                println!("PROFILE s {x:.0} v {:.2} kappa {:.5}", line.speed_profile().v_at(x), line.trajectory().curvature_at(x));
                x += 10.0;
            }
        }
        let len = w.track().length();
        let nb = v_solo.len();
        let mut ahead_since: Option<u64> = None;
        let mut pass_lap = None;
        let (mut gaps, mut ratios, mut conf_corner) = (Vec::new(), Vec::new(), Vec::new());
        // Speed ratio by section: corner (|kappa| > CORNER_KAPPA), braking (the solo speed falls
        // over the next bin), straight (the rest); and the follower's wake multipliers.
        let (mut r_corner, mut r_brake, mut r_straight) = (Vec::new(), Vec::new(), Vec::new());
        let mut cl_rear = Vec::new();
        // In braking sections: which limit binds the follower (v_safe, the gap law, or free).
        let (mut b_safe, mut b_gap, mut b_free) = (0u32, 0u32, 0u32);
        let mut pressure_ticks = 0u64;
        let mut tick = 0u64;
        let mut bz_prev_s0 = true;
        let mut last_lap = 0u32;
        let mut last_onsets = 0u32;
        let mut lead_v: std::collections::VecDeque<(f64, i8, f64)> = std::collections::VecDeque::new();
        let (mut all_ticks, mut safe_ticks, mut safe_cut) = ([0u64; 2], [0u64; 2], [0.0f64; 2]);
        // Time lost against the solo lap while behind within 1.5 s, by section [s]:
        // corner, braking, straight; and the time spent there.
        let (mut lost, mut spent) = ([0.0f64; 3], 0.0f64);
        let mut cause_lost = [[0.0f64; 4]; 3];
        let mut phases: std::collections::BTreeMap<String, u64> = std::collections::BTreeMap::new();
        let mut trace_left: u32 = if std::env::var("STAGE0_WHY").is_ok() && (delta - 1.0).abs() < 1e-9 { 400 } else { 0 };
        while w.vehicles()[0].laps_completed < duel_laps && tick < 60 * 1300 {
            w.step_sim_tick();
            tick += 1;
            let (l, f) = (&w.vehicles()[0], &w.vehicles()[1]);
            let pos = |e: &sim_core::VehicleEntry| e.laps_completed as f64 * len + e.coord.s;
            // 6.21 check: the bumper gap when the follower enters a braking zone (per zone entry).
            {
                let prof = w.racing_line().unwrap().speed_profile();
                let x = f.coord.s;
                let bz = prof.v_at(w.track().wrap_s(x + 5.0)) < prof.v_at(w.track().wrap_s(x)) - 1e-6;
                if bz && !bz_prev_s0 {
                    println!("BZ delta {delta:.1} lap {} s {x:.0} bumper {:.2} phase {:?}", f.laps_completed, pos(l) - pos(f) - 4.72, w.driver(sim_core::VehicleId(1)).and_then(|d| d.engagement()).map(|b| b.phase));
                }
                bz_prev_s0 = bz;
            }
            {
                let d1 = w.driver(VehicleId(1)).unwrap();
                let x = f.coord.s;
                if x >= 3188.0 && x <= 3266.0 && d1.engagement().is_some_and(|b| b.phase == EngagementPhase::Pressure) {
                    let (v_free, v_gap) = d1.gap_speeds();
                    let (v_safe, car) = d1.safe_bound();
                    let bound = (v_gap.is_finite() && v_gap < v_free) || (car == Some(0) && v_safe < v_free);
                    if bound {
                        cue_peak = cue_peak.max(v_free - f.vehicle.state().forward_speed());
                    }
                }
                if f.laps_completed != cue_lap {
                    println!("CUE delta {delta:.1} lap {cue_lap} peak {cue_peak:.2}");
                    cue_lap = f.laps_completed;
                    cue_peak = f64::NEG_INFINITY;
                }
            }
            {
                // 6.41 CUE2: the lead's onset by the same rule, per lap.
                if l.laps_completed != l_lap {
                    l_lap = l.laps_completed;
                    l_vmax = f64::NEG_INFINITY;
                    l_onset_done = false;
                }
                let (x, v) = (l.coord.s, l.vehicle.state().forward_speed());
                if !l_onset_done && (2900.0..=3270.0).contains(&x) {
                    l_vmax = l_vmax.max(v);
                    if v <= l_vmax - 2.0 {
                        l_onset_done = true;
                        let d1 = w.driver(VehicleId(1)).unwrap();
                        let gap = pos(l) - pos(f);
                        let valid = d1
                            .engagement()
                            .is_some_and(|b| b.phase == EngagementPhase::Pressure && b.opponent == 0)
                            && gap <= 25.0;
                        println!(
                            "CUE2 delta {delta:.1} lap {} s_lead {x:.1} s_own {s_own:.1} zone_adv {:.1} valid {valid} gap {gap:.1}",
                            l.laps_completed,
                            s_own - x
                        );
                    }
                }
            }
            for &st in &stations {
                if prev_lead_s < st && l.coord.s >= st {
                    let d1 = w.driver(VehicleId(1)).unwrap();
                    let es = d1.engagement_status();
                    println!(
                        "MST lap {} station {st:.0} phase {:?} centre_gap {:.2} vL {:.2} vF {:.2} f_off {:.2} held {:?}",
                        l.laps_completed,
                        es.belief.map(|b| b.phase),
                        pos(l) - pos(f),
                        l.vehicle.state().forward_speed(),
                        f.vehicle.state().forward_speed(),
                        f.coord.t - w.racing_line().unwrap().trajectory().t_at(f.coord.s),
                        es.held_up_fraction
                    );
                }
            }
            let ahead = pos(f) > pos(l);
            match (ahead, ahead_since) {
                (true, None) => ahead_since = Some(tick),
                (false, _) => ahead_since = None,
                _ => {}
            }
            if pass_lap.is_none() && ahead_since.is_some_and(|t0| tick - t0 >= PASS_HOLD_TICKS) {
                pass_lap = Some(f.laps_completed);
            }
            prev_lead_s = l.coord.s;
            if l.laps_completed != last_lap {
                last_lap = l.laps_completed;
                println!(
                    "LAP delta {delta:.1} lead lap {} gap {:.1} m phase {:?} cum m_reached {} q {} attacks {} lead_mistakes {}",
                    last_lap,
                    pos(l) - pos(f) - 4.8,
                    w.driver(VehicleId(1)).unwrap().engagement().map(|b| b.phase),
                    w.driver(VehicleId(1)).unwrap().engagement_status().counters.m_reached,
                    w.driver(VehicleId(1)).unwrap().engagement_status().counters.q_reached,
                    w.driver(VehicleId(1)).unwrap().engagement_status().counters.attack_entries,
                    w.driver(VehicleId(0)).unwrap().pressure_mistakes()
                );
            }
            let ld0 = w.driver(VehicleId(0)).unwrap();
            lead_v.push_back((
                l.vehicle.state().forward_speed(),
                ld0.last_input().gear,
                ld0.last_input().throttle,
            ));
            if lead_v.len() > 40 {
                lead_v.pop_front();
            }
            let d = w.driver(VehicleId(1)).unwrap();
            let on = d.predictive_status().anomaly_onsets;
            if on != last_onsets {
                last_onsets = on;
                let ld = w.driver(VehicleId(0)).unwrap();
                println!(
                    "ONSET delta {delta:.1} tick {tick} lead s {:.1} v {:.1} brake {:.2} gap {:.1} m reason {:?}",
                    l.coord.s.rem_euclid(len),
                    l.vehicle.state().forward_speed(),
                    ld.last_input().brake,
                    pos(l) - pos(f) - 4.8,
                    d.predictive_status().onsets_by_reason,
                );
                let a: Vec<String> = lead_v
                    .iter()
                    .zip(lead_v.iter().skip(1))
                    .map(|(p, q)| format!("{:.1}/g{}/th{:.2}", (p.0 - q.0) * 60.0, q.1, q.2))
                    .collect();
                println!("  lead decel/gear/throttle over the last 40 ticks: {}", a.join(" "));
            }
            if !ahead && l.laps_completed >= 2 && f.laps_completed >= 2 {
                let vf = f.vehicle.state().forward_speed();
                let gap_s = (pos(l) - pos(f) - 4.8) / vf.max(1.0);
                let b = ((f.coord.s.rem_euclid(len)) / BIN_M) as usize % nb;
                if gap_s < 1.5 && v_solo[b].is_finite() && v_solo[b] > 1.0 && vf > 1.0 {
                    let ds = vf / 60.0;
                    let kap = w
                        .racing_line()
                        .unwrap()
                        .trajectory()
                        .curvature_at(f.coord.s.rem_euclid(len));
                    let next = v_solo[(b + 1) % nb];
                    let k = if kap.abs() > CORNER_KAPPA {
                        0
                    } else if next.is_finite() && next < v_solo[b] - 0.2 {
                        1
                    } else {
                        2
                    };
                    let ph = w.driver(VehicleId(1)).unwrap().engagement().map(|x| x.phase);
                    *phases.entry(format!("{ph:?}")).or_insert(0u64) += 1;
                    let dl = ds / vf - ds / v_solo[b];
                    lost[k] += dl;
                    spent += 1.0 / 60.0;
                    // Attribution of the loss of this tick (only where the follower is slower).
                    if dl > 0.0 {
                        let dr = w.driver(VehicleId(1)).unwrap();
                        let (v_free, _) = dr.gap_speeds();
                        let v_tgt = dr.plan().v_target;
                        let vs = v_solo[b];
                        let cause = if v_free < vs - 0.5 {
                            0 // the free target itself is lower than solo
                        } else if v_tgt < v_free - 0.5 {
                            1 // a cap below the free target
                        } else if v_tgt >= vs - 0.5 && vf < v_tgt - 0.5 {
                            2 // the target is there, the car does not reach it
                        } else {
                            3 // arrived slow / small
                        };
                        cause_lost[k][cause] += dl;
                        if trace_left > 0 && dl * 60.0 > 0.002 {
                            trace_left -= 1;
                            println!(
                                "WHY delta {delta:.1} tick {tick} s {:.0} sec {k} gap {gap_s:.2}s v {vf:.1} solo {vs:.1} free {v_free:.1} tgt {v_tgt:.1} safe {:.1} th {:.2} br {:.2} mode {:?} off {} cd {:.3} cause {cause} parts {:?}",
                                f.coord.s.rem_euclid(len),
                                dr.safe_bound().0,
                                dr.last_input().throttle,
                                dr.last_input().brake,
                                dr.intent().mode,
                                dr.plan().offset.is_some(),
                                w.aero_wake(VehicleId(1)).map_or(1.0, |x| x.cd_mult),
                                dr.free_parts().map(|x| (x * 10.0).round() / 10.0),
                            );
                        }
                    }
                }
            }
            // Every tick behind the lead (not only Pressure): does v_safe bind, and where.
            if !ahead && l.laps_completed >= 1 {
                let (v_free, _) = d.gap_speeds();
                let (v_safe, car) = d.safe_bound();
                let b = ((f.coord.s.rem_euclid(len)) / BIN_M) as usize % nb;
                let next = v_solo[(b + 1) % nb];
                let braking = next.is_finite() && v_solo[b].is_finite() && next < v_solo[b] - 0.2;
                let k = usize::from(braking);
                all_ticks[k] += 1;
                if v_safe < v_free - 0.05 && car == Some(0) {
                    safe_ticks[k] += 1;
                    safe_cut[k] += v_free - v_safe;
                }
            }
            if std::env::var("STAGE0_TRACE").is_ok() && delta > 2.0 && tick % 12 == 0 {
                let vf = f.vehicle.state().forward_speed();
                let gap = pos(l) - pos(f) - 4.8;
                if std::env::var("STAGE0_TRACE_ALL").is_ok() || (gap > -10.0 && gap < vf.max(1.0)) {
                    let (v_free, v_gap) = d.gap_speeds();
                    println!(
                        "TR {tick} lap {} s {:.0} gap {gap:.1} dt {:+.2} vf {vf:.1} vl {:.1} phase {:?} mode {:?} vfree {v_free:.1} vgap {v_gap:.1} vsafe {:.1} th {:.2} br {:.2}",
                        f.laps_completed,
                        f.coord.s.rem_euclid(len),
                        f.coord.t - l.coord.t,
                        l.vehicle.state().forward_speed(),
                        d.engagement().map(|b| b.phase),
                        d.intent().mode,
                        d.safe_bound().0,
                        d.last_input().throttle,
                        d.last_input().brake,
                    );
                }
            }
            let in_pressure = d
                .engagement()
                .is_some_and(|b| b.phase == EngagementPhase::Pressure);
            if !ahead && in_pressure && l.laps_completed >= 1 {
                pressure_ticks += 1;
                let vf = f.vehicle.state().forward_speed();
                let gap = pos(l) - pos(f) - 4.8;
                gaps.push(gap / vf.max(1.0));
                let b = ((f.coord.s.rem_euclid(len)) / BIN_M) as usize % nb;
                let kappa_here = w
                    .racing_line()
                    .unwrap()
                    .trajectory()
                    .curvature_at(f.coord.s.rem_euclid(len));
                if v_solo[b].is_finite() && v_solo[b] > 1.0 {
                    let r = vf / v_solo[b];
                    ratios.push(r);
                    let next = v_solo[(b + 1) % nb];
                    if kappa_here.abs() > CORNER_KAPPA {
                        r_corner.push(r);
                    } else if next.is_finite() && next < v_solo[b] - 0.2 {
                        r_brake.push(r);
                        let (v_free, v_gap) = d.gap_speeds();
                        let (v_safe, _) = d.safe_bound();
                        if v_safe < v_free - 0.05 && v_safe <= v_gap {
                            b_safe += 1;
                        } else if v_gap < v_free - 0.05 {
                            b_gap += 1;
                        } else {
                            b_free += 1;
                        }
                    } else {
                        r_straight.push(r);
                    }
                }
                if let Some(wk) = w.aero_wake(VehicleId(1)) {
                    cl_rear.push(wk.cl_rear_mult);
                }
                let kappa = w
                    .racing_line()
                    .unwrap()
                    .trajectory()
                    .curvature_at(f.coord.s.rem_euclid(len));
                if kappa.abs() > CORNER_KAPPA {
                    conf_corner.push(d.confidence());
                }
            }
        }
        println!(
            "BIND delta {delta:.1}: v_safe from the lead binds on {:.1} % of non-braking ticks (mean cut {:.2} m/s) and {:.1} % of braking ticks (mean cut {:.2} m/s)",
            100.0 * safe_ticks[0] as f64 / all_ticks[0].max(1) as f64,
            safe_cut[0] / safe_ticks[0].max(1) as f64,
            100.0 * safe_ticks[1] as f64 / all_ticks[1].max(1) as f64,
            safe_cut[1] / safe_ticks[1].max(1) as f64,
        );
        let laps = spent / lead_lap.max(1.0);
        println!(
            "LOSS delta {delta:.1}: {laps:.2} laps within 1.5 s; time lost per lap vs solo: corner {:+.2} s, braking {:+.2} s, straight {:+.2} s, total {:+.2} s",
            lost[0] / laps.max(1e-9),
            lost[1] / laps.max(1e-9),
            lost[2] / laps.max(1e-9),
            (lost[0] + lost[1] + lost[2]) / laps.max(1e-9),
        );
        let nl = laps.max(1e-9);
        println!(
            "CAUSE delta {delta:.1} per lap [free-low, capped, not-reached, inherited]: corner {:?} braking {:?} straight {:?}",
            cause_lost[0].map(|x| (x / nl * 100.0).round() / 100.0),
            cause_lost[1].map(|x| (x / nl * 100.0).round() / 100.0),
            cause_lost[2].map(|x| (x / nl * 100.0).round() / 100.0),
        );
        let ec = w.driver(VehicleId(1)).unwrap().engagement_status().counters;
        println!(
            "PHASES delta {delta:.1} within 1.5 s: {phases:?}; assess entries {} pressure entries {} exits released {} dropped {}",
            ec.assess_entries, ec.pressure_entries, ec.pressure_exits_released, ec.beliefs_dropped
        );
        println!(
            "ANOM delta {delta:.1}: {:?}",
            w.driver(VehicleId(1)).unwrap().predictive_status()
        );
        let c = w.driver(VehicleId(1)).unwrap().engagement_status().counters;
        println!(
            "DELTA {delta:.1} s/lap: follower pace {pace:.3}; pass {}; Pressure ticks {pressure_ticks}; settled gap median {:.2} s; speed ratio median {:.3} (corner {:.3} n {}, braking {:.3} n {}, straight {:.3} n {}); cl_rear median {:.3}; braking binds safe {} gap {} free {}; corner confidence median {:.2}; attacks {} alongside {} completions {} not-in-tow {} no-advantage {}",
            pass_lap.map_or("none".to_string(), |l| format!("on lap {l}")),
            median(gaps),
            median(ratios),
            median(r_corner.clone()),
            r_corner.len(),
            median(r_brake.clone()),
            r_brake.len(),
            median(r_straight.clone()),
            r_straight.len(),
            median(cl_rear),
            b_safe,
            b_gap,
            b_free,
            median(conf_corner),
            c.attack_entries,
            c.alongside_entries,
            c.completions,
            c.refused_not_in_tow,
            c.refused_no_advantage,
        );
    }
}
