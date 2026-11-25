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

const LEAD_PACE: f64 = 0.3;
const PACE_GRID: [f64; 8] = [0.0, 0.15, 0.3, 0.45, 0.6, 0.75, 0.9, 1.0];
const BUMPER_GAP_M: f64 = 2.5;
const RUN_TICKS: u64 = 60 * 90;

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
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    w
}

/// Spawn cars `(pace, s, rolling)`.
/// 6.27: `PLACED_SPECS = "lead,follower"` (variant indices: 0 A, 1 B, 2 C, 3 D); default A, A.
/// 6.36 step 1a: the scripted inside offset (`SCRIPT_OFFSET`, default 3 m).
fn script_off() -> f64 {
    std::env::var("SCRIPT_OFFSET").ok().and_then(|v| v.parse().ok()).unwrap_or(3.0)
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

#[test]
#[ignore = "overtaking v2 6.19 cheap check"]
fn placed_in_the_tow() {
    let cal: Vec<(f64, f64)> = if specs().is_some() { vec![(0.0, 0.0), (1.0, 0.0)] } else { PACE_GRID.iter().map(|&p| (p, solo_lap(p))).collect() };
    let lead_lap = solo_lap(LEAD_PACE);
    println!("LEAD solo lap {lead_lap:.2}");
    let len = base().track().length();
    let car_len = sim_core::variants::variant_params(0).dimensions.length;
    let car_w = sim_core::variants::variant_params(0).dimensions.width;
    let deltas: Vec<f64> = if specs().is_some() { vec![0.0] } else { vec![1.0, 1.5] };
    println!("SPECS {:?}", specs());
    for delta in deltas {
        let want = lead_lap - delta;
        let mut pace = if specs().is_some() { LEAD_PACE } else { f64::NAN };
        for k in 0..cal.len() - 1 {
            if specs().is_some() {
                break;
            }
            let ((p0, t0), (p1, t1)) = (cal[k], cal[k + 1]);
            if (want <= t0 && want >= t1) || (want >= t0 && want <= t1) {
                pace = p0 + (p1 - p0) * (want - t0) / (t1 - t0);
                break;
            }
        }
        println!("DELTA {delta:.1} follower pace {pace:.3}");
        let (mut n_q, mut n_bad, mut n_m) = (0, 0, 0);
        for k in 0..10 {
            let s_lead = 2400.0 + 50.0 * k as f64;
            let s_fol = s_lead - car_len - BUMPER_GAP_M;
            let mut w = world(&[(LEAD_PACE, s_lead, true), (pace, s_fol, true)]);
            let (mut contact_runs, mut in_contact, mut exc_ticks) = (0u32, false, 0u32);
            let mut first_q: Option<u64> = None;
            let mut min_ds = f64::INFINITY;
            let mut bz_prev = true;
            let mut prev_entries = 0u32;
            let mut commit_dv: Vec<String> = Vec::new();
            let mut bz_gaps: Vec<(f64, f64)> = Vec::new();
            let trace = std::env::var("PLACED_TRACE").ok().is_some_and(|v| v == format!("{delta}:{k}"));
            for tick in 0..RUN_TICKS {
                w.step_sim_tick();
                let (l, f) = (&w.vehicles()[0], &w.vehicles()[1]);
                let ds = w.track().signed_delta_s(f.coord.s, l.coord.s);
                let dt = (f.coord.t - l.coord.t).abs();
                min_ds = min_ds.min(ds.abs());
                {
                    let prof = w.racing_line().unwrap().speed_profile();
                    let x = f.coord.s;
                    let bz = prof.v_at(w.track().wrap_s(x + 5.0)) < prof.v_at(w.track().wrap_s(x)) - 1e-6;
                    if bz && !bz_prev && ds > 0.0 {
                        bz_gaps.push((x, ds - car_len));
                    }
                    bz_prev = bz;
                }
                let touching = ds.abs() < car_len && dt < car_w;
                if touching && !in_contact {
                    contact_runs += 1;
                }
                in_contact = touching;
                if !w.track().is_within_limits(f.coord) || !w.track().is_within_limits(l.coord) {
                    exc_ticks += 1;
                }
                if trace && (tick % 6 == 0 || (f.coord.s > 1325.0 && f.coord.s < 1375.0)) {
                    let d = w.driver(VehicleId(1)).unwrap();
                    let st = d.engagement_status();
                    if let Some(b) = st.belief {
                        let (vf, vg) = d.gap_speeds();
                        let (vs, _) = d.safe_bound();
                        let fp = d.free_parts();
                        let ld = w.driver(VehicleId(0)).unwrap();
                        println!(
                            "TR t {:.1} s {:.0} ph {:?} held {:?} ds {ds:.2} dt {:.2} vF {:.2} vL {:.2} vfree {vf:.2} vgap {vg:.2} vsafe {vs:.2} vx_bind {} parts [{:.1} {:.1} {:.1} {:.1} {:.1}] off {:?} lead_room {} armed_bind {} vs_car {:?} rejoin {:?} tl {:.2} tf {:.2} wl {:?}",
                            tick as f64 / 60.0, f.coord.s, b.phase, st.held_up_fraction.map(|x| (x * 100.0).round() / 100.0), f.coord.t - l.coord.t,
                            f.vehicle.state().forward_speed(), l.vehicle.state().forward_speed(),
                            st.counters.v_x_binding_ticks, fp[0], fp[1], fp[2], fp[3], fp[4],
                            st.target_offset.map(|x| (x * 100.0).round() / 100.0),
                            ld.engagement_status().counters.room_obligation_ticks, st.counters.v_x_binding_ticks, d.safe_bound().1, d.rejoin_status(), l.coord.t, f.coord.t, w.track().is_within_limits(f.coord),
                        );
                    }
                }
                {
                    let st = w.driver(VehicleId(1)).unwrap().engagement_status();
                    if st.counters.attack_entries > prev_entries {
                        prev_entries = st.counters.attack_entries;
                        let (l, f) = (&w.vehicles()[0], &w.vehicles()[1]);
                        commit_dv.push(format!(
                            "{:?}:{:.2}",
                            st.attack_kind,
                            f.vehicle.state().forward_speed() - l.vehicle.state().forward_speed()
                        ));
                    }
                }
                let c = w.driver(VehicleId(1)).unwrap().engagement_status().counters;
                if c.q_reached > 0 && first_q.is_none() {
                    first_q = Some(tick);
                }
            }
            let c = w.driver(VehicleId(1)).unwrap().engagement_status().counters;
            let pos = |e: &sim_core::VehicleEntry| e.laps_completed as f64 * len + e.coord.s;
            let ahead = pos(&w.vehicles()[1]) > pos(&w.vehicles()[0]);
            let q = c.q_reached > 0;
            n_q += u32::from(q);
            n_m += u32::from(c.m_reached > 0);
            n_bad += u32::from(contact_runs > 0 || exc_ticks > 0);
            println!(
                "PLACE delta {delta:.1} s_lead {s_lead:.0}: attacks {} dives {} M {} Q {} (first at {:.1} s, s {:.0}) completions {} aborts {} ahead_at_end {ahead} contact_runs {contact_runs} excursion_ticks {exc_ticks} min_centre_ds {min_ds:.2} commit_dv {:?} brake_zone_bumper_gaps {:?}",
                c.attack_entries,
                c.dive_entries,
                c.m_reached,
                c.q_reached,
                first_q.map_or(f64::NAN, |t| t as f64 / 60.0),
                s_lead,
                c.completions,
                c.aborts,
                commit_dv,
                bz_gaps.iter().map(|(x, g)| format!("{x:.0}:{g:.1}")).collect::<Vec<_>>(),
            );
        }
        println!("SUMMARY delta {delta:.1}: M in {n_m} of 10; Q in {n_q} of 10; placements with contact or excursion {n_bad}");
    }
}

/// Overtaking v2 6.30 scripted check: the follower already pulled out to the inside of the left
/// hairpin (+3 m), 5 m bumper behind, commits off (no `v_X`); the lead with the switch on. Does a
/// braking-skill gap put the follower's front axle at the lead's mirror (M) before s 3300?
#[test]
#[ignore = "overtaking v2 6.30 scripted check"]
fn scripted_inside_dive() {
    let mk = |pace: f64, braking: f64| DriverModel {
        braking_skill: braking,
        ..model(pace)
    };
    let car_len = sim_core::variants::variant_params(0).dimensions.length;
    let car_w = sim_core::variants::variant_params(0).dimensions.width;
    let control = std::env::var("SCRIPT_CONTROL").is_ok();
    // 6.32: `SCRIPT_GAP` bumper gap [m] (default 5); `SCRIPT_INLINE=1`: start in line, the +3 m
    // target set when the lead is 3.5 s before the braking point at s 3188.
    let gap0: f64 = std::env::var("SCRIPT_GAP").ok().and_then(|v| v.parse().ok()).unwrap_or(5.0);
    let inline = std::env::var("SCRIPT_INLINE").is_ok();
    let cases: Vec<(&str, f64, f64)> = if control {
        vec![("ctl-equal", 0.3, 0.35)]
    } else {
        vec![("2.5", 0.795, 0.75), ("3.0", 0.947, 0.75)]
    };
    for (label, pace_f, brk_f) in cases {
        let (mut n_m, mut n_contact, mut n_exc) = (0, 0, 0);
        for k in 0..10 {
            // 6.33 S0: spawn at the trigger (`SCRIPT_SPAWN_AT_TRIGGER`), `SCRIPT_T_BEFORE` s before
            // the braking point at s 3188, in line, and pull out at once.
            let at_trigger = std::env::var("SCRIPT_SPAWN_AT_TRIGGER").is_ok();
            let mut live_x = f64::NAN;
            let s_lead = if at_trigger {
                let t_before: f64 = std::env::var("SCRIPT_T_BEFORE").ok().and_then(|v| v.parse().ok()).unwrap_or(3.5);
                let w0 = base();
                let prof = w0.racing_line().unwrap().speed_profile();
                let mut x = 3000.0;
                for _ in 0..8 {
                    x = 3188.0 - t_before * prof.v_at(x) * 0.97;
                }
                let x_k = x - 3.0 * k as f64;
                // 6.38 R: `SCRIPT_RUNIN=1` spawns in line 160 m earlier and pulls out at `x_k`.
                // 6.39 R2: `SCRIPT_LIVE=1` spawns 150 m past the turn-in (3416 + 3k) and pulls out
                // at `x_k` on the next lap.
                if std::env::var("SCRIPT_LIVE").is_ok() {
                    live_x = x_k;
                    3416.0 + 3.0 * k as f64
                } else if std::env::var("SCRIPT_RUNIN").is_ok() {
                    x_k - 160.0
                } else {
                    x_k
                }
            } else if inline {
                2850.0 + 10.0 * k as f64
            } else {
                3040.0 + 10.0 * k as f64
            };
            let s_fol = s_lead - car_len - gap0;
            // 6.35 H: `SCRIPT_STEADY=1` spawns both cars at the lead model's own steady speed at
            // `s_lead` (a solo run from 400 m before), so the lead does not brake from a spawn.
            let steady = std::env::var("SCRIPT_STEADY").is_ok().then(|| {
                let mut ws = base();
                let race = Rng::from_seed(0x0E20_5000);
                let s0 = ws.track().wrap_s(s_lead - 400.0);
                let line = ws.racing_line().unwrap();
                let (t0, v0) = (line.trajectory().t_at(s0), line.speed_profile().v_at(s0) * 0.97);
                ws.spawn_with_driver_rolling(
                    sim_core::variants::variant_params(0),
                    s0,
                    t0,
                    mk(0.3, 0.35),
                    sim_core::rng::driver_rng(&race, VehicleId(0)),
                    v0,
                )
                .expect("spawn");
                for _ in 0..60 * 20 {
                    ws.step_sim_tick();
                    if ws.track().signed_delta_s(ws.vehicles()[0].coord.s, s_lead) <= 0.0 {
                        break;
                    }
                }
                ws.vehicles()[0].vehicle.state().forward_speed()
            });
            let mut w = base();
            w.set_attack_commits_enabled(true);
            let race = Rng::from_seed(0x0E20_5000);
            for (i, (s, pace, brk, off)) in
                {
                // 6.45: `SCRIPT_BRK="lead,follower"` overrides the braking skills.
                let (bl, bf) = std::env::var("SCRIPT_BRK")
                    .ok()
                    .and_then(|v| {
                        let (a, b) = v.split_once(',')?;
                        Some((a.parse().ok()?, b.parse().ok()?))
                    })
                    .unwrap_or((0.35, brk_f));
                [(s_lead, 0.3, bl, 0.0), (s_fol, pace_f, bf, if inline { 0.0 } else { 3.0 })]
            }.into_iter().enumerate()
            {
                let line = w.racing_line().unwrap();
                let t = line.trajectory().t_at(s) + off;
                let v = steady.unwrap_or(line.speed_profile().v_at(s) * 0.97);
                w.spawn_with_driver_rolling(
                    sim_core::variants::variant_params(0),
                    s,
                    t,
                    mk(pace, brk),
                    sim_core::rng::driver_rng(&race, VehicleId(i)),
                    v,
                )
                .expect("spawn");
            }
            // 6.44 step 3a: `SCRIPT_NATURAL=1` keeps the follower's commits on and lets its own set-up
            // commit (SU) pull out; the harness only starts counting at `x_pull`.
            let natural = std::env::var("SCRIPT_NATURAL").is_ok();
            if std::env::var("SCRIPT_N_CS_OFF").is_ok() {
                w.driver_mut_for_tests(VehicleId(1)).unwrap().set_setup_station_abort_off_for_tests(true);
            }
            let hold = natural && std::env::var("SCRIPT_NATURAL_HOLD").is_ok();
            if hold {
                w.driver_mut_for_tests(VehicleId(1)).unwrap().pause_attack_commits_for_tests(true);
            }
            if std::env::var("SCRIPT_N_TI_OFF").is_ok() {
                w.driver_mut_for_tests(VehicleId(1)).unwrap().set_setup_ti_off_for_tests(true);
            }
            if natural {
            } else if std::env::var("SCRIPT_SWITCH_ON").is_ok() {
                w.driver_mut_for_tests(VehicleId(1)).unwrap().pause_attack_commits_for_tests(true);
            } else {
                w.driver_mut_for_tests(VehicleId(1)).unwrap().set_attack_commits_enabled(false);
            }
            w.set_lateral_offset_target(VehicleId(1), if inline { 0.0 } else { 3.0 });
            let mut pulled = !inline;
            let live = std::env::var("SCRIPT_LIVE").is_ok();
            let runin = std::env::var("SCRIPT_RUNIN").is_ok() || live;
            let x_pull = if live { live_x } else { s_lead + 160.0 };
            let lap_spawn = w.vehicles()[0].laps_completed;
            let (mut valid_r, mut pull_info, mut gate_miss) = (true, String::new(), 0u32);
            if std::env::var("SCRIPT_SPAWN_AT_TRIGGER").is_ok() && !runin {
                w.set_lateral_offset_target(VehicleId(1), script_off());
                pulled = true;
            }
            let (mut m_at, mut contact, mut exc, mut min_ds) = (None, false, false, f64::INFINITY);
            let mut first_bind: Option<f64> = None;
            // 6.36: the lead's turn-in `s_d` (first station after 3188 with |kappa_ref| >= 0.004)
            // and contacts after an M reached before it (the lead-side defect row).
            let s_d = {
                let tr = w.racing_line().unwrap().trajectory();
                let mut x = 3188.0;
                while tr.curvature_at(x).abs() < 0.004 && x < 3400.0 {
                    x += 1.0;
                }
                x - 6.0 // 6.41 S_D_LEAD_M
            };
            let mut contact_m_early = false;
            let mut m_by_sd: Option<f64> = None;
            let mut prev_l_s = w.vehicles()[0].coord.s;
            let mut last_obs: Option<[f64; 7]> = None;
            let mut last_sd = f64::NAN;
            let v_spawn = w.vehicles()[0].vehicle.state().forward_speed();
            let mut prev_lead_off = w.vehicles()[0].coord.t - w.racing_line().unwrap().trajectory().t_at(w.vehicles()[0].coord.s);
            let (mut lead_dev, mut lead_decel, mut v_prev) = (0.0f64, 0.0f64, v_spawn);
            for tick in 0..60 * if live { 110 } else { 12 } {
                w.step_sim_tick();
                if tick < 60 {
                    let vl = w.vehicles()[0].vehicle.state().forward_speed();
                    lead_dev = lead_dev.max((vl - v_spawn).abs());
                    if tick == 59 && std::env::var("SCRIPT_VDEBUG").is_ok() {
                        println!("VDEBUG spawn {v_spawn:.2} at1s {vl:.2}");
                    }
                    lead_decel = lead_decel.max((v_prev - vl) * 60.0);
                    v_prev = vl;
                }
                if runin
                    && !pulled
                    && w.vehicles()[0].coord.s >= x_pull
                    && (!live || w.vehicles()[0].laps_completed > lap_spawn)
                {
                    let (l, f) = (&w.vehicles()[0], &w.vehicles()[1]);
                    let ds_p = w.track().signed_delta_s(f.coord.s, l.coord.s);
                    let bel = w.driver(VehicleId(1)).unwrap().engagement().map(|b| (b.opponent, b.phase));
                    let f_off = f.coord.t - w.racing_line().unwrap().trajectory().t_at(f.coord.s);
                    valid_r = if live {
                        // 6.39: Pressure on the lead, centre gap inside the step M band +- 1 m
                        // (2981: 9.55-20.66; 3008: 10.58-20.19; 3036: 11.49-19.69), on the line.
                        let (lo, hi) = if x_pull > 3030.0 {
                            (11.49, 19.69)
                        } else if x_pull > 3000.0 {
                            (10.58, 20.19)
                        } else {
                            (9.55, 20.66)
                        };
                        bel.is_some_and(|(o, ph)| o == 0 && format!("{ph:?}") == "Pressure")
                            && ds_p >= lo - 1.0
                            && ds_p <= hi + 1.0
                            && f_off.abs() <= 0.5
                    } else {
                        bel.is_some_and(|(o, _)| o == 0) && (ds_p - 14.65).abs() <= 1.0
                    };
                    pull_info = format!("pull ds {ds_p:.2} belief {bel:?}");
                    if !natural {
                        w.set_lateral_offset_target(VehicleId(1), script_off());
                    }
                    if hold {
                        w.driver_mut_for_tests(VehicleId(1)).unwrap().pause_attack_commits_for_tests(false);
                    }
                    pulled = true;
                }
                if std::env::var("SCRIPT_VD").is_ok() {
                    let len = w.track().length();
                    let (l, f) = (&w.vehicles()[0], &w.vehicles()[1]);
                    let pl = l.laps_completed as f64 * len + l.coord.s;
                    let pf = f.laps_completed as f64 * len + f.coord.s;
                    if let Some(d) = w.driver(VehicleId(1)).unwrap().engagement_status().v_debug {
                        println!("VD k{k} tick {tick} pl {pl:.2} pf {pf:.2} dbg {:?}", d.map(|x| (x * 1000.0).round() / 1000.0));
                    }
                    if prev_l_s < s_d && l.coord.s >= s_d {
                        println!("SD k{k} tick {tick} pl {pl:.2} pf {pf:.2} centre_gap {:.2}", pl - pf);
                    }
                }
                if std::env::var("SCRIPT_OBS").is_ok() {
                    let st = w.driver(VehicleId(1)).unwrap().engagement_status();
                    if st.brake_obs_last != last_obs {
                        last_obs = st.brake_obs_last;
                        println!("OBS k{k} tick {tick} lead_s {:.1} obs {:?}", w.vehicles()[0].coord.s, last_obs);
                    }
                    if let Some(d) = st.v_debug {
                        if last_sd.is_nan() || (d[10] - last_sd).abs() > 0.5 {
                            last_sd = d[10];
                            println!("ESD k{k} tick {tick} engagement_s_d {:.1} harness_s_d {s_d:.1}", d[10]);
                        }
                    }
                }
                prev_l_s = w.vehicles()[0].coord.s;
                if runin && pulled && w.vehicles()[0].coord.s < s_d {
                    let pd = w.driver(VehicleId(1)).unwrap().p_debug();
                    if pd.3 == Some(0) && pd.0.is_none() {
                        gate_miss += 1;
                    }
                }
                if !pulled && !runin {
                    let l = &w.vehicles()[0];
                    let v_l = l.vehicle.state().forward_speed().max(1.0);
                    if 3188.0 - l.coord.s <= 3.5 * v_l {
                        w.set_lateral_offset_target(VehicleId(1), script_off());
                        pulled = true;
                    }
                }
                if w.vehicles()[1].coord.s > 3350.0 {
                    w.set_lateral_offset_target(VehicleId(1), 0.0);
                }
                let (l, f) = (&w.vehicles()[0], &w.vehicles()[1]);
                let ds = w.track().signed_delta_s(f.coord.s, l.coord.s);
                let dt = (f.coord.t - l.coord.t).abs();
                min_ds = min_ds.min(ds);
                if ds.abs() < car_len && dt < car_w && pulled {
                    contact = true;
                    if m_at.is_some_and(|(_, sl): (f64, f64)| sl < s_d) {
                        contact_m_early = true;
                    }
                }
                if !w.track().is_within_limits(f.coord) {
                    exc = true;
                }
                let d = w.driver(VehicleId(1)).unwrap();
                if std::env::var("SCRIPT_TRACE").ok().and_then(|v| v.parse::<usize>().ok()) == Some(k) && tick % 6 == 0 {
                    let off = f.coord.t - w.racing_line().unwrap().trajectory().t_at(f.coord.s);
                    println!(
                        "ST t {:.1} sL {:.0} ds {ds:.2} dt {dt:.2} off {off:.2} vF {:.1} vL {:.1} vsafe {:.1} car {:?} gap_speeds {:?} free {:?}",
                        tick as f64 / 60.0, l.coord.s, f.vehicle.state().forward_speed(), l.vehicle.state().forward_speed(),
                        d.safe_bound().0, d.safe_bound().1, d.gap_speeds(), d.free_parts()
                    );
                    // 6.36 step 1a: the in-path prediction rebuilt in the harness (an approximation
                    // of `PathCtx::relation`: closing time floored at 1 m/s and capped at 2 s; ego at
                    // the line plus its scripted offset; lead at its offset plus drift times dt, the
                    // drift clamped to 1 m; reach = both half widths + 0.3 m).
                    let tr = w.racing_line().unwrap().trajectory();
                    let vf = f.vehicle.state().forward_speed();
                    let vl = l.vehicle.state().forward_speed();
                    let dtc = (ds / (vf - vl).max(1.0)).clamp(0.0, 2.0);
                    let s_meet = w.track().wrap_s(l.coord.s + vl * dtc);
                    let lead_off = l.coord.t - tr.t_at(l.coord.s);
                    let drift = (lead_off - prev_lead_off) * 10.0;
                    let lead_pred = tr.t_at(s_meet) + lead_off + (drift * dtc).clamp(-1.0, 1.0);
                    let ego_pred = tr.t_at(s_meet) + script_off();
                    let reach = car_w + 0.3;
                    println!(
                        "PRED t {:.1} dtc {dtc:.2} drift {drift:.2} pred_sep {:.2} reach {reach:.2} predicted {} overlapping_now {} lead_set {} | p_debug {:?} belief {:?} eng_target {:?} kappa_lead {:.4}",
                        tick as f64 / 60.0,
                        (ego_pred - lead_pred).abs(),
                        (ego_pred - lead_pred).abs() < reach,
                        dt < car_w,
                        d.gap_speeds().1.is_finite(),
                        d.p_debug(),
                        d.engagement().map(|b| (b.opponent, b.phase)),
                        d.engagement_status().target_offset,
                        w.racing_line().unwrap().trajectory().curvature_at(l.coord.s)
                    );
                    prev_lead_off = lead_off;
                }
                if first_bind.is_none() && d.safe_bound().1 == Some(0) && d.safe_bound().0 < f.vehicle.state().forward_speed() {
                    first_bind = Some(f.coord.s);
                }
                if m_by_sd.is_none() && pulled && l.coord.s < s_d && ds <= 0.92 && dt >= car_w {
                    m_by_sd = Some(l.coord.s);
                }
                if m_at.is_none() && pulled && l.coord.s < 3300.0 && ds <= 0.92 && dt >= car_w {
                    m_at = Some((tick as f64 / 60.0, l.coord.s));
                }
                if pulled && l.coord.s > 3420.0 {
                    break;
                }
            }
            {
                let c = w.driver(VehicleId(1)).unwrap().engagement_status();
                let (l, f) = (&w.vehicles()[0], &w.vehicles()[1]);
                println!(
                    "SU3A s_lead {s_lead:.0}: refusals {:?} attacks {} setup {} v_waived {} aborts {} aborts_turn_in {} completions {} q {} m {} final_ds {:.1} phase {:?}",
                    c.counters.setup_refusals, c.counters.attack_entries, c.counters.setup_entries, c.counters.v_waived_ticks, c.counters.aborts,
                    c.counters.aborts_turn_in, c.counters.completions, c.counters.q_reached, c.counters.m_reached,
                    w.track().signed_delta_s(f.coord.s, l.coord.s), c.belief.map(|b| b.phase)
                );
            }
            n_m += u32::from(m_at.is_some());
            n_contact += u32::from(contact);
            n_exc += u32::from(exc);
            println!(
                "SCRIPT delta {label} gap {gap0} inline {inline} s_lead {s_lead:.0}: M {m_at:?} min_ds {min_ds:.2} contact {contact} excursion {exc} first_vsafe_bind_s {first_bind:?} runin_valid {valid_r} {pull_info} gate_miss_ticks {gate_miss} m_by_sd {m_by_sd:?} s_d {s_d:.0} contact_m_early {contact_m_early} lead_first_1s_dev {lead_dev:.2} max_decel {lead_decel:.2} valid {}", lead_dev <= 1.0 && lead_decel <= 3.0
            );
        }
        println!("SCRIPT SUMMARY delta {label} gap {gap0} inline {inline}: M in {n_m} of 10; contact {n_contact}; excursion {n_exc}");
    }
}

/// Overtaking v2 6.31 check 1: the follower's own attack logic (switch on for both), placed in line
/// 12 m bumper behind before the hairpin straight's end; Pro/Am braking 0.35 (lead) vs 0.75.
/// `NATURAL_CONTROL=1`: equal drivers.
#[test]
#[ignore = "overtaking v2 6.31 natural check"]
fn natural_inside_dive() {
    let mk = |pace: f64, braking: f64| DriverModel {
        braking_skill: braking,
        ..model(pace)
    };
    let car_len = sim_core::variants::variant_params(0).dimensions.length;
    let car_w = sim_core::variants::variant_params(0).dimensions.width;
    let (label, pace_f, brk_f) = if std::env::var("NATURAL_CONTROL").is_ok() {
        ("ctl-equal", 0.3, 0.35)
    } else {
        ("2.5", 0.795, 0.75)
    };
    let (mut n_m, mut n_pass, mut n_bad) = (0, 0, 0);
    for k in 0..10 {
        let s_lead = 2700.0 + 20.0 * k as f64;
        let s_fol = s_lead - car_len - 12.0;
        let mut w = base();
        w.set_attack_commits_enabled(true);
        let race = Rng::from_seed(0x0E20_5000);
        for (i, (s, pace, brk)) in [(s_lead, 0.3, 0.35), (s_fol, pace_f, brk_f)].into_iter().enumerate() {
            let line = w.racing_line().unwrap();
            let t = line.trajectory().t_at(s);
            let v = line.speed_profile().v_at(s) * 0.97;
            w.spawn_with_driver_rolling(
                sim_core::variants::variant_params(0),
                s,
                t,
                mk(pace, brk),
                sim_core::rng::driver_rng(&race, VehicleId(i)),
                v,
            )
            .expect("spawn");
        }
        let (mut m_at, mut contact, mut exc, mut min_ds) = (None, false, false, f64::INFINITY);
        let mut lap0 = None;
        for tick in 0..60 * 20u64 {
            w.step_sim_tick();
            let (l, f) = (&w.vehicles()[0], &w.vehicles()[1]);
            let ds = w.track().signed_delta_s(f.coord.s, l.coord.s);
            let dt = (f.coord.t - l.coord.t).abs();
            min_ds = min_ds.min(ds);
            if ds.abs() < car_len && dt < car_w {
                contact = true;
            }
            if !w.track().is_within_limits(f.coord) || !w.track().is_within_limits(l.coord) {
                exc = true;
            }
            if m_at.is_none() && ds <= 0.92 && dt >= car_w {
                m_at = Some((tick as f64 / 60.0, l.coord.s));
            }
            let lap = l.laps_completed;
            if lap0.is_none() {
                lap0 = Some(lap);
            }
            if l.coord.s > 3420.0 && l.coord.s < 3500.0 && lap0 == Some(lap) {
                break;
            }
        }
        let c = w.driver(VehicleId(1)).unwrap().engagement_status().counters;
        let passed = min_ds < -car_len;
        n_m += u32::from(m_at.is_some());
        n_pass += u32::from(passed);
        n_bad += u32::from(contact || exc);
        println!(
            "NATURAL {label} s_lead {s_lead:.0}: attacks {} dives {} q {} M {m_at:?} min_ds {min_ds:.2} passed {passed} contact {contact} excursion {exc}",
            c.attack_entries, c.dive_entries, c.q_reached
        );
    }
    println!("NATURAL SUMMARY {label}: M {n_m} of 10; passes {n_pass}; contact or excursion {n_bad}");
}

/// Overtaking v2 6.33 step 1 sweep: a 3 m set-up move with the fast transition (test hook) on the
/// straight before the hairpin, at 50/60/66/72 m/s and reaction 0.15/0.25/0.40 s. Rows: no spin or
/// excursion; overshoot beyond 3 m at most 0.3 m.
#[test]
#[ignore = "overtaking v2 6.33 L sweep"]
fn fast_move_sweep() {
    let mut fails = 0;
    for v0 in [50.0, 60.0, 66.0, 72.0] {
        for rt in [0.15, 0.25, 0.40] {
            let mut w = base();
            w.set_attack_commits_enabled(true);
            let race = Rng::from_seed(0x0E20_5000);
            let s0 = 2600.0;
            let t0 = w.racing_line().unwrap().trajectory().t_at(s0);
            w.spawn_with_driver_rolling(
                sim_core::variants::variant_params(0),
                s0,
                t0,
                DriverModel { reaction_time: rt, pace: 1.0, ..model(1.0) },
                sim_core::rng::driver_rng(&race, VehicleId(0)),
                v0,
            )
            .expect("spawn");
            w.driver_mut_for_tests(VehicleId(0)).unwrap().set_fast_transition_for_tests(std::env::var("SWEEP_BASELINE").is_err());
            let (mut max_off, mut exc, mut min_v) = (f64::NEG_INFINITY, false, f64::INFINITY);
            let mut start_s = f64::NAN;
            let mut reach_s = f64::NAN;
            for tick in 0..60 * 5u64 {
                if tick == 30 {
                    w.set_lateral_offset_target(VehicleId(0), 3.0);
                    start_s = w.vehicles()[0].coord.s;
                }
                w.step_sim_tick();
                let e = &w.vehicles()[0];
                let off = e.coord.t - w.racing_line().unwrap().trajectory().t_at(e.coord.s);
                if tick > 30 {
                    max_off = max_off.max(off);
                    if reach_s.is_nan() && off >= 2.9 {
                        reach_s = e.coord.s;
                    }
                }
                exc |= !w.track().is_within_limits(e.coord);
                min_v = min_v.min(e.vehicle.state().forward_speed());
                if e.coord.s > 3150.0 {
                    break;
                }
            }
            let over = max_off - 3.0;
            let spin = min_v < 0.5 * v0.min(60.0);
            let ok = !exc && !spin && over <= 0.3;
            fails += u32::from(!ok);
            println!(
                "SWEEP v0 {v0} rt {rt}: move length {:.0} m overshoot {over:.2} excursion {exc} min_v {min_v:.1} ok {ok}",
                reach_s - start_s
            );
        }
    }
    println!("SWEEP SUMMARY fails {fails}");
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
