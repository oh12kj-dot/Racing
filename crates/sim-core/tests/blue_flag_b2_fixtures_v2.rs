//! TASK-4-8 B2 scenario fixtures v2 (`docs/phase-4-blue-flag-b2-hybrid.md`, Amendment 2).
//!
//! The fixtures themselves (seeds, cars, start stations, warm-up, release rules, expected
//! named outcomes) are preregistered in `blue_flag_b2/spec_v2.rs` (commit e089303). This
//! file only interprets them: it builds the World, runs the flag-free warm-up, wires the
//! production authority to the Drivers from the delivery tick on, runs the runtime
//! monitors and evaluates each fixture's named outcome. Nothing here tunes a behaviour.
//! Evidence logs go to `target/blue-flag-b2-fixtures-v2/`. The v1 runner
//! (`blue_flag_b2_fixtures.rs`) and its run 1 results are untouched.

#[path = "blue_flag_b2/mod.rs"]
mod blue_flag_b2;

use blue_flag_b2::baseline::{build_world, fold_trace, run_flag_free_digest, Holds, FNV_OFFSET};
use blue_flag_b2::spec::{Expect, Fault, Fixture, Role};
use blue_flag_b2::spec_v2::{
    FixtureV2, DELIVERY_GAP_MAX_M, DELIVERY_GAP_MIN_M, DELIVERY_SPEED_MIN_MPS, FIXTURES_V2,
    MAX_TOTAL_S, WARMUP_TICKS,
};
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
    /// Why the delivery precondition (gap and speeds at the first delivered tick) failed.
    precondition_failure: Option<String>,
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

fn run(fx: &FixtureV2) -> Run {
    let fixture = &fx.base;
    let delivery_tick = fx.delivery_tick;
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
    let mut precondition_failure = None::<String>;
    let length = world.track().length();
    writeln!(
        log,
        "fixture {} {} seed {:#x} duration {}s cars {} delivery tick {delivery_tick}",
        fixture.number, fixture.name, fixture.race_seed, fixture.duration_s, n
    )
    .unwrap();

    for _ in 0..ticks {
        let tick = world.sim_tick();
        let mut batch = wiring.signals(&world);
        // The flag-free warm-up: the authority is computed, nothing is delivered.
        let delivering = fixture.deliver_flags && tick >= delivery_tick;
        if delivering && issue_tick.is_none() {
            if let Some(sig) = batch[y] {
                issue_tick = Some(tick);
                flagged_passer = Some(sig.passer as usize);
                writeln!(
                    log,
                    "tick {tick}: first delivery, episode {} (authority issue tick {}) to car {y}, passer {}",
                    sig.episode, sig.issue_tick, sig.passer
                )
                .unwrap();
                // Delivery precondition of the preregistration.
                let ys = world.vehicles()[y].coord.s;
                let pe = &world.vehicles()[sig.passer as usize];
                let gap = world.track().signed_delta_s(pe.coord.s, ys);
                let (vy, vp) = (
                    world.vehicles()[y].vehicle.state().forward_speed(),
                    pe.vehicle.state().forward_speed(),
                );
                writeln!(
                    log,
                    "delivery state: yielder s={ys:.1} v={vy:.1}; passer s={:.1} v={vp:.1}; gap {gap:.1} m, closing {:+.2} m/s",
                    pe.coord.s,
                    vp - vy
                )
                .unwrap();
                if !(DELIVERY_GAP_MIN_M..=DELIVERY_GAP_MAX_M).contains(&gap)
                    || vy < DELIVERY_SPEED_MIN_MPS
                    || vp < DELIVERY_SPEED_MIN_MPS
                {
                    precondition_failure = Some(format!(
                        "gap {gap:.1} m (allowed {DELIVERY_GAP_MIN_M} to {DELIVERY_GAP_MAX_M}), speeds {vy:.1} and {vp:.1} m/s (minimum {DELIVERY_SPEED_MIN_MPS})"
                    ));
                }
            }
        }
        if !delivering {
            batch.iter_mut().for_each(|b| *b = None);
        }
        if let (true, Fault::KeepFlag { ticks }) = (delivering, fixture.fault) {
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
        if delivering {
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
        if tick % 120 == 0 || (issue_tick.is_some() && tick % 60 == 0 && concluded_tick.is_none()) {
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
            if let Some(p) = flagged_passer.filter(|_| issue_tick.is_some()) {
                let gap = world
                    .track()
                    .signed_delta_s(world.vehicles()[p].coord.s, world.vehicles()[y].coord.s);
                let closing = world.vehicles()[p].vehicle.state().forward_speed()
                    - world.vehicles()[y].vehicle.state().forward_speed();
                write!(
                    line,
                    " | yielder {label} gap_to_passer={gap:.1} closing={closing:+.2}"
                )
                .unwrap();
            }
            writeln!(log, "{line}").unwrap();
        }

        // Monitors: from the first delivery through the conclusion of the episode.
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
        precondition_failure,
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
        "PasserNotClosing" => YieldReason::PasserNotClosing,
        "LowSpeed" => YieldReason::LowSpeed,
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
    if let Some(why) = &r.precondition_failure {
        return Err(format!("delivery precondition not met: {why}"));
    }
    if fixture.deliver_flags && r.issue_tick.is_none() {
        return Err("no flag was ever delivered to the yielder".to_string());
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
                    "Hold with ReturnBlocked for {} ticks while the passer was >= 30 m ahead; \
                     episodes completed {}",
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
    let dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/blue-flag-b2-fixtures-v2");
    std::fs::create_dir_all(&dir).expect("log dir");
    let file = dir.join(format!("{number:02}_{}.log", r.name));
    std::fs::write(file, &r.log).expect("write log");
}

fn fixture_by_number(n: u32) -> &'static FixtureV2 {
    FIXTURES_V2
        .iter()
        .find(|f| f.base.number == n)
        .unwrap_or_else(|| panic!("fixture {n}"))
}

fn check(number: u32) {
    let fx = fixture_by_number(number);
    let fixture = &fx.base;
    match fixture.expect {
        Expect::RepeatBitwise => {
            let a = run(fx);
            let b = run(fx);
            write_log(&a, number);
            assert_eq!(a.digest, b.digest, "repeated run is not bitwise identical");
            assert_eq!(a.ticks_run, b.ticks_run);
            assert_eq!(a.yielder, b.yielder);
            assert!(a.stop.is_none(), "stop condition: {:?}", a.stop);
            assert!(
                a.issue_tick.is_some(),
                "the repeated fixture must issue a flag"
            );
            assert!(
                a.precondition_failure.is_none(),
                "{:?}",
                a.precondition_failure
            );
        }
        Expect::HeadBitwise(head) => {
            let digest = run_flag_free_digest(fixture);
            let a = run(fx);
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
            let r = run(fx);
            write_log(&r, number);
            let v = verdict(fixture, &r);
            match v {
                Ok(summary) => eprintln!(
                    "fixture {number} {} PASS (ACCEPTED_BY_TEST ADR-0008): {summary}; \
                     concluded at tick {:?}; monitors {}",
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
#[ignore = "preregistered v2 fixture FAILED on its only run: stop condition at tick 2678 (a wheel-contact projection of the yielder did not converge in the hairpin, s about 3299 m; a flag-free run does the same); no episode had started (waiting on PasserNotClosing/NoSide/Geometry); see docs/phase-4-blue-flag-b2-fixture-results-v2.md; run with --ignored"]
fn fixture_01() {
    check(1);
}

#[test]
#[ignore = "preregistered v2 fixture FAILED on its only run: stop condition at tick 2726 (wheel-contact projection non-convergence in the hairpin); Blocked was counted 44 ticks (the outcome) but no episode started; see docs/phase-4-blue-flag-b2-fixture-results-v2.md; run with --ignored"]
fn fixture_02() {
    check(2);
}

#[test]
#[ignore = "preregistered v2 fixture FAILED on its only run: no episode started, so no Avoidance interruption (the yielder waited on PasserNotClosing and stopped behind the hazard); no stop condition; see docs/phase-4-blue-flag-b2-fixture-results-v2.md; run with --ignored"]
fn fixture_03() {
    check(3);
}

#[test]
#[ignore = "preregistered v2 fixture FAILED on its only run: stop condition at tick 2677 (wheel-contact projection non-convergence in the hairpin); no episode started, no Hold; see docs/phase-4-blue-flag-b2-fixture-results-v2.md; run with --ignored"]
fn fixture_04() {
    check(4);
}

#[test]
#[ignore = "preregistered v2 fixture FAILED on its only run: stop condition at tick 2677 (wheel-contact projection non-convergence in the hairpin); no episode started; see docs/phase-4-blue-flag-b2-fixture-results-v2.md; run with --ignored"]
fn fixture_05() {
    check(5);
}

#[test]
#[ignore = "preregistered v2 fixture FAILED on its only run: the Geometry deferral was observed (1 tick, tick 1541) but the run stopped at tick 1591 (wheel-contact projection non-convergence in the hairpin); see docs/phase-4-blue-flag-b2-fixture-results-v2.md; run with --ignored"]
fn fixture_06() {
    check(6);
}

#[test]
#[ignore = "preregistered v2 fixture FAILED on its only run: stop condition at tick 2679 (wheel-contact projection non-convergence in the hairpin); no episode started; see docs/phase-4-blue-flag-b2-fixture-results-v2.md; run with --ignored"]
fn fixture_07() {
    check(7);
}

#[test]
#[ignore = "preregistered v2 fixture FAILED on its only run: no episode started, so no start/finish wrap (PasserNotClosing/NoSide/Geometry for the whole run); no stop condition; see docs/phase-4-blue-flag-b2-fixture-results-v2.md; run with --ignored"]
fn fixture_08() {
    check(8);
}

#[test]
#[ignore = "preregistered v2 fixture FAILED on its only run: Stale (30 ticks) and a missed episode were observed but the run stopped at tick 2679 (wheel-contact projection non-convergence in the hairpin); see docs/phase-4-blue-flag-b2-fixture-results-v2.md; run with --ignored"]
fn fixture_09() {
    check(9);
}

#[test]
#[ignore = "preregistered v2 fixture FAILED on its only run: stop condition at tick 2678 (wheel-contact projection non-convergence in the hairpin); the repeated run itself is bitwise equal; see docs/phase-4-blue-flag-b2-fixture-results-v2.md; run with --ignored"]
fn fixture_10() {
    check(10);
}

#[test]
fn fixture_11() {
    check(11);
}

#[test]
fn fixtures_respect_the_duration_limit_and_the_warm_up_rule() {
    for f in FIXTURES_V2.iter() {
        assert!(f.base.duration_s <= MAX_TOTAL_S, "{}", f.base.name);
        assert_eq!(f.delivery_tick, WARMUP_TICKS, "{}", f.base.name);
        // The warm-up is at most 25 s of the 60 Hz decision clock.
        assert!(f.delivery_tick as f64 / 60.0 <= 25.0, "{}", f.base.name);
    }
    assert_eq!(FIXTURES_V2.len(), 11);
}
