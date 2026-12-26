//! Pit procedure fixtures, preregistered in `docs/phase-6b-pit-procedure.md` section 10.4:
//! S1, S2, S2b, P9, P10, P11. Thresholds are the contract's. `PROC_SEED` (hex) selects an
//! exploration seed; without it the fixtures use `0x6B00_0001`.
//! Run: cargo test --release -p sim-core --test phase6b_procedure -- --ignored --nocapture

#[path = "phase6b/mod.rs"]
mod phase6b;

use phase6b::{bodies_overlap, fixture_rules, pit_def, wheels_vs_limits, PitWiring};
use sim_core::rng::driver_rng;
use sim_core::variants::variant_params;
use sim_core::{ConsumablesConfig, DriverModel, RacingLine, VehicleId, World, STATIONARY_HOLD};
use sim_math::Rng;
use sim_race::{PitPlan, PitState, PitViolation, RaceConfig, RaceControl, RaceState, StopOutcome};
use sim_track::{load_track, BoxClass};

const TYRE_TIME_S: f64 = 24.0;
const LIMIT_MPS: f64 = 16.667;
const NEVER: u32 = 1_000_000;
const THREADS: usize = 12;

fn seed() -> u64 {
    std::env::var("PROC_SEED")
        .ok()
        .and_then(|s| u64::from_str_radix(&s, 16).ok())
        .unwrap_or(0x6B00_0001)
}

fn world(pits: bool) -> World {
    world_with_venue(pits, false)
}

fn world_with_venue(pits: bool, venue_walls: bool) -> World {
    let track = load_track(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .unwrap();
    let mut w = World::new(track);
    if venue_walls {
        w.configure_venue_walls(Some(include_str!(
            "../../../assets/tracks/aoyama_ring.venue.json"
        )))
        .unwrap();
    }
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    w.set_consumables(Some(ConsumablesConfig::race_default()));
    if pits {
        let specs: Vec<_> = (0..4).map(variant_params).collect();
        w.enable_pit_lane(pit_def(), &specs);
    }
    w
}

fn spawn_rolling(w: &mut World, variant: usize, s: f64) -> VehicleId {
    let params = variant_params(variant);
    let t = w
        .racing_line_of_spec(&params.name)
        .expect("line")
        .trajectory()
        .t_at(s);
    let id = VehicleId(w.vehicles().len());
    let rng = driver_rng(&Rng::from_seed(seed()), id);
    w.spawn_with_driver_rolling(params, s, t, DriverModel::balanced(), rng, 20.0)
        .unwrap()
}

fn spawn_at(w: &mut World, s: f64, t: f64) -> VehicleId {
    let id = VehicleId(w.vehicles().len());
    let rng = driver_rng(&Rng::from_seed(seed()), id);
    let s = s.rem_euclid(w.track().length());
    w.spawn_with_driver(variant_params(0), s, t, DriverModel::balanced(), rng)
        .unwrap()
}

/// Runs `jobs` on worker threads and returns the results in order.
fn par_map<J: Sync, R: Send>(jobs: &[J], f: impl Fn(&J) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out: Vec<std::sync::Mutex<Option<R>>> =
        jobs.iter().map(|_| std::sync::Mutex::new(None)).collect();
    std::thread::scope(|sc| {
        for _ in 0..THREADS {
            sc.spawn(|| loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if k >= jobs.len() {
                    break;
                }
                *out[k].lock().unwrap() = Some(f(&jobs[k]));
            });
        }
    });
    out.into_iter()
        .map(|m| m.into_inner().unwrap().unwrap())
        .collect()
}

fn hold_list(n: usize) -> Vec<Option<sim_core::ControlInput>> {
    (0..n).map(|i| (i > 0).then_some(STATIONARY_HOLD)).collect()
}

/// One stop's measurements. Car 0 stops; any other car stands parked, held.
#[derive(Debug, Default, Clone)]
struct Stop {
    k: u32,
    lap: u32,
    variant: usize,
    outcome: Option<StopOutcome>,
    on_mark: bool,
    ds: f64,
    dt: f64,
    zone_max: f64,
    outside: u64,
    recoveries: u64,
    suspect: u64,
    contact: u64,
    lap_tick: u64,
    service_tick: Option<u64>,
    released_tick: Option<u64>,
    called_tick: Option<u64>,
    max_lane_dev_far: f64,
    violations: Vec<PitViolation>,
    forced: bool,
}

fn no_stop_lap_tick(variant: usize, lap_target: u32) -> u64 {
    let mut w = world(false);
    spawn_rolling(&mut w, variant, 40.0);
    while w.vehicles()[0].laps_completed < lap_target && w.sim_tick() < 60 * 60 * 90 {
        w.step_sim_tick();
    }
    w.sim_tick()
}

/// Car 0, spec `variant`, box `k`, called on lap `lap`; parked cars at `(box, ds, t)`.
fn run_stop(variant: usize, k: u32, lap: u32, parked: &[(u32, f64)]) -> Stop {
    run_stop_with_venue(variant, k, lap, parked, false)
}

fn run_stop_with_venue(
    variant: usize,
    k: u32,
    lap: u32,
    parked: &[(u32, f64)],
    venue_walls: bool,
) -> Stop {
    let mut w = world_with_venue(true, venue_walls);
    let def = pit_def();
    let length = w.track().length();
    spawn_rolling(&mut w, variant, 40.0);
    let mut boxes = vec![k];
    for &(b, ds) in parked {
        spawn_at(&mut w, def.box_s(b, length) + ds, def.box_t);
        boxes.push(b);
    }
    let n = boxes.len();
    let mut stop_lap = vec![NEVER; n];
    stop_lap[0] = lap;
    let mut p = PitWiring::new(
        &w,
        def,
        fixture_rules(),
        PitPlan {
            stop_lap,
            tyre_time_s: vec![TYRE_TIME_S; n],
            box_index: boxes,
        },
    );
    let holds = hold_list(n);
    let target = lap + 2;
    let mut out = Stop {
        k,
        lap,
        variant,
        ..Stop::default()
    };
    let (box_s, _) = p.ctl.box_of(0);
    let mut was_held = false;
    while w.vehicles()[0].laps_completed < target && w.sim_tick() < 60 * 60 * 60 {
        p.update(&mut w, Some(0), &|_| false);
        w.step_sim_tick_with_overrides(&holds);
        let tick = w.sim_tick();
        let e = &w.vehicles()[0];
        let st = e.vehicle.state();
        out.recoveries = st.recovered_steps;
        if e.last_crossing == sim_core::LapCrossing::Suspect {
            out.suspect += 1;
        }
        let called = p.ctl.is_called(0);
        if called {
            out.called_tick.get_or_insert(tick);
            if wheels_vs_limits(w.track(), e).0 {
                out.outside += 1;
            }
            if def.in_limit_zone(e.coord.s, length) {
                out.zone_max = out.zone_max.max(st.forward_speed());
            }
            let d = w.track().signed_delta_s(e.coord.s, box_s);
            if p.ctl.is_released(0) && d <= -20.0 && d >= -60.0 {
                out.max_lane_dev_far = out.max_lane_dev_far.max((e.coord.t - def.lane_t).abs());
            }
        }
        for o in 1..n {
            if bodies_overlap(e, &w.vehicles()[o]) {
                out.contact += 1;
            }
        }
        if e.vehicle.services_done() > 0 && out.service_tick.is_none() {
            out.service_tick = Some(tick);
        }
        let holding =
            w.driver(VehicleId(0)).unwrap().pit_phase() == Some(sim_driver::PitPhase::Hold);
        if holding && !was_held {
            out.ds = w.track().signed_delta_s(box_s, e.coord.s);
            out.dt = e.coord.t - def.box_t;
            out.on_mark = def.box_class(e.coord.s, e.coord.t, box_s, length) == BoxClass::OnMark;
        }
        was_held = holding;
        if p.ctl.is_released(0) && out.released_tick.is_none() {
            out.released_tick = Some(tick);
        }
    }
    out.lap_tick = w.sim_tick();
    out.outcome = p.ctl.outcome(0);
    out.violations = p.ctl.violations().iter().map(|v| v.2).collect();
    out.forced = p.ctl.forced_release(0);
    out
}

#[test]
#[ignore = "preregistered fixture"]
fn s1_every_box_solo() {
    let mut jobs: Vec<(usize, u32, u32)> = Vec::new();
    for k in 0..24 {
        jobs.push((0, k, 3));
        jobs.push((0, k, 18));
        for v in 1..4 {
            jobs.push((v, k, 18));
        }
    }
    assert_eq!(jobs.len(), 120);
    let twins: Vec<(usize, u32)> = vec![(0, 3), (0, 18), (1, 18), (2, 18), (3, 18)];
    let twin_ticks = par_map(&twins, |&(v, lap)| no_stop_lap_tick(v, lap + 2));
    let twin = |v: usize, lap: u32| twin_ticks[twins.iter().position(|x| *x == (v, lap)).unwrap()];
    let rows = par_map(&jobs, |&(v, k, lap)| run_stop(v, k, lap, &[]));
    let mut failed = 0;
    let mut on_mark = 0;
    for s in &rows {
        let loss = (s.lap_tick as f64 - twin(s.variant, s.lap) as f64) / 60.0;
        let ok = s.outside == 0
            && s.zone_max <= LIMIT_MPS
            && s.recoveries == 0
            && s.suspect == 0
            && (45.0..=80.0).contains(&loss)
            && matches!(
                s.outcome,
                Some(StopOutcome::Served) | Some(StopOutcome::ServedOffMark)
            );
        on_mark += u32::from(s.on_mark);
        if !ok {
            failed += 1;
        }
        println!(
            "S1 v{} box {:2} lap {:2}: {} {:?} ds {:.2} dt {:.2} zone {:.2} outside {} rec {} sus {} loss {:.1}",
            s.variant, s.k, s.lap, if ok { "ok  " } else { "FAIL" }, s.outcome, s.ds, s.dt,
            s.zone_max, s.outside, s.recoveries, s.suspect, loss
        );
    }
    println!("S1: {failed} failed of 120; on mark {on_mark} of 120 (gate >= 118)");
    assert_eq!(failed, 0);
    assert!(on_mark >= 118);
}

#[test]
#[ignore = "preregistered fixture"]
fn s2_parked_neighbours() {
    let mut jobs: Vec<(u32, u32)> = Vec::new();
    for k in 1..=22 {
        jobs.push((k, 3));
        jobs.push((k, 18));
    }
    let rows = par_map(&jobs, |&(k, lap)| {
        run_stop(0, k, lap, &[(k - 1, 0.0), (k + 1, 0.0)])
    });
    let mut failed = 0;
    for s in &rows {
        let left_s = match (s.service_tick, s.released_tick) {
            (Some(a), Some(b)) => (b.saturating_sub(a)) as f64 / 60.0,
            _ => f64::INFINITY,
        };
        let ok = matches!(
            s.outcome,
            Some(StopOutcome::Served) | Some(StopOutcome::ServedOffMark)
        ) && s.contact == 0
            && s.outside == 0
            && left_s <= 60.0;
        if !ok {
            failed += 1;
        }
        println!(
            "S2 box {:2} lap {:2}: {} {:?} ds {:.2} dt {:.2} contact {} outside {} left {:.1} s",
            s.k,
            s.lap,
            if ok { "ok  " } else { "FAIL" },
            s.outcome,
            s.ds,
            s.dt,
            s.contact,
            s.outside,
            left_s
        );
    }
    println!("S2: {failed} failed of {}", rows.len());
    assert_eq!(failed, 0);
}

#[test]
#[ignore = "preregistered fixture"]
fn s2b_intruding_neighbours() {
    let jobs: Vec<u32> = vec![1, 11, 12, 22];
    let rows = par_map(&jobs, |&k| {
        run_stop(0, k, 18, &[(k - 1, 2.7), (k + 1, -2.7)])
    });
    let mut failed = 0;
    for s in &rows {
        let ended_s = match (s.called_tick, s.released_tick) {
            (Some(a), Some(b)) => (b - a) as f64 / 60.0,
            _ => f64::INFINITY,
        };
        let ok = s.contact == 0 && s.outcome.is_some();
        if !ok {
            failed += 1;
        }
        println!(
            "S2b box {:2}: {} {:?} contact {} forced {} from call {:.1} s violations {:?}",
            s.k,
            if ok { "ok  " } else { "FAIL" },
            s.outcome,
            s.contact,
            s.forced,
            ended_s,
            s.violations
        );
    }
    assert_eq!(failed, 0);
}

#[test]
#[ignore = "preregistered fixture"]
fn p9_off_mark_poses() {
    // (ds, t, allowed outcomes: 0 = ServedOffMark only, 1 = Served or ServedOffMark, 2 = any).
    let poses: Vec<(f64, f64, u8)> = vec![
        (2.7, 20.4, 0),
        (-2.9, 21.5, 1),
        (1.4, 17.1, 2),
        (-5.5, 20.0, 1),
        (4.5, 18.0, 0),
        (0.0, 15.0, 2),
    ];
    let rows = par_map(&poses, |&(ds, t, kind)| {
        let mut w = world(true);
        let def = pit_def();
        let length = w.track().length();
        const K: u32 = 5;
        let id = spawn_at(&mut w, def.box_s(K, length) + ds, t);
        let mut p = PitWiring::new(
            &w,
            def,
            fixture_rules(),
            PitPlan {
                stop_lap: vec![NEVER],
                tyre_time_s: vec![TYRE_TIME_S],
                box_index: vec![K],
            },
        );
        p.ctl.call_now(0, 0, 0);
        let mut outside = 0u64;
        let mut ended = None;
        while w.vehicles()[0].laps_completed < 2 && w.sim_tick() < 60 * 60 * 10 {
            p.update(&mut w, Some(0), &|_| false);
            w.step_sim_tick();
            if p.ctl.is_called(0) && wheels_vs_limits(w.track(), &w.vehicles()[0]).0 {
                outside += 1;
            }
            if ended.is_none() && p.ctl.outcome(0).is_some() {
                ended = Some(w.sim_tick());
            }
        }
        let outcome = p.ctl.outcome(0);
        let kind_ok = match kind {
            0 => outcome == Some(StopOutcome::ServedOffMark),
            1 => matches!(
                outcome,
                Some(StopOutcome::Served) | Some(StopOutcome::ServedOffMark)
            ),
            _ => outcome.is_some(),
        };
        let time_ok = ended.is_some_and(|e| e as f64 / 60.0 <= 95.0 + TYRE_TIME_S);
        let e = &w.vehicles()[id.0];
        let ok =
            kind_ok && time_ok && outside == 0 && e.laps_completed >= 1 && !p.ctl.wants_retire(0);
        println!(
            "P9 ({ds:+.1}, {t:.1}): {} {:?} ended {:?} s outside {outside} laps {} violations {:?}",
            if ok { "ok  " } else { "FAIL" },
            outcome,
            ended.map(|x| x as f64 / 60.0),
            e.laps_completed,
            p.ctl.violations().iter().map(|v| v.2).collect::<Vec<_>>()
        );
        ok
    });
    assert!(rows.iter().all(|x| *x));
}

fn rc_config() -> RaceConfig {
    RaceConfig {
        sim_dt: sim_core::SIM_DT,
        countdown_ticks: 0,
        total_laps: 1_000_000,
        retire_stall_ticks: 3600,
        retire_stall_ds: 0.5,
    }
}

#[test]
#[ignore = "preregistered fixture"]
fn p10_dead_car() {
    const DEAD_S: f64 = 3900.0;
    let cases = vec![15.0, 17.1, 20.0];
    let rows = par_map(&cases, |&t| {
        let mut w = world(true);
        let def = pit_def();
        spawn_at(&mut w, DEAD_S, t);
        for s in [3100.0, 3000.0, 2900.0] {
            spawn_rolling(&mut w, 0, s);
        }
        const N: usize = 4;
        // Boxes 40 m and more beyond the dead car; the dead car's own far away.
        let mut p = PitWiring::new(
            &w,
            def,
            fixture_rules(),
            PitPlan {
                stop_lap: vec![NEVER, 0, 0, 0],
                tyre_time_s: vec![TYRE_TIME_S; N],
                box_index: vec![20, 8, 9, 10],
            },
        );
        p.ctl.call_now(0, 0, 0);
        let mut rc = RaceControl::new(&[0.0; N], rc_config());
        rc.try_transition(RaceState::Gridded).unwrap();
        rc.try_transition(RaceState::Countdown).unwrap();
        let mut green = None;
        let mut contact = 0u64;
        let mut zone = 0.0f64;
        let mut first_stand = [None::<u64>; N];
        let mut passed = [None::<u64>; N];
        let mut retired_tick = None;
        let mut withdrawn_tick = None;
        let length = w.track().length();
        while w.sim_tick() < 60 * 60 * 8 {
            let tick = w.sim_tick();
            let snaps: Vec<_> = w
                .vehicles()
                .iter()
                .map(|e| sim_race::CarSnapshot {
                    laps: e.laps_completed,
                    s: e.coord.s,
                })
                .collect();
            rc.update(tick, &snaps);
            if green.is_none() && rc.state() == RaceState::Green {
                green = Some(tick);
            }
            p.update(&mut w, green, &|i| rc.is_retired(i));
            let log = p.race_control(&mut w, &mut rc, tick);
            for (c, what) in log {
                if c == 0 && what == "retired" {
                    retired_tick = Some(tick);
                }
                if c == 0 && what == "withdrawn" {
                    withdrawn_tick = Some(tick);
                }
            }
            let mut holds: Vec<_> = (0..N)
                .map(|i| rc.is_held(i).then_some(STATIONARY_HOLD))
                .collect();
            holds[0] = Some(STATIONARY_HOLD);
            w.step_sim_tick_with_overrides(&holds);
            for a in 1..N {
                let e = &w.vehicles()[a];
                if def.in_limit_zone(e.coord.s, length) && p.ctl.is_called(a) {
                    zone = zone.max(e.vehicle.state().forward_speed());
                }
                let d = w.track().signed_delta_s(e.coord.s, DEAD_S);
                if d > 0.0 && d < 30.0 && e.vehicle.state().forward_speed().abs() < 0.5 {
                    first_stand[a].get_or_insert(tick);
                }
                if d < -3.0 && d > -200.0 {
                    passed[a].get_or_insert(tick);
                }
                for b in 0..a {
                    if !w.is_withdrawn(VehicleId(b))
                        && !w.is_withdrawn(VehicleId(a))
                        && bodies_overlap(e, &w.vehicles()[b])
                    {
                        contact += 1;
                    }
                }
            }
        }
        let stops: Vec<_> = (1..N).map(|i| p.ctl.outcome(i)).collect();
        let pass_s: Vec<f64> = (1..N)
            .map(|i| match (first_stand[i], passed[i]) {
                (Some(a), Some(b)) => b.saturating_sub(a) as f64 / 60.0,
                (None, Some(_)) => 0.0,
                _ => f64::INFINITY,
            })
            .collect();
        let ok = stops.iter().all(|o| {
            matches!(
                o,
                Some(StopOutcome::Served) | Some(StopOutcome::ServedOffMark)
            )
        }) && contact == 0
            && pass_s.iter().all(|x| *x <= 30.0)
            && zone <= LIMIT_MPS
            && retired_tick.is_some_and(|x| x as f64 / 60.0 <= 241.0)
            && withdrawn_tick.is_some_and(|x| x as f64 / 60.0 <= 301.0)
            && (1..N).all(|i| p.ctl.state(i) == PitState::Done || p.ctl.is_called(i));
        println!(
            "P10 t {t}: {} states {:?} outcomes {stops:?} contacts {contact} pass {pass_s:?} s zone {zone:.2} retired {:?} s withdrawn {:?} s violations {:?}",
            if ok { "ok  " } else { "FAIL" },
            (1..N).map(|i| p.ctl.state(i)).collect::<Vec<_>>(),
            retired_tick.map(|x| x as f64 / 60.0),
            withdrawn_tick.map(|x| x as f64 / 60.0),
            p.ctl.violations().iter().map(|v| (v.1, v.2)).collect::<Vec<_>>()
        );
        ok
    });
    assert!(rows.iter().all(|x| *x));
}

#[test]
#[ignore = "preregistered fixture"]
fn p11_weave_guard() {
    let s = run_stop(0, 5, 18, &[(7, 0.0)]);
    println!(
        "P11: {:?} largest |t - 15| for d -20..-60: {:.3} contact {}",
        s.outcome, s.max_lane_dev_far, s.contact
    );
    assert!(s.max_lane_dev_far <= 1.0);
    assert_eq!(s.contact, 0);
}

/// P12 (contract section 16): the standing car a leaving car has latched on drives off.
#[test]
#[ignore = "preregistered fixture"]
fn p12_the_latched_car_drives_off() {
    const K: u32 = 8;
    const DEAD_S: f64 = 3960.0;
    let mut w = world(true);
    let def = pit_def();
    let length = w.track().length();
    // Car 0 stands on the lane ahead of box 8, with no call yet; its box is behind it, so that
    // when it is called it leaves at once, along the lane and out of the zone.
    spawn_at(&mut w, DEAD_S, def.lane_t);
    spawn_at(&mut w, def.box_s(K, length), def.box_t);
    let mut p = PitWiring::new(
        &w,
        def,
        fixture_rules(),
        PitPlan {
            stop_lap: vec![NEVER, NEVER],
            tyre_time_s: vec![TYRE_TIME_S; 2],
            box_index: vec![5, K],
        },
    );
    p.ctl.call_now(1, 0, 0);
    let (mut moved, mut back) = (None::<u64>, None::<u64>);
    let (mut worst_lane, mut outside, mut contact) = (0.0f64, 0u64, 0u64);
    let mut left_at = None::<u64>;
    while w.vehicles()[1].laps_completed < 2 && w.sim_tick() < 60 * 60 * 6 {
        let tick = w.sim_tick();
        p.update(&mut w, Some(0), &|_| false);
        let ego_t = w.vehicles()[1].coord.t;
        if left_at.is_none() && p.ctl.is_released(1) && ego_t < 14.0 {
            // Beside the standing car, so the bypass is on: it drives off.
            left_at = Some(tick);
            p.ctl.call_now(0, tick, 0);
        }
        let holds = [left_at.is_none().then_some(STATIONARY_HOLD), None];
        w.step_sim_tick_with_overrides(&holds);
        let (a, e) = (&w.vehicles()[0], &w.vehicles()[1]);
        if bodies_overlap(a, e) {
            contact += 1;
        }
        if p.ctl.is_called(1) && wheels_vs_limits(w.track(), e).0 {
            outside += 1;
        }
        if left_at.is_some() {
            if moved.is_none() && a.vehicle.state().forward_speed() > 1.0 {
                moved = Some(w.sim_tick());
            }
            if p.ctl.is_called(1) && def.in_limit_zone(e.coord.s, length) {
                worst_lane = worst_lane.max((e.coord.t - def.lane_t).abs());
            }
            if moved.is_some() && back.is_none() && (e.coord.t - def.lane_t).abs() <= 0.4 {
                back = Some(w.sim_tick());
            }
        }
    }
    let back_s = match (moved, back) {
        (Some(a), Some(b)) => b.saturating_sub(a) as f64 / 60.0,
        _ => f64::INFINITY,
    };
    let e = &w.vehicles()[1];
    println!(
        "P12: left at {left_at:?} moved {moved:?} back on the lane {back_s:.1} s after it moved; \
         largest |t - lane| in the zone {worst_lane:.2}; outside {outside} contact {contact} \
         outcome {:?} laps {}",
        p.ctl.outcome(1),
        e.laps_completed
    );
    assert!(left_at.is_some(), "the bypass never came on");
    assert!(back_s <= 10.0);
    assert!(worst_lane <= def.lane_half_width);
    assert_eq!(outside, 0);
    assert_eq!(contact, 0);
    assert!(e.laps_completed >= 2);
    assert!(!p.ctl.wants_retire(1));
}

/// P14 (contract sections 16.7 and 19): a car stands on the lane's line past the limit zone's
/// end, from just past it to 200 m down the exit road.
#[test]
#[ignore = "preregistered fixture"]
fn p14_car_stands_just_past_the_zone() {
    const K: u32 = 8;
    // `P14_CASES` (read-only probe): other distances, comma separated.
    let cases: Vec<f64> = std::env::var("P14_CASES").map_or(
        vec![0.0, 2.0, 5.0, 10.0, 15.0, 22.0, 40.0, 80.0, 110.0, 200.0],
        |v| v.split(',').map(|x| x.parse().unwrap()).collect(),
    );
    let rows = par_map(&cases, |&d| {
        let mut w = world(true);
        let def = pit_def();
        let length = w.track().length();
        spawn_at(&mut w, def.limit_end_s + d, def.lane_t);
        spawn_at(&mut w, def.box_s(K, length), def.box_t);
        let mut p = PitWiring::new(
            &w,
            def,
            fixture_rules(),
            PitPlan {
                stop_lap: vec![NEVER, NEVER],
                tyre_time_s: vec![TYRE_TIME_S; 2],
                box_index: vec![5, K],
            },
        );
        p.ctl.call_now(1, 0, 0);
        let (mut contact, mut outside, mut retire) = (0u64, 0u64, false);
        while w.vehicles()[1].laps_completed < 2 && w.sim_tick() < 60 * 60 * 6 {
            p.update(&mut w, Some(0), &|_| false);
            let holds = [Some(STATIONARY_HOLD), None];
            w.step_sim_tick_with_overrides(&holds);
            let (a, e) = (&w.vehicles()[0], &w.vehicles()[1]);
            contact += u64::from(bodies_overlap(a, e));
            outside += u64::from(p.ctl.is_called(1) && wheels_vs_limits(w.track(), e).0);
            retire |= p.ctl.wants_retire(1);
        }
        let done = w.vehicles()[1].laps_completed >= 2;
        (d, contact, outside, retire, done, p.ctl.outcome(1))
    });
    for (d, contact, outside, retire, done, outcome) in &rows {
        println!(
            "P14 +{d} m: contact {contact} outside {outside} retire {retire} lap done {done} \
             outcome {outcome:?}"
        );
    }
    for &(_, contact, outside, retire, done, _) in &rows {
        assert_eq!(contact, 0);
        assert_eq!(outside, 0);
        assert!(!retire);
        assert!(done);
    }
}

/// P13 (contract section 16): a called car stands before the limit zone.
#[test]
#[ignore = "preregistered fixture"]
fn p13_called_car_stands_before_the_zone() {
    // On the track, and on the entry road's overlay.
    let cases: Vec<(f64, f64, bool)> = vec![(3500.0, 0.0, false), (3770.0, 12.0, true)];
    let rows = par_map(&cases, |&(s, t, on_pit)| {
        let mut w = world(true);
        spawn_at(&mut w, s, t);
        let mut p = PitWiring::new(
            &w,
            pit_def(),
            fixture_rules(),
            PitPlan {
                stop_lap: vec![NEVER],
                tyre_time_s: vec![TYRE_TIME_S],
                box_index: vec![5],
            },
        );
        p.ctl.call_now(0, 0, 0);
        let mut rc = RaceControl::new(&[0.0], rc_config());
        rc.try_transition(RaceState::Gridded).unwrap();
        rc.try_transition(RaceState::Countdown).unwrap();
        let (mut retired, mut withdrawn, mut green) = (None::<u64>, None::<u64>, None);
        let surface_ok = (w.track().surface_at(w.vehicles()[0].coord)
            == sim_track::SurfaceKind::PitLane)
            == on_pit;
        while w.sim_tick() < 60 * 60 * 5 {
            let tick = w.sim_tick();
            let e = &w.vehicles()[0];
            let snaps = [sim_race::CarSnapshot {
                laps: e.laps_completed,
                s: e.coord.s,
            }];
            rc.update(tick, &snaps);
            if green.is_none() && rc.state() == RaceState::Green {
                green = Some(tick);
            }
            p.update(&mut w, green, &|i| rc.is_retired(i));
            for (_, what) in p.race_control(&mut w, &mut rc, tick) {
                if what == "retired" {
                    retired = Some(tick);
                }
                if what == "withdrawn" {
                    withdrawn = Some(tick);
                }
            }
            w.step_sim_tick_with_overrides(&[Some(STATIONARY_HOLD)]);
        }
        let r = retired.map(|x| x as f64 / 60.0);
        let wd = withdrawn.map(|x| x as f64 / 60.0);
        let ok = surface_ok
            && r.is_some_and(|x| (179.9..=181.0).contains(&x))
            && if on_pit {
                wd.is_some_and(|x| x <= 241.0)
            } else {
                wd.is_none()
            }
            && p.ctl.state(0) == PitState::Dnf;
        println!(
            "P13 s {s} t {t}: {} surface ok {surface_ok} retired {r:?} s withdrawn {wd:?} s state {:?}",
            if ok { "ok  " } else { "FAIL" },
            p.ctl.state(0)
        );
        ok
    });
    assert!(rows.iter().all(|x| *x));
}

#[test]
fn desktop_pit_entry_wall_regression() {
    for (variant, k) in [(0, 0), (1, 12), (2, 23)] {
        let s = run_stop_with_venue(variant, k, 1, &[], true);
        println!(
            "pit route variant={variant} box={k} called={:?} serviced={:?} released={:?} outside={} recoveries={} outcome={:?}",
            s.called_tick, s.service_tick, s.released_tick, s.outside, s.recoveries, s.outcome,
        );
        assert_eq!(s.outcome, Some(StopOutcome::Served), "box {k}");
        assert!(
            s.service_tick.is_some() && s.released_tick.is_some(),
            "box {k}"
        );
        assert_eq!(
            s.outside, 0,
            "one or more wheels left the legal pit surface: box {k}"
        );
        assert_eq!(s.recoveries, 0, "car needed a physics recovery: box {k}");
        assert!(
            s.lap_tick < 60 * 60 * 60,
            "did not rejoin and cross the line: box {k}"
        );
    }
}
