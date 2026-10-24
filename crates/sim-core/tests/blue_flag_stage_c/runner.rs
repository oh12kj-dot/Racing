//! The Stage C closed-loop run (`docs/phase-4-blue-flag-stage-c.md`, `identity.rs`).
//!
//! 24 cars, the standard grid and race start, 60 simulated minutes, the production
//! authority. The runner only observes: it never writes a Driver, a vehicle or a flag
//! beyond what the production orchestration delivers. Evidence goes to
//! `target/<dir>/`. The run stops at the first attributable contact, in-window monitor
//! event or non-finite state, with all evidence preserved.

use super::identity as id;
use super::wiring::StageCWiring;
use crate::blue_flag_b2::baseline::{fold_trace, FNV_OFFSET};
use sim_core::{
    ControlInput, DriverModel, LapCrossing, RacingLine, Track, TrackCoord, VehicleEntry, VehicleId,
    World, YieldCounters, YieldReason, YieldStatus, STATIONARY_HOLD,
};
use sim_math::{Rng, Vec2, Vec3};
use sim_race::{build_grid, CarSnapshot, GridSpec, RaceConfig, RaceControl, RaceState};
use sim_track::load_track;
use sim_vehicle::{VehicleParams, WheelIndex};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;

const N: usize = id::CARS;

// ---------------------------------------------------------------------------------------
// World construction (the grid and the spawn of grid_spawn.rs / race_start.rs)
// ---------------------------------------------------------------------------------------

fn params() -> VehicleParams {
    VehicleParams::from_json_str(include_str!(
        "../../../../assets/vehicles/gt_proto_a.spec.json"
    ))
    .expect("gt_proto_a loads")
}

fn world_with_line() -> World {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads");
    let mut world = World::new(track);
    let line = RacingLine::generate(world.track(), &params(), RacingLine::DEFAULT_STEP_M);
    world.attach_racing_line(line);
    world
}

fn build_real_grid(world: &World, n: usize) -> Vec<TrackCoord> {
    let track = world.track();
    let line = world.racing_line().expect("racing line attached");
    let corridor = line.corridor();
    let trajectory = line.trajectory();
    let p = params();
    let spec = GridSpec {
        n,
        car_length: p.dimensions.length,
        car_width: p.dimensions.width,
        d_lat: id::D_LAT_M,
        start_finish_s: track.start_finish_s(),
    };
    build_grid(
        track,
        spec,
        |s| trajectory.t_at(s),
        |s| corridor.white_bounds(s),
    )
    .expect("24-car grid fits the real S/F straight")
}

fn spawn_grid_varied(world: &mut World, coords: &[TrackCoord], race_seed: u64, m: &[DriverModel]) {
    let race = Rng::from_seed(race_seed);
    for (i, coord) in coords.iter().enumerate() {
        let vid = VehicleId(i);
        let rng = sim_core::rng::driver_rng(&race, vid);
        let got = world
            .spawn_with_driver(params(), coord.s, coord.t, m[i], rng)
            .unwrap();
        assert_eq!(
            got, vid,
            "spawn_with_driver must assign VehicleId in call order"
        );
    }
}

fn race_config() -> RaceConfig {
    RaceConfig {
        sim_dt: sim_core::SIM_DT,
        countdown_ticks: id::COUNTDOWN_TICKS,
        total_laps: id::TOTAL_LAPS,
        retire_stall_ticks: id::RETIRE_STALL_TICKS,
        retire_stall_ds: id::RETIRE_STALL_DS_M,
    }
}

// ---------------------------------------------------------------------------------------
// Geometry helpers (contacts and monitors, as in the v7 fixtures)
// ---------------------------------------------------------------------------------------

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
    ref_not_converged: u32,
    wheel_not_converged: u32,
    wheel_out_of_limits: u32,
    non_finite: u32,
    recoveries: u32,
    teleports: u32,
    max_ref_iterations: u32,
    max_wheel_iterations: u32,
    checked_car_ticks: u64,
    first_event: Option<String>,
}

impl Monitors {
    fn events(&self) -> u32 {
        self.ref_not_converged
            + self.wheel_not_converged
            + self.wheel_out_of_limits
            + self.non_finite
            + self.recoveries
            + self.teleports
    }
    fn describe(&self) -> String {
        format!(
            "ref_not_converged={} wheel_not_converged={} wheel_out_of_limits={} non_finite={} \
             recoveries={} teleports={} max_ref_iterations={} max_wheel_iterations={} \
             checked_car_ticks={} first_event={:?}",
            self.ref_not_converged,
            self.wheel_not_converged,
            self.wheel_out_of_limits,
            self.non_finite,
            self.recoveries,
            self.teleports,
            self.max_ref_iterations,
            self.max_wheel_iterations,
            self.checked_car_ticks,
            self.first_event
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

/// Per-tick monitors of one car: reference and wheel-contact projections converge, every
/// wheel contact point is within the limits, no recovery or teleport. (The finite state is
/// checked for every car before.)
fn monitor_car(world: &World, i: usize, tick: u64, prev_recovered: &mut [u64], m: &mut Monitors) {
    let track = world.track();
    let e = &world.vehicles()[i];
    let st = e.vehicle.state();
    m.checked_car_ticks += 1;
    let note = |m: &mut Monitors, what: String| {
        if m.first_event.is_none() {
            m.first_event = Some(format!("tick {tick} car {i} s={:.1}: {what}", e.coord.s));
        }
    };
    let (_, ok, iters) = track.world_to_track_checked(st.position, Some(e.coord.s));
    if !ok {
        m.ref_not_converged += 1;
        note(m, "reference projection not converged".to_string());
    }
    m.max_ref_iterations = m.max_ref_iterations.max(iters);
    let params = e.vehicle.params();
    for w in WheelIndex::ALL {
        let (center, _) = e.vehicle.wheel_world_transform(w);
        let contact = center - st.up() * params.tyre_radius(w);
        let (coord, ok, iters) = track.world_to_track_checked(contact, Some(e.coord.s));
        if !ok {
            m.wheel_not_converged += 1;
            note(m, format!("wheel {w:?} projection not converged"));
        }
        m.max_wheel_iterations = m.max_wheel_iterations.max(iters);
        if !track.is_within_limits(coord) {
            m.wheel_out_of_limits += 1;
            note(
                m,
                format!("wheel {w:?} outside the limits (t={:.2})", coord.t),
            );
        }
    }
    if st.recovered_steps > prev_recovered[i] {
        m.recoveries += 1;
        note(m, "recovery".to_string());
    }
    prev_recovered[i] = st.recovered_steps;
    if e.last_crossing == LapCrossing::Suspect {
        m.teleports += 1;
        note(m, "suspect lap crossing (teleport)".to_string());
    }
}

/// Lateral distance [m] from the track coordinate `c` to the nearest track limit on its
/// side: positive inside the limits, negative outside (bisection over `is_within_limits`).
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

// ---------------------------------------------------------------------------------------
// Episodes (windows)
// ---------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    Completed,
    /// The machine counted the episode as missed before an Outward move.
    Missed,
    /// The authority dropped the flag before an Outward move.
    FlagCleared,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReturnKind {
    Ordinary,
    Deadline,
    Late,
    LateGeometry,
}

#[derive(Clone, Debug)]
struct Window {
    yielder: usize,
    /// The authority's passer.
    passer: usize,
    /// The machine's latched passer, once known.
    latched: Option<usize>,
    /// Authority episode id.
    episode: u64,
    issue_tick: u64,
    issue_s: f64,
    /// A start with no flag window to attach to (the flag was already cleared).
    orphan: bool,
    started: Option<(u64, f64)>,
    concluded: Option<(u64, End)>,
    kind: Option<ReturnKind>,
    counters_at_start: YieldCounters,
    prev_s: f64,
    seam_crossed: bool,
    min_clearance: Option<(f64, u64, f64)>,
}

impl Window {
    fn open(&self) -> bool {
        self.concluded.is_none()
    }
    fn participants(&self) -> [Option<usize>; 3] {
        [Some(self.yielder), Some(self.passer), self.latched]
    }
}

#[derive(Default)]
struct Stats {
    flags_issued: u32,
    orphan_starts: u32,
    attributable_contact_runs: u32,
    attributable_contact_ticks: u64,
    other_contact_runs: u32,
    other_contact_ticks: u64,
    other_contact_log: Vec<String>,
    min_clearance: Option<(f64, u64, usize, f64)>,
    authority_errors_cleared_ticks: u32,
}

// ---------------------------------------------------------------------------------------
// The run
// ---------------------------------------------------------------------------------------

pub struct RunOptions {
    pub seed: u64,
    pub ticks: u64,
    /// Directory below `target/`.
    pub dir: &'static str,
    /// File stem of the evidence (`run`, `replay`).
    pub label: &'static str,
}

pub struct RunResult {
    pub digest: u64,
    pub ticks_run: u64,
    pub stop: Option<String>,
    pub verdict_before_replay: &'static str,
    pub summary: String,
}

fn evidence_dir(dir: &str) -> PathBuf {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(dir);
    std::fs::create_dir_all(&p).expect("evidence directory");
    p
}

fn reason_names() -> [(YieldReason, &'static str); YieldReason::COUNT] {
    [
        (YieldReason::PerceptionDelay, "PerceptionDelay"),
        (YieldReason::Stale, "Stale"),
        (YieldReason::AvoidanceActive, "AvoidanceActive"),
        (YieldReason::Coverage, "Coverage"),
        (YieldReason::Blocked, "Blocked"),
        (YieldReason::Geometry, "Geometry"),
        (YieldReason::NoSide, "NoSide"),
        (YieldReason::PathBusy, "PathBusy"),
        (YieldReason::PasserNotBehind, "PasserNotBehind"),
        (YieldReason::ReturnBlocked, "ReturnBlocked"),
        (YieldReason::HoldGeometryLimited, "HoldGeometryLimited"),
        (YieldReason::SettlingUnavailable, "SettlingUnavailable"),
        (YieldReason::PasserNotClosing, "PasserNotClosing"),
        (YieldReason::LowSpeed, "LowSpeed"),
        (YieldReason::HoldBeyondWindow, "HoldBeyondWindow"),
        (YieldReason::LateReturnGeometry, "LateReturnGeometry"),
    ]
}

fn status_of(world: &World, i: usize) -> YieldStatus {
    world
        .driver(VehicleId(i))
        .map(|d| d.blue_flag_status().yielding)
        .unwrap_or_default()
}

pub fn run(opts: &RunOptions) -> RunResult {
    let started_at = std::time::Instant::now();
    let dir = evidence_dir(opts.dir);
    let mut log = std::io::BufWriter::new(
        std::fs::File::create(dir.join(format!("{}.log", opts.label))).expect("log file"),
    );

    let mut world = world_with_line();
    let coords = build_real_grid(&world, N);
    let models = id::abilities();
    spawn_grid_varied(&mut world, &coords, opts.seed, &models);
    let reaction_times: Vec<f64> = models.iter().map(|m| m.reaction_time).collect();
    let mut rc = RaceControl::new(&reaction_times, race_config());
    rc.try_transition(RaceState::Gridded).unwrap();
    rc.try_transition(RaceState::Countdown).unwrap();
    let mut wiring = StageCWiring::new(&world).expect("authority config valid");
    let length = world.track().length();

    let mut stats = Stats::default();
    let mut windows: Vec<Window> = Vec::new();
    let mut last_episode: [Option<u64>; N] = [None; N];
    let mut prev_counters: [YieldCounters; N] = [YieldCounters::default(); N];
    let mut prev_recovered = vec![0u64; N];
    let mut mon_in = Monitors::default();
    let mut mon_out = Monitors::default();
    let mut last_contact_tick = vec![u64::MAX; N * N];
    let mut hash = FNV_OFFSET;
    let mut stop: Option<String> = None;
    let mut ticks_run = 0u64;

    writeln!(
        log,
        "Stage C {} seed {:#x} ticks {} cars {} base test {} abilities sha256 {} head {}",
        opts.label,
        opts.seed,
        opts.ticks,
        N,
        id::BASE_TEST,
        id::abilities_sha256(),
        id::REGISTERED_ON_HEAD
    )
    .unwrap();

    for _ in 0..opts.ticks {
        let tick = world.sim_tick();
        // Race control, authority, delivery (production orchestration).
        let snapshots: Vec<CarSnapshot> = world
            .vehicles()
            .iter()
            .map(|e| CarSnapshot {
                laps: e.laps_completed,
                s: e.coord.s,
            })
            .collect();
        rc.update(tick, &snapshots);
        let batch = wiring.signals(&world, &rc);
        world.set_blue_flags(&batch).expect("valid authority batch");

        // Flags issued: the first tick on which the authority flags a car with a new episode.
        let mut active_episode: [Option<u64>; N] = [None; N];
        for (i, sig) in batch.iter().enumerate() {
            if let Some(sig) = sig {
                active_episode[i] = Some(sig.episode);
                if last_episode[i] != Some(sig.episode) {
                    last_episode[i] = Some(sig.episode);
                    stats.flags_issued += 1;
                    let e = &world.vehicles()[i];
                    writeln!(
                        log,
                        "tick {tick}: flag issued episode {} to car {i} (passer {}) at s={:.1} \
                         v={:.1} (authority issue tick {})",
                        sig.episode,
                        sig.passer,
                        e.coord.s,
                        e.vehicle.state().forward_speed(),
                        sig.issue_tick
                    )
                    .unwrap();
                    windows.push(Window {
                        yielder: i,
                        passer: sig.passer as usize,
                        latched: None,
                        episode: sig.episode,
                        issue_tick: tick,
                        issue_s: e.coord.s,
                        orphan: false,
                        started: None,
                        concluded: None,
                        kind: None,
                        counters_at_start: YieldCounters::default(),
                        prev_s: e.coord.s,
                        seam_crossed: false,
                        min_clearance: None,
                    });
                }
            }
        }
        if wiring.errors.last().is_some_and(|(t, _)| *t == tick) {
            stats.authority_errors_cleared_ticks += 1;
        }

        let overrides: Vec<Option<ControlInput>> = (0..N)
            .map(|i| rc.is_held(i).then_some(STATIONARY_HOLD))
            .collect();
        world.step_sim_tick_with_overrides(&overrides);
        ticks_run += 1;

        // Digest: the full trace of the fixtures plus the yielding status and the batch.
        fold_trace(&world, &mut hash);
        let extra = format!(
            "{:?}|{:?}",
            batch,
            (0..N).map(|i| status_of(&world, i)).collect::<Vec<_>>()
        );
        for byte in extra.bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }

        // Non-finite state of any car stops the run at any tick.
        if world.vehicles().iter().any(|e| !finite_car(e)) {
            mon_in.non_finite += 1;
            stop = Some(format!("tick {tick}: non-finite state"));
            break;
        }

        // Machine events -> windows.
        let statuses: Vec<YieldStatus> = (0..N).map(|i| status_of(&world, i)).collect();
        for i in 0..N {
            let c = statuses[i].counters;
            let p = prev_counters[i];
            let d_started = c.episodes_started.saturating_sub(p.episodes_started);
            let d_completed = c.episodes_completed.saturating_sub(p.episodes_completed);
            let d_missed = c.episodes_missed.saturating_sub(p.episodes_missed);
            let e = &world.vehicles()[i];
            for _ in 0..d_started {
                let slot = windows
                    .iter()
                    .position(|w| w.yielder == i && w.open() && w.started.is_none());
                let w = match slot {
                    Some(k) => &mut windows[k],
                    None => {
                        stats.orphan_starts += 1;
                        let passer = statuses[i].passer.map_or(usize::MAX, |p| p as usize);
                        windows.push(Window {
                            yielder: i,
                            passer,
                            latched: None,
                            episode: statuses[i].episode.unwrap_or(0),
                            issue_tick: tick,
                            issue_s: e.coord.s,
                            orphan: true,
                            started: None,
                            concluded: None,
                            kind: None,
                            counters_at_start: YieldCounters::default(),
                            prev_s: e.coord.s,
                            seam_crossed: false,
                            min_clearance: None,
                        });
                        windows.last_mut().unwrap()
                    }
                };
                w.started = Some((tick, e.coord.s));
                w.counters_at_start = p;
                w.prev_s = e.coord.s;
                writeln!(
                    log,
                    "tick {tick}: episode {} of car {i} starts Outward at s={:.1} v={:.1} side {:?} \
                     passer {:?}{}",
                    w.episode,
                    e.coord.s,
                    e.vehicle.state().forward_speed(),
                    statuses[i].side,
                    statuses[i].passer,
                    if w.orphan { " (no open flag window)" } else { "" }
                )
                .unwrap();
            }
            for _ in 0..d_completed {
                if let Some(w) = windows
                    .iter_mut()
                    .find(|w| w.yielder == i && w.open() && w.started.is_some())
                {
                    let kind = if c.late_return_geometry > w.counters_at_start.late_return_geometry
                    {
                        ReturnKind::LateGeometry
                    } else if c.late_returns > w.counters_at_start.late_returns {
                        ReturnKind::Late
                    } else if c.deadline_returns > w.counters_at_start.deadline_returns {
                        ReturnKind::Deadline
                    } else {
                        ReturnKind::Ordinary
                    };
                    w.concluded = Some((tick, End::Completed));
                    w.kind = Some(kind);
                    writeln!(
                        log,
                        "tick {tick}: episode {} of car {i} completed ({kind:?} Return) at s={:.1}; \
                         Outward at tick {:?}; seam crossed {}",
                        w.episode,
                        e.coord.s,
                        w.started.map(|s| s.0),
                        w.seam_crossed
                    )
                    .unwrap();
                }
            }
            for _ in 0..d_missed {
                if let Some(w) = windows
                    .iter_mut()
                    .find(|w| w.yielder == i && w.open() && w.started.is_none())
                {
                    w.concluded = Some((tick, End::Missed));
                    writeln!(log, "tick {tick}: episode {} of car {i} missed", w.episode).unwrap();
                }
            }
            prev_counters[i] = c;
        }
        // A flag dropped by the authority before an Outward move ends its window.
        for w in windows.iter_mut() {
            if w.open() && w.started.is_none() && active_episode[w.yielder] != Some(w.episode) {
                w.concluded = Some((tick, End::FlagCleared));
                writeln!(
                    log,
                    "tick {tick}: flag of episode {} (car {}) cleared before an Outward move",
                    w.episode, w.yielder
                )
                .unwrap();
            }
        }
        // Latched passers, seam crossings and the clearance of the open windows.
        for w in windows.iter_mut().filter(|w| w.open()) {
            let st = &statuses[w.yielder];
            if st.episode == Some(w.episode) || w.orphan {
                if let Some(p) = st.passer {
                    w.latched = Some(p as usize);
                }
            }
            if w.started.is_some() {
                let e = &world.vehicles()[w.yielder];
                if w.prev_s > 0.5 * length && e.coord.s < 0.5 * length {
                    w.seam_crossed = true;
                }
                w.prev_s = e.coord.s;
                let sv = e.vehicle.state();
                let vp = e.vehicle.params();
                for wh in WheelIndex::ALL {
                    let (center, _) = e.vehicle.wheel_world_transform(wh);
                    let contact = center - sv.up() * vp.tyre_radius(wh);
                    let (coord, _, _) = world
                        .track()
                        .world_to_track_checked(contact, Some(e.coord.s));
                    let cl = limit_clearance(world.track(), coord);
                    if w.min_clearance.is_none_or(|(m0, _, _)| cl < m0) {
                        w.min_clearance = Some((cl, tick, e.coord.s));
                    }
                    if stats.min_clearance.is_none_or(|(m0, _, _, _)| cl < m0) {
                        stats.min_clearance = Some((cl, tick, w.yielder, e.coord.s));
                    }
                }
            }
        }

        // Participant sets. Contact window: flag issue .. conclusion (the conclusion tick
        // included). Monitor window: Outward start .. conclusion (conclusion excluded).
        let mut contact_p = [false; N];
        let mut monitor_p = [false; N];
        for w in &windows {
            let in_contact = w.open() || w.concluded.is_some_and(|(t, _)| t == tick);
            if in_contact {
                for p in w.participants().into_iter().flatten().filter(|p| *p < N) {
                    contact_p[p] = true;
                }
            }
            if w.open() && w.started.is_some() {
                for p in w.participants().into_iter().flatten().filter(|p| *p < N) {
                    monitor_p[p] = true;
                }
            }
        }

        // Contacts between any two cars (SAT on the footprints).
        let obbs: Vec<Obb> = world.vehicles().iter().map(Obb::of).collect();
        let mut attributable_now = false;
        for a in 0..N {
            for b in (a + 1)..N {
                if (obbs[a].c - obbs[b].c).length() > 8.0 {
                    continue;
                }
                let Some(depth) = sat_depth(&obbs[a], &obbs[b]) else {
                    continue;
                };
                let k = a * N + b;
                let new_run = last_contact_tick[k] == u64::MAX || last_contact_tick[k] + 1 != tick;
                last_contact_tick[k] = tick;
                let attributable = contact_p[a] || contact_p[b];
                if attributable {
                    stats.attributable_contact_ticks += 1;
                    if new_run {
                        stats.attributable_contact_runs += 1;
                    }
                    attributable_now = true;
                    if stop.is_none() {
                        stop = Some(format!(
                            "tick {tick}: attributable contact cars {a}-{b} depth {depth:.3} at \
                             s={:.1} (participants {}{})",
                            world.vehicles()[a].coord.s,
                            if contact_p[a] { "a" } else { "-" },
                            if contact_p[b] { "b" } else { "-" }
                        ));
                    }
                } else {
                    stats.other_contact_ticks += 1;
                    if new_run {
                        stats.other_contact_runs += 1;
                        if stats.other_contact_log.len() < 100 {
                            stats.other_contact_log.push(format!(
                                "tick {tick}: cars {a}-{b} depth {depth:.3} at s={:.1} \
                                 (within limits {}/{})",
                                world.vehicles()[a].coord.s,
                                world.track().is_within_limits(world.vehicles()[a].coord),
                                world.track().is_within_limits(world.vehicles()[b].coord)
                            ));
                        }
                    }
                }
            }
        }

        // Monitors: in window for the participants of a started episode, otherwise out of
        // window (counted, not a stop).
        for (i, in_window) in monitor_p.iter().enumerate() {
            if *in_window {
                monitor_car(&world, i, tick, &mut prev_recovered, &mut mon_in);
            } else {
                monitor_car(&world, i, tick, &mut prev_recovered, &mut mon_out);
            }
        }
        if stop.is_none() && mon_in.events() > 0 {
            stop = Some(format!(
                "tick {tick}: in-window monitor event: {}",
                mon_in.describe()
            ));
        }
        if attributable_now || stop.is_some() {
            writeln!(log, "STOP {}", stop.as_deref().unwrap_or("")).unwrap();
            break;
        }

        if tick % 6000 == 0 {
            let started = windows.iter().filter(|w| w.started.is_some()).count();
            let done = windows
                .iter()
                .filter(|w| matches!(w.concluded, Some((_, End::Completed))))
                .count();
            let msg = format!(
                "progress tick {tick} ({:.0} s sim, {:.0} s wall): flags {} started {} completed {} \
                 contacts attributable {} other {} monitors in {} out {}",
                tick as f64 / 60.0,
                started_at.elapsed().as_secs_f64(),
                stats.flags_issued,
                started,
                done,
                stats.attributable_contact_ticks,
                stats.other_contact_ticks,
                mon_in.events(),
                mon_out.events()
            );
            writeln!(log, "{msg}").unwrap();
            log.flush().unwrap();
            println!("{msg}");
        }
    }
    let wall = started_at.elapsed().as_secs_f64();

    // ------------------------------------------------------------------ summary
    let final_statuses: Vec<YieldStatus> = (0..N).map(|i| status_of(&world, i)).collect();
    let mut total = YieldCounters::default();
    let mut reasons = [0u64; YieldReason::COUNT];
    for st in &final_statuses {
        let c = &st.counters;
        total.episodes_started += c.episodes_started;
        total.episodes_completed += c.episodes_completed;
        total.episodes_missed += c.episodes_missed;
        total.interrupts_avoidance += c.interrupts_avoidance;
        total.interrupts_traffic += c.interrupts_traffic;
        total.settlings_installed += c.settlings_installed;
        total.deadline_returns += c.deadline_returns;
        total.late_returns += c.late_returns;
        total.late_return_geometry += c.late_return_geometry;
        total.return_blocked_after_release += c.return_blocked_after_release;
        for (slot, v) in reasons.iter_mut().zip(c.reasons.iter()) {
            *slot += u64::from(*v);
        }
    }
    let completed_windows: Vec<&Window> = windows
        .iter()
        .filter(|w| matches!(w.concluded, Some((_, End::Completed))))
        .collect();
    let by_kind = |k: ReturnKind| {
        completed_windows
            .iter()
            .filter(|w| w.kind == Some(k))
            .count()
    };
    let ordinary_or_deadline = by_kind(ReturnKind::Ordinary) + by_kind(ReturnKind::Deadline);
    let started_windows: Vec<&Window> = windows.iter().filter(|w| w.started.is_some()).collect();
    let seam_spanning = started_windows.iter().filter(|w| w.seam_crossed).count();
    let seam_spanning_completed = completed_windows.iter().filter(|w| w.seam_crossed).count();
    let open_started = started_windows.iter().filter(|w| w.open()).count();
    let open_unstarted = windows
        .iter()
        .filter(|w| w.open() && w.started.is_none())
        .count();
    let not_started_ends = |e: End| {
        windows
            .iter()
            .filter(|w| w.started.is_none() && matches!(w.concluded, Some((_, x)) if x == e))
            .count()
    };
    let retired = (0..N).filter(|i| rc.is_retired(*i)).count();
    let laps: Vec<u32> = world.vehicles().iter().map(|e| e.laps_completed).collect();
    let flags_per_car: Vec<u32> = (0..N)
        .map(|i| {
            windows
                .iter()
                .filter(|w| w.yielder == i && !w.orphan)
                .count() as u32
        })
        .collect();

    let verdict_before_replay = if stop.is_some() {
        "FAIL"
    } else if stats.flags_issued == 0 || ordinary_or_deadline == 0 {
        "NO_EXPOSURE"
    } else {
        "PASS_PENDING_REPLAY"
    };

    let mut s = String::new();
    writeln!(s, "label {}", opts.label).unwrap();
    writeln!(s, "seed {:#x}", opts.seed).unwrap();
    writeln!(s, "ticks_requested {}", opts.ticks).unwrap();
    writeln!(s, "ticks_run {ticks_run}").unwrap();
    writeln!(s, "sim_seconds_run {:.2}", ticks_run as f64 / 60.0).unwrap();
    writeln!(s, "wall_seconds {wall:.1}").unwrap();
    writeln!(s, "digest {hash:#018x}").unwrap();
    writeln!(s, "stop {:?}", stop).unwrap();
    writeln!(s, "verdict_before_replay {verdict_before_replay}").unwrap();
    writeln!(s, "flags_issued {}", stats.flags_issued).unwrap();
    writeln!(s, "flags_per_car {flags_per_car:?}").unwrap();
    writeln!(
        s,
        "episodes_started (machine counters) {} / tracked windows started {}",
        total.episodes_started,
        started_windows.len()
    )
    .unwrap();
    writeln!(
        s,
        "episodes_completed (machine counters) {} / tracked completed {}",
        total.episodes_completed,
        completed_windows.len()
    )
    .unwrap();
    writeln!(
        s,
        "episodes_missed (machine counters) {} / tracked missed-before-start {}",
        total.episodes_missed,
        not_started_ends(End::Missed)
    )
    .unwrap();
    writeln!(
        s,
        "flag windows cleared before an Outward move {}",
        not_started_ends(End::FlagCleared)
    )
    .unwrap();
    writeln!(
        s,
        "open at end: started {open_started}, not started {open_unstarted}; orphan starts {}",
        stats.orphan_starts
    )
    .unwrap();
    writeln!(
        s,
        "completed by Return kind: ordinary {} deadline {} late {} late_geometry {} \
         (ordinary or deadline {ordinary_or_deadline})",
        by_kind(ReturnKind::Ordinary),
        by_kind(ReturnKind::Deadline),
        by_kind(ReturnKind::Late),
        by_kind(ReturnKind::LateGeometry)
    )
    .unwrap();
    writeln!(
        s,
        "counters (sum over cars): deadline_returns {} late_returns {} late_return_geometry {} \
         interrupts_avoidance {} interrupts_traffic {} settlings_installed {} \
         return_blocked_after_release {}",
        total.deadline_returns,
        total.late_returns,
        total.late_return_geometry,
        total.interrupts_avoidance,
        total.interrupts_traffic,
        total.settlings_installed,
        total.return_blocked_after_release
    )
    .unwrap();
    writeln!(s, "reason ticks (sum over cars):").unwrap();
    for (reason, name) in reason_names() {
        writeln!(s, "  {name} {}", reasons[reason.index()]).unwrap();
    }
    writeln!(
        s,
        "SettlingUnavailable ticks {} | HoldBeyondWindow ticks {} | LateReturnGeometry count {}",
        reasons[YieldReason::SettlingUnavailable.index()],
        reasons[YieldReason::HoldBeyondWindow.index()],
        total.late_return_geometry
    )
    .unwrap();
    writeln!(
        s,
        "episodes spanning the S/F seam: {seam_spanning} (completed {seam_spanning_completed}){}",
        if seam_spanning == 0 {
            " (seam UNCOVERED)"
        } else {
            ""
        }
    )
    .unwrap();
    writeln!(
        s,
        "min realised limit clearance of yielding cars in a started window (m, tick, car, s): {:?}",
        stats.min_clearance
    )
    .unwrap();
    writeln!(
        s,
        "attributable contacts: ticks {} runs {}",
        stats.attributable_contact_ticks, stats.attributable_contact_runs
    )
    .unwrap();
    writeln!(
        s,
        "non-attributable contacts: ticks {} runs {}",
        stats.other_contact_ticks, stats.other_contact_runs
    )
    .unwrap();
    writeln!(s, "monitors in window: {}", mon_in.describe()).unwrap();
    writeln!(s, "monitors out of window: {}", mon_out.describe()).unwrap();
    writeln!(
        s,
        "authority errors {} (ticks with a cleared batch {}): {:?}",
        wiring.errors.len(),
        stats.authority_errors_cleared_ticks,
        wiring.errors.iter().take(10).collect::<Vec<_>>()
    )
    .unwrap();
    writeln!(
        s,
        "laps per car {laps:?}; retired cars {retired}; race state {:?}",
        rc.state()
    )
    .unwrap();
    writeln!(s, "episode table (yielder, passer, latched, authority episode, issue tick/s, Outward tick/s, conclusion, kind, seam, min clearance):").unwrap();
    for w in &windows {
        writeln!(
            s,
            "  car {} passer {} latched {:?} ep {} issue {}/{:.1} outward {:?} end {:?} kind {:?} seam {} clearance {:?}{}",
            w.yielder,
            w.passer,
            w.latched,
            w.episode,
            w.issue_tick,
            w.issue_s,
            w.started,
            w.concluded,
            w.kind,
            w.seam_crossed,
            w.min_clearance,
            if w.orphan { " ORPHAN" } else { "" }
        )
        .unwrap();
    }
    writeln!(s, "non-attributable contact log (first 100 runs):").unwrap();
    for l in &stats.other_contact_log {
        writeln!(s, "  {l}").unwrap();
    }
    log.flush().unwrap();
    std::fs::write(dir.join(format!("{}.summary.txt", opts.label)), &s).expect("summary file");
    std::fs::write(
        dir.join(format!("{}.digest", opts.label)),
        format!("{hash:#018x} {ticks_run}\n"),
    )
    .expect("digest file");

    RunResult {
        digest: hash,
        ticks_run,
        stop,
        verdict_before_replay,
        summary: s,
    }
}

/// Reads `<label>.digest` written by an earlier run.
pub fn read_digest(dir: &str, label: &str) -> Option<(String, u64)> {
    let text = std::fs::read_to_string(evidence_dir(dir).join(format!("{label}.digest"))).ok()?;
    let mut it = text.split_whitespace();
    Some((it.next()?.to_string(), it.next()?.parse().ok()?))
}

pub fn write_text(dir: &str, name: &str, text: &str) {
    std::fs::write(evidence_dir(dir).join(name), text).expect("evidence file");
}
