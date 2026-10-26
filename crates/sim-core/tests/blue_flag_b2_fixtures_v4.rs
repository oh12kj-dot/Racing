//! TASK-4-8 B2 scenario fixtures v4 (`docs/phase-4-blue-flag-b2-hybrid.md`, Amendment 4).
//!
//! The fixtures themselves (seeds, cars, start stations, warm-up, release rules, expected
//! named outcomes, the stop window definition) are preregistered in
//! `blue_flag_b2/spec_v4.rs` (commit f58f6a5). This file only interprets them: it builds
//! the World, runs the flag-free warm-up, wires the production authority to the Drivers
//! from the delivery tick on, runs the runtime monitors and evaluates each fixture's
//! named outcome. Nothing here tunes a behaviour. Evidence logs go to
//! `target/blue-flag-b2-fixtures-v4/`. The v1, v2 and v3 runners and their results are
//! untouched.
//!
//! Monitor window (Amendment 4, item 3): the stop conditions apply from the tick on
//! which the yielder is first in Outward up to, and excluding, the tick on which its
//! episode is concluded: the first tick after the window opened on which
//! `episodes_completed` or `episodes_missed` has grown ([`EpisodeBaseline`]). Every
//! monitor count from the first delivery on that falls outside that window is recorded
//! separately and reported, and does not stop the run. A non-finite state of any car stops
//! the run at any tick.

#[path = "blue_flag_b2/mod.rs"]
mod blue_flag_b2;

use blue_flag_b2::baseline::{build_world, fold_trace, run_flag_free_digest, Holds, FNV_OFFSET};
use blue_flag_b2::spec::{Expect, Fault, Fixture, Role};
use blue_flag_b2::spec_v4::{
    FixtureV4, DELIVERY_GAP_MAX_M, DELIVERY_GAP_MIN_M, DELIVERY_SPEED_MIN_MPS, FIXTURES_V4,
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

/// The ticks on which the stop conditions apply (Amendment 4, item 3): from the tick on
/// which the yielder is first in Outward up to, and excluding, the tick on which its
/// episode is concluded (a completed Return or a missed episode). A window that never
/// opened contains no tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct MonitorWindow {
    opened: Option<u64>,
    closed: Option<u64>,
}

impl MonitorWindow {
    fn contains(&self, tick: u64) -> bool {
        self.opened.is_some_and(|o| tick >= o) && self.closed.is_none_or(|c| tick < c)
    }
}

/// The episode counters on the tick the stop window opened. The episode is concluded on
/// the first tick on which `episodes_completed` or `episodes_missed` exceeds them
/// (Amendment 4, item 3; the machine has no cancellation path or counter).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EpisodeBaseline {
    completed: u32,
    missed: u32,
}

impl EpisodeBaseline {
    fn of(status: &YieldStatus) -> EpisodeBaseline {
        EpisodeBaseline {
            completed: status.counters.episodes_completed,
            missed: status.counters.episodes_missed,
        }
    }

    fn concluded_by(&self, status: &YieldStatus) -> bool {
        status.counters.episodes_completed > self.completed
            || status.counters.episodes_missed > self.missed
    }
}

/// Whether the run stops on `m`: only a violation counted inside the window stops it.
fn stops(in_window: bool, m: &Monitors) -> bool {
    in_window && m.violated()
}

/// Records the contacts between any participant and any other car at this tick.
fn monitor_contacts(
    world: &World,
    fixture: &Fixture,
    participants: &[usize],
    tick: u64,
    m: &mut Monitors,
) {
    let n = fixture.cars.len();
    let obbs: Vec<Obb> = world.vehicles().iter().map(Obb::of).collect();
    for a in 0..n {
        for b in (a + 1)..n {
            if !(participants.contains(&a) || participants.contains(&b)) {
                continue;
            }
            if let Some(depth) = sat_depth(&obbs[a], &obbs[b]) {
                m.contact_ticks += 1;
                if m.first_contact.is_none() {
                    m.first_contact = Some(format!(
                        "tick {tick}: {}-{} depth {depth:.3} at s={:.1}",
                        fixture.cars[a].name,
                        fixture.cars[b].name,
                        world.vehicles()[a].coord.s
                    ));
                }
            }
        }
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
    /// Monitor counts inside the stop window (first Outward .. conclusion).
    monitors: Monitors,
    /// Monitor counts from the first delivery on, outside the stop window (not a stop).
    monitors_outside: Monitors,
    /// `(s_r, s_dead)` of the first episode, as reported by the machine at its start.
    stations: Option<(f64, f64)>,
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

fn run(fx: &FixtureV4) -> Run {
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
    let mut monitors_outside = Monitors::default();
    let mut stations = None::<(f64, f64)>;
    let mut prev_recovered = vec![0u64; n];
    let mut issue_tick = None;
    let mut flagged_passer = None;
    let mut concluded_tick = None;
    let mut baseline = None::<EpisodeBaseline>;
    let mut v_sep_logged = None::<f64>;
    let mut pass_logged = None::<u64>;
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
        if let (None, Some(base)) = (concluded_tick, baseline) {
            if base.concluded_by(&status) {
                concluded_tick = Some(tick);
                writeln!(
                    log,
                    "tick {tick}: episode concluded (completed {} -> {}, missed {} -> {})",
                    base.completed,
                    status.counters.episodes_completed,
                    base.missed,
                    status.counters.episodes_missed
                )
                .unwrap();
            }
        }
        if v_sep_logged.is_none() {
            if let Some(v_sep) = status.v_sep {
                v_sep_logged = Some(v_sep);
                let (sy, vy) = (
                    world.vehicles()[y].coord.s,
                    world.vehicles()[y].vehicle.state().forward_speed(),
                );
                let detail = flagged_passer.map_or(String::new(), |p| {
                    let pe = &world.vehicles()[p];
                    let gap = world.track().signed_delta_s(pe.coord.s, sy);
                    format!(
                        "passer.s={:.1} passer.t={:+.2} yielder.t={:+.2} gap={gap:.1} closing={:+.2}",
                        pe.coord.s,
                        pe.coord.t,
                        world.vehicles()[y].coord.t,
                        pe.vehicle.state().forward_speed() - vy
                    )
                });
                writeln!(
                    log,
                    "tick {tick}: separation achieved, v_sep={v_sep:.2} cap={:?} y.s={sy:.1} v={vy:.2} {detail}",
                    status.cap_speed
                )
                .unwrap();
            }
        }
        if pass_logged.is_none() && issue_tick.is_some() {
            if let Some(p) = flagged_passer {
                let sy = world.vehicles()[y].coord.s;
                let pe = &world.vehicles()[p];
                let ahead = world.track().signed_delta_s(sy, pe.coord.s);
                if ahead > 0.0 {
                    pass_logged = Some(tick);
                    let vy = world.vehicles()[y].vehicle.state().forward_speed();
                    writeln!(
                        log,
                        "tick {tick}: passer centre ahead of the yielder by {ahead:.1} m: \
                         y.s={sy:.1} v={vy:.2} passer.s={:.1} closing={:+.2} t gap={:+.2} state {:?}{}",
                        pe.coord.s,
                        pe.vehicle.state().forward_speed() - vy,
                        pe.coord.t - world.vehicles()[y].coord.t,
                        status.state,
                        status.cap_speed.map_or(String::new(), |c| format!(" cap={c:.2}"))
                    )
                    .unwrap();
                }
            }
        }
        if stations.is_none() {
            if let (Some(r), Some(d)) = (status.return_station, status.deadline_station) {
                stations = Some((r, d));
                let sy = world.vehicles()[y].coord.s;
                writeln!(
                    log,
                    "tick {tick}: stations of the episode: s_r={r:.1} s_dead={d:.1} (yielder s={sy:.1})"
                )
                .unwrap();
            }
        }
        if first_outward.is_none() && status.state == YieldState::Outward {
            let sy = world.vehicles()[y].coord.s;
            let sp = flagged_passer.map_or(f64::NAN, |p| world.vehicles()[p].coord.s);
            first_outward = Some((tick, sy, sp));
            baseline = Some(EpisodeBaseline::of(&status));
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

        // Monitors. From the first delivery on every tick is classified: inside the window
        // (first Outward .. conclusion) the stop conditions apply, outside it the counts
        // are recorded only.
        if issue_tick.is_some() {
            let window = MonitorWindow {
                opened: first_outward.map(|f| f.0),
                closed: concluded_tick,
            };
            let in_window = window.contains(tick);
            let m = if in_window {
                &mut monitors
            } else {
                &mut monitors_outside
            };
            m.checked_ticks += 1;
            for &i in &participants {
                monitor_car(&world, i, &mut prev_recovered, m);
            }
            monitor_contacts(&world, fixture, &participants, tick, m);
            if stops(in_window, &monitors) {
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
    writeln!(log, "monitors in window: {}", monitors.describe()).unwrap();
    writeln!(
        log,
        "monitors outside window: {}",
        monitors_outside.describe()
    )
    .unwrap();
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
        monitors_outside,
        stations,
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
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/blue-flag-b2-fixtures-v4");
    std::fs::create_dir_all(&dir).expect("log dir");
    let file = dir.join(format!("{number:02}_{}.log", r.name));
    std::fs::write(file, &r.log).expect("write log");
}

fn fixture_by_number(n: u32) -> &'static FixtureV4 {
    FIXTURES_V4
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
                     concluded at tick {:?}; stations (s_r, s_dead) {:?}; monitors in window {}; \
                     outside window {}",
                    fixture.name,
                    r.concluded_tick,
                    r.stations,
                    r.monitors.describe(),
                    r.monitors_outside.describe()
                ),
                Err(why) => panic!(
                    "fixture {number} {} FAIL: {why}\nstates {:?}\nstations (s_r, s_dead) {:?}; \
                     monitors outside window {}",
                    fixture.name,
                    r.states_seen,
                    r.stations,
                    r.monitors_outside.describe()
                ),
            }
        }
    }
}

#[test]
#[ignore = "superseded by v8 after faster cars (lateral-controller-redesign ruling)"]
fn fixture_01() {
    check(1);
}

#[test]
fn fixture_02() {
    check(2);
}

#[test]
#[ignore = "preregistered v4 fixture FAILED on its only run: outcome AvoidanceInterruption not observed (the Outward ended at tick 1721; Avoidance became active only during the Hold, at tick 1768, y.s 2629 m, because the yielder already in the right lane at t = -6.4 m saw the hazard on the line at t = -1.08 m later than the flag-free on-line calibration, 2546 m; interrupts_avoidance 0); no stop condition; see docs/phase-4-blue-flag-b2-fixture-results-v4.md; run with --ignored"]
fn fixture_03() {
    check(3);
}

#[test]
#[ignore = "superseded by Amendment 5: the v4 verdict (8 PASS, 3 FAIL) stays in docs/phase-4-blue-flag-b2-fixture-results-v4.md; with the pass corridor around the reference trajectory a wheel leaves the track limits at tick 2228 inside the stop window (wheel_out_of_limits 1) with the pre-placed v4 hazard; run with --ignored"]
fn fixture_04() {
    check(4);
}

#[test]
#[ignore = "preregistered v4 fixture FAILED on its only run: outcome BlockedReturn not observed (the passer stayed 30 m to 35 m behind in Following, never got ahead, the authority never released the flag; deadline Return at tick 2363); no stop condition; see docs/phase-4-blue-flag-b2-fixture-results-v4.md; run with --ignored"]
fn fixture_05() {
    check(5);
}

#[test]
#[ignore = "preregistered v4 fixture FAILED on its only run: outcome Deferral(Geometry) not observed (Geometry 0 ticks; the first episode started at tick 2546 and returned at tick 3011 with the passer 24.6 m ahead); no stop condition; see docs/phase-4-blue-flag-b2-fixture-results-v4.md; run with --ignored"]
fn fixture_06() {
    check(6);
}

#[test]
#[ignore = "superseded by v8 after faster cars (lateral-controller-redesign ruling)"]
fn fixture_07() {
    check(7);
}

#[test]
#[ignore = "superseded by Amendment 5: the v4 verdict (8 PASS, 3 FAIL) stays in docs/phase-4-blue-flag-b2-fixture-results-v4.md; with the pass corridor around the reference trajectory the first episode of this layout starts at s 222 m and no longer crosses the start/finish seam (wrap_crossed false); run with --ignored"]
fn fixture_08() {
    check(8);
}

#[test]
fn fixture_09() {
    check(9);
}

#[test]
fn fixture_10() {
    check(10);
}

#[test]
fn fixture_11() {
    check(11);
}

#[test]
fn the_stop_window_runs_from_the_first_outward_to_the_conclusion() {
    // Never opened: no tick is in the window.
    let none = MonitorWindow::default();
    assert!(!none.contains(0) && !none.contains(1_000_000));
    // Open, not yet concluded: from the opening tick on (inclusive).
    let open = MonitorWindow {
        opened: Some(100),
        closed: None,
    };
    assert!(!open.contains(99));
    assert!(open.contains(100));
    assert!(open.contains(100_000));
    // Concluded: up to the tick before the conclusion (exclusive).
    let closed = MonitorWindow {
        opened: Some(100),
        closed: Some(250),
    };
    assert!(!closed.contains(99));
    assert!(closed.contains(100));
    assert!(closed.contains(249));
    assert!(!closed.contains(250));
    assert!(!closed.contains(251));
}

#[test]
fn only_a_violation_inside_the_window_stops_the_run() {
    let clean = Monitors::default();
    let bad_wheel = Monitors {
        wheel_not_converged: 1,
        ..Monitors::default()
    };
    let contact = Monitors {
        contact_ticks: 1,
        ..Monitors::default()
    };
    // Inside the window every violation stops, a clean tick does not.
    assert!(!stops(true, &clean));
    assert!(stops(true, &bad_wheel));
    assert!(stops(true, &contact));
    // Outside the window the counts are recorded and nothing stops.
    assert!(!stops(false, &bad_wheel));
    assert!(!stops(false, &contact));
    assert!(!stops(false, &clean));
    // Every monitor kind is a violation (so none can escape the window by accident).
    let kinds = [
        Monitors {
            ref_not_converged: 1,
            ..Monitors::default()
        },
        Monitors {
            wheel_out_of_limits: 1,
            ..Monitors::default()
        },
        Monitors {
            non_finite: 1,
            ..Monitors::default()
        },
        Monitors {
            recoveries: 1,
            ..Monitors::default()
        },
        Monitors {
            teleports: 1,
            ..Monitors::default()
        },
    ];
    for m in &kinds {
        assert!(m.violated() && stops(true, m) && !stops(false, m));
    }
}

#[test]
fn fixtures_respect_the_duration_limit_and_the_warm_up_rule() {
    for f in FIXTURES_V4.iter() {
        assert!(f.base.duration_s <= MAX_TOTAL_S, "{}", f.base.name);
        assert_eq!(f.delivery_tick, WARMUP_TICKS, "{}", f.base.name);
        // The warm-up is at most 25 s of the 60 Hz decision clock.
        assert!(f.delivery_tick as f64 / 60.0 <= 25.0, "{}", f.base.name);
    }
    assert_eq!(FIXTURES_V4.len(), 11);
}

/// Amendment 4, item 4: v4 is v3 with only fixtures 3 and 4 re-placed (the stop window
/// definition lives in the runner and the spec header).
#[test]
fn v4_differs_from_v3_only_in_fixtures_3_and_4() {
    use blue_flag_b2::spec_v3::FIXTURES_V3;
    for (a, b) in FIXTURES_V3.iter().zip(FIXTURES_V4.iter()) {
        let same = a.delivery_tick == b.delivery_tick
            && a.base.number == b.base.number
            && a.base.name == b.base.name
            && a.base.race_seed == b.base.race_seed
            && a.base.duration_s == b.base.duration_s
            && a.base.deliver_flags == b.base.deliver_flags
            && a.base.fault == b.base.fault
            && a.base.expect == b.base.expect
            && a.base.cars.len() == b.base.cars.len()
            && a.base
                .cars
                .iter()
                .zip(b.base.cars.iter())
                .all(|(x, y)| format!("{x:?}") == format!("{y:?}"));
        assert_eq!(
            same,
            !matches!(a.base.number, 3 | 4),
            "fixture {}",
            a.base.number
        );
    }
    // Fixtures 3 and 4 keep their cars and abilities; only the hazard moved.
    for k in [2usize, 3] {
        let (a, b) = (&FIXTURES_V3[k].base.cars, &FIXTURES_V4[k].base.cars);
        for (x, y) in a.iter().zip(b.iter()).take(2) {
            assert_eq!(format!("{x:?}"), format!("{y:?}"));
        }
        assert_ne!(
            format!("{:?}", a[2]),
            format!("{:?}", b[2]),
            "fixture {}",
            k + 1
        );
    }
}

fn status_with(completed: u32, missed: u32) -> YieldStatus {
    let mut s = YieldStatus::default();
    s.counters.episodes_completed = completed;
    s.counters.episodes_missed = missed;
    s
}

/// Amendment 4, item 3: the episode is concluded by a completed Return or a missed
/// episode, not by "Idle with the cap released".
#[test]
fn an_episode_is_concluded_by_a_completed_or_a_missed_episode_only() {
    let base = EpisodeBaseline::of(&status_with(2, 1));
    assert!(!base.concluded_by(&status_with(2, 1)));
    assert!(base.concluded_by(&status_with(3, 1)));
    assert!(base.concluded_by(&status_with(2, 2)));
    // A still flagged car that is Idle / Pending with the cap released does not conclude
    // anything: only the counters do.
    let mut idle_released = status_with(2, 1);
    idle_released.state = YieldState::Idle;
    idle_released.cap_speed = None;
    assert!(!base.concluded_by(&idle_released));
    // The window closes at the concluding tick (exclusive) and is open before it.
    let window = MonitorWindow {
        opened: Some(10),
        closed: Some(20),
    };
    assert!(window.contains(19) && !window.contains(20));
}
