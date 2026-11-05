//! Phase 6B fixtures, preregistered in `docs/phase-6b-pits.md` section 7. Thresholds are the
//! contract's; nothing here changes after the first run. P7 is in `rejoin_fix_fixtures.rs` (it
//! uses that file's D1 pose). `probe_explore` is not a fixture: it runs on its own seed.
//! Run: cargo test --release -p sim-core --test phase6b_fixtures -- --ignored --nocapture

#[path = "phase6b/mod.rs"]
mod phase6b;

use phase6b::{
    bodies_overlap, fixture_rules, pit_def, race_rules, wheels_vs_limits, Episodes, PitWiring,
};
use sim_core::rng::driver_rng;
use sim_core::variants::variant_params;
use sim_core::{ConsumablesConfig, DriverModel, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_race::{build_grid, GridSpec, PitPlan, PitViolation, RaceConfig, RaceControl, RaceState};
use sim_track::load_track;

const SEED: u64 = 0x6B00_0001;
const TYRE_TIME_S: f64 = 24.0;
const LIMIT_MPS: f64 = 16.667;
const GRID_S: f64 = 40.0;
const ROLLING_MPS: f64 = 20.0;

fn world(cfg: ConsumablesConfig, pits: bool) -> World {
    world_with(cfg, pits.then(pit_def))
}

fn world_with(cfg: ConsumablesConfig, pits: Option<sim_track::PitLaneDef>) -> World {
    let track = load_track(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .unwrap();
    let mut w = World::new(track);
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    w.set_consumables(Some(cfg));
    if let Some(def) = pits {
        let specs: Vec<_> = (0..4).map(variant_params).collect();
        w.enable_pit_lane(def, &specs);
    }
    w
}

fn spawn(w: &mut World, seed: u64, variant: usize, s: f64) -> VehicleId {
    let params = variant_params(variant);
    let t = w
        .racing_line_of_spec(&params.name)
        .expect("line")
        .trajectory()
        .t_at(s);
    let id = VehicleId(w.vehicles().len());
    let rng = driver_rng(&Rng::from_seed(seed), id);
    w.spawn_with_driver_rolling(params, s, t, DriverModel::balanced(), rng, ROLLING_MPS)
        .unwrap()
}

/// What one solo run measured.
#[derive(Debug, Default)]
struct Solo {
    lap_ticks: Vec<u64>,
    laps: u32,
    stop_box_ds: f64,
    stop_box_dt: f64,
    stopped: bool,
    max_zone_speed: f64,
    outside_while_called: u64,
    recoveries: u64,
    suspect: u64,
    stationary_s: f64,
    stops: u32,
    wear_after: f64,
    temp_after: f64,
    stint_after: Option<u32>,
    fuel_before: f64,
    fuel_after: f64,
    violations: Vec<PitViolation>,
    outlap_outside: u64,
}

fn run_solo(variant: usize, stop_lap: Option<u32>, refuel_kg: f64, laps_target: u32) -> Solo {
    run_solo_def(pit_def(), variant, stop_lap, refuel_kg, laps_target)
}

fn run_solo_def(
    def: sim_track::PitLaneDef,
    variant: usize,
    stop_lap: Option<u32>,
    refuel_kg: f64,
    laps_target: u32,
) -> Solo {
    let mut w = world_with(ConsumablesConfig::race_default(), stop_lap.map(|_| def));
    let id = spawn(&mut w, SEED, variant, GRID_S);
    let mut wiring = stop_lap.map(|lap| {
        let mut p = PitWiring::new(
            &w,
            def,
            fixture_rules(),
            PitPlan {
                stop_lap: vec![lap],
                tyre_time_s: vec![TYRE_TIME_S],
                box_index: vec![0],
            },
        );
        p.refuel_kg = refuel_kg;
        p
    });
    let mut out = Solo::default();
    let mut prev_laps = 0;
    let length = w.track().length();
    let mut done_tick: Option<u64> = None;
    while w.vehicles()[0].laps_completed < laps_target && w.sim_tick() < 60 * 60 * 90 {
        if let Some(p) = wiring.as_mut() {
            p.update(&mut w, Some(0), &|_| false);
        }
        w.step_sim_tick();
        let tick = w.sim_tick();
        let e = &w.vehicles()[0];
        if e.laps_completed != prev_laps {
            prev_laps = e.laps_completed;
            out.lap_ticks.push(tick);
        }
        let st = e.vehicle.state();
        out.recoveries = st.recovered_steps;
        if e.last_crossing == sim_core::LapCrossing::Suspect {
            out.suspect += 1;
        }
        let (outside, _) = wheels_vs_limits(w.track(), e);
        if let Some(p) = wiring.as_ref() {
            let called = p.ctl.is_called(0);
            if called && outside {
                out.outside_while_called += 1;
            }
            if called && !out.stopped && p.ctl.stationary_s(0) > 0.0 {
                out.stopped = true;
                let (box_s, _) = p.ctl.box_of(0);
                out.stop_box_ds = w.track().signed_delta_s(e.coord.s, box_s);
                out.stop_box_dt = e.coord.t - def.box_t;
                out.fuel_before = st.consumables.and_then(|c| c.fuel_kg).unwrap_or(0.0);
            }
            if p.ctl.is_released(0) && done_tick.is_none() {
                done_tick = Some(tick);
                let c = st.consumables.expect("consumables");
                out.wear_after = c.tyres.iter().map(|t| t.wear).fold(0.0, f64::max);
                out.temp_after = c.tyres.iter().map(|t| t.temp_c).fold(0.0, f64::max);
                out.fuel_after = c.fuel_kg.unwrap_or(0.0);
            }
            if done_tick.is_some_and(|d| tick == d + 120) {
                out.stint_after = w.dash(id).map(|d| d.stint_laps);
            }
            if done_tick.is_some_and(|d| tick <= d + 100 * 60) && outside {
                out.outlap_outside += 1;
            }
            if def.in_limit_zone(e.coord.s, length) && called {
                out.max_zone_speed = out.max_zone_speed.max(st.forward_speed());
            }
        }
    }
    out.laps = w.vehicles()[0].laps_completed;
    if let Some(p) = wiring.as_ref() {
        out.stationary_s = p.ctl.stationary_s(0);
        out.stops = p.ctl.stops(0);
        out.violations = p.ctl.violations().iter().map(|v| v.2).collect();
    }
    out
}

fn p1_gates(label: &str, s: &Solo, twin: &Solo, lap: usize) -> bool {
    let loss = (s.lap_ticks[lap] as f64 - twin.lap_ticks[lap] as f64) / 60.0;
    let rows = [
        (
            "stopped in the box",
            s.stopped && s.stop_box_ds.abs() <= 1.0 && s.stop_box_dt.abs() <= 0.5,
        ),
        ("zone speed", s.max_zone_speed <= LIMIT_MPS),
        ("limits", s.outside_while_called == 0),
        ("integrity", s.recoveries == 0 && s.suspect == 0),
        ("pit loss", (45.0..=80.0).contains(&loss)),
        ("one stop", s.stops == 1),
        ("no violations", s.violations.is_empty()),
    ];
    println!(
        "{label}: ds {:.2} dt {:.2} zone {:.3} outside {} rec {} sus {} loss {:.1} s stops {} stat {:.1} s viol {:?}",
        s.stop_box_ds, s.stop_box_dt, s.max_zone_speed, s.outside_while_called, s.recoveries,
        s.suspect, loss, s.stops, s.stationary_s, s.violations
    );
    let mut ok = true;
    for (name, pass) in rows {
        println!("  {label} {name}: {}", if pass { "PASS" } else { "FAIL" });
        ok &= pass;
    }
    ok
}

#[test]
#[ignore = "preregistered fixture"]
fn p1_solo_stop() {
    let s = run_solo(0, Some(3), 0.0, 6);
    let twin = run_solo(0, None, 0.0, 6);
    assert!(p1_gates("P1", &s, &twin, 4));
}

#[test]
#[ignore = "preregistered fixture"]
fn p2_service_results() {
    let s = run_solo(0, Some(3), 20.0, 6);
    let rise = s.fuel_after - s.fuel_before;
    println!(
        "P2: wear {:.4} T {:.2} stint {:?} fuel {:.2} -> {:.2} stat {:.2}",
        s.wear_after, s.temp_after, s.stint_after, s.fuel_before, s.fuel_after, s.stationary_s
    );
    assert!(s.wear_after < 1e-6);
    assert!((s.temp_after - 60.0).abs() < 1.0, "T just after the fit");
    assert_eq!(s.stint_after, Some(0));
    assert!((rise - 20.0).abs() <= 0.5);
    assert!(s.stationary_s >= 24.0);
}

#[test]
#[ignore = "preregistered fixture"]
fn p3_fresh_tyres_are_faster() {
    let s = run_solo(0, Some(20), 0.0, 27);
    let lap = |k: usize| (s.lap_ticks[k] - s.lap_ticks[k - 1]) as f64 / 60.0;
    // lap_ticks[k] is the crossing that completes lap k + 1.
    let before = (lap(16) + lap(17) + lap(18)) / 3.0;
    let after = (lap(22) + lap(23) + lap(24)) / 3.0;
    println!(
        "P3: laps 17-19 {before:.3} s, laps 23-25 {after:.3} s, gain {:.3} s, out-lap outside {}",
        before - after,
        s.outlap_outside
    );
    assert!(before - after >= 0.3);
    assert_eq!(s.outlap_outside, 0);
}

#[test]
#[ignore = "preregistered fixture"]
fn p4_other_specs() {
    let mut ok = true;
    for v in 1..4 {
        let s = run_solo(v, Some(3), 0.0, 6);
        let twin = run_solo(v, None, 0.0, 6);
        ok &= p1_gates(&format!("P4 v{v}"), &s, &twin, 4);
    }
    assert!(ok);
}

#[test]
#[ignore = "preregistered fixture"]
fn p5_adjacent_boxes() {
    const N: usize = 4;
    let mut w = world(ConsumablesConfig::race_default(), true);
    // Nose to tail, 40 m apart, so they arrive in order, adjacent boxes in reverse so the
    // later cars pass the earlier ones' bays.
    for k in 0..N {
        spawn(&mut w, SEED, 0, GRID_S + 40.0 * (N - 1 - k) as f64);
    }
    let def = pit_def();
    let mut p = PitWiring::new(
        &w,
        def,
        fixture_rules(),
        PitPlan {
            stop_lap: vec![2; N],
            tyre_time_s: vec![TYRE_TIME_S; N],
            box_index: (0..N as u32).collect(),
        },
    );
    let length = w.track().length();
    let mut contact_ticks = 0u64;
    let mut outside = 0u64;
    let mut zone = 0.0f64;
    while w.vehicles().iter().any(|e| e.laps_completed < 5) && w.sim_tick() < 60 * 60 * 15 {
        p.update(&mut w, Some(0), &|_| false);
        w.step_sim_tick();
        for a in 0..N {
            let e = &w.vehicles()[a];
            if p.ctl.is_called(a) {
                if wheels_vs_limits(w.track(), e).0 {
                    outside += 1;
                }
                if def.in_limit_zone(e.coord.s, length) {
                    zone = zone.max(e.vehicle.state().forward_speed());
                }
            }
            for b in a + 1..N {
                if bodies_overlap(e, &w.vehicles()[b]) {
                    contact_ticks += 1;
                }
            }
        }
    }
    let stops: Vec<u32> = (0..N).map(|i| p.ctl.stops(i)).collect();
    let v: Vec<_> = p.ctl.violations().iter().map(|v| v.2).collect();
    println!("P5: contacts {contact_ticks} outside {outside} zone {zone:.3} stops {stops:?} violations {v:?}");
    assert_eq!(contact_ticks, 0);
    assert_eq!(outside, 0);
    assert!(zone <= LIMIT_MPS);
    assert!(stops.iter().all(|&x| x == 1));
    assert!(v.iter().all(|x| *x != PitViolation::UnsafeRelease));
}

fn rc_config() -> RaceConfig {
    RaceConfig {
        sim_dt: sim_core::SIM_DT,
        countdown_ticks: 120,
        total_laps: 1_000_000,
        retire_stall_ticks: 3600,
        retire_stall_ds: 0.5,
    }
}

/// Runs the small race. `seed` selects the fixture or the exploration.
fn small_race(seed: u64, trace: bool) -> bool {
    const N: usize = 12;
    const TICKS: u64 = 15 * 60 * 60;
    const START_PHASE_TICKS: u64 = 30 * 60;
    let mut w = world(ConsumablesConfig::race_default(), true);
    let coords = {
        let line = w.racing_line().expect("line");
        let p = variant_params(0);
        build_grid(
            w.track(),
            GridSpec {
                n: N,
                car_length: p.dimensions.length,
                car_width: p.dimensions.width,
                d_lat: 2.117,
                start_finish_s: w.track().start_finish_s(),
            },
            |s| line.trajectory().t_at(s),
            |s| line.corridor().white_bounds(s),
        )
        .expect("grid")
    };
    let race = Rng::from_seed(seed);
    let mut abilities_rng = race.derive("abilities");
    let models: Vec<DriverModel> = (0..N)
        .map(|_| {
            let mut m = DriverModel::balanced();
            m.reaction_time = abilities_rng.range_f64(0.15, 0.25);
            m
        })
        .collect();
    for (i, c) in coords.iter().enumerate() {
        w.spawn_with_driver(
            variant_params(0),
            c.s,
            c.t,
            models[i],
            driver_rng(&race, VehicleId(i)),
        )
        .unwrap();
    }
    let reaction: Vec<f64> = models.iter().map(|m| m.reaction_time).collect();
    let mut rc = RaceControl::new(&reaction, rc_config());
    rc.try_transition(RaceState::Gridded).unwrap();
    rc.try_transition(RaceState::Countdown).unwrap();
    let mut p = PitWiring::new(
        &w,
        pit_def(),
        fixture_rules(),
        PitPlan::for_field(&race, N, (3, 5)),
    );
    let mut green = None;
    let mut episodes = vec![Episodes::default(); N];
    let mut contact_ticks = 0u64;
    let mut integrity = 0u64;
    for _ in 0..TICKS {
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
        p.race_control(&mut w, &mut rc, tick);
        let holds: Vec<_> = (0..N)
            .map(|i| rc.is_held(i).then_some(sim_core::STATIONARY_HOLD))
            .collect();
        w.step_sim_tick_with_overrides(&holds);
        if trace && tick % 30 == 0 {
            for a in 0..N {
                if !p.ctl.is_called(a)
                    || !pit_def().on_road(w.vehicles()[a].coord.s, w.track().length())
                {
                    continue;
                }
                let e = &w.vehicles()[a];
                println!(
                    "W {tick} car {a} {:?} {:?} s {:.1} t {:.2} v {:.2} mode {:?}",
                    p.ctl.state(a),
                    w.driver(VehicleId(a)).unwrap().pit_phase(),
                    e.coord.s,
                    e.coord.t,
                    e.vehicle.state().forward_speed(),
                    w.driver(VehicleId(a)).unwrap().intent().mode
                );
            }
        }
        for a in 0..N {
            let e = &w.vehicles()[a];
            let (o, b) = wheels_vs_limits(w.track(), e);
            episodes[a].update(tick, o, b);
            if e.vehicle.state().recovered_steps > 0
                || e.last_crossing == sim_core::LapCrossing::Suspect
            {
                integrity += 1;
            }
            if green.is_some_and(|g| tick >= g + START_PHASE_TICKS) {
                for bb in a + 1..N {
                    if bodies_overlap(e, &w.vehicles()[bb]) {
                        contact_ticks += 1;
                        if trace {
                            let o = &w.vehicles()[bb];
                            println!(
                                "contact tick {tick} cars {a} {bb} s {:.1} t {:.1} v {:.1} {:?} | s {:.1} t {:.1} v {:.1} {:?}",
                                e.coord.s, e.coord.t, e.vehicle.state().forward_speed(), p.ctl.state(a),
                                o.coord.s, o.coord.t, o.vehicle.state().forward_speed(), p.ctl.state(bb),
                            );
                        }
                    }
                }
            }
        }
    }
    let count: usize = episodes.iter().map(Episodes::count).sum();
    let longest = episodes
        .iter()
        .map(Episodes::longest_ticks)
        .max()
        .unwrap_or(0);
    let open = episodes.iter().filter(|e| e.is_open()).count();
    let stops: Vec<u32> = (0..N).map(|i| p.ctl.stops(i)).collect();
    let v: Vec<_> = p.ctl.violations().to_vec();
    let laps: Vec<u32> = w.vehicles().iter().map(|e| e.laps_completed).collect();
    println!(
        "small race seed {seed:#x}: integrity {integrity} episodes {count} longest {:.1} s open {open} contacts {contact_ticks} stops {stops:?} laps {laps:?} violations {v:?}",
        longest as f64 / 60.0
    );
    integrity == 0
        && count <= 6
        && longest <= 3600
        && open == 0
        && contact_ticks == 0
        && stops.iter().all(|&x| x == 1)
        && v.is_empty()
}

#[test]
#[ignore = "preregistered fixture"]
fn p6_small_race() {
    assert!(small_race(SEED, true));
}

/// P8, added after the fact (contract section 11; written after the races of run 3 failed): the
/// only box at the last box's position, on fresh and on worn tyres.
#[test]
#[ignore = "fixture added after the fact, Amendment 3"]
fn p8_far_box() {
    let mut def = pit_def();
    def.box_first_s =
        (def.box_first_s + def.box_spacing_m * f64::from(def.box_count - 1)).rem_euclid(4138.0);
    def.box_count = 1;
    let mut ok = true;
    for (lap, target, idx) in [(3u32, 6u32, 4usize), (18, 21, 19)] {
        let s = run_solo_def(def, 0, Some(lap), 0.0, target);
        let twin = run_solo(0, None, 0.0, target);
        ok &= p1_gates(&format!("P8 lap {lap}"), &s, &twin, idx);
    }
    assert!(ok);
}

/// Not a fixture: exploration on its own seed, with a trace of one stop.
#[test]
#[ignore = "exploration, not preregistered"]
fn probe_explore() {
    let mut w = world(ConsumablesConfig::race_default(), true);
    let _ = race_rules();
    spawn(&mut w, 0x6B0E_0001, 0, GRID_S);
    let mut p = PitWiring::new(
        &w,
        pit_def(),
        fixture_rules(),
        PitPlan {
            stop_lap: vec![2],
            tyre_time_s: vec![TYRE_TIME_S],
            box_index: vec![0],
        },
    );
    let mut last = None;
    let mut lastp = None;
    while w.vehicles()[0].laps_completed < 4 && w.sim_tick() < 60 * 60 * 8 {
        p.update(&mut w, Some(0), &|_| false);
        w.step_sim_tick();
        let e = &w.vehicles()[0];
        let st = e.vehicle.state();
        let d = w.driver(VehicleId(0)).unwrap();
        let state = p.ctl.state(0);
        if (p.ctl.is_called(0) && w.sim_tick() % 120 == 0 && pit_def().on_road(e.coord.s, 4138.0))
            || last != Some(state)
            || w.driver(VehicleId(0)).unwrap().pit_phase() != lastp
        {
            println!(
                "tick {} {:?} {:?} s {:.1} t {:.2} v {:.2} psi {:.3} in {:?} mode {:?} rejoin {:?} fuel {:.1} w {:.3}",
                w.sim_tick(), state, d.pit_phase(), e.coord.s, e.coord.t, st.forward_speed(),
                d.perceived().heading_error, d.last_input().steer, d.intent().mode, d.rejoin_status(),
                st.consumables.and_then(|c| c.fuel_kg).unwrap_or(0.0),
                st.consumables.map_or(0.0, |c| c.tyres[0].wear)
            );
            last = Some(state);
            lastp = d.pit_phase();
        }
    }
    println!(
        "laps {} violations {:?}",
        w.vehicles()[0].laps_completed,
        p.ctl.violations()
    );
}

/// Diagnostic after fixture failure 1 (read-only, the fixture's seed): where wheels leave, why
/// cars queue, where speeding happens.
#[test]
#[ignore = "diagnostic"]
fn diag_small_race() {
    const N: usize = 12;
    let mut w = world(ConsumablesConfig::race_default(), true);
    let coords = {
        let line = w.racing_line().expect("line");
        let p = variant_params(0);
        build_grid(
            w.track(),
            GridSpec {
                n: N,
                car_length: p.dimensions.length,
                car_width: p.dimensions.width,
                d_lat: 2.117,
                start_finish_s: w.track().start_finish_s(),
            },
            |s| line.trajectory().t_at(s),
            |s| line.corridor().white_bounds(s),
        )
        .expect("grid")
    };
    let race = Rng::from_seed(SEED);
    let mut abilities_rng = race.derive("abilities");
    let models: Vec<DriverModel> = (0..N)
        .map(|_| {
            let mut m = DriverModel::balanced();
            m.reaction_time = abilities_rng.range_f64(0.15, 0.25);
            m
        })
        .collect();
    for (i, c) in coords.iter().enumerate() {
        w.spawn_with_driver(
            variant_params(0),
            c.s,
            c.t,
            models[i],
            driver_rng(&race, VehicleId(i)),
        )
        .unwrap();
    }
    let reaction: Vec<f64> = models.iter().map(|m| m.reaction_time).collect();
    let mut rc = RaceControl::new(&reaction, rc_config());
    rc.try_transition(RaceState::Gridded).unwrap();
    rc.try_transition(RaceState::Countdown).unwrap();
    let mut p = PitWiring::new(
        &w,
        pit_def(),
        fixture_rules(),
        PitPlan::for_field(&race, N, (3, 5)),
    );
    let mut green = None;
    let mut seen = 0;
    for _ in 0..(15 * 60 * 60) {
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
        p.race_control(&mut w, &mut rc, tick);
        let holds: Vec<_> = (0..N)
            .map(|i| rc.is_held(i).then_some(sim_core::STATIONARY_HOLD))
            .collect();
        w.step_sim_tick_with_overrides(&holds);
        // After failure 2: the two contact episodes and the speeding, read-only.
        let watch: &[(u64, u64, &[usize])] = &[
            (25100, 25240, &[6, 7]),
            (27300, 27450, &[8, 11]),
            (22560, 22590, &[6]),
            (22690, 22720, &[5]),
        ];
        for (a, b, cars) in watch {
            if tick >= *a && tick <= *b && (tick - a) % 10 == 0 {
                for &i in *cars {
                    let e = &w.vehicles()[i];
                    let d = w.driver(VehicleId(i)).unwrap();
                    let inp = d.last_input();
                    println!(
                        "W {tick} car {i} {:?} {:?} s {:.1} t {:.2} v {:.2} psi {:.3} gap {:?} gs {:?} th {:.2} br {:.2} mode {:?} own {:?} cd {:.3}",
                        p.ctl.state(i), d.pit_phase(), e.coord.s, e.coord.t, e.vehicle.state().forward_speed(),
                        d.perceived().heading_error, d.gap().map(|g| g.gap_s), d.gap_speeds(), inp.throttle, inp.brake,
                        d.intent().mode, d.plan().offset.map(|o| o.owner), w.aero_wake(VehicleId(i)).map_or(1.0, |a| a.cd_mult)
                    );
                }
            }
        }
        for v in &p.ctl.violations()[seen..] {
            let e = &w.vehicles()[v.1];
            println!(
                "VIOL tick {} car {} {:?} s {:.1} t {:.2} v {:.2} g_plan {:?}",
                v.0,
                v.1,
                v.2,
                e.coord.s,
                e.coord.t,
                e.vehicle.state().forward_speed(),
                w.driver(VehicleId(v.1)).unwrap().perceived_grip()
            );
        }
        seen = p.ctl.violations().len();
    }
}

#[test]
#[ignore = "diagnostic"]
fn diag_where_wheels_leave() {
    let mut w = world(ConsumablesConfig::race_default(), true);
    spawn(&mut w, SEED, 0, GRID_S);
    let mut p = PitWiring::new(
        &w,
        pit_def(),
        fixture_rules(),
        PitPlan {
            stop_lap: vec![3],
            tyre_time_s: vec![TYRE_TIME_S],
            box_index: vec![0],
        },
    );
    let mut printed = 0;
    while w.vehicles()[0].laps_completed < 5 {
        p.update(&mut w, Some(0), &|_| false);
        w.step_sim_tick();
        let e = &w.vehicles()[0];
        if p.ctl.is_called(0) && wheels_vs_limits(w.track(), e).0 {
            printed += 1;
            if printed % 8 == 1 {
                println!(
                    "OUT tick {} s {:.2} t {:.2} psi {:.3} v {:.2} phase {:?}",
                    w.sim_tick(),
                    e.coord.s,
                    e.coord.t,
                    w.driver(VehicleId(0)).unwrap().perceived().heading_error,
                    e.vehicle.state().forward_speed(),
                    p.ctl.state(0)
                );
            }
        }
    }
    println!("out ticks {printed}");
}

/// Not a fixture: Amendment 2's pre-run check, on seeds other than the fixtures'.
#[test]
#[ignore = "exploration, not preregistered"]
fn probe_a2_small_races() {
    for seed in [0x6B0E_0011u64, 0x6B0E_0012, 0x6B0E_0013] {
        println!("{seed:#x} passes the P6 gates: {}", small_race(seed, true));
    }
}
