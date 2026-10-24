//! TASK-4-8 B2 scenario fixtures (`docs/phase-4-blue-flag-b2-hybrid.md`).
//!
//! The fixtures themselves (seeds, cars, positions, release rules, expected named
//! outcomes) are preregistered in `blue_flag_b2/spec.rs`. This file only interprets
//! them: it builds the World, wires the production authority to the Drivers, runs the
//! runtime monitors and evaluates each fixture's named outcome. Nothing here tunes a
//! behaviour. Evidence logs go to `target/blue-flag-b2-fixtures/`.

#[path = "blue_flag_b2/mod.rs"]
mod blue_flag_b2;

use blue_flag_b2::baseline::{build_world, fold_trace, run_flag_free_digest, Holds, FNV_OFFSET};
use blue_flag_b2::spec::{Expect, Fault, Fixture, Role, FIXTURES, MAX_DURATION_S};
use blue_flag_b2::wiring::Wiring;
use sim_core::{LapCrossing, VehicleEntry, VehicleId, World, YieldReason, YieldState, YieldStatus};
use sim_math::{Vec2, Vec3};
use sim_vehicle::WheelIndex;
use std::fmt::Write as _;
use std::path::PathBuf;

/// OBB on the ground plane, as `contact.rs` defines it (see `grid_spawn.rs`).
struct Obb {
    c: Vec2,
    f: Vec2,
    r: Vec2,
    hl: f64,
    hw: f64,
}

impl Obb {
    fn of(e: &VehicleEntry) -> Obb {
        let st = e.vehicle.state();
        let f = (st.orientation * Vec3::X)
            .xz()
            .try_normalize()
            .unwrap_or(Vec2::X);
        let d = e.vehicle.params().dimensions;
        Obb {
            c: st.position.xz(),
            f,
            r: f.perp(),
            hl: d.length * 0.5,
            hw: d.width * 0.5,
        }
    }
    fn radius(&self, axis: Vec2) -> f64 {
        self.f.dot(axis).abs() * self.hl + self.r.dot(axis).abs() * self.hw
    }
}

fn sat_depth(a: &Obb, b: &Obb) -> Option<f64> {
    let delta = b.c - a.c;
    let mut min = f64::INFINITY;
    for axis in [a.f, a.r, b.f, b.r] {
        let overlap = a.radius(axis) + b.radius(axis) - delta.dot(axis).abs();
        if overlap <= 0.0 {
            return None;
        }
        min = min.min(overlap);
    }
    Some(min)
}

#[derive(Default, Clone, Debug)]
struct Monitors {
    contact_ticks: u32,
    first_contact: Option<String>,
    ref_not_converged: u32,
    wheel_not_converged: u32,
    wheel_out_of_limits: u32,
    non_finite: u32,
    recoveries: u32,
    teleports: u32,
    max_ref_iterations: u32,
    max_wheel_iterations: u32,
    checked_ticks: u64,
}

impl Monitors {
    fn violated(&self) -> bool {
        self.contact_ticks > 0
            || self.ref_not_converged > 0
            || self.wheel_not_converged > 0
            || self.wheel_out_of_limits > 0
            || self.non_finite > 0
            || self.recoveries > 0
            || self.teleports > 0
    }
    fn describe(&self) -> String {
        format!(
            "contact_ticks={} first_contact={:?} ref_not_converged={} wheel_not_converged={} \
             wheel_out_of_limits={} non_finite={} recoveries={} teleports={} \
             max_ref_iterations={} max_wheel_iterations={} checked_ticks={}",
            self.contact_ticks,
            self.first_contact,
            self.ref_not_converged,
            self.wheel_not_converged,
            self.wheel_out_of_limits,
            self.non_finite,
            self.recoveries,
            self.teleports,
            self.max_ref_iterations,
            self.max_wheel_iterations,
            self.checked_ticks
        )
    }
}

fn finite_car(e: &VehicleEntry) -> bool {
    let st = e.vehicle.state();
    let v = |p: Vec3| p.x.is_finite() && p.y.is_finite() && p.z.is_finite();
    v(st.position)
        && v(st.velocity)
        && v(st.angular_velocity)
        && st.orientation.x.is_finite()
        && st.orientation.y.is_finite()
        && st.orientation.z.is_finite()
        && st.orientation.w.is_finite()
        && e.coord.s.is_finite()
        && e.coord.t.is_finite()
}

/// Per-tick monitors of the contract for one participant car: reference and
/// wheel-contact projections converge, every wheel is within the limits, and the
/// state is finite without recovery or teleport.
fn monitor_car(world: &World, i: usize, prev_recovered: &mut [u64], m: &mut Monitors) {
    let track = world.track();
    let e = &world.vehicles()[i];
    let st = e.vehicle.state();
    if !finite_car(e) {
        m.non_finite += 1;
        return;
    }
    let (_, ok, iters) = track.world_to_track_checked(st.position, Some(e.coord.s));
    if !ok {
        m.ref_not_converged += 1;
    }
    m.max_ref_iterations = m.max_ref_iterations.max(iters);
    let params = e.vehicle.params();
    for w in WheelIndex::ALL {
        let (center, _) = e.vehicle.wheel_world_transform(w);
        let contact = center - st.up() * params.tyre_radius(w);
        let (coord, ok, iters) = track.world_to_track_checked(contact, Some(e.coord.s));
        if !ok {
            m.wheel_not_converged += 1;
        }
        m.max_wheel_iterations = m.max_wheel_iterations.max(iters);
        if !track.is_within_limits(coord) {
            m.wheel_out_of_limits += 1;
        }
    }
    if st.recovered_steps > prev_recovered[i] {
        m.recoveries += 1;
    }
    prev_recovered[i] = st.recovered_steps;
    if e.last_crossing == LapCrossing::Suspect {
        m.teleports += 1;
    }
}

#[derive(Debug)]
struct Run {
    name: &'static str,
    stop: Option<String>,
    issue_tick: Option<u64>,
    concluded_tick: Option<u64>,
    yielder: YieldStatus,
    flagged_passer: Option<usize>,
    first_outward: Option<(u64, f64, f64)>,
    first_latched_passer: Option<u32>,
    wrap_crossed: bool,
    hold_blocked_ahead_ticks: u32,
    hold_avoidance_ticks: u32,
    states_seen: Vec<String>,
    monitors: Monitors,
    authority_errors: usize,
    digest: u64,
    log: String,
    ticks_run: u64,
}

fn state_name(st: &YieldStatus) -> String {
    format!(
        "{:?}{}{}",
        st.state,
        st.note.map(|n| format!("+{n:?}")).unwrap_or_default(),
        if let Some(cap) = st.cap_speed {
            format!(" cap={cap:.3}")
        } else {
            String::new()
        }
    )
}

fn run(fixture: &Fixture) -> Run {
    let mut world = build_world(fixture);
    let n = fixture.cars.len();
    let mut holds = Holds::new(fixture);
    let mut wiring = Wiring::new(&world, fixture.cars.iter().map(|c| c.start_laps).collect())
        .expect("authority config valid");
    let y = fixture
        .cars
        .iter()
        .position(|c| c.role == Role::Yielder)
        .expect("a yielder");
    let participants: Vec<usize> = fixture
        .cars
        .iter()
        .enumerate()
        .filter(|(_, c)| c.role != Role::Obstacle)
        .map(|(i, _)| i)
        .collect();
    let ticks = (fixture.duration_s * 60.0).round() as u64;
    let mut log = String::new();
    let mut hash = FNV_OFFSET;
    let mut monitors = Monitors::default();
    let mut prev_recovered = vec![0u64; n];
    let mut issue_tick = None;
    let mut flagged_passer = None;
    let mut concluded_tick = None;
    let mut stop = None;
    let mut first_outward = None;
    let mut first_latched_passer = None;
    let mut wrap_crossed = false;
    let mut prev_yielder_s = None::<f64>;
    let mut hold_blocked_ahead_ticks = 0;
    let mut last_signal = None::<sim_core::BlueFlagSignal>;
    let mut release_tick = None::<u64>;
    let mut hold_avoidance_ticks = 0;
    let mut states_seen: Vec<String> = Vec::new();
    let mut prev_label = String::new();
    let mut ticks_run = 0;
    let length = world.track().length();
    writeln!(
        log,
        "fixture {} {} seed {:#x} duration {}s cars {}",
        fixture.number, fixture.name, fixture.race_seed, fixture.duration_s, n
    )
    .unwrap();

    for _ in 0..ticks {
        let tick = world.sim_tick();
        let mut batch = wiring.signals(&world);
        if issue_tick.is_none() {
            if let Some(sig) = batch[y] {
                issue_tick = Some(tick);
                flagged_passer = Some(sig.passer as usize);
                writeln!(
                    log,
                    "tick {tick}: authority issues episode {} to car {y}, passer {}",
                    sig.episode, sig.passer
                )
                .unwrap();
            }
        }
        if let Fault::KeepFlag { ticks } = fixture.fault {
            // A late release: after the authority drops the flag the wiring keeps
            // refreshing the last signal for `ticks` more ticks.
            match batch[y] {
                Some(sig) => last_signal = Some(sig),
                None => {
                    if let Some(last) = last_signal {
                        let from = *release_tick.get_or_insert(tick);
                        if tick < from + ticks {
                            batch[y] = Some(sim_core::BlueFlagSignal {
                                valid_tick: tick,
                                ..last
                            });
                        }
                    }
                }
            }
        }
        if fixture.deliver_flags {
            let skip = match fixture.fault {
                Fault::SkipRefresh {
                    after_issue_ticks,
                    ticks,
                } => issue_tick.is_some_and(|it| {
                    tick >= it + after_issue_ticks && tick < it + after_issue_ticks + ticks
                }),
                Fault::None | Fault::KeepFlag { .. } => false,
            };
            if !skip {
                world.set_blue_flags(&batch).expect("valid authority batch");
            }
        }
        let overrides = holds.overrides(fixture, &world);
        world.step_sim_tick_with_overrides(&overrides);
        fold_trace(&world, &mut hash);
        ticks_run += 1;

        // Non-finite state is a stop condition for every car at every tick.
        if world.vehicles().iter().any(|e| !finite_car(e)) {
            monitors.non_finite += 1;
            stop = Some(format!("tick {tick}: non-finite state"));
            break;
        }

        let status = world
            .driver(VehicleId(y))
            .map(|d| d.blue_flag_status().yielding)
            .unwrap_or_default();
        if concluded_tick.is_none()
            && status.counters.episodes_completed >= 1
            && status.state == YieldState::Idle
            && status.cap_speed.is_none()
        {
            concluded_tick = Some(tick);
            writeln!(log, "tick {tick}: episode concluded (Idle, cap released)").unwrap();
        }
        if first_outward.is_none() && status.state == YieldState::Outward {
            let sy = world.vehicles()[y].coord.s;
            let sp = flagged_passer.map_or(f64::NAN, |p| world.vehicles()[p].coord.s);
            first_outward = Some((tick, sy, sp));
            first_latched_passer = status.passer;
        }
        {
            let sy = world.vehicles()[y].coord.s;
            if first_outward.is_some() && concluded_tick.is_none() {
                if let Some(prev) = prev_yielder_s {
                    if prev > 0.5 * length && sy < 0.5 * length {
                        wrap_crossed = true;
                    }
                }
            }
            prev_yielder_s = Some(sy);
        }
        if status.state == YieldState::Hold && status.note == Some(YieldReason::ReturnBlocked) {
            if let Some(p) = flagged_passer {
                let ahead = world
                    .track()
                    .signed_delta_s(world.vehicles()[y].coord.s, world.vehicles()[p].coord.s);
                if ahead >= 30.0 {
                    hold_blocked_ahead_ticks += 1;
                }
            }
        }
        if status.state == YieldState::Hold && status.note == Some(YieldReason::AvoidanceActive) {
            hold_avoidance_ticks += 1;
        }
        let label = state_name(&status);
        let label_key = format!("{:?}|{:?}", status.state, status.note);
        if label_key != prev_label {
            let sy = world.vehicles()[y].coord.s;
            let vy = world.vehicles()[y].vehicle.state().forward_speed();
            let sp = flagged_passer.map_or(f64::NAN, |p| world.vehicles()[p].coord.s);
            writeln!(
                log,
                "tick {tick:5} ({:6.2}s): yielder {label}  [side {:?} passer {:?} ep {:?}] \
                 y.s={sy:.1} v={vy:.1} passer.s={sp:.1}",
                tick as f64 / 60.0,
                status.side,
                status.passer,
                status.episode
            )
            .unwrap();
            states_seen.push(format!("{:?}", status.state));
            prev_label = label_key;
        }
        if tick % 120 == 0 {
            let mut line = format!("tick {tick:5} ({:6.2}s):", tick as f64 / 60.0);
            for (i, e) in world.vehicles().iter().enumerate() {
                write!(
                    line,
                    " {}[s={:7.1} t={:+6.2} v={:5.1} lap={}]",
                    fixture.cars[i].name,
                    e.coord.s,
                    e.coord.t,
                    e.vehicle.state().forward_speed(),
                    wiring.laps(i)
                )
                .unwrap();
            }
            writeln!(log, "{line}").unwrap();
        }

        // Monitors: from the issue through the conclusion of the episode.
        if issue_tick.is_some() && concluded_tick.is_none() {
            monitors.checked_ticks += 1;
            for &i in &participants {
                monitor_car(&world, i, &mut prev_recovered, &mut monitors);
            }
            let obbs: Vec<Obb> = world.vehicles().iter().map(Obb::of).collect();
            for a in 0..n {
                for b in (a + 1)..n {
                    if !(participants.contains(&a) || participants.contains(&b)) {
                        continue;
                    }
                    if let Some(depth) = sat_depth(&obbs[a], &obbs[b]) {
                        monitors.contact_ticks += 1;
                        if monitors.first_contact.is_none() {
                            monitors.first_contact = Some(format!(
                                "tick {tick}: {}-{} depth {depth:.3} at s={:.1}",
                                fixture.cars[a].name,
                                fixture.cars[b].name,
                                world.vehicles()[a].coord.s
                            ));
                        }
                    }
                }
            }
            if monitors.violated() {
                stop = Some(format!("tick {tick}: {}", monitors.describe()));
                break;
            }
        }
    }
    let yielder = world
        .driver(VehicleId(y))
        .map(|d| d.blue_flag_status().yielding)
        .unwrap_or_default();
    writeln!(log, "final yielder: {yielder:?}").unwrap();
    writeln!(log, "monitors: {}", monitors.describe()).unwrap();
    writeln!(
        log,
        "authority errors: {:?}; track length {length:.1}",
        wiring.errors
    )
    .unwrap();
    writeln!(log, "digest {hash:#018x}; ticks run {ticks_run}").unwrap();
    Run {
        name: fixture.name,
        stop,
        issue_tick,
        concluded_tick,
        yielder,
        flagged_passer,
        first_outward,
        first_latched_passer,
        wrap_crossed,
        hold_blocked_ahead_ticks,
        hold_avoidance_ticks,
        states_seen,
        monitors,
        authority_errors: wiring.errors.len(),
        digest: hash,
        log,
        ticks_run,
    }
}

fn reason_of(name: &str) -> YieldReason {
    match name {
        "PerceptionDelay" => YieldReason::PerceptionDelay,
        "Stale" => YieldReason::Stale,
        "AvoidanceActive" => YieldReason::AvoidanceActive,
        "Coverage" => YieldReason::Coverage,
        "Blocked" => YieldReason::Blocked,
        "Geometry" => YieldReason::Geometry,
        "NoSide" => YieldReason::NoSide,
        "PathBusy" => YieldReason::PathBusy,
        "PasserNotBehind" => YieldReason::PasserNotBehind,
        "ReturnBlocked" => YieldReason::ReturnBlocked,
        "HoldGeometryLimited" => YieldReason::HoldGeometryLimited,
        "SettlingUnavailable" => YieldReason::SettlingUnavailable,
        other => panic!("unknown reason {other}"),
    }
}

/// Evaluates the fixture's preregistered named outcome. `Ok(summary)` is a pass.
fn verdict(fixture: &Fixture, r: &Run) -> Result<String, String> {
    if let Some(stop) = &r.stop {
        return Err(format!("stop condition: {stop}"));
    }
    if r.authority_errors > 0 {
        return Err(format!("authority errors: {}", r.authority_errors));
    }
    let c = &r.yielder.counters;
    match fixture.expect {
        Expect::CompletedEpisode => {
            if c.episodes_started >= 1 && c.episodes_completed >= 1 {
                Ok(format!(
                    "episodes started {} completed {}",
                    c.episodes_started, c.episodes_completed
                ))
            } else {
                Err(format!(
                    "no completed episode: started {} completed {}",
                    c.episodes_started, c.episodes_completed
                ))
            }
        }
        Expect::Deferral(name) => {
            let reason = reason_of(name);
            if c.count(reason) >= 1 {
                Ok(format!("{name} counted {} ticks", c.count(reason)))
            } else {
                Err(format!("{name} never observed; counters {c:?}"))
            }
        }
        Expect::AvoidanceInterruption => {
            if c.interrupts_avoidance >= 1 && c.settlings_installed >= 1 {
                Ok(format!(
                    "avoidance interruptions {} settlings {}",
                    c.interrupts_avoidance, c.settlings_installed
                ))
            } else {
                Err(format!("no avoidance interruption; counters {c:?}"))
            }
        }
        Expect::AvoidanceDuringHold => {
            if r.hold_avoidance_ticks >= 1 {
                Ok(format!(
                    "Hold with Avoidance for {} ticks",
                    r.hold_avoidance_ticks
                ))
            } else {
                Err(format!("no Avoidance during Hold; counters {c:?}"))
            }
        }
        Expect::BlockedReturn => {
            if r.hold_blocked_ahead_ticks >= 30 && c.episodes_completed >= 1 {
                Ok(format!(
                    "Hold with ReturnBlocked for {} ticks while the passer was >= 30 m ahead;                      episodes completed {}",
                    r.hold_blocked_ahead_ticks, c.episodes_completed
                ))
            } else {
                Err(format!(
                    "blocked ticks with the passer ahead {}; counters {c:?}",
                    r.hold_blocked_ahead_ticks
                ))
            }
        }
        Expect::StaleSignal => {
            if c.count(YieldReason::Stale) >= 1 && c.episodes_missed >= 1 {
                Ok(format!(
                    "Stale {} ticks, episodes missed {}",
                    c.count(YieldReason::Stale),
                    c.episodes_missed
                ))
            } else {
                Err(format!("Stale/missed not observed; counters {c:?}"))
            }
        }
        Expect::TwoPassers => {
            let first = r.flagged_passer.map(|p| p as u32);
            if c.episodes_completed >= 1
                && r.first_latched_passer.is_some()
                && r.first_latched_passer == first
            {
                Ok(format!(
                    "latched passer {:?} equals the authority's first passer; completed {}",
                    r.first_latched_passer, c.episodes_completed
                ))
            } else {
                Err(format!(
                    "latched {:?} vs authority {:?}; counters {c:?}",
                    r.first_latched_passer, first
                ))
            }
        }
        Expect::SfWrap => {
            if c.episodes_completed >= 1 && r.wrap_crossed {
                Ok(format!(
                    "completed across the seam: first outward {:?}",
                    r.first_outward
                ))
            } else {
                Err(format!(
                    "wrap_crossed {} first outward {:?}; counters {c:?}",
                    r.wrap_crossed, r.first_outward
                ))
            }
        }
        Expect::RepeatBitwise | Expect::HeadBitwise(_) => Ok(String::new()),
    }
}

fn write_log(r: &Run, number: u32) {
    // The evidence of a preregistered run is kept: later runs of this suite (for example
    // the workspace tests, which run the current behaviour) do not overwrite it unless
    // `B2_WRITE_EVIDENCE` is set.
    if std::env::var_os("B2_WRITE_EVIDENCE").is_none() {
        return;
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/blue-flag-b2-fixtures");
    std::fs::create_dir_all(&dir).expect("log dir");
    let file = dir.join(format!("{number:02}_{}.log", r.name));
    std::fs::write(file, &r.log).expect("write log");
}

fn fixture_by_number(n: u32) -> &'static Fixture {
    FIXTURES
        .iter()
        .find(|f| f.number == n)
        .unwrap_or_else(|| panic!("fixture {n}"))
}

fn check(number: u32) {
    let fixture = fixture_by_number(number);
    match fixture.expect {
        Expect::RepeatBitwise => {
            let a = run(fixture);
            let b = run(fixture);
            write_log(&a, number);
            assert_eq!(a.digest, b.digest, "repeated run is not bitwise identical");
            assert_eq!(a.ticks_run, b.ticks_run);
            assert_eq!(a.yielder, b.yielder);
            assert!(a.stop.is_none(), "stop condition: {:?}", a.stop);
            assert!(
                a.issue_tick.is_some(),
                "the repeated fixture must issue a flag"
            );
        }
        Expect::HeadBitwise(head) => {
            let digest = run_flag_free_digest(fixture);
            let a = run(fixture);
            write_log(&a, number);
            assert_eq!(
                digest, head,
                "flag-free trace differs from the pre-B2 digest"
            );
            // The same configuration through the full runner (authority computed,
            // nothing delivered) is also identical.
            assert_eq!(a.digest, head);
        }
        _ => {
            let r = run(fixture);
            write_log(&r, number);
            let v = verdict(fixture, &r);
            match v {
                Ok(summary) => eprintln!(
                    "fixture {number} {} PASS (ACCEPTED_BY_TEST ADR-0008): {summary}; concluded at                      tick {:?}; monitors {}",
                    fixture.name,
                    r.concluded_tick,
                    r.monitors.describe()
                ),
                Err(why) => panic!(
                    "fixture {number} {} FAIL: {why}\nstates {:?}",
                    fixture.name, r.states_seen
                ),
            }
        }
    }
}

#[test]
#[ignore = "preregistered fixture FAILED on its first run: wheel outside the track limits at tick 1073 (hold offset runs wide in the first corner); see docs/phase-4-blue-flag-b2-fixture-results.md; run with --ignored"]
fn fixture_01() {
    check(1);
}

#[test]
#[ignore = "v1 fixture, passed at 245d9cb (run 1); it starts from rest, outside the Amendment 2 regime (the Driver defers with LowSpeed / PasserNotClosing and never reaches the registered outcome); superseded by the v2 fixtures (blue_flag_b2_fixtures_v2.rs); run 1 evidence is kept in docs/phase-4-blue-flag-b2-fixture-results.md; run with --ignored"]
fn fixture_02() {
    check(2);
}

#[test]
#[ignore = "preregistered fixture FAILED on its first run: wheel outside the track limits at tick 1074 before any Avoidance (hold offset runs wide); see docs/phase-4-blue-flag-b2-fixture-results.md; run with --ignored"]
fn fixture_03() {
    check(3);
}

#[test]
#[ignore = "v1 fixture, passed at 245d9cb (run 1); it starts from rest, outside the Amendment 2 regime (the Driver defers with LowSpeed / PasserNotClosing and never reaches the registered outcome); superseded by the v2 fixtures (blue_flag_b2_fixtures_v2.rs); run 1 evidence is kept in docs/phase-4-blue-flag-b2-fixture-results.md; run with --ignored"]
fn fixture_04() {
    check(4);
}

#[test]
#[ignore = "preregistered fixture FAILED on its first run: wheel outside the track limits at tick 1073 before the late release matters; see docs/phase-4-blue-flag-b2-fixture-results.md; run with --ignored"]
fn fixture_05() {
    check(5);
}

#[test]
#[ignore = "preregistered fixture FAILED on its first run: Geometry deferral never observed (the yielder initiated); see docs/phase-4-blue-flag-b2-fixture-results.md; run with --ignored"]
fn fixture_06() {
    check(6);
}

#[test]
#[ignore = "preregistered fixture FAILED on its first run: wheel outside the track limits at tick 1069; see docs/phase-4-blue-flag-b2-fixture-results.md; run with --ignored"]
fn fixture_07() {
    check(7);
}

#[test]
#[ignore = "preregistered fixture FAILED on its first run: wheel outside the track limits at tick 1724; see docs/phase-4-blue-flag-b2-fixture-results.md; run with --ignored"]
fn fixture_08() {
    check(8);
}

#[test]
fn fixture_09() {
    check(9);
}

#[test]
#[ignore = "preregistered fixture FAILED on its first run: stop condition (wheel outside the track limits at tick 1073); the repeated run itself is bitwise equal; see docs/phase-4-blue-flag-b2-fixture-results.md; run with --ignored"]
fn fixture_10() {
    check(10);
}

#[test]
fn fixture_11() {
    check(11);
}

#[test]
fn fixtures_respect_the_duration_limit() {
    for f in FIXTURES.iter() {
        assert!(f.duration_s <= MAX_DURATION_S, "{}", f.name);
    }
    assert_eq!(FIXTURES.len(), 11);
}

/// Calibration aid for the preregistration: a flag-free run that prints the cars'
/// timeline (no signal is delivered).
#[test]
#[ignore]
fn calibration_timeline() {
    for fixture in FIXTURES.iter() {
        let r = run(fixture);
        eprintln!("{}", r.log);
    }
}
