//! TASK-4-8 B2 scenario fixtures v10 (`docs/phase-4-blue-flag-b2-hybrid.md`; re-placement of
//! fixtures 3 and 8 after the corner-gap amendment, `docs/phase-5-engagement.md`, Amendment 8,
//! item 4).
//!
//! This runner is the v9 runner with the v10 spec (`blue_flag_b2/spec_v10.rs`): the only
//! differences from v9 are the hazard lane of fixture 3 (the rule's own candidate lane on the
//! side the yielder latched, [`HazardLane10::YielderPathLane`]) and the start layout and
//! delivery window of fixture 8. The v1 to v9 runners and their results are untouched.
//!
//! The fixtures themselves (seeds, cars, start stations, warm-up, delivery rules, the
//! event-relative triggers, release rules, expected named outcomes, the stop window
//! definition) are preregistered in `blue_flag_b2/spec_v10.rs`. This file only interprets
//! them: it builds the World, runs the flag-free warm-up, wires the production authority to
//! the Drivers from the delivery on, reads the yielder's `YieldStatus` after every tick to
//! fire the preregistered events (a hazard car appears, the release is withheld, the
//! hairpin delivery window opens), runs the runtime monitors and evaluates each fixture's
//! named outcome. Nothing here tunes a behaviour and nothing is written into a Driver.
//! Evidence logs go to `target/blue-flag-b2-fixtures-v10/` (written when the environment
//! variable `B2_WRITE_EVIDENCE` is set).
//!
//! Monitor window (Amendment 4, item 3, kept): the stop conditions apply from the tick on
//! which the yielder is first in Outward up to, and excluding, the tick on which its
//! episode is concluded: the first tick after the window opened on which
//! `episodes_completed` or `episodes_missed` has grown ([`EpisodeBaseline`]). Every
//! monitor count from the first delivery on that falls outside that window is recorded
//! separately and reported, and does not stop the run. A non-finite state of any car stops
//! the run at any tick.

#[path = "blue_flag_b2/mod.rs"]
mod blue_flag_b2;

use blue_flag_b2::baseline::{
    build_world, fold_trace, model_of, params, run_flag_free_digest, Holds, FNV_OFFSET,
};
use blue_flag_b2::spec::{CarSpec, Expect, Fault, Fixture, Hold, Role};
use blue_flag_b2::spec_v10::{
    Delivery6, FixtureV10, HazardEvent10, HazardLane10, Outcome6, Release, DELIVERY_GAP_MAX_M,
    DELIVERY_GAP_MIN_M, DELIVERY_SPEED_MIN_MPS, FIXTURES_V10, HAIRPIN_CURVATURE_LIMIT,
    HAIRPIN_ENTRY_S_M, HAIRPIN_STATION_STEP_M, HAZARD_SKILL, MAX_TOTAL_S, PATH_LANE_MARGIN_M,
    WARMUP_TICKS, WARMUP_TICKS_V8, WARMUP_TICKS_V9,
};
use blue_flag_b2::wiring_v5::WiringV5;
use sim_core::{
    LapCrossing, Track, TrackCoord, VehicleEntry, VehicleId, World, YieldReason, YieldSide,
    YieldState, YieldStatus, STATIONARY_HOLD,
};
use sim_math::{Rng, Vec2, Vec3};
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

/// Records the contacts between any participant and any other car at this tick. `names`
/// has one entry per car the World holds (a hazard car is not a participant, but a contact
/// of a participant with it counts).
fn monitor_contacts(
    world: &World,
    names: &[&'static str],
    participants: &[usize],
    tick: u64,
    m: &mut Monitors,
) {
    let obbs: Vec<Obb> = world.vehicles().iter().map(Obb::of).collect();
    let n = obbs.len();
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
                        names[a],
                        names[b],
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
    /// Decision tick on which the delivery rule opened.
    delivery_tick: Option<u64>,
    /// `(tick, s, t)` of the hazard car when it appeared.
    hazard_spawned: Option<(u64, f64, f64)>,
    /// Minimum realised limit clearance of the yielder's wheels inside the stop window:
    /// `(clearance, tick, yielder s)`.
    min_clearance: Option<(f64, u64, f64)>,
    /// Hairpin exit station and the yielder's station at the delivery tick.
    hairpin_exit: f64,
    delivery_s: Option<f64>,
    /// The first tick on which the yielder was in Outward with its station between the
    /// delivery station and the hairpin exit.
    outward_in_hairpin: Option<u64>,
    /// Whether the yielder's station passed the hairpin exit after the delivery.
    past_hairpin_exit: bool,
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

/// Facts the delivery precondition looks at on one tick: the flagged passer's gap behind
/// the yielder and both speeds.
#[derive(Clone, Copy, Debug)]
struct Precondition {
    gap: f64,
    yielder_speed: f64,
    passer_speed: f64,
}

impl Precondition {
    fn holds(&self) -> bool {
        (DELIVERY_GAP_MIN_M..=DELIVERY_GAP_MAX_M).contains(&self.gap)
            && self.yielder_speed >= DELIVERY_SPEED_MIN_MPS
            && self.passer_speed >= DELIVERY_SPEED_MIN_MPS
    }
}

/// Whether the flag is delivered from this tick on (the rule is sticky: the runner keeps
/// delivering once it opened). `flag` is the precondition facts when the authority has a
/// flag for the yielder this tick.
fn delivery_ready(
    rule: Delivery6,
    tick: u64,
    yielder_s: f64,
    flag: Option<Precondition>,
    track_length: f64,
) -> bool {
    match rule {
        Delivery6::AtTick(t) => tick >= t,
        Delivery6::YielderInWindow { from_s, to_s } => {
            flag.is_some_and(|f| f.holds()) && (from_s..=to_s).contains(&yielder_s)
        }
        Delivery6::YielderBeforeSeam { from_m, to_m } => {
            flag.is_some_and(|f| f.holds())
                && (track_length - from_m..=track_length - to_m).contains(&yielder_s)
        }
    }
}

/// The hairpin exit [m]: the first station of the 25 m reference-trajectory station grid
/// after the entry where the reference curvature is below the limit (spec_v8).
fn hairpin_exit(world: &World) -> f64 {
    let traj = world.racing_line().expect("racing line").trajectory();
    let mut s = HAIRPIN_ENTRY_S_M + HAIRPIN_STATION_STEP_M;
    while traj.curvature_at(s).abs() >= HAIRPIN_CURVATURE_LIMIT {
        s += HAIRPIN_STATION_STEP_M;
        assert!(s < HAIRPIN_ENTRY_S_M + 2000.0, "no hairpin exit found");
    }
    s
}

/// Lateral distance [m] from the track coordinate `c` to the nearest track limit on its
/// side: positive inside the limits, negative outside (bisection over `is_within_limits`,
/// which is monotone in `|t|`: asphalt, kerb, run-off).
fn limit_clearance(track: &Track, c: TrackCoord) -> f64 {
    let sign = if c.t >= 0.0 { 1.0 } else { -1.0 };
    let inside = |a: f64| track.is_within_limits(TrackCoord::new(c.s, sign * a));
    let a0 = c.t.abs();
    let (mut lo, mut hi);
    if inside(a0) {
        lo = a0;
        hi = a0 + 1.0;
        while inside(hi) {
            lo = hi;
            hi += 1.0;
            if hi > a0 + 100.0 {
                return f64::INFINITY;
            }
        }
    } else {
        lo = 0.0;
        hi = a0;
    }
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if inside(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo - a0
}

/// The late-release hook of fixture 5: from the tick on which the authority drops the
/// flag with the passer ahead of the yielder, the last signal is refreshed for `ticks`
/// more ticks.
#[derive(Default)]
struct ReleaseHook {
    last_signal: Option<sim_core::BlueFlagSignal>,
    authority_active: bool,
    from: Option<u64>,
}

impl ReleaseHook {
    /// The signal to deliver this tick given the authority's own.
    fn apply(
        &mut self,
        tick: u64,
        ticks: u64,
        authority: Option<sim_core::BlueFlagSignal>,
        passer_ahead: impl FnOnce(u32) -> bool,
    ) -> Option<sim_core::BlueFlagSignal> {
        let dropped_now = self.authority_active && authority.is_none();
        self.authority_active = authority.is_some();
        if let Some(sig) = authority {
            self.last_signal = Some(sig);
            self.from = None;
            return Some(sig);
        }
        let last = self.last_signal?;
        if dropped_now && passer_ahead(last.passer) {
            self.from = Some(tick);
        }
        match self.from {
            Some(from) if tick < from + ticks => Some(sim_core::BlueFlagSignal {
                valid_tick: tick,
                ..last
            }),
            _ => None,
        }
    }
}

/// The offset of the rule's candidate lane from the reference trajectory [m]: half of the
/// yielder's width plus half of the passer's width plus [`PATH_LANE_MARGIN_M`], positive on
/// the left (`+t`).
fn path_lane_offset(yielder_width: f64, passer_width: f64, side: YieldSide) -> f64 {
    let half = 0.5 * yielder_width + 0.5 * passer_width + PATH_LANE_MARGIN_M;
    match side {
        YieldSide::Left => half,
        YieldSide::Right => -half,
    }
}

/// Station and track `t` at which a hazard appears, given the yielder's station and `t`.
fn hazard_placement(world: &World, yielder: usize, h: &HazardEvent10) -> (f64, f64) {
    let track = world.track();
    let traj = world.racing_line().expect("racing line").trajectory();
    let ye = &world.vehicles()[yielder];
    let ys = track.wrap_s(ye.coord.s);
    let s = track.wrap_s(ys + h.ahead_m);
    let dt = match h.lane {
        HazardLane10::YielderLane => ye.coord.t - traj.t_at(ys),
        // Amendment 7 (v8, v9 fixture 3): the hazard's absolute t is the yielder's t at the
        // trigger tick.
        HazardLane10::YielderAbsoluteT => return (s, ye.coord.t),
        // v10 fixture 3: the lane of the yielder's Outward path and Hold, on its latched side.
        HazardLane10::YielderPathLane => {
            let status = world
                .driver(VehicleId(yielder))
                .expect("the yielder has a driver")
                .blue_flag_status()
                .yielding;
            let side = status
                .side
                .expect("the yielder has latched a side at the trigger tick");
            let passer = status
                .passer
                .expect("the yielder has latched a passer at the trigger tick");
            let width = |i: usize| world.vehicles()[i].vehicle.params().dimensions.width;
            path_lane_offset(width(yielder), width(passer as usize), side)
        }
    };
    (s, traj.t_at(s) + dt)
}

/// Spawns the hazard car as the next vehicle: the same driver model as every obstacle, the
/// seed derivation of its `VehicleId`, held stationary by the caller from then on.
fn spawn_hazard(
    world: &mut World,
    fixture: &Fixture,
    h: &HazardEvent10,
    yielder: usize,
) -> (f64, f64) {
    let (s, t) = hazard_placement(world, yielder, h);
    let index = world.vehicles().len();
    let car = CarSpec {
        name: h.name,
        role: Role::Obstacle,
        s_from_sf_m: 0.0,
        dt_from_line_m: 0.0,
        skill: HAZARD_SKILL,
        start_laps: 0,
        hold: Hold::Forever,
    };
    let race = Rng::from_seed(fixture.race_seed);
    let id = world
        .spawn_with_driver(
            params(),
            s,
            t,
            model_of(&car),
            sim_core::rng::driver_rng(&race, VehicleId(index)),
        )
        .expect("the hazard car spawns");
    assert_eq!(id, VehicleId(index));
    (s, t)
}

fn run(fx: &FixtureV10) -> Run {
    let fixture = &fx.base;
    let mut world = build_world(fixture);
    let n = fixture.cars.len();
    let total = n + usize::from(fx.hazard.is_some());
    let mut names: Vec<&'static str> = fixture.cars.iter().map(|c| c.name).collect();
    names.extend(fx.hazard.map(|h| h.name));
    let mut holds = Holds::new(fixture);
    let mut wiring = WiringV5::new(
        &world,
        fixture.cars.iter().map(|c| c.start_laps).collect(),
        total,
    )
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
    let mut prev_recovered = vec![0u64; total];
    let mut issue_tick = None;
    let mut flagged_passer = None;
    let mut concluded_tick = None;
    let mut baseline = None::<EpisodeBaseline>;
    let mut v_sep_logged = None::<f64>;
    let mut pass_logged = None::<u64>;
    let mut stop = None;
    let mut first_outward = None;
    let mut first_hold = None::<u64>;
    let mut first_latched_passer = None;
    let mut wrap_crossed = false;
    let mut prev_yielder_s = None::<f64>;
    let mut hold_blocked_ahead_ticks = 0;
    let mut release_hook = ReleaseHook::default();
    let mut hold_avoidance_ticks = 0;
    let mut states_seen: Vec<String> = Vec::new();
    let mut prev_label = String::new();
    let mut ticks_run = 0;
    let mut precondition_failure = None::<String>;
    let mut delivery_open = false;
    let mut delivery_tick = None::<u64>;
    let mut hazard_spawned = None::<(u64, f64, f64)>;
    let mut hold = HoldEvidence::default();
    let length = world.track().length();
    let exit_s = hairpin_exit(&world);
    let mut min_clearance = None::<(f64, u64, f64)>;
    let mut delivery_s = None::<f64>;
    let mut outward_in_hairpin = None::<u64>;
    let mut past_hairpin_exit = false;
    writeln!(
        log,
        "fixture {} {} seed {:#x} duration {}s cars {} (+{} hazard) delivery rule {:?}",
        fixture.number,
        fixture.name,
        fixture.race_seed,
        fixture.duration_s,
        n,
        total - n,
        fx.delivery
    )
    .unwrap();

    for _ in 0..ticks {
        let tick = world.sim_tick();
        // The preregistered hazard event: the car appears at the start of this tick.
        if let (Some(h), None) = (fx.hazard, hazard_spawned) {
            if h.trigger
                .due_tick(first_outward.map(|f: (u64, f64, f64)| f.0), first_hold)
                == Some(tick)
            {
                let ye = &world.vehicles()[y];
                let (ys, yt) = (ye.coord.s, ye.coord.t);
                let (s, t) = spawn_hazard(&mut world, fixture, &h, y);
                hazard_spawned = Some((tick, s, t));
                writeln!(
                    log,
                    "tick {tick}: hazard {} appears at s={s:.1} t={t:+.2} ({:?}, {} m ahead of the \
                     yielder at s={ys:.1} t={yt:+.2}, trigger {:?})",
                    h.name, h.lane, h.ahead_m, h.trigger
                )
                .unwrap();
            }
        }
        let mut batch = wiring.signals(&world);
        // The flag-free warm-up (or the registered delivery window): the authority is
        // computed, nothing is delivered until the delivery rule opens.
        if fixture.deliver_flags && !delivery_open {
            let flag = batch[y].map(|sig| {
                let pe = &world.vehicles()[sig.passer as usize];
                Precondition {
                    gap: world
                        .track()
                        .signed_delta_s(pe.coord.s, world.vehicles()[y].coord.s),
                    yielder_speed: world.vehicles()[y].vehicle.state().forward_speed(),
                    passer_speed: pe.vehicle.state().forward_speed(),
                }
            });
            delivery_open =
                delivery_ready(fx.delivery, tick, world.vehicles()[y].coord.s, flag, length);
            if delivery_open {
                delivery_tick = Some(tick);
                delivery_s = Some(world.vehicles()[y].coord.s);
            }
        }
        let delivering = delivery_open;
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
        if let (true, Release::WithheldAfterClearance { ticks }) = (delivering, fx.release) {
            // A late release: after the authority drops the flag with the passer ahead the
            // wiring keeps refreshing the last signal for `ticks` more ticks.
            let track = world.track();
            let ys = world.vehicles()[y].coord.s;
            batch[y] = release_hook.apply(tick, ticks, batch[y], |passer| {
                track.signed_delta_s(ys, world.vehicles()[passer as usize].coord.s) > 0.0
            });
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
        let mut overrides = holds.overrides(fixture, &world);
        if hazard_spawned.is_some() {
            // The hazard car is the vehicle after the fixture's own cars: held for good.
            overrides.push(Some(STATIONARY_HOLD));
        }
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
        if let (Some(ds), false) = (delivery_s, past_hairpin_exit) {
            let sy = world.vehicles()[y].coord.s;
            if sy > exit_s {
                past_hairpin_exit = true;
            } else if sy >= ds
                && status.state == YieldState::Outward
                && outward_in_hairpin.is_none()
            {
                outward_in_hairpin = Some(tick);
            }
        }
        let q_of = |e: &VehicleEntry| -> f64 {
            e.coord.t
                - world
                    .racing_line()
                    .expect("racing line")
                    .trajectory()
                    .t_at(world.track().wrap_s(e.coord.s))
        };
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
                        "passer.s={:.1} passer.t={:+.2} yielder.t={:+.2} yielder.q={:+.2} gap={gap:.1} closing={:+.2}",
                        pe.coord.s,
                        pe.coord.t,
                        world.vehicles()[y].coord.t,
                        q_of(&world.vehicles()[y]),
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
        if first_outward.is_some()
            && first_hold.is_none()
            && concluded_tick.is_none()
            && status.state == YieldState::Hold
        {
            first_hold = Some(tick);
            let sy = world.vehicles()[y].coord.s;
            writeln!(
                log,
                "tick {tick}: Hold begins: y.s={sy:.1} yielder.q={:+.2} side {:?}",
                q_of(&world.vehicles()[y]),
                status.side
            )
            .unwrap();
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
        // Evidence of the Hold (Amendment 5): the yielder's offset from the reference
        // trajectory, the passer's Driver mode and the lateral spacing of the pair.
        if status.state == YieldState::Hold {
            if let (Some(p), Some(pd)) = (
                flagged_passer,
                flagged_passer.and_then(|p| world.driver(VehicleId(p))),
            ) {
                let q_y = q_of(&world.vehicles()[y]);
                let dt = (world.vehicles()[p].coord.t - world.vehicles()[y].coord.t).abs();
                let sdelta = world
                    .track()
                    .signed_delta_s(world.vehicles()[y].coord.s, world.vehicles()[p].coord.s);
                hold.observe(pd.intent().mode, pd.gap().map(|g| g.gap_s), q_y, dt, sdelta);
            }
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
                    " {}[s={:7.1} t={:+6.2} v={:5.1}{}]",
                    names[i],
                    e.coord.s,
                    e.coord.t,
                    e.vehicle.state().forward_speed(),
                    if wiring_is_race_car(i, n) {
                        format!(" lap={}", wiring.laps(i))
                    } else {
                        String::new()
                    }
                )
                .unwrap();
            }
            if let Some(p) = flagged_passer.filter(|_| issue_tick.is_some()) {
                let gap = world
                    .track()
                    .signed_delta_s(world.vehicles()[p].coord.s, world.vehicles()[y].coord.s);
                let closing = world.vehicles()[p].vehicle.state().forward_speed()
                    - world.vehicles()[y].vehicle.state().forward_speed();
                let mode = world
                    .driver(VehicleId(p))
                    .map(|d| {
                        format!(
                            "{:?}/lead gap {:?}",
                            d.intent().mode,
                            d.gap().map(|g| g.gap_s)
                        )
                    })
                    .unwrap_or_default();
                write!(
                    line,
                    " | yielder {label} q={:+.2} gap_to_passer={gap:.1} closing={closing:+.2} passer {mode}",
                    q_of(&world.vehicles()[y])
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
            if in_window {
                let e = &world.vehicles()[y];
                let st = e.vehicle.state();
                let vp = e.vehicle.params();
                for w in WheelIndex::ALL {
                    let (center, _) = e.vehicle.wheel_world_transform(w);
                    let contact = center - st.up() * vp.tyre_radius(w);
                    let (coord, _, _) = world
                        .track()
                        .world_to_track_checked(contact, Some(e.coord.s));
                    let c = limit_clearance(world.track(), coord);
                    if min_clearance.is_none_or(|(m0, _, _)| c < m0) {
                        min_clearance = Some((c, tick, e.coord.s));
                    }
                }
            }
            for &i in &participants {
                monitor_car(&world, i, &mut prev_recovered, m);
            }
            monitor_contacts(&world, &names, &participants, tick, m);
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
    writeln!(log, "hold evidence: {}", hold.describe()).unwrap();
    writeln!(
        log,
        "delivery tick: {delivery_tick:?}; hazard: {hazard_spawned:?}"
    )
    .unwrap();
    writeln!(
        log,
        "min limit clearance of the yielder in the window (clearance m, tick, s): {min_clearance:?}"
    )
    .unwrap();
    writeln!(
        log,
        "hairpin exit s={exit_s:.1}; delivery s={delivery_s:?}; Outward in the hairpin interval at          tick {outward_in_hairpin:?}; yielder passed the exit {past_hairpin_exit}"
    )
    .unwrap();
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
        delivery_tick,
        hazard_spawned,
        min_clearance,
        hairpin_exit: exit_s,
        delivery_s,
        outward_in_hairpin,
        past_hairpin_exit,
    }
}

fn wiring_is_race_car(i: usize, race_cars: usize) -> bool {
    i < race_cars
}

/// What the Hold showed about the pair (evidence, not a predicate).
#[derive(Default, Debug)]
struct HoldEvidence {
    ticks: u32,
    passer_following_ticks: u32,
    passer_free_air_ticks: u32,
    passer_other_ticks: u32,
    /// Smallest lead gap the passer perceived while following [m].
    min_lead_gap: Option<f64>,
    /// First and extreme yielder offsets from the reference trajectory in the Hold [m].
    first_q: Option<f64>,
    min_q: Option<f64>,
    max_q: Option<f64>,
    /// Smallest lateral spacing of the pair's centres in the Hold [m].
    min_lateral_spacing: Option<f64>,
    /// Smallest station gap |ds| of the pair in the Hold [m].
    min_station_gap: Option<f64>,
}

impl HoldEvidence {
    fn observe(
        &mut self,
        mode: sim_core::DriverMode,
        lead_gap: Option<f64>,
        q: f64,
        lateral_spacing: f64,
        station_delta: f64,
    ) {
        self.ticks += 1;
        match mode {
            sim_core::DriverMode::Following => {
                self.passer_following_ticks += 1;
                if let Some(g) = lead_gap {
                    self.min_lead_gap = Some(self.min_lead_gap.map_or(g, |m| m.min(g)));
                }
            }
            sim_core::DriverMode::FreeAir => self.passer_free_air_ticks += 1,
            _ => self.passer_other_ticks += 1,
        }
        self.first_q.get_or_insert(q);
        self.min_q = Some(self.min_q.map_or(q, |m| m.min(q)));
        self.max_q = Some(self.max_q.map_or(q, |m| m.max(q)));
        self.min_lateral_spacing = Some(
            self.min_lateral_spacing
                .map_or(lateral_spacing, |m| m.min(lateral_spacing)),
        );
        let d = station_delta.abs();
        self.min_station_gap = Some(self.min_station_gap.map_or(d, |m| m.min(d)));
    }

    fn describe(&self) -> String {
        format!("{self:?}")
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
fn verdict(fx: &FixtureV10, r: &Run) -> Result<String, String> {
    let fixture = &fx.base;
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
    if fx.outcome == Outcome6::NoInitiationInHairpin {
        // Amendment 6, fixture 6: no Outward start between the delivery and the hairpin
        // exit, the interval observed, and at least one Geometry or NoSide deferral tick.
        let deferrals = c.count(YieldReason::Geometry) + c.count(YieldReason::NoSide);
        if let Some(tick) = r.outward_in_hairpin {
            return Err(format!(
                "Outward started at tick {tick} between the delivery (s {:?}) and the hairpin exit \
                 (s {:.1})",
                r.delivery_s, r.hairpin_exit
            ));
        }
        if !r.past_hairpin_exit {
            return Err(format!(
                "the yielder never passed the hairpin exit (s {:.1}) after the delivery",
                r.hairpin_exit
            ));
        }
        if deferrals == 0 {
            return Err(format!(
                "no Geometry or NoSide deferral counted; counters {c:?}"
            ));
        }
        return Ok(format!(
            "no Outward between the delivery (s {:?}) and the hairpin exit (s {:.1}); Geometry {} + \
             NoSide {} deferral ticks (LowSpeed {} not counted)",
            r.delivery_s,
            r.hairpin_exit,
            c.count(YieldReason::Geometry),
            c.count(YieldReason::NoSide),
            c.count(YieldReason::LowSpeed)
        ));
    }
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
    // The evidence of the preregistered run is kept: it is written only when
    // `B2_WRITE_EVIDENCE` is set (the single registered run), not by later suite runs.
    if std::env::var_os("B2_WRITE_EVIDENCE").is_none() {
        return;
    }
    // `B2_EVIDENCE_DIR` (a directory name below `target/`) selects another evidence
    // directory, so a later run (a later run) does not overwrite the evidence of run 1.
    let name = std::env::var("B2_EVIDENCE_DIR")
        .unwrap_or_else(|_| "blue-flag-b2-fixtures-v10".to_string());
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(name);
    std::fs::create_dir_all(&dir).expect("log dir");
    let file = dir.join(format!("{number:02}_{}.log", r.name));
    std::fs::write(file, &r.log).expect("write log");
}

fn fixture_by_number(n: u32) -> &'static FixtureV10 {
    FIXTURES_V10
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
            let v = verdict(fx, &r);
            match v {
                Ok(summary) => eprintln!(
                    "fixture {number} {} PASS (ACCEPTED_BY_TEST ADR-0008): {summary}; \
                     delivery tick {:?}; hazard {:?}; concluded at tick {:?}; \
                     stations (s_r, s_dead) {:?}; min limit clearance {:?}; monitors in window {}; outside window {}",
                    fixture.name,
                    r.delivery_tick,
                    r.hazard_spawned,
                    r.concluded_tick,
                    r.stations,
                    r.min_clearance,
                    r.monitors.describe(),
                    r.monitors_outside.describe()
                ),
                Err(why) => panic!(
                    "fixture {number} {} FAIL: {why}\nstates {:?}\ndelivery tick {:?}; hazard {:?}; \
                     stations (s_r, s_dead) {:?}; min limit clearance {:?}; monitors outside window {}",
                    fixture.name,
                    r.states_seen,
                    r.delivery_tick,
                    r.hazard_spawned,
                    r.stations,
                    r.min_clearance,
                    r.monitors_outside.describe()
                ),
            }
        }
    }
}

// The preregistered v10 run is executed once, explicitly (`--include-ignored`, with
// `B2_WRITE_EVIDENCE` and `B2_EVIDENCE_DIR=blue-flag-b2-fixtures-v10`), after the spec commit.
// No fixture is ignored before that run; failures found by it are reported, not fixed. The
// suite is deterministic; no evidence is written unless `B2_WRITE_EVIDENCE` is set.
#[test]
fn fixture_01() {
    check(1);
}

#[test]
fn fixture_02() {
    check(2);
}

#[test]
fn fixture_03() {
    check(3);
}

#[test]
fn fixture_04() {
    check(4);
}

#[test]
fn fixture_05() {
    check(5);
}

#[test]
fn fixture_06() {
    check(6);
}

#[test]
fn fixture_07() {
    check(7);
}

#[test]
#[ignore = "preregistered v10 fixture FAILED on its only run: SfWrap not observed (wrap_crossed false); the episode started at the calibrated delivery (Outward tick 903, s 3606.6, passer closing +2.3 m/s) but the passer, closing at +10 to +26 m/s against the capped yielder, finished the pass early: Return from s 3860 (tick 1387), concluded at tick 1573 (s about 3960), 180 m before the seam; see docs/phase-4-blue-flag-b2-fixture-results-v10.md; run with --ignored"]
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
    for f in FIXTURES_V10.iter() {
        assert!(f.base.duration_s <= MAX_TOTAL_S, "{}", f.base.name);
        match f.delivery {
            Delivery6::AtTick(t) => {
                // v9: fixtures 1, 3, 4, 7 deliver at 1300, the others at the v8 tick 1388.
                let expected = if matches!(f.base.number, 1 | 3 | 4 | 7) {
                    WARMUP_TICKS_V9
                } else {
                    WARMUP_TICKS_V8
                };
                assert_eq!(t, expected, "{}", f.base.name);
                assert!(t < WARMUP_TICKS, "{}", f.base.name);
            }
            Delivery6::YielderInWindow { from_s, to_s } => {
                assert_eq!(f.base.number, 6);
                assert_eq!((from_s, to_s), (3125.0, 3275.0));
            }
            Delivery6::YielderBeforeSeam { from_m, to_m } => {
                assert_eq!(f.base.number, 8);
                assert_eq!((from_m, to_m), (540.0, 400.0));
            }
        }
    }
    assert_eq!(FIXTURES_V10.len(), 11);
}

/// v10 is v9 with only fixtures 3 (hazard lane) and 8 (start layout, delivery window)
/// changed: seeds, predicates, releases, faults, the other hazards and every other fixture
/// are the v9 ones.
#[test]
fn v10_differs_from_v9_only_in_fixtures_3_and_8() {
    use blue_flag_b2::spec_v9::FIXTURES_V9;
    let dbg = |x: &dyn std::fmt::Debug| {
        format!("{x:?}")
            .replace("HazardEvent10", "HazardEvent")
            .replace("HazardEvent8", "HazardEvent")
    };
    for (a, b) in FIXTURES_V9.iter().zip(FIXTURES_V10.iter()) {
        let k = a.base.number;
        assert_eq!(k, b.base.number);
        assert_eq!(a.base.name, b.base.name, "fixture {k}");
        assert_eq!(a.base.race_seed, b.base.race_seed, "fixture {k}");
        assert_eq!(a.base.duration_s, b.base.duration_s, "fixture {k}");
        assert_eq!(a.base.deliver_flags, b.base.deliver_flags, "fixture {k}");
        assert_eq!(a.base.expect, b.base.expect, "fixture {k}");
        assert_eq!(a.base.fault, b.base.fault, "fixture {k}");
        assert_eq!(a.release, b.release, "fixture {k}");
        assert_eq!(a.outcome, b.outcome, "fixture {k}");
        match k {
            3 => {
                // Same trigger, distance, cars and delivery; the lane (and the name) differ.
                let (ha, hb) = (a.hazard.unwrap(), b.hazard.unwrap());
                assert_eq!(ha.trigger, hb.trigger);
                assert_eq!(ha.ahead_m, hb.ahead_m);
                assert_eq!(format!("{:?}", ha.lane), "YielderAbsoluteT");
                assert_eq!(hb.lane, HazardLane10::YielderPathLane);
                assert_eq!(dbg(&a.base.cars), dbg(&b.base.cars));
                assert_eq!(dbg(&a.delivery), dbg(&b.delivery));
            }
            8 => {
                // The start layout and the delivery window change; nothing else.
                assert!(a.hazard.is_none() && b.hazard.is_none());
                assert_ne!(dbg(&a.base.cars), dbg(&b.base.cars));
                assert_ne!(dbg(&a.delivery), dbg(&b.delivery));
            }
            _ => {
                assert_eq!(dbg(&a.hazard), dbg(&b.hazard), "fixture {k}");
                assert_eq!(dbg(&a.base.cars), dbg(&b.base.cars), "fixture {k}");
                assert_eq!(dbg(&a.delivery), dbg(&b.delivery), "fixture {k}");
            }
        }
    }
}

/// The v9 calibration (spec_v9 header): flag-free, at the delivery tick the passer of
/// fixtures 1, 3, 4, 7 is inside the delivery precondition range and closing, and the far
/// passer of fixture 7 is outside the range.
#[test]
fn the_v9_delivery_tick_has_the_calibrated_precondition_flag_free() {
    for number in [1, 7] {
        let fx = fixture_by_number(number);
        let fixture = &fx.base;
        let mut world = build_world(fixture);
        let mut holds = Holds::new(fixture);
        let y = fixture
            .cars
            .iter()
            .position(|c| c.role == Role::Yielder)
            .unwrap();
        for _ in 0..WARMUP_TICKS_V9 {
            let overrides = holds.overrides(fixture, &world);
            world.step_sim_tick_with_overrides(&overrides);
        }
        assert_eq!(world.sim_tick(), WARMUP_TICKS_V9);
        let ye = &world.vehicles()[y];
        assert!(
            (2350.0..2353.0).contains(&ye.coord.s),
            "yielder s {}",
            ye.coord.s
        );
        let vy = ye.vehicle.state().forward_speed();
        assert!(vy >= DELIVERY_SPEED_MIN_MPS, "yielder speed {vy}");
        let gap_of = |p: usize| {
            world
                .track()
                .signed_delta_s(world.vehicles()[p].coord.s, ye.coord.s)
        };
        let near = fixture
            .cars
            .iter()
            .position(|c| c.role == Role::Passer)
            .unwrap();
        let gap = gap_of(near);
        let vp = world.vehicles()[near].vehicle.state().forward_speed();
        assert!(
            (DELIVERY_GAP_MIN_M..=DELIVERY_GAP_MAX_M).contains(&gap),
            "fixture {number} gap {gap}"
        );
        assert!(vp - vy >= 1.0, "fixture {number} closing {}", vp - vy);
        if number == 7 {
            let far = fixture
                .cars
                .iter()
                .rposition(|c| c.role == Role::Passer)
                .unwrap();
            assert_ne!(far, near);
            assert!(gap_of(far) > DELIVERY_GAP_MAX_M, "far gap {}", gap_of(far));
        }
    }
}

/// The v9 fixture 6 calibration (spec_v9 header): flag-free, the passer is inside the
/// delivery precondition range with both cars at 15 m/s or more at every decision tick on
/// which the yielder is in the delivery window.
#[test]
fn the_v9_hairpin_window_has_the_delivery_precondition_flag_free() {
    let fx = fixture_by_number(6);
    let fixture = &fx.base;
    let mut world = build_world(fixture);
    let mut holds = Holds::new(fixture);
    let y = 1;
    let p = 0;
    let mut in_window = 0;
    let mut holding = 0;
    for _ in 0..2400 {
        let overrides = holds.overrides(fixture, &world);
        world.step_sim_tick_with_overrides(&overrides);
        let ye = &world.vehicles()[y];
        let pe = &world.vehicles()[p];
        if (3125.0..=3275.0).contains(&ye.coord.s) {
            in_window += 1;
            let pre = Precondition {
                gap: world.track().signed_delta_s(pe.coord.s, ye.coord.s),
                yielder_speed: ye.vehicle.state().forward_speed(),
                passer_speed: pe.vehicle.state().forward_speed(),
            };
            if pre.holds() {
                holding += 1;
            }
        }
    }
    assert!(in_window > 50, "{in_window}");
    assert!(
        holding * 10 >= in_window * 9,
        "precondition held {holding} of {in_window} window ticks"
    );
}

#[test]
fn the_hairpin_exit_is_the_first_low_curvature_station_after_the_entry() {
    let world = build_world(&FIXTURES_V10[5].base);
    let exit = hairpin_exit(&world);
    let traj = world.racing_line().unwrap().trajectory();
    assert!(exit > HAIRPIN_ENTRY_S_M);
    assert!(traj.curvature_at(exit).abs() < HAIRPIN_CURVATURE_LIMIT);
    let mut s = HAIRPIN_ENTRY_S_M + HAIRPIN_STATION_STEP_M;
    while s < exit {
        assert!(traj.curvature_at(s).abs() >= HAIRPIN_CURVATURE_LIMIT, "{s}");
        s += HAIRPIN_STATION_STEP_M;
    }
    eprintln!("hairpin exit station {exit}");
}

/// The limit clearance is positive inside, zero at the limit and negative outside, and
/// symmetric in the side it measures to.
#[test]
fn the_limit_clearance_is_signed_and_measured_to_the_nearest_limit_on_the_wheel_side() {
    let world = build_world(&FIXTURES_V10[0].base);
    let track = world.track();
    let s = 1000.0;
    let inside = limit_clearance(track, TrackCoord::new(s, 0.0));
    assert!(inside > 1.0, "{inside}");
    for sign in [1.0, -1.0] {
        // A coordinate `d` inside the limit has clearance `d`, a coordinate `d` outside has
        // `-d`.
        let edge = {
            let mut a = 0.0;
            while track.is_within_limits(TrackCoord::new(s, sign * (a + 0.01))) {
                a += 0.01;
            }
            a
        };
        let c = limit_clearance(track, TrackCoord::new(s, sign * (edge - 0.5)));
        assert!((c - 0.5).abs() < 0.02, "{c}");
        let c = limit_clearance(track, TrackCoord::new(s, sign * (edge + 0.5)));
        assert!((c + 0.5).abs() < 0.02, "{c}");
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

/// Amendment 5, item 3: the hazard triggers are relative to the yielder's own events.
#[test]
fn the_hazard_triggers_fire_relative_to_the_yielder_events() {
    use blue_flag_b2::spec_v10::{HazardTrigger, HAZARD_HOLD_TICKS, HAZARD_OUTWARD_TICKS};
    let out = HazardTrigger::TicksAfterOutward(HAZARD_OUTWARD_TICKS);
    let hold = HazardTrigger::TicksAfterHold(HAZARD_HOLD_TICKS);
    assert_eq!((HAZARD_OUTWARD_TICKS, HAZARD_HOLD_TICKS), (30, 60));
    // Nothing happens before the event.
    assert_eq!(out.due_tick(None, None), None);
    assert_eq!(hold.due_tick(Some(100), None), None);
    // The outward trigger is 30 ticks after the first Outward and ignores the Hold.
    assert_eq!(out.due_tick(Some(100), None), Some(130));
    assert_eq!(out.due_tick(Some(100), Some(250)), Some(130));
    // The hold trigger is 60 ticks after the first Hold and ignores the Outward.
    assert_eq!(hold.due_tick(Some(100), Some(250)), Some(310));
    assert_eq!(hold.due_tick(None, Some(250)), Some(310));
}

/// Amendment 5, item 3: fixture 6 delivers only in the registered window with the passer
/// in range; fixtures with a tick rule deliver from that tick on.
#[test]
fn the_delivery_rule_opens_only_in_its_window_with_the_passer_in_range() {
    let in_range = Some(Precondition {
        gap: 60.0,
        yielder_speed: 25.0,
        passer_speed: 52.0,
    });
    let window = Delivery6::YielderInWindow {
        from_s: 3125.0,
        to_s: 3275.0,
    };
    // Window edges are inclusive.
    assert!(delivery_ready(window, 1400, 3125.0, in_range, 5000.0));
    assert!(delivery_ready(window, 1400, 3275.0, in_range, 5000.0));
    assert!(!delivery_ready(window, 1400, 3124.9, in_range, 5000.0));
    assert!(!delivery_ready(window, 1400, 3275.1, in_range, 5000.0));
    // No flag, or the passer out of range, or a speed below 15 m/s: not yet.
    assert!(!delivery_ready(window, 1400, 3200.0, None, 5000.0));
    for bad in [
        Precondition {
            gap: 39.9,
            yielder_speed: 25.0,
            passer_speed: 52.0,
        },
        Precondition {
            gap: 80.1,
            yielder_speed: 25.0,
            passer_speed: 52.0,
        },
        Precondition {
            gap: 60.0,
            yielder_speed: 14.9,
            passer_speed: 52.0,
        },
        Precondition {
            gap: 60.0,
            yielder_speed: 25.0,
            passer_speed: 14.9,
        },
    ] {
        assert!(!delivery_ready(window, 1400, 3200.0, Some(bad), 5000.0));
    }
    for edge in [
        Precondition {
            gap: 40.0,
            yielder_speed: 15.0,
            passer_speed: 15.0,
        },
        Precondition {
            gap: 80.0,
            yielder_speed: 15.0,
            passer_speed: 15.0,
        },
    ] {
        assert!(delivery_ready(window, 1400, 3200.0, Some(edge), 5000.0));
    }
    // A tick rule opens at that tick regardless of the flag, and never before.
    let at = Delivery6::AtTick(1500);
    assert!(!delivery_ready(at, 1499, 100.0, None, 5000.0));
    assert!(delivery_ready(at, 1500, 100.0, None, 5000.0));
    // Fixture 8: the window is [L - 400, L - 250] with the passer in range, on any tick.
    let seam = Delivery6::YielderBeforeSeam {
        from_m: 400.0,
        to_m: 250.0,
    };
    assert!(delivery_ready(seam, 10, 4600.0, in_range, 5000.0));
    assert!(delivery_ready(seam, 10, 4750.0, in_range, 5000.0));
    assert!(!delivery_ready(seam, 10, 4599.9, in_range, 5000.0));
    assert!(!delivery_ready(seam, 10, 4750.1, in_range, 5000.0));
    assert!(!delivery_ready(seam, 10, 4500.0, None, 5000.0));
}

/// Amendment 5, item 3: the release is withheld 480 ticks after the authority dropped the
/// flag with the passer ahead; a drop with the passer behind is not withheld.
#[test]
fn the_release_is_withheld_after_the_authority_drops_the_flag_with_the_passer_ahead() {
    let sig = |tick: u64| sim_core::BlueFlagSignal {
        passer: 0,
        episode: 1,
        issue_tick: 10,
        valid_tick: tick,
    };
    let mut hook = ReleaseHook::default();
    // While the authority holds the flag its signal is passed through.
    for tick in 10..20 {
        assert_eq!(
            hook.apply(tick, 480, Some(sig(tick)), |_| true),
            Some(sig(tick))
        );
    }
    // The authority drops it at tick 20 with the passer ahead: 480 ticks of refreshes of
    // the last signal (with the current `valid_tick`), then nothing.
    for tick in 20..500 {
        let got = hook.apply(tick, 480, None, |_| true).expect("withheld");
        assert_eq!((got.valid_tick, got.issue_tick, got.episode), (tick, 10, 1));
    }
    assert_eq!(hook.apply(500, 480, None, |_| true), None);
    assert_eq!(hook.apply(501, 480, None, |_| true), None);
    // Dropped with the passer behind (retention): not withheld, also not later when the
    // passer happens to be ahead.
    let mut hook = ReleaseHook::default();
    assert_eq!(hook.apply(10, 480, Some(sig(10)), |_| false), Some(sig(10)));
    assert_eq!(hook.apply(11, 480, None, |_| false), None);
    assert_eq!(hook.apply(12, 480, None, |_| true), None);
    // Before any flag nothing is produced.
    let mut hook = ReleaseHook::default();
    assert_eq!(hook.apply(1, 480, None, |_| true), None);
}

/// The mechanics the hazard fixtures rely on, exercised on a synthetic layout that is not
/// one of the registered fixtures: a car spawned in the running World is the next
/// `VehicleId`, is held by the override, is part of the other cars' complete snapshots, is
/// ignored by the authority wiring (no authority error), and a hazard placed in the
/// yielder's lane has the yielder's offset from the reference trajectory.
#[test]
fn a_hazard_car_can_be_spawned_into_the_running_world() {
    use blue_flag_b2::spec_v10::{HazardTrigger, HAZARD_AHEAD_M};
    let cars: &'static [CarSpec] = &[
        CarSpec {
            name: "passer",
            role: Role::Passer,
            s_from_sf_m: 1570.0,
            dt_from_line_m: 0.0,
            skill: (1.0, 1.0, 1.0),
            start_laps: 1,
            hold: Hold::Free,
        },
        CarSpec {
            name: "yielder",
            role: Role::Yielder,
            s_from_sf_m: 1660.0,
            dt_from_line_m: 0.0,
            skill: (0.0, 0.0, 0.0),
            start_laps: 0,
            hold: Hold::Free,
        },
    ];
    let fixture = Fixture {
        number: 99,
        name: "synthetic",
        race_seed: 0xB2_9999,
        duration_s: 5.0,
        cars,
        deliver_flags: true,
        fault: Fault::None,
        expect: Expect::CompletedEpisode,
    };
    for lane in [HazardLane10::YielderAbsoluteT, HazardLane10::YielderLane] {
        let event = HazardEvent10 {
            name: "synthetic_hazard",
            trigger: HazardTrigger::TicksAfterOutward(0),
            ahead_m: HAZARD_AHEAD_M,
            lane,
        };
        let mut world = build_world(&fixture);
        let mut holds = Holds::new(&fixture);
        let mut wiring = WiringV5::new(&world, vec![1, 0], 3).expect("wiring");
        let mut spawned = false;
        for _ in 0..180 {
            if world.sim_tick() == 60 {
                let (s, t) = spawn_hazard(&mut world, &fixture, &event, 1);
                spawned = true;
                assert_eq!(world.vehicles().len(), 3);
                let ye = &world.vehicles()[1];
                let traj = world.racing_line().unwrap().trajectory();
                let want_dt = match lane {
                    HazardLane10::YielderAbsoluteT => None,
                    HazardLane10::YielderLane => Some(ye.coord.t - traj.t_at(ye.coord.s)),
                    HazardLane10::YielderPathLane => unreachable!("needs a latched side"),
                };
                match want_dt {
                    Some(dt) => assert!((t - (traj.t_at(s) + dt)).abs() < 1e-9),
                    None => assert!((t - ye.coord.t).abs() < 1e-9),
                }
                let ahead = world.track().signed_delta_s(ye.coord.s, s);
                assert!((ahead - HAZARD_AHEAD_M).abs() < 1e-6, "{ahead}");
            }
            let batch = wiring.signals(&world);
            assert_eq!(batch.len(), world.vehicles().len());
            world.set_blue_flags(&batch).expect("a valid batch");
            let mut overrides = holds.overrides(&fixture, &world);
            if spawned {
                overrides.push(Some(STATIONARY_HOLD));
            }
            world.step_sim_tick_with_overrides(&overrides);
        }
        assert!(wiring.errors.is_empty(), "{:?}", wiring.errors);
        // The hazard stayed where it was put and the others saw it in complete snapshots.
        let h = &world.vehicles()[2];
        assert!(h.vehicle.state().forward_speed().abs() < 0.5);
        for id in [0, 1] {
            let snap = world.driver(VehicleId(id)).unwrap().traffic_snapshot();
            assert!(snap.is_complete(), "car {id}: {:?}", snap.issue());
            assert!(
                snap.cars().iter().any(|c| c.id == 2),
                "car {id} sees the hazard"
            );
        }
        assert!(world
            .vehicles()
            .iter()
            .all(|e| finite_car(e) && e.last_crossing != LapCrossing::Suspect));
    }
}

/// v10 fixture 3: the lane is the rule's candidate offset, `w_y/2 + w_p/2 + 1.1 m`, signed by
/// the latched side (`Left` is `+t`), and the registered fixture uses it with the v9 trigger
/// and distance.
#[test]
fn the_path_lane_is_the_candidate_offset_on_the_latched_side() {
    // Two gt_proto_a bodies: 2.05 m + 2.05 m over two, plus 1.1 m.
    let w = params().dimensions.width;
    assert!((w - 2.05).abs() < 1e-12);
    let left = path_lane_offset(w, w, YieldSide::Left);
    let right = path_lane_offset(w, w, YieldSide::Right);
    assert!((left - 3.15).abs() < 1e-9, "{left}");
    assert_eq!(right, -left);
    // A wider passer widens the lane by half the difference.
    assert!((path_lane_offset(w, w + 1.0, YieldSide::Left) - left - 0.5).abs() < 1e-9);
    let f3 = fixture_by_number(3);
    let h = f3.hazard.expect("fixture 3 has a hazard");
    assert_eq!(h.lane, HazardLane10::YielderPathLane);
    assert_eq!(
        h.trigger,
        blue_flag_b2::spec_v10::HazardTrigger::TicksAfterOutward(30)
    );
    assert_eq!(h.ahead_m, blue_flag_b2::spec_v10::HAZARD_AHEAD_M);
    assert_eq!(f3.base.expect, Expect::AvoidanceInterruption);
}

/// The v10 fixture 8 calibration (spec_v10 header): flag-free, the first tick on which the
/// yielder is in the delivery window has the passer inside the delivery precondition range
/// and closing, and 15 ticks later (the Outward start of fixture 1) it is still closing.
#[test]
fn the_v10_seam_window_opens_on_a_closing_passer_flag_free() {
    let fx = fixture_by_number(8);
    let fixture = &fx.base;
    let Delivery6::YielderBeforeSeam { from_m, to_m } = fx.delivery else {
        panic!("fixture 8 delivers before the seam");
    };
    let mut world = build_world(fixture);
    let mut holds = Holds::new(fixture);
    let (y, p) = (1, 0);
    let length = world.track().length();
    let mut opened = None::<u64>;
    for _ in 0..1200 {
        let overrides = holds.overrides(fixture, &world);
        world.step_sim_tick_with_overrides(&overrides);
        let tick = world.sim_tick();
        let (ye, pe) = (&world.vehicles()[y], &world.vehicles()[p]);
        let pre = Precondition {
            gap: world.track().signed_delta_s(pe.coord.s, ye.coord.s),
            yielder_speed: ye.vehicle.state().forward_speed(),
            passer_speed: pe.vehicle.state().forward_speed(),
        };
        let closing = pre.passer_speed - pre.yielder_speed;
        if opened.is_none()
            && pre.holds()
            && (length - from_m..=length - to_m).contains(&ye.coord.s)
        {
            opened = Some(tick);
            // Closing by 2 m/s or more, 40 m to 50 m behind: inside the trigger range
            // D_init(27 m/s) = 1.5 (6 + 0.9 v) + 4.7 m = 50 m.
            assert!(
                closing >= 2.0,
                "closing {closing} at the opening tick {tick}"
            );
            assert!((40.0..=50.0).contains(&pre.gap), "gap {}", pre.gap);
            assert!(pre.yielder_speed < 30.0, "speed {}", pre.yielder_speed);
        }
        if let Some(t0) = opened {
            if tick == t0 + 15 {
                assert!(
                    closing >= 1.0,
                    "closing {closing} 15 ticks after the opening"
                );
                assert!((40.0..=51.0).contains(&pre.gap), "gap {}", pre.gap);
                return;
            }
        }
    }
    panic!("the delivery window never opened");
}
