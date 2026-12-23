//! The TASK-4-9 closed-loop run (`docs/phase-4-task-4-9-integration.md`, `identity.rs`).
//!
//! The Stage C configuration (24 cars, standard grid and race start, 60 simulated minutes,
//! production authority, default wake and avoidance, blue flags wired). The runner only
//! observes: it never writes a Driver, a vehicle or a flag beyond what the production
//! orchestration delivers. Unlike Stage C it never stops at an event: every run executes to
//! the end and the criteria are evaluated on the whole trace. Evidence goes to
//! `target/<dir>/`.

use super::identity as id;
use super::metrics::{
    self, Aggregates, ContactKind, ContactStats, FollowTracker, Obb, OldLead, PassDetector, TickObs,
};
use crate::blue_flag_b2::baseline::{fold_trace, FnvSink, FNV_OFFSET};
use crate::blue_flag_stage_c::wiring::StageCWiring;
use crate::phase5_incidents::{
    heading_error, wheel_beyond, ContactTick, IncidentTracker, OvertakeDetector,
};
use sim_core::{
    ControlInput, DriverMode, DriverModel, LapCrossing, RacingLine, TrackCoord, VehicleEntry,
    VehicleId, World, YieldCounters, YieldReason, YieldStatus, STATIONARY_HOLD,
};
use sim_math::DetMath;
use sim_math::{Rng, Vec2, Vec3};
use sim_race::{build_grid, CarSnapshot, GridSpec, RaceConfig, RaceControl, RaceState};
use sim_track::load_track;
use sim_vehicle::{VehicleParams, WheelIndex};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;

const N: usize = id::CARS;
const START_PHASE_TICKS: u64 = (id::START_PHASE_S * id::TICKS_PER_S as f64) as u64;

// ---------------------------------------------------------------------------------------
// World construction (the grid and the spawn of Stage C / grid_spawn.rs / race_start.rs)
// ---------------------------------------------------------------------------------------

fn params() -> VehicleParams {
    VehicleParams::from_json_str(include_str!(
        "../../../../assets/vehicles/gt_proto_a.spec.json"
    ))
    .expect("gt_proto_a loads")
}

fn world_with_line(foundation: bool, optimal_lines: bool) -> World {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads");
    let mut world = World::new(track);
    if foundation {
        world.enable_overtaking_foundation();
        world.set_optimal_lines_enabled(optimal_lines);
        world.attach_field_racing_lines(&[params()], RacingLine::DEFAULT_STEP_M);
    } else {
        let line = RacingLine::generate(world.track(), &params(), RacingLine::DEFAULT_STEP_M);
        world.attach_racing_line(line);
    }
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
        d_lat: 2.117,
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
        countdown_ticks: 120,
        total_laps: 1_000_000,
        // Race control's stall fallback (no 0.5 m of progress for 120 s). It must not fire
        // before the gravel law's own end: a stuck car starts its first Crawl after the 10 s stuck
        // window and beaches at the latest at the end of its second 30 s Crawl (about 71 s). At
        // 60 s the fallback retired two cars tangled in a gravel trap first, which froze them
        // without a Beached record (run a2c, race 6 none, cars 20 and 21: stage C section).
        retire_stall_ticks: sim_session::PRODUCT_RETIRE_STALL_TICKS,
        retire_stall_ds: 0.5,
    }
}

// ---------------------------------------------------------------------------------------
// Geometry and monitors (as in Stage C)
// ---------------------------------------------------------------------------------------

fn obb_of(e: &VehicleEntry) -> Obb {
    let st = e.vehicle.state();
    let f = (st.orientation * Vec3::X)
        .xz()
        .try_normalize()
        .unwrap_or(Vec2::X);
    let d = e.vehicle.params().dimensions;
    Obb::new(st.position.xz(), f, d.length * 0.5, d.width * 0.5)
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

/// Criterion 1 counters, over every car and every tick.
#[derive(Default, Clone, Debug)]
struct Integrity {
    non_finite_car_ticks: u64,
    recovery_events: u64,
    suspect_car_ticks: u64,
    /// Wheel contact points outside the limits by any amount (wheel-ticks).
    wheel_out_of_limits_wheel_ticks: u64,
    /// Wheel contact points more than 1 m beyond the limits (wheel-ticks / car-ticks).
    wheel_beyond_wheel_ticks: u64,
    wheel_beyond_car_ticks: u64,
    /// Most negative clearance seen beyond 1 m: (clearance, tick, car, s).
    worst_beyond: Option<(f64, u64, usize, f64)>,
    /// On-track reference projections with |g| above 1e-6 m (car-ticks).
    ref_g_violations: u64,
    max_ref_g_on_track: f64,
    ref_off_track_car_ticks: u64,
    first_events: Vec<String>,
    /// Run 4 (Amendment 4 §5): car-ticks with a wheel beyond 1 m by the lateral owner of the
    /// car's plan (`Reference` without an offset path; `+rejoin` while REJOIN-1 is active).
    beyond_by_owner: std::collections::BTreeMap<String, u64>,
    /// Phase 6A races (Amendment 3d, `docs/phase-6-tyres-fuel.md` 13d): criterion 1 is split into
    /// 1a (integrity, zero tolerance, without the beyond-limits counter) and 1b (excursion
    /// episodes, a rate). `false` = the unchanged criterion 1 of the Phase 4/5 races.
    split_1a_1b: bool,
    /// Per-car excursion episode trackers (grown on first use).
    episodes: Vec<CarEpisodes>,
    /// REJOIN fix (`docs/rejoin-fix.md` 10.4): (car, tick) of every wheel more than 8 m beyond
    /// the limits (the "peak > 8 m" episode row).
    deep: Vec<(usize, u64)>,
}

/// Excursion episodes of one car (1b). An episode starts when any wheel is more than
/// `WHEEL_BEYOND_LIMITS_M` beyond the limits and ends when all four wheels have been within the
/// limits for `EPISODE_END_TICKS` ticks; its end tick is the last tick with a wheel outside the
/// limits. A new episode that starts less than `EPISODE_MERGE_TICKS` after the previous one's end
/// is merged into it.
#[derive(Default, Clone, Debug)]
struct CarEpisodes {
    /// Start (tick, s) of the open episode.
    open: Option<(u64, f64)>,
    last_outside: u64,
    streak: u32,
    /// Closed episodes: (start tick, start s, last-outside tick).
    done: Vec<(u64, f64, u64)>,
}

const EPISODE_END_TICKS: u32 = 60;
const EPISODE_MERGE_TICKS: u64 = 300;
/// An episode longer than 60 s fails 1b.
const EPISODE_MAX_TICKS: u64 = 3600;

impl CarEpisodes {
    fn update(&mut self, tick: u64, s: f64, outside_any: bool, beyond: bool) {
        if outside_any {
            self.last_outside = tick;
            self.streak = 0;
        } else {
            self.streak += 1;
        }
        match self.open {
            None => {
                if beyond {
                    match self.done.last().copied() {
                        Some((st, s0, end)) if tick - end < EPISODE_MERGE_TICKS => {
                            self.done.pop();
                            self.open = Some((st, s0));
                        }
                        _ => self.open = Some((tick, s)),
                    }
                }
            }
            Some((st, s0)) => {
                if self.streak >= EPISODE_END_TICKS {
                    self.done.push((st, s0, self.last_outside));
                    self.open = None;
                }
            }
        }
    }
}

impl Integrity {
    /// All episodes as (car, start tick, start s, duration ticks, still open at the end).
    fn all_episodes(&self) -> Vec<(usize, u64, f64, u64, bool)> {
        let mut v = Vec::new();
        for (c, e) in self.episodes.iter().enumerate() {
            for &(st, s0, end) in &e.done {
                v.push((c, st, s0, end - st + 1, false));
            }
            if let Some((st, s0)) = e.open {
                v.push((c, st, s0, e.last_outside - st + 1, true));
            }
        }
        v.sort_by_key(|x| x.1);
        v
    }

    fn note(&mut self, text: String) {
        if self.first_events.len() < 40 {
            self.first_events.push(text);
        }
    }
    fn failures(&self) -> u64 {
        self.non_finite_car_ticks
            + self.recovery_events
            + self.suspect_car_ticks
            + if self.split_1a_1b {
                0
            } else {
                self.wheel_beyond_wheel_ticks
            }
            + self.ref_g_violations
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

/// Per-tick monitors of one car: the Stage C monitors (into `m`: in or out of window) and
/// the criterion 1 counters (into `integ`, always).
fn monitor_car(
    world: &World,
    i: usize,
    tick: u64,
    prev_recovered: &mut [u64],
    m: &mut Monitors,
    integ: &mut Integrity,
) {
    let track = world.track();
    let e = &world.vehicles()[i];
    let st = e.vehicle.state();
    m.checked_car_ticks += 1;
    let note = |m: &mut Monitors, what: String| {
        if m.first_event.is_none() {
            m.first_event = Some(format!("tick {tick} car {i} s={:.1}: {what}", e.coord.s));
        }
    };
    let (ref_coord, ok, iters) = track.world_to_track_checked(st.position, Some(e.coord.s));
    if !ok {
        m.ref_not_converged += 1;
        note(m, "reference projection not converged".to_string());
    }
    m.max_ref_iterations = m.max_ref_iterations.max(iters);
    // Criterion 1: an on-track reference projection must have converged to 1e-6 m.
    if track.is_within_limits(ref_coord) {
        let g = metrics::projection_residual(track, st.position, ref_coord).abs();
        integ.max_ref_g_on_track = integ.max_ref_g_on_track.max(g);
        if g.is_nan() || g > id::PROJECTION_G_M {
            integ.ref_g_violations += 1;
            integ.note(format!(
                "tick {tick} car {i} s={:.1}: on-track reference projection |g| = {g:.3e} m",
                e.coord.s
            ));
        }
    } else {
        integ.ref_off_track_car_ticks += 1;
    }
    let params = e.vehicle.params();
    let mut beyond_this_car = false;
    let mut outside_this_car = false;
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
            outside_this_car = true;
            m.wheel_out_of_limits += 1;
            integ.wheel_out_of_limits_wheel_ticks += 1;
            note(
                m,
                format!("wheel {w:?} outside the limits (t={:.2})", coord.t),
            );
            if let Some(cl) = metrics::wheel_beyond_limits(track, coord) {
                integ.wheel_beyond_wheel_ticks += 1;
                beyond_this_car = true;
                if cl < -DEEP_BEYOND_M && integ.deep.last() != Some(&(i, tick)) {
                    integ.deep.push((i, tick));
                }
                if integ.worst_beyond.is_none_or(|(c0, _, _, _)| cl < c0) {
                    integ.worst_beyond = Some((cl, tick, i, e.coord.s));
                }
                integ.note(format!(
                    "tick {tick} car {i} s={:.1}: wheel {w:?} {cl:.2} m beyond the limits",
                    e.coord.s
                ));
            }
        }
    }
    if integ.episodes.len() <= i {
        integ.episodes.resize(i + 1, CarEpisodes::default());
    }
    integ.episodes[i].update(tick, e.coord.s, outside_this_car, beyond_this_car);
    if beyond_this_car {
        integ.wheel_beyond_car_ticks += 1;
        let d = world.driver(sim_core::VehicleId(i)).expect("driver");
        let owner = d
            .plan()
            .offset
            .map_or("Reference".to_string(), |o| format!("{:?}", o.owner));
        let key = if d.rejoin_status().0 {
            format!("{owner}+rejoin")
        } else {
            owner
        };
        *integ.beyond_by_owner.entry(key).or_insert(0) += 1;
    }
    if st.recovered_steps > prev_recovered[i] {
        m.recoveries += 1;
        integ.recovery_events += 1;
        note(m, "recovery".to_string());
        integ.note(format!("tick {tick} car {i}: recovery"));
    }
    prev_recovered[i] = st.recovered_steps;
    if e.last_crossing == LapCrossing::Suspect {
        m.teleports += 1;
        integ.suspect_car_ticks += 1;
        note(m, "suspect lap crossing (teleport)".to_string());
        integ.note(format!("tick {tick} car {i}: suspect lap crossing"));
    }
}

// ---------------------------------------------------------------------------------------
// Episodes (windows), as in Stage C
// ---------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    Completed,
    Missed,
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
    passer: usize,
    latched: Option<usize>,
    episode: u64,
    issue_tick: u64,
    issue_s: f64,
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
    fn new(yielder: usize, passer: usize, episode: u64, tick: u64, s: f64, orphan: bool) -> Window {
        Window {
            yielder,
            passer,
            latched: None,
            episode,
            issue_tick: tick,
            issue_s: s,
            orphan,
            started: None,
            concluded: None,
            kind: None,
            counters_at_start: YieldCounters::default(),
            prev_s: s,
            seam_crossed: false,
            min_clearance: None,
        }
    }
}

#[derive(Default)]
struct Stats {
    flags_issued: u32,
    orphan_starts: u32,
    attributable_contact_runs: u32,
    attributable_contact_ticks: u64,
    attributable_log: Vec<String>,
    min_clearance: Option<(f64, u64, usize, f64)>,
    authority_errors_cleared_ticks: u32,
}

#[derive(Default)]
struct LockStats {
    front_onsets: u32,
    rear_onsets: u32,
    per_car: Vec<u32>,
}

#[derive(Default)]
struct PassStats {
    total: u32,
    in_start_phase: u32,
    after_start_phase: u32,
    log: Vec<String>,
}

// ---------------------------------------------------------------------------------------
// Phase 6A observer (`docs/phase-6a-fixtures.md`, race criterion 5). Read-only; only exists
// when `RunOptions::consumables` is `Some`.
// ---------------------------------------------------------------------------------------

// ---------------------------------------------------------------------------------------
// Phase 6A Amendment 3 (D) diagnostics: read-only, only active when the environment variable
// `PB2_6A_DIAG` names an output file (D1: first late beyond-limits / first T > 150 C per car;
// D2: per-tick trace of one car around a given tick window). Nothing is written to the world.
// ---------------------------------------------------------------------------------------

struct Diag6a {
    path: String,
    first_beyond: Vec<bool>,
    first_hot: Vec<bool>,
    d2_car: usize,
    d2_lo: u64,
    d2_hi: u64,
    lines: Vec<String>,
}

impl Diag6a {
    fn from_env(n: usize) -> Option<Diag6a> {
        let path = std::env::var("PB2_6A_DIAG").ok()?;
        Some(Diag6a {
            path,
            first_beyond: vec![false; n],
            first_hot: vec![false; n],
            d2_car: 16,
            d2_lo: 3879,
            d2_hi: 3999,
            lines: Vec::new(),
        })
    }

    fn row(world: &World, i: usize, tick: u64) -> String {
        let e = &world.vehicles()[i];
        let d = world.driver(sim_core::VehicleId(i)).expect("driver");
        let c = e.vehicle.state().consumables.expect("consumables");
        let w: Vec<String> = (0..4).map(|k| format!("{:.4}", c.tyres[k].wear)).collect();
        let t: Vec<String> = (0..4)
            .map(|k| format!("{:.1}", c.tyres[k].temp_c))
            .collect();
        let g: Vec<String> = (0..4)
            .map(|k| format!("{:.4}", c.tyres[k].grip_factor))
            .collect();
        let owner = d
            .plan()
            .offset
            .map_or("Reference".to_string(), |o| format!("{:?}", o.owner));
        let wake = world.aero_wake(sim_core::VehicleId(i));
        format!(
            "tick {tick} car {i} s={:.1} laps={} v={:.2} v_target={:.2} w={w:?} T={t:?} g={g:?} g_plan={:?} c_feel={:.4} dash={:?} owner={owner} rejoin={:?} eng={:?} wake={:?}",
            e.coord.s,
            e.laps_completed,
            e.vehicle.state().velocity.length(),
            d.plan().v_target,
            d.perceived_grip(),
            d.grip_feel(),
            d.perceived_dash().map(|x| (x.tyre_temp_c, x.fuel_kg, x.stint_laps)),
            d.rejoin_status(),
            d.engagement_status(),
            wake.map(|a| (a.cd_mult, a.cl_front_mult, a.cl_rear_mult)),
        )
    }

    /// `tick` is the tick index before the step (the one the integrity log prints).
    fn observe(&mut self, world: &World, tick: u64) {
        let track = world.track();
        for i in 0..world.vehicles().len() {
            let e = &world.vehicles()[i];
            if i == self.d2_car && (self.d2_lo..=self.d2_hi).contains(&tick) {
                self.lines.push(format!("D2 {}", Self::row(world, i, tick)));
            }
            let Some(c) = e.vehicle.state().consumables else {
                continue;
            };
            if !self.first_hot[i] && c.tyres.iter().any(|t| t.temp_c > 150.0) {
                self.first_hot[i] = true;
                self.lines
                    .push(format!("D1hot {}", Self::row(world, i, tick)));
            }
            if tick > 12000 && !self.first_beyond[i] {
                let st = e.vehicle.state();
                let params = e.vehicle.params();
                let beyond = WheelIndex::ALL.into_iter().any(|w| {
                    let (centre, _) = e.vehicle.wheel_world_transform(w);
                    let contact = centre - st.up() * params.tyre_radius(w);
                    let (coord, _, _) = track.world_to_track_checked(contact, Some(e.coord.s));
                    metrics::wheel_beyond_limits(track, coord).is_some()
                });
                if beyond {
                    self.first_beyond[i] = true;
                    self.lines
                        .push(format!("D1beyond {}", Self::row(world, i, tick)));
                }
            }
        }
    }

    fn finish(&self) {
        let _ = std::fs::write(
            &self.path,
            self.lines.join(
                "
",
            ) + "
",
        );
    }
}

// ---------------------------------------------------------------------------------------
// REJOIN fix section 4 isolation evidence: read-only, only active when `PB2_ISO_FILE` names an
// output file. Every 60 ticks one FNV hash of each car's position, velocity and orientation
// bits; every REJOIN entry (episode count change) with its tick. Nothing is written to the world.
// ---------------------------------------------------------------------------------------

struct RejoinIso {
    path: String,
    lines: Vec<String>,
    episodes: Vec<u32>,
}

impl RejoinIso {
    fn from_env() -> Option<RejoinIso> {
        Some(RejoinIso {
            path: std::env::var("PB2_ISO_FILE").ok()?,
            lines: Vec::new(),
            episodes: Vec::new(),
        })
    }

    fn observe(&mut self, world: &World, tick: u64) {
        let n = world.vehicles().len();
        self.episodes.resize(n, 0);
        for i in 0..n {
            let (_, ep) = world
                .driver(sim_core::VehicleId(i))
                .expect("driver")
                .rejoin_status();
            if ep != self.episodes[i] {
                self.episodes[i] = ep;
                self.lines
                    .push(format!("ENTRY {tick} car {i} episode {ep}"));
            }
        }
        if tick % 60 != 0 {
            return;
        }
        let mut row = format!("S {tick}");
        for e in world.vehicles() {
            let st = e.vehicle.state();
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            let q = st.orientation;
            for x in [
                st.position.x,
                st.position.y,
                st.position.z,
                st.velocity.x,
                st.velocity.y,
                st.velocity.z,
                q.w,
                q.x,
                q.y,
                q.z,
            ] {
                h = (h ^ x.to_bits()).wrapping_mul(0x0000_0100_0000_01b3);
            }
            row.push_str(&format!(" {h:016x}"));
        }
        self.lines.push(row);
    }

    fn finish(&self) {
        std::fs::write(
            &self.path,
            self.lines.join(
                "
",
            ),
        )
        .expect("write iso file");
    }
}

// ---------------------------------------------------------------------------------------
// REJOIN fix D1 (`docs/rejoin-fix.md` 2.3): read-only, only active when `PB2_REJOIN_D1` names
// an output file. Cars 22 and 1 every 30 ticks over 134000-142000, car 22 every tick over
// 132100-132400. Nothing is written to the world.
// ---------------------------------------------------------------------------------------

struct RejoinD1 {
    path: String,
    lines: Vec<String>,
}

impl RejoinD1 {
    fn from_env() -> Option<RejoinD1> {
        Some(RejoinD1 {
            path: std::env::var("PB2_REJOIN_D1").ok()?,
            lines: Vec::new(),
        })
    }

    fn row(world: &World, i: usize, tick: u64) -> String {
        let e = &world.vehicles()[i];
        let st = e.vehicle.state();
        let d = world.driver(sim_core::VehicleId(i)).expect("driver");
        let frame = world.track().frame_at(e.coord.s);
        let tan_yaw = (-frame.tangent.z).datan2(frame.tangent.x);
        let psi = sim_math::wrap_angle(st.yaw() - tan_yaw);
        let surface = world
            .track()
            .surface_at(sim_track::TrackCoord::new(e.coord.s, e.coord.t));
        let inp = d.last_input();
        let (cap, blocked) = d.rejoin_telemetry();
        let (v_free, v_gap) = d.gap_speeds();
        let (active, episodes) = d.rejoin_status();
        let rl = &st.wheels[WheelIndex::RearLeft as usize];
        let rr = &st.wheels[WheelIndex::RearRight as usize];
        let (temp, grip) = st.consumables.map_or((f64::NAN, f64::NAN), |c| {
            (
                c.tyres.iter().map(|t| t.temp_c).sum::<f64>() / 4.0,
                c.tyres.iter().map(|t| t.grip_factor).sum::<f64>() / 4.0,
            )
        });
        format!(
            "tick {tick} car {i} s={:.2} t={:.3} psi_deg={:.1} surf={:?} v={:.3} gear={} thr={:.3} brk={:.3} clutch={:.3} steer={:.3} rear_spin=[{:.2} {:.2}] rear_slip=[{:.3} {:.3}] thr_cap={:.3} blocked={} v_target={:.3} v_free={:.3} v_gap={:.3} safe_decel={:?} rejoin=({active},{episodes}) T_mean={:.1} g_mean={:.4}",
            e.coord.s,
            e.coord.t,
            psi.to_degrees(),
            surface,
            st.forward_speed(),
            inp.gear,
            inp.throttle,
            inp.brake,
            inp.clutch,
            inp.steer,
            rl.spin,
            rr.spin,
            rl.slip_ratio,
            rr.slip_ratio,
            cap,
            blocked,
            d.plan().v_target,
            v_free,
            v_gap,
            d.plan().safe_brake_decel,
            temp,
            grip,
        )
    }

    /// `tick` is the pre-step tick; the state is the one after the step.
    fn observe(&mut self, world: &World, tick: u64) {
        // `PB2_REJOIN_D1_SPEC` = "t0,t1,every,car,car,...": these rows instead of the fixed ones.
        if let Ok(spec) = std::env::var("PB2_REJOIN_D1_SPEC") {
            let v: Vec<u64> = spec.split(',').map(|x| x.parse().unwrap()).collect();
            if tick >= v[0] && tick <= v[1] && tick % v[2] == 0 {
                for &c in &v[3..] {
                    self.lines
                        .push(format!("S {}", Self::row(world, c as usize, tick)));
                }
            }
            return;
        }
        if (132100..=132400).contains(&tick) {
            self.lines.push(format!("G {}", Self::row(world, 22, tick)));
        }
        if (134000..=142000).contains(&tick) && tick % 30 == 0 {
            for i in [22usize, 1] {
                self.lines.push(format!("P {}", Self::row(world, i, tick)));
            }
        }
    }

    fn finish(&self) {
        let _ = std::fs::write(
            &self.path,
            self.lines.join(
                "
",
            ) + "
",
        );
    }
}

// ---------------------------------------------------------------------------------------
// REJOIN fix race rows (`docs/rejoin-fix.md` 10.4): read-only observer of the Beached flag, the
// Crawls, the stops off track and the grip at the first Crawl. Nothing is written to the world.
// ---------------------------------------------------------------------------------------

/// A wheel this far beyond the limits counts as a "peak > 8 m" episode [m].
const DEEP_BEYOND_M: f64 = 8.0;
/// Off track and `v < 1 m/s` for longer than this without the flag fails [ticks] (45 s).
const OFF_TRACK_STOP_TICKS: u64 = 45 * 60;
/// The stop is judged this long after the Beached latch [ticks] (5 s).
const BEACHED_STOP_GRACE_TICKS: u64 = 5 * 60;
/// A Beached car's rear-axle grip at the first Crawl must be below this.
const BEACHED_MAX_REAR_G: f64 = 0.90;

#[derive(Clone, Debug, Default)]
struct BeachRec {
    tick: u64,
    first_crawl_tick: u64,
    s: f64,
    on_gravel: bool,
    d_in: f64,
    rear_g: Option<f64>,
    min_g: Option<f64>,
    /// Largest |v| from the grace after the latch.
    v_after_max: f64,
}

#[derive(Clone, Debug, Default)]
struct CarRejoinWatch {
    crawls_prev: u32,
    /// (rear-axle mean grip, lowest grip) at the first Crawl of the current episode.
    g_first_crawl: Option<(f64, f64)>,
    /// Ticks at which a Crawl started.
    crawl_ticks: Vec<u64>,
    beached: Option<BeachRec>,
    /// The latch disappeared after it was set (must not happen).
    unlatched: bool,
    stop_run: u64,
    stop_longest: (u64, u64),
}

struct RejoinWatch {
    cars: Vec<CarRejoinWatch>,
}

impl RejoinWatch {
    fn new(n: usize) -> RejoinWatch {
        RejoinWatch {
            cars: vec![CarRejoinWatch::default(); n],
        }
    }

    /// `tick` is the pre-step tick; the state is the one after the step.
    fn observe(&mut self, world: &World, tick: u64) {
        for (i, cw) in self.cars.iter_mut().enumerate() {
            let e = &world.vehicles()[i];
            let st = e.vehicle.state();
            let d = world.driver(sim_core::VehicleId(i)).expect("driver");
            let v = st.forward_speed();
            let crawls = d.rejoin_crawls();
            if crawls > cw.crawls_prev {
                cw.crawl_ticks.push(tick);
                if cw.g_first_crawl.is_none() {
                    cw.g_first_crawl = st.consumables.as_ref().map(|c| {
                        let g = |k: usize| c.tyres[k].grip_factor;
                        let rear = 0.5
                            * (g(WheelIndex::RearLeft as usize)
                                + g(WheelIndex::RearRight as usize));
                        (rear, (0..4).map(g).fold(f64::INFINITY, f64::min))
                    });
                }
            }
            if crawls == 0 {
                cw.g_first_crawl = None;
            }
            cw.crawls_prev = crawls;
            match (d.beached(), cw.beached.as_mut()) {
                (Some(b), None) => {
                    let dim = e.vehicle.params().dimensions;
                    let frame = world.track().frame_at(e.coord.s);
                    let tan_yaw = (-frame.tangent.z).datan2(frame.tangent.x);
                    let psi = sim_math::wrap_angle(st.yaw() - tan_yaw);
                    let (_, ext) =
                        sim_driver::projected_half_extents(0.5 * dim.length, 0.5 * dim.width, psi);
                    let (right, left) = world
                        .racing_line()
                        .expect("racing line")
                        .corridor()
                        .limit_bounds(e.coord.s);
                    cw.beached = Some(BeachRec {
                        tick,
                        first_crawl_tick: b.first_crawl_tick,
                        s: e.coord.s,
                        on_gravel: world.track().surface_at(e.coord)
                            == sim_track::SurfaceKind::Gravel,
                        d_in: (right - (e.coord.t + ext)).max((e.coord.t - ext) - left),
                        rear_g: cw.g_first_crawl.map(|g| g.0),
                        min_g: cw.g_first_crawl.map(|g| g.1),
                        v_after_max: 0.0,
                    });
                }
                (Some(_), Some(rec)) => {
                    if tick >= rec.tick + BEACHED_STOP_GRACE_TICKS {
                        rec.v_after_max = rec.v_after_max.max(v.abs());
                    }
                }
                (None, Some(_)) => cw.unlatched = true,
                (None, None) => {}
            }
            let off = !world.track().is_within_limits(e.coord);
            if v.abs() < 1.0 && off && cw.beached.is_none() {
                cw.stop_run += 1;
                if cw.stop_run > cw.stop_longest.0 {
                    cw.stop_longest = (cw.stop_run, tick);
                }
            } else {
                cw.stop_run = 0;
            }
        }
    }

    fn beached_cars(&self) -> Vec<usize> {
        (0..self.cars.len())
            .filter(|i| self.cars[*i].beached.is_some())
            .collect()
    }
}

// ---------------------------------------------------------------------------------------
// Phase 6A Amendment 3b (D3) diagnostics (`docs/phase-6-tyres-fuel.md` section 13b): read-only,
// only active when `PB2_6A_D3_OUT` names an output directory. Works with or without
// consumables. Mode `b` (default): per-car per-lap per-wheel table, onsets and 10 s pre-onset
// traces. Mode `c`: per-run scan for wheels beyond the limits before tick 6000 and a fine trace
// of `PB2_6A_D3_CARS` while s is in [`PB2_6A_D3_S_LO`, `PB2_6A_D3_S_HI`]. Nothing is written to
// the world.
// ---------------------------------------------------------------------------------------

#[derive(Clone)]
struct D3Sample {
    tick: u64,
    s: f64,
    laps: u32,
    v: f64,
    beta: f64,
    yaw: f64,
    steer: f64,
    thr: f64,
    brk: f64,
    kappa: [f64; 4],
    alpha: [f64; 4],
    usage: [f64; 4],
    fz: [f64; 4],
    owner: &'static str,
    phase: &'static str,
    mode: &'static str,
    t_target_err: f64,
    wake_min: f64,
    rejoin: bool,
}

#[derive(Clone, Default)]
struct D3LapAcc {
    ticks: u32,
    t_sum: [f64; 4],
    t_max: [f64; 4],
    g_sum: [f64; 4],
    k_sum: [f64; 4],
    a_sum: [f64; 4],
    wake: u32,
    assess: u32,
    pressure: u32,
    follow: u32,
    start_tick: u64,
}

struct Diag6aD3 {
    dir: PathBuf,
    mode_c: bool,
    cars: Vec<usize>,
    s_lo: f64,
    s_hi: f64,
    ring: Vec<std::collections::VecDeque<D3Sample>>,
    acc: Vec<D3LapAcc>,
    prev_laps: Vec<u32>,
    prev_split: Vec<[[f64; 2]; 4]>,
    prev_rejoin: Vec<bool>,
    onset_done: Vec<bool>,
    onsets: Vec<String>,
    traces: Vec<String>,
    lap_rows: Vec<String>,
    beyond1_first: Vec<Option<(u64, f64)>>,
    beyond0_first: Vec<Option<u64>>,
    fine: Vec<String>,
}

fn d3_owner(world: &World, i: usize) -> &'static str {
    let d = world.driver(sim_core::VehicleId(i)).expect("driver");
    match d.plan().offset.map(|o| format!("{:?}", o.owner)).as_deref() {
        None => "Reference",
        Some("Scenario") => "Scenario",
        Some("Avoidance") => "Avoidance",
        Some("BlueFlag") => "BlueFlag",
        Some("Engagement") => "Engagement",
        Some("SideClearance") => "SideClearance",
        Some(_) => "Other",
    }
}

impl Diag6aD3 {
    fn from_env(n: usize) -> Option<Diag6aD3> {
        let dir = PathBuf::from(std::env::var("PB2_6A_D3_OUT").ok()?);
        std::fs::create_dir_all(&dir).expect("D3 output dir");
        let envf = |k: &str, d: f64| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(d)
        };
        let cars = std::env::var("PB2_6A_D3_CARS")
            .ok()
            .map(|v| v.split(',').filter_map(|x| x.trim().parse().ok()).collect())
            .unwrap_or_default();
        Some(Diag6aD3 {
            dir,
            mode_c: std::env::var("PB2_6A_D3_MODE").as_deref() == Ok("c"),
            cars,
            s_lo: envf("PB2_6A_D3_S_LO", 1950.0),
            s_hi: envf("PB2_6A_D3_S_HI", 2100.0),
            ring: vec![std::collections::VecDeque::new(); n],
            acc: vec![D3LapAcc::default(); n],
            prev_laps: vec![0; n],
            prev_split: vec![[[0.0; 2]; 4]; n],
            prev_rejoin: vec![false; n],
            onset_done: vec![false; n],
            onsets: Vec::new(),
            traces: Vec::new(),
            lap_rows: Vec::new(),
            beyond1_first: vec![None; n],
            beyond0_first: vec![None; n],
            fine: Vec::new(),
        })
    }

    fn sample(world: &World, i: usize, tick: u64) -> D3Sample {
        let e = &world.vehicles()[i];
        let st = e.vehicle.state();
        let d = world.driver(sim_core::VehicleId(i)).expect("driver");
        let vel = st.velocity;
        let vlong = vel.dot(st.forward());
        let vlat = vel.dot(st.right());
        let beta = if vel.length() > 1.0 {
            vlat.datan2(vlong.abs().max(1e-9))
        } else {
            0.0
        };
        let phase = match d.engagement().map(|b| format!("{:?}", b.phase)).as_deref() {
            None => "-",
            Some("Assess") => "Assess",
            Some("Pressure") => "Pressure",
            Some("Attack") => "Attack",
            Some("Alongside") => "Alongside",
            Some("Complete") => "Complete",
            Some(_) => "Other",
        };
        let mode = match d.intent().mode {
            DriverMode::Following => "Follow",
            DriverMode::Avoiding => "Avoid",
            _ => "Free",
        };
        let wake = world.aero_wake(sim_core::VehicleId(i));
        D3Sample {
            tick,
            s: e.coord.s,
            laps: e.laps_completed,
            v: vel.length(),
            beta,
            yaw: st.angular_velocity.dot(st.up()),
            steer: st.last_input.steer,
            thr: st.last_input.throttle,
            brk: st.last_input.brake,
            kappa: std::array::from_fn(|k| st.wheels[k].slip_ratio),
            alpha: std::array::from_fn(|k| st.wheels[k].slip_angle),
            usage: std::array::from_fn(|k| st.wheels[k].grip_usage),
            fz: std::array::from_fn(|k| st.wheels[k].load),
            owner: d3_owner(world, i),
            phase,
            mode,
            t_target_err: e.coord.t - d.plan().t_target,
            wake_min: wake.map_or(1.0, |a| a.cl_front_mult.min(a.cl_rear_mult)),
            rejoin: d.rejoin_status().0,
        }
    }

    fn fmt(s: &D3Sample) -> String {
        let f4 = |a: &[f64; 4], sc: f64, p: usize| {
            a.iter()
                .map(|x| format!("{:.*}", p, x * sc))
                .collect::<Vec<_>>()
                .join(" ")
        };
        format!(
            "{} s={:.1} lap={} v={:.2} beta_deg={:.2} yaw={:.3} steer={:.3} thr={:.2} brk={:.2} kappa[{}] alpha_deg[{}] usage[{}] Fz[{}] owner={} phase={} mode={} wake={:.3} t_err={:.2} rejoin={}",
            s.tick,
            s.s,
            s.laps,
            s.v,
            s.beta.to_degrees(),
            s.yaw,
            s.steer,
            s.thr,
            s.brk,
            f4(&s.kappa, 1.0, 3),
            f4(&s.alpha, 57.29577951308232, 2),
            f4(&s.usage, 1.0, 2),
            f4(&s.fz, 1.0, 0),
            s.owner,
            s.phase,
            s.mode,
            s.wake_min,
            s.t_target_err,
            s.rejoin
        )
    }

    /// Wheel contact clearance to the limits [m]: positive inside, negative beyond.
    fn wheel_clearances(world: &World, i: usize) -> [f64; 4] {
        let track = world.track();
        let e = &world.vehicles()[i];
        let st = e.vehicle.state();
        let params = e.vehicle.params();
        let mut out = [0.0; 4];
        for w in WheelIndex::ALL {
            let (centre, _) = e.vehicle.wheel_world_transform(w);
            let contact = centre - st.up() * params.tyre_radius(w);
            let (coord, _, _) = track.world_to_track_checked(contact, Some(e.coord.s));
            out[w as usize] = if track.is_within_limits(coord) {
                metrics::limit_clearance(track, coord).max(0.0)
            } else {
                metrics::limit_clearance(track, coord).min(-1e-9)
            };
        }
        out
    }

    /// `tick` is the tick index before the step (the one the integrity log prints).
    fn observe(&mut self, world: &World, tick: u64) {
        let n = world.vehicles().len();
        for i in 0..n {
            let smp = Self::sample(world, i, tick);
            let e = &world.vehicles()[i];
            let st = e.vehicle.state();
            if !self.mode_c {
                self.observe_b(world, i, tick, &smp);
                let _ = st;
            } else if tick < 6000 {
                let cl = Self::wheel_clearances(world, i);
                let worst = cl.iter().copied().fold(f64::INFINITY, f64::min);
                if worst < 0.0 && self.beyond0_first[i].is_none() {
                    self.beyond0_first[i] = Some(tick);
                }
                if worst < -1.0 && self.beyond1_first[i].is_none() {
                    self.beyond1_first[i] = Some((tick, worst));
                }
                if self.cars.contains(&i) && smp.s >= self.s_lo && smp.s <= self.s_hi {
                    let lead = find_lead(world, i);
                    let (tlo, thi) = world
                        .racing_line_of(sim_core::VehicleId(i))
                        .map_or((f64::NAN, f64::NAN), |l| l.corridor().white_bounds(smp.s));
                    let c_cl = metrics::limit_clearance(world.track(), e.coord);
                    self.fine.push(format!(
                        "C car {i} {} wclr[{}] ctr_clr_limit={:.2} white_edge_L={:.2} white_edge_R={:.2} gap_ahead={}",
                        Self::fmt(&smp),
                        cl.iter().map(|c| format!("{c:.2}")).collect::<Vec<_>>().join(" "),
                        c_cl,
                        thi - e.coord.t,
                        e.coord.t - tlo,
                        lead.map_or("none".to_string(), |(j, g)| format!("{g:.1}(car{j})"))
                    ));
                }
            }
        }
    }

    fn observe_b(&mut self, world: &World, i: usize, tick: u64, smp: &D3Sample) {
        let e = &world.vehicles()[i];
        let st = e.vehicle.state();
        {
            let a = &mut self.acc[i];
            a.ticks += 1;
            if let Some(c) = st.consumables {
                for k in 0..4 {
                    a.t_sum[k] += c.tyres[k].temp_c;
                    a.t_max[k] = a.t_max[k].max(c.tyres[k].temp_c);
                    a.g_sum[k] += c.tyres[k].grip_factor;
                }
            }
            for k in 0..4 {
                a.k_sum[k] += smp.kappa[k].abs();
                a.a_sum[k] += smp.alpha[k].abs();
            }
            if smp.wake_min < 0.99 {
                a.wake += 1;
            }
            match smp.phase {
                "Assess" => a.assess += 1,
                "Pressure" => a.pressure += 1,
                _ => {}
            }
            if smp.mode == "Follow" {
                a.follow += 1;
            }
        }
        if e.laps_completed != self.prev_laps[i] {
            let split = e.vehicle.slip_energy_split_j();
            let a = std::mem::take(&mut self.acc[i]);
            let nt = f64::from(a.ticks.max(1));
            let cons = st.consumables;
            let mut row = format!(
                "{},{},{},{:.1},{:.3},{:.3},{:.3},{:.3}",
                i,
                e.laps_completed,
                a.ticks,
                (tick + 1 - a.start_tick) as f64 / 60.0,
                f64::from(a.wake) / nt,
                f64::from(a.assess) / nt,
                f64::from(a.pressure) / nt,
                f64::from(a.follow) / nt
            );
            for k in 0..4 {
                let (w, g) =
                    cons.map_or((f64::NAN, f64::NAN), |c| (c.tyres[k].wear, a.g_sum[k] / nt));
                write!(
                    row,
                    ",{:.1},{:.1},{:.3},{:.3},{:.0},{:.0},{:.4},{:.2}",
                    a.t_sum[k] / nt,
                    a.t_max[k],
                    w,
                    g,
                    (split[k][0] - self.prev_split[i][k][0]) / 1000.0,
                    (split[k][1] - self.prev_split[i][k][1]) / 1000.0,
                    a.k_sum[k] / nt,
                    (a.a_sum[k] / nt).to_degrees()
                )
                .unwrap();
            }
            self.lap_rows.push(row);
            self.prev_split[i] = split;
            self.prev_laps[i] = e.laps_completed;
            self.acc[i].start_tick = tick + 1;
        }
        let ring = &mut self.ring[i];
        if ring.len() == 600 {
            ring.pop_front();
        }
        ring.push_back(smp.clone());
        if tick > 12000 && !self.onset_done[i] {
            let cl = Self::wheel_clearances(world, i);
            let beyond = cl.iter().any(|&c| c < 0.0);
            let rejoin_entry = smp.rejoin && !self.prev_rejoin[i];
            if beyond || rejoin_entry {
                self.onset_done[i] = true;
                let kind = if beyond { "beyond0" } else { "rejoin" };
                let idx = self.onsets.len();
                self.onsets.push(format!(
                    "onset#{idx} tick {tick} car {i} kind {kind} rejoin_entry {rejoin_entry} s={:.1} v={:.2} clearance[{}]",
                    smp.s,
                    smp.v,
                    cl.iter()
                        .map(|c| format!("{c:.2}"))
                        .collect::<Vec<_>>()
                        .join(" ")
                ));
                if idx < 8 {
                    self.traces
                        .push(format!("# onset#{idx} car {i} tick {tick} kind {kind}"));
                    for s in &self.ring[i] {
                        self.traces.push(format!("T{idx} {}", Self::fmt(s)));
                    }
                }
            }
        }
        self.prev_rejoin[i] = smp.rejoin;
    }

    fn finish(&self, label: &str) {
        let wr = |name: &str, text: String| {
            let _ = std::fs::write(self.dir.join(format!("{label}.{name}")), text);
        };
        if self.mode_c {
            let mut s = String::new();
            for (i, (b0, b1)) in self
                .beyond0_first
                .iter()
                .zip(self.beyond1_first.iter())
                .enumerate()
            {
                if b0.is_some() || b1.is_some() {
                    writeln!(
                        s,
                        "car {i} first_wheel_beyond_0m_tick {b0:?} first_wheel_beyond_1m (tick, clearance) {b1:?}"
                    )
                    .unwrap();
                }
            }
            if s.is_empty() {
                s.push_str("no wheel beyond the limits before tick 6000\n");
            }
            wr("beyond.txt", s);
            wr("fine.txt", self.fine.join("\n") + "\n");
        } else {
            let mut hdr = String::from("car,lap,ticks,lap_s,wake_f,assess_f,pressure_f,follow_f");
            for w in ["FL", "FR", "RL", "RR"] {
                for c in [
                    "Tm",
                    "Tmax",
                    "w",
                    "g",
                    "Plong_kJ",
                    "Plat_kJ",
                    "kappa",
                    "alpha_deg",
                ] {
                    write!(hdr, ",{w}_{c}").unwrap();
                }
            }
            wr("laps.csv", format!("{hdr}\n{}\n", self.lap_rows.join("\n")));
            wr("onsets.txt", self.onsets.join("\n") + "\n");
            wr("pre_onset.txt", self.traces.join("\n") + "\n");
        }
    }
}

/// Samples the classification every this many sim ticks for the informative position-change count.
const RANK_SAMPLE_TICKS: u64 = 600;

struct ConsumableWatch {
    /// Lower temperature bound `T_env - 1` and upper bound 150 [degC] (criterion 5).
    t_lo: f64,
    t_hi: f64,
    min_t: f64,
    max_t: f64,
    out_of_range_wheel_ticks: u64,
    wear_prev: Vec<[f64; 4]>,
    wear_decreases: u64,
    /// Tyre fits seen per car (Phase 6B: a fit legitimately resets the wear).
    fits_prev: Vec<u32>,
    missing_state_car_ticks: u64,
    lap_prev: Vec<u32>,
    lap_start_tick: Vec<u64>,
    lap_times: Vec<Vec<f64>>,
    rank_prev: Vec<usize>,
    rank_changes: u64,
}

impl ConsumableWatch {
    fn new(cfg: &sim_core::ConsumablesConfig, n: usize) -> ConsumableWatch {
        let t_env = cfg.compound.map_or(30.0, |c| c.t_env_c);
        ConsumableWatch {
            t_lo: t_env - 1.0,
            t_hi: 150.0,
            min_t: f64::INFINITY,
            max_t: f64::NEG_INFINITY,
            out_of_range_wheel_ticks: 0,
            wear_prev: vec![[0.0; 4]; n],
            wear_decreases: 0,
            fits_prev: vec![0; n],
            missing_state_car_ticks: 0,
            lap_prev: vec![0; n],
            lap_start_tick: vec![0; n],
            lap_times: vec![Vec::new(); n],
            rank_prev: Vec::new(),
            rank_changes: 0,
        }
    }

    fn observe(&mut self, world: &World, tick_after: u64) {
        for (i, e) in world.vehicles().iter().enumerate() {
            let Some(c) = e.vehicle.state().consumables else {
                self.missing_state_car_ticks += 1;
                continue;
            };
            for w in 0..4 {
                let t = c.tyres[w].temp_c;
                self.min_t = self.min_t.min(t);
                self.max_t = self.max_t.max(t);
                if !(self.t_lo..=self.t_hi).contains(&t) {
                    self.out_of_range_wheel_ticks += 1;
                }
                if c.tyres[w].wear < self.wear_prev[i][w]
                    && e.vehicle.tyre_fits() == self.fits_prev[i]
                {
                    self.wear_decreases += 1;
                }
                self.wear_prev[i][w] = c.tyres[w].wear;
            }
            self.fits_prev[i] = e.vehicle.tyre_fits();
            if e.laps_completed != self.lap_prev[i] {
                self.lap_prev[i] = e.laps_completed;
                self.lap_times[i].push((tick_after - self.lap_start_tick[i]) as f64 / 60.0);
                self.lap_start_tick[i] = tick_after;
            }
        }
        if tick_after % RANK_SAMPLE_TICKS == 0 {
            // Invariant 7: classification is (laps_completed, s), lexicographic, descending.
            let order = rank_order(world);
            if !self.rank_prev.is_empty() {
                self.rank_changes += order
                    .iter()
                    .zip(self.rank_prev.iter())
                    .filter(|(a, b)| a != b)
                    .count() as u64;
            }
            self.rank_prev = order;
        }
    }

    /// Criterion 5 (`docs/phase-6-tyres-fuel.md` §5): every car's fuel > 0 at the finish,
    /// every wheel temperature in `[T_env - 1, 150]` degC on every tick, wear monotone.
    fn finish(&self, world: &World) -> (Criterion, String) {
        let fuel: Vec<Option<f64>> = world
            .vehicles()
            .iter()
            .map(|e| e.vehicle.state().consumables.and_then(|c| c.fuel_kg))
            .collect();
        let fuel_ok = fuel.iter().all(|f| f.is_some_and(|x| x > 0.0));
        let min_fuel = fuel.iter().flatten().copied().fold(f64::INFINITY, f64::min);
        let pass = fuel_ok
            && self.out_of_range_wheel_ticks == 0
            && self.wear_decreases == 0
            && self.missing_state_car_ticks == 0;
        let detail = format!(
            "cars with fuel <= 0 or no fuel model at the finish {} (minimum fuel {:.2} kg); wheel-ticks with T outside [{:.0}, {:.0}] C {} (T range seen {:.1} .. {:.1} C); wear decreases {}; car-ticks without a consumable state {}",
            fuel.iter().filter(|f| !f.is_some_and(|x| x > 0.0)).count(),
            min_fuel,
            self.t_lo,
            self.t_hi,
            self.out_of_range_wheel_ticks,
            self.min_t,
            self.max_t,
            self.wear_decreases,
            self.missing_state_car_ticks
        );
        // Informative (M6 evidence): lap-time spread over the stint, position changes.
        let mut info = String::new();
        for (i, lt) in self.lap_times.iter().enumerate() {
            let row: Vec<String> = lt.iter().map(|x| format!("{x:.2}")).collect();
            info += &format!(
                "LAPS {i} {}
",
                row.join(" ")
            );
        }
        let mut all_laps: Vec<f64> = Vec::new();
        let mut slopes: Vec<f64> = Vec::new();
        for lt in &self.lap_times {
            // Laps 3.. (lap 1 is the standing start, lap 2 the warm-up), as the solo fixtures.
            let v: Vec<f64> = lt.iter().skip(2).copied().collect();
            if v.len() >= 3 {
                let n = v.len() as f64;
                let mx = (n - 1.0) / 2.0;
                let my = v.iter().sum::<f64>() / n;
                let num: f64 = v
                    .iter()
                    .enumerate()
                    .map(|(k, y)| (k as f64 - mx) * (y - my))
                    .sum();
                let den: f64 = (0..v.len()).map(|k| (k as f64 - mx).powi(2)).sum();
                slopes.push(num / den);
            }
            all_laps.extend(v);
        }
        if !all_laps.is_empty() {
            let n = all_laps.len() as f64;
            let mean = all_laps.iter().sum::<f64>() / n;
            let sd = (all_laps.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n).sqrt();
            let mn = all_laps.iter().copied().fold(f64::INFINITY, f64::min);
            let mx = all_laps.iter().copied().fold(0.0f64, f64::max);
            info += &format!(
                "INFO lap times (laps 3.., all cars, {} laps): mean {mean:.2} s, sd {sd:.2} s, min {mn:.2} s, max {mx:.2} s\n",
                all_laps.len()
            );
        }
        // Overtaking v2 (harness): each car's best and median lap (laps 3..), the field's pace.
        for (c, lt) in self.lap_times.iter().enumerate() {
            let mut v: Vec<f64> = lt.iter().skip(2).copied().collect();
            if v.is_empty() {
                continue;
            }
            v.sort_by(|a, b| a.total_cmp(b));
            info += &format!(
                "INFO car {c} laps {} best {:.2} median {:.2}
",
                v.len(),
                v[0],
                v[v.len() / 2]
            );
        }
        if !slopes.is_empty() {
            let mean = slopes.iter().sum::<f64>() / slopes.len() as f64;
            let mn = slopes.iter().copied().fold(f64::INFINITY, f64::min);
            let mx = slopes.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            info += &format!(
                "INFO per-car lap-time slope over laps 3.. [s/lap]: mean {mean:.4}, min {mn:.4}, max {mx:.4} ({} cars)\n",
                slopes.len()
            );
        }
        info += &format!(
            "INFO classification (laps, s) rank changes between {}-tick samples: {}\n",
            RANK_SAMPLE_TICKS, self.rank_changes
        );
        (
            Criterion {
                number: 5,
                name: "consumables (fuel > 0, T window, wear monotone)",
                pass,
                detail,
            },
            info,
        )
    }
}

// ---------------------------------------------------------------------------------------
// The run
// ---------------------------------------------------------------------------------------

/// Signed arc distance from `a` to `b`.
fn track_for_trace(world: &World, a: f64, b: f64) -> f64 {
    world.track().signed_delta_s(a, b)
}

/// Classification order: car indices, best first (invariant 7).
fn rank_order(world: &World) -> Vec<usize> {
    let mut o: Vec<usize> = (0..world.vehicles().len()).collect();
    o.sort_by(|&a, &b| {
        let (ea, eb) = (&world.vehicles()[a], &world.vehicles()[b]);
        (eb.laps_completed, eb.coord.s)
            .partial_cmp(&(ea.laps_completed, ea.coord.s))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    o
}

#[derive(Clone)]
pub struct RunOptions {
    pub seed: u64,
    pub ticks: u64,
    /// Directory below `target/`.
    pub dir: &'static str,
    /// File stem of the evidence (`r1`, `r1_replay`, ...).
    pub label: &'static str,
    /// R1 must show a completed ordinary/deadline Return (Stage C criterion 1); in R2 zero
    /// episodes is reported and is not a failure.
    pub require_exposure: bool,
    /// Mixed field: car `i` is spec `i mod 4` with its own racing line (ADR-0010).
    pub mixed: bool,
    /// Phase 6A consumables (`World::set_consumables`). `None` is the unchanged pre-6A run:
    /// no observer, no criterion 5.
    pub consumables: Option<sim_core::ConsumablesConfig>,
    /// Phase 6B: pit lane, stops and DNF (`docs/phase-6b-pits.md`). Needs consumables. Adds
    /// criteria 6 and 7.
    pub pits: bool,
    /// Phase 6C: which cars have a strategist.
    pub strategy: crate::phase6b::StrategyArm,
}

#[derive(Clone, Debug)]
pub struct Criterion {
    pub number: u32,
    pub name: &'static str,
    pub pass: bool,
    pub detail: String,
}

pub struct RunResult {
    pub digest: u64,
    pub ticks_run: u64,
    pub criteria: Vec<Criterion>,
    pub summary: String,
}

pub fn evidence_dir(dir: &str) -> PathBuf {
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

/// Car `a` holds car `b` as its latched engagement opponent in Pressure, Attack, Alongside or Abort:
/// an engagement pair. Contacts and close gaps within a pair are judged under the incident bands
/// (R.1a) and not under criteria 2 and 3 (GT Amendment 1).
fn pair_with(world: &World, a: usize, b: usize) -> bool {
    world
        .driver(VehicleId(a))
        .and_then(|d| d.engagement())
        .is_some_and(|bel| {
            bel.opponent as usize == b
                && matches!(
                    bel.phase,
                    sim_core::EngagementPhase::Pressure
                        | sim_core::EngagementPhase::Attack
                        | sim_core::EngagementPhase::Alongside
                        | sim_core::EngagementPhase::Abort
                )
        })
}

fn status_of(world: &World, i: usize) -> YieldStatus {
    world
        .driver(VehicleId(i))
        .map(|d| d.blue_flag_status().yielding)
        .unwrap_or_default()
}

/// The ground-truth lead of car `i`: the nearest car ahead in the same lane within range
/// (the `perception.rs` rule on current truth). Returns `(lead, centre arc gap)`.
fn find_lead(world: &World, i: usize) -> Option<(usize, f64)> {
    let track = world.track();
    let me = &world.vehicles()[i];
    let mut best: Option<(usize, f64)> = None;
    for (j, other) in world.vehicles().iter().enumerate() {
        if j == i {
            continue;
        }
        let d = track.signed_delta_s(me.coord.s, other.coord.s);
        let same_lane = (me.coord.t - other.coord.t).abs() < id::SAME_LANE_HALF_WIDTH_M;
        if d > 0.0 && d < id::FOLLOW_SEARCH_MAX_M && same_lane && best.is_none_or(|(_, g)| d < g) {
            best = Some((j, d));
        }
    }
    best
}

fn git_line(args: &[&str]) -> String {
    std::process::Command::new("git")
        .args(args)
        .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

pub fn attack_options_from_env() -> sim_core::AttackOptions {
    let mut options = attack_options_base_from_env();
    // Overtaking v3 G2: `PB2_OWNERSHIP = 1` turns the ownership dive on (exploration and G2-4 only).
    options.ownership = std::env::var("PB2_OWNERSHIP").as_deref() == Ok("1");
    options
}

fn attack_options_base_from_env() -> sim_core::AttackOptions {
    if let Ok(components) = std::env::var("PB2_ATTACK_COMPONENTS") {
        let mut options = sim_core::AttackOptions::default();
        for component in components.split(',').filter(|part| !part.is_empty()) {
            match component {
                "commit" => options.commit = true,
                "slow_allowance" => options.slow_allowance = true,
                "gap_floor_at_lead" => options.gap_floor_at_lead = true,
                "live_abort" => options.live_abort = true,
                "tow_close" => options.tow_close = true,
                "mirror_rule" => options.mirror_rule = true,
                _ => panic!("unknown PB2_ATTACK_COMPONENTS entry {component}"),
            }
        }
        return options;
    }
    // Overtaking v2 study: `PB2_ATTACK = 1` turns the attack commits on (exploration only).
    if std::env::var("PB2_ATTACK").as_deref() == Ok("1") {
        return sim_core::AttackOptions::coupled(true);
    }
    sim_core::AttackOptions::default()
}

pub fn run(opts: &RunOptions) -> RunResult {
    // `PB2_TICKS` (smoke runs of the launchers only, docs/sim-speedup.md section 14): caps the
    // race length. Unset in every acceptance; then `opts` is used as given.
    let capped;
    let opts = match std::env::var("PB2_TICKS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
    {
        Some(t) if t < opts.ticks => {
            capped = RunOptions {
                ticks: t,
                ..opts.clone()
            };
            &capped
        }
        _ => opts,
    };
    let started_at = std::time::Instant::now();
    let dir = evidence_dir(opts.dir);
    let mut log = std::io::BufWriter::new(
        std::fs::File::create(dir.join(format!("{}.log", opts.label))).expect("log file"),
    );

    // Overtaking v3 step 1: `PB2_BOP = 1` makes a mixed field the BoP set (exploration only).
    let bop = opts.mixed && std::env::var("PB2_BOP").as_deref() == Ok("1");
    let foundation = std::env::var("PB2_FOUNDATION").as_deref() == Ok("1");
    // Disable only the baked lines to isolate the effect of S3 on the same seed.
    let optimal_lines = foundation && std::env::var("PB2_NO_OPT_LINES").as_deref() != Ok("1");
    assert!(
        !(optimal_lines && bop),
        "the experimental BoP specs have no baked S3 lines"
    );
    let mut world = if opts.mixed {
        let track = load_track(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/tracks/aoyama_ring.track.json"),
        )
        .expect("Aoyama loads");
        let mut w = World::new(track);
        if foundation {
            w.enable_overtaking_foundation();
            w.set_optimal_lines_enabled(optimal_lines);
        }
        if bop {
            let specs: Vec<VehicleParams> = (0..sim_core::variants::BOP_COUNT)
                .map(sim_core::variants::bop_params)
                .collect();
            w.attach_field_racing_lines(&specs, RacingLine::DEFAULT_STEP_M);
        } else {
            w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
        }
        w
    } else {
        world_with_line(foundation, optimal_lines)
    };
    // docs/sim-speedup.md section 9: `SIM_THREADS = n` runs the per-car phases on n threads
    // (speed only; the digest is the same bits).
    let mut step_pool = std::env::var("SIM_THREADS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 1)
        .map(|n| std::sync::Arc::new(sim_core::pool::StepPool::new(n)));
    // `SIM_THREADS_AUTO = "cores,dir"`: every 600 ticks the pool is resized to
    // cores / (entries in dir), between 1 and 8 (the launcher keeps one entry per running race).
    let auto_threads: Option<(usize, PathBuf)> =
        std::env::var("SIM_THREADS_AUTO").ok().and_then(|v| {
            let (c, d) = v.split_once(',')?;
            Some((c.trim().parse().ok()?, PathBuf::from(d.trim())))
        });
    let mut cur_threads = step_pool.as_ref().map_or(1, |p| p.threads());
    world.set_step_pool(step_pool.clone());
    let attack_options = attack_options_from_env();
    world.set_attack_options(attack_options);
    // Overtaking v3 A1 (exploration only): `PB2_TYRESKILL = 1` / `PB2_AVOIDGAP = 1` turn the
    // tyre skill / the braking-only avoidance gap on.
    if std::env::var("PB2_TYRESKILL").as_deref() == Ok("1") {
        world.set_tyre_skill_enabled(true);
    }
    if std::env::var("PB2_AVOIDGAP").as_deref() == Ok("1") {
        world.set_gap_law_braking_avoidance_enabled(true);
    }
    // Overtaking v3 A1: `PB2_NOTYRESKILL = 1` turns the tyre skill off (comparison only).
    if std::env::var("PB2_NOTYRESKILL").as_deref() == Ok("1") {
        world.set_tyre_skill_enabled(false);
    }
    // Overtaking v3 A2 (exploration only): `PB2_CMISTAKE = 1` turns the corner mistakes on.
    if std::env::var("PB2_CMISTAKE").as_deref() == Ok("1") {
        world.set_corner_mistakes_enabled(true);
    }
    // Contract M1 (exploration): `PB2_MISTAKE_PSIZE = k` grows a pressed driver's mistakes.
    if let Ok(k) = std::env::var("PB2_MISTAKE_PSIZE") {
        world.set_mistake_press_size(k.parse().expect("PB2_MISTAKE_PSIZE is a number"));
    }
    // Contract M2 (exploration): `PB2_M2 = 1`, a slow car ahead is not a breakdown.
    if std::env::var("PB2_M2").as_deref() == Ok("1") {
        world.set_mistake_not_breakdown(true);
    }
    // Contract M3b (exploration): `PB2_M3B = 1|2`, the loss detector / the pull-out on it.
    if let Ok(m) = std::env::var("PB2_M3B") {
        world.set_loss_mode(m.parse().expect("PB2_M3B is 0, 1 or 2"));
    }
    // Late-brake contract LB1 (exploration): `PB2_LB = 1`, the hot-entry late braking.
    if let Ok(m) = std::env::var("PB2_LB") {
        world.set_late_brake_mode(m.parse().expect("PB2_LB is 0 or 1"));
    }
    // Contract HW1: `PB2_HW = 1`, the hot entry runs wide and the follower reads it.
    if std::env::var("PB2_HW").is_ok_and(|v| v == "1") {
        world.set_hot_wide(true);
    }
    // Contract PL1: `PB2_PLG = 1`, a flat-out kink counts as power-limited.
    if std::env::var("PB2_PLG").is_ok_and(|v| v == "1") {
        world.set_power_limited_by_grip(true);
    }
    // Contract WT1: `PB2_WT = 1`, the wake is measured from the lead's path.
    if std::env::var("PB2_WT").is_ok_and(|v| v == "1") {
        world.set_wake_trail(true);
    }
    // Contract AA1: `PB2_AAF = 1`, an aborting attacker entirely ahead is not capped.
    if std::env::var("PB2_AAF").is_ok_and(|v| v == "1") {
        world.set_abort_ahead_free(true);
    }
    // Contract AO1: `PB2_AO = 1`, plain attack commits run the ownership logic.
    if std::env::var("PB2_AO").is_ok_and(|v| v == "1") {
        world.set_attack_ownership(true);
    }
    // Contract AA2: `PB2_AAF2 = 1`, an aborting attacker with its nose ahead is not capped.
    if std::env::var("PB2_AAF2").is_ok_and(|v| v == "1") {
        world.set_abort_nose_ahead_free(true);
    }
    // Contract MM1: `PB2_MM = 1`, the attacker's meet needs a margin inside `reach`.
    if std::env::var("PB2_MM").is_ok_and(|v| v == "1") {
        world.set_meet_margin(true);
    }
    // Contract MJ1: `PB2_MJ = 1`, a jumped meet does not give up a Go.
    if std::env::var("PB2_MJ").is_ok_and(|v| v == "1") {
        world.set_meet_jump_guard(true);
    }
    // Contract DI1-B: `PB2_DI = 1`, a dive Go takes the inside line at the window entry.
    if std::env::var("PB2_DI").is_ok_and(|v| v == "1") {
        world.set_dive_inside_hold(true);
    }
    // Overtaking v3 F1 (exploration only): `PB2_FLATOUT = 1` turns flat-out straights on.
    if std::env::var("PB2_FLATOUT").as_deref() == Ok("1") {
        world.set_flat_out_straights_enabled(true);
    }
    // Overtaking v3 S4 (F1b): `PB2_PITRETURN = 1` turns the checked pit-exit return on.
    if std::env::var("PB2_PITRETURN").as_deref() == Ok("1") {
        world.set_pit_return_check_enabled(true);
    }
    // Safety bound contract C-d1/C-d2 (APP1 M2 comparison): `FOLLOW_GAP_DR = 1` / `FOLLOW_GAP_GEOM = 1`,
    // the same names and the same place as `sim_session::Pb2Config::apply`.
    {
        let dr = std::env::var("FOLLOW_GAP_DR").as_deref() == Ok("1");
        let geom = std::env::var("FOLLOW_GAP_GEOM").as_deref() == Ok("1");
        if dr || geom {
            world.set_follow_gap_fix(dr, geom);
        }
    }
    // Overtaking v3 step 1 (exploration only): `PB2_PHOLD = 1` turns the Pressure hold on
    // (docs/overtaking-v3-step1.md section 5).
    if std::env::var("PB2_PHOLD").as_deref() == Ok("1") {
        world.set_pressure_hold_enabled(true);
    }
    // Overtaking v3 step 2 (exploration only): `PB2_WAKE_DRAG = x` sets the wake's maximum drag
    // reduction (default 0.15).
    if let Some(x) = std::env::var("PB2_WAKE_DRAG")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
    {
        world.set_wake_drag_reduction(x);
    }
    // Overtaking v3 step 1 (diagnosis only): `PB2_NOWAKE = 1` turns the aero wake off.
    if std::env::var("PB2_NOWAKE").as_deref() == Ok("1") {
        world.set_aero_wake_enabled(false);
    }
    // Phase 6A: before any spawn; `None` leaves the World untouched.
    world.set_consumables(opts.consumables);
    if opts.pits {
        let specs: Vec<VehicleParams> = if bop {
            (0..sim_core::variants::BOP_COUNT)
                .map(sim_core::variants::bop_params)
                .collect()
        } else if opts.mixed {
            (0..sim_core::variants::VARIANT_COUNT)
                .map(sim_core::variants::variant_params)
                .collect()
        } else {
            vec![params()]
        };
        world.enable_pit_lane(crate::phase6b::pit_def(), &specs);
    }
    let mut watch: Option<ConsumableWatch> = opts
        .consumables
        .as_ref()
        .map(|c| ConsumableWatch::new(c, N));
    let mut diag6a: Option<Diag6a> = Diag6a::from_env(N);
    let mut diag_d3: Option<Diag6aD3> = Diag6aD3::from_env(N);
    let mut rejoin_iso = RejoinIso::from_env();
    let mut rejoin_d1: Option<RejoinD1> = RejoinD1::from_env();
    let mut rejoin_watch = RejoinWatch::new(N);
    let mut flag_log: Vec<(u64, usize)> = Vec::new();
    let coords = build_real_grid(&world, N);
    let models = id::abilities();
    // Overtaking v3 step 1 (read-only): `PB2_ABIL = 1` prints each car's abilities and stops.
    if std::env::var("PB2_ABIL").as_deref() == Ok("1") {
        for (i, m) in models.iter().enumerate() {
            eprintln!(
                "ABIL {i} pace {:.3} braking {:.3} cornering {:.3} aggression {:.3} tyre {:.3} consistency {:.3}",
                m.pace, m.braking_skill, m.cornering_skill, m.aggression, m.tyre_management, m.consistency
            );
        }
        std::process::exit(0);
    }
    if opts.mixed {
        let race = Rng::from_seed(opts.seed);
        for (i, coord) in coords.iter().enumerate() {
            let vid = VehicleId(i);
            let rng = sim_core::rng::driver_rng(&race, vid);
            let got = world
                .spawn_with_driver(
                    if bop {
                        sim_core::variants::bop_field_params(i)
                    } else {
                        sim_core::variants::mixed_field_params(i)
                    },
                    coord.s,
                    coord.t,
                    models[i],
                    rng,
                )
                .unwrap();
            assert_eq!(got, vid);
        }
    } else {
        spawn_grid_varied(&mut world, &coords, opts.seed, &models);
    }
    // Overtaking v3 G2 Amendment 2: every car has its baked dive limits (a hash mismatch is an error).
    assert!(
        world.dive_limit_errors().is_empty(),
        "{:?}",
        world.dive_limit_errors()
    );
    let reaction_times: Vec<f64> = models.iter().map(|m| m.reaction_time).collect();
    let mut rc = RaceControl::new(&reaction_times, race_config());
    rc.try_transition(RaceState::Gridded).unwrap();
    rc.try_transition(RaceState::Countdown).unwrap();
    let mut wiring = StageCWiring::new(&world).expect("authority config valid");
    let mut pit_wiring = opts.pits.then(|| {
        crate::phase6b::PitWiring::new(
            &world,
            crate::phase6b::pit_def(),
            crate::phase6b::race_rules(),
            {
                let mut plan = sim_race::PitPlan::for_field(
                    &Rng::from_seed(opts.seed).derive("pits"),
                    N,
                    crate::phase6b::RACE_STOP_LAPS,
                );
                for i in (0..N).filter(|&i| opts.strategy.has(i)) {
                    plan.stop_lap[i] = u32::MAX;
                }
                plan
            },
        )
    });
    let mut strategy_wiring = (opts.pits && opts.strategy != crate::phase6b::StrategyArm::None)
        .then(|| {
            let rules = crate::phase6b::race_rules();
            let active: Vec<bool> = (0..N).map(|i| opts.strategy.has(i)).collect();
            crate::phase6b::StrategyWiring::new(
                sim_race::StrategyAi::new(
                    sim_race::StrategyConfig::race_default(),
                    rules,
                    rules.call_s / world.track().length(),
                    &Rng::from_seed(opts.seed).derive("strategy"),
                    &active,
                ),
                N,
            )
        });
    let mut rank_pre: Option<Vec<usize>> = None;
    let mut rank_post: Option<Vec<usize>> = None;
    let mut dnf_log: Vec<(u64, usize)> = Vec::new();
    let mut overlay_run = vec![0u32; N];
    let mut overlay_misuse: Vec<(u64, usize)> = Vec::new();
    // Stage C (the user's decision 2026-11-22: "事故として進めて"): an uncalled car on the lane
    // while its off-track rejoin is active (a spin across the pit surface) is an incident, listed
    // and judged by the real rates, not lane misuse.
    let mut overlay_rejoin: Vec<(u64, usize)> = Vec::new();
    // Procedure contract 10.5: forbidden events and pit contact.
    let mut f2_run = vec![0u32; N];
    let mut f2_events: Vec<(u64, usize, f64, f64)> = Vec::new();
    let mut pit_contacts: Vec<(u64, usize, usize, f64, f64, f64)> = Vec::new();
    let mut f6_events = 0u32;
    let mut pair_last: std::collections::HashMap<(usize, usize), u64> =
        std::collections::HashMap::new();
    let mut pit_stuck: Vec<(u64, usize)> = Vec::new();
    let mut lap_marks: Vec<Vec<u64>> = vec![Vec::new(); N];
    let mut lap_last = vec![0u32; N];
    let mut lane_dev_far = 0.0f64;
    let length = world.track().length();
    let half_len: Vec<f64> = world
        .vehicles()
        .iter()
        .map(|e| e.vehicle.params().dimensions.length * 0.5)
        .collect();

    let mut stats = Stats::default();
    let mut windows: Vec<Window> = Vec::new();
    let mut last_episode: [Option<u64>; N] = [None; N];
    let mut prev_counters: [YieldCounters; N] = [YieldCounters::default(); N];
    let mut prev_recovered = vec![0u64; N];
    let mut mon_in = Monitors::default();
    let mut mon_out = Monitors::default();
    let mut integ = Integrity {
        split_1a_1b: opts.consumables.is_some(),
        ..Integrity::default()
    };
    let mut last_contact_tick = vec![u64::MAX; N * N];
    // Criterion 2 attribution (read-only): `PB2_C2_TRACE = 1` prints each new rear-end run outside
    // the excluded windows with both cars' speeds, accelerations, phases and decisions.
    let c2_trace = std::env::var("PB2_C2_TRACE").as_deref() == Ok("1");
    let mut c2_prev_v = vec![f64::NAN; N];
    let mut contacts = ContactStats::default();
    let mut hash = FNV_OFFSET;
    // docs/sim-speedup.md section 9: with a step pool the digest texts are hashed on their own
    // thread (not with PB2_HASH_EVERY, which reads the running hash).
    let mut piped = ((step_pool.is_some() || auto_threads.is_some())
        && std::env::var("PB2_HASH_EVERY").is_err())
    .then(|| crate::blue_flag_b2::baseline::PipedFnv::new(FNV_OFFSET));
    let mut ticks_run = 0u64;
    let mut green_tick: Option<u64> = None;

    let mut trackers: Vec<FollowTracker> = (0..N).map(FollowTracker::new).collect();
    let mut agg = Aggregates::default();
    let mut lock = LockStats {
        per_car: vec![0; N],
        ..LockStats::default()
    };
    let mut locked = [[false; 4]; N];
    let mut passes = PassStats::default();
    let mut detector = PassDetector::new(N, 50.0, 3.0);
    // --- PB-2 extras (observation only) ---
    let mut pr_samples = 0u64;
    let mut pr_min = f64::INFINITY;
    let mut pr_min_info = String::new();
    let mut pr_min_same = f64::INFINITY;
    let mut pr_below_2 = 0u64;
    let mut pr_below_1 = 0u64;
    let mut pr_below_1_info: Vec<String> = Vec::new();
    let mut dl_slow = vec![0u64; N];
    let mut dl_events = 0u64;
    let mut dl_slowest = (f64::INFINITY, 0usize, 0.0f64);
    let mut anomalous_car_ticks = 0u64;
    let mut pair_ticks = 0u64;
    let mut latched_reason_ticks = [0u64; 4];
    let mut att_contact_ticks = [0u64; 4];
    let mut att_contact_runs = [0u64; 4];
    let mut att_contact_eps: std::collections::BTreeSet<(usize, u32)> = Default::default();
    let mut att_contact_log: Vec<String> = Vec::new();
    // Overtaking v2 6.17 step 1: the attack ledger (`PB2_LEDGER=1`; harness only, reads the world).
    let ledger_on = std::env::var("PB2_LEDGER").as_deref() == Ok("1");
    let mut ledger_hist: std::collections::VecDeque<Vec<f64>> = Default::default();
    let mut ledger_prev: Vec<(u32, u32, u32, u32)> = vec![(0, 0, 0, 0); N];
    let mut ledger_open: Vec<Option<LedgerEp>> = vec![None; N];
    let mut ledger_rows: Vec<String> = Vec::new();
    let mut phase_ticks = std::collections::BTreeMap::<String, u64>::new();
    // A+B+R race metrics (Amendment R / R.1a): incidents, stranded cars, overtakes.
    let mut incident_tracker = IncidentTracker::new(N);
    let mut pair_close_run = [0u64; N];
    let mut pair_close_episodes = 0u64;
    let mut pair_close_ticks = 0u64;
    let mut pair_min_centre = f64::INFINITY;
    let mut overtake_detector = OvertakeDetector::new(N);

    writeln!(
        log,
        "TASK-4-9 {} seed {:#x} ticks {} cars {} abilities sha256 {} registered on head {} head {} \
         uncommitted {:?}",
        opts.label,
        opts.seed,
        opts.ticks,
        N,
        id::abilities_sha256(),
        id::REGISTERED_ON_HEAD,
        git_line(&["rev-parse", "HEAD"]),
        git_line(&["status", "--porcelain", "--", "crates", "assets", "Cargo.lock"])
    )
    .unwrap();

    let mut phase_prev: Vec<Option<(sim_core::EngagementPhase, u32)>> = Vec::new();
    let mut exit_watch: Vec<Option<(u64, u32, u32)>> = Vec::new();
    // `PB2_AVOIDLOG = 1` (read-only): episodes where the braking-only avoidance gap speed is
    // below the car's other targets (it binds, or would bind with the switch off).
    let avoid_log = std::env::var("PB2_AVOIDLOG").as_deref() == Ok("1");
    let mut avoid_ep: Vec<Option<(u64, f64)>> = Vec::new();
    let trace: Option<(u64, u64, u64)> = std::env::var("PB2_FIELD_TRACE").ok().map(|v| {
        let p: Vec<u64> = v.split(',').map(|x| x.parse().unwrap()).collect();
        (p[0], p[1], p[2])
    });
    // Read-only; write changes immediately and a sample each second while a pair is near.
    let overtake_trace = std::env::var("PB2_OVERTAKE_TRACE").as_deref() == Ok("1");
    // Attack funnel trace (test-only): `PB2_ATK_TRACE = 1` prints each engagement event.
    let atk_trace = std::env::var("PB2_ATK_TRACE").as_deref() == Ok("1");
    let mut atk_prev: Vec<&'static str> = vec!["-"; N];
    let mut atk_dive_prev: Vec<u32> = vec![0; N];
    let own_trace = std::env::var("PB2_OWN_TRACE").as_deref() == Ok("1");
    let mut own_prev: Vec<bool> = vec![false; N];
    let mut overtake_previous = [None; N];
    if overtake_trace {
        println!("OVERTAKE_CONFIG seed {} foundation {foundation} optimal_lines {optimal_lines} attack {attack_options:?}", opts.seed);
        println!("OVERTAKE_FIELDS tick ego nearest opponent lap s ds dv speed vfree vgap vsafe safe_car phase decision setup return t dt target conflict_remaining mirror_seen own dive_meet dive_apex normal_meet normal_apex");
    }
    let refuse_on = std::env::var("PB2_REFUSE_MAP").is_ok();
    let mut refuse_prev = [[0u32; 14]; N];
    let mut refuse_map = std::collections::BTreeMap::<usize, [u64; 15]>::new();
    let bind_trace: Option<(u64, u64, u64)> = std::env::var("PB2_BIND_TRACE").ok().map(|v| {
        let p: Vec<u64> = v.split(',').map(|x| x.parse().unwrap()).collect();
        (p[0], p[1], p[2])
    });
    let hash_every: Option<u64> = std::env::var("PB2_HASH_EVERY")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|&n| n > 0);
    // The read-only tick-loop diagnostics' switches, read once before the loop (audit A3-3c-07).
    let csv_u64 =
        |spec: String| -> Vec<u64> { spec.split(',').map(|x| x.parse().unwrap()).collect() };
    let bind_all = std::env::var("PB2_BIND_ALL").is_ok();
    let diag_6b: Option<Vec<u64>> = std::env::var("PB2_6B_DIAG").ok().map(csv_u64);
    let phase_log = std::env::var("PB2_PHASELOG").as_deref() == Ok("1");
    let pair_spec: Option<Vec<u64>> = std::env::var("PB2_PAIR").ok().map(csv_u64);
    let gap_log = std::env::var("PB2_GAPLOG").as_deref() == Ok("1");
    let trace_cars: Option<Vec<u64>> = std::env::var("PB2_TRACE").ok().map(csv_u64);
    for _ in 0..opts.ticks {
        let tick = world.sim_tick();
        if let Some((cores, dir)) = auto_threads.as_ref() {
            if tick % 600 == 0 {
                let running = std::fs::read_dir(dir).map_or(1, |d| d.count()).max(1);
                let want = (cores / running).clamp(1, 8);
                if want != cur_threads {
                    step_pool = (want > 1)
                        .then(|| std::sync::Arc::new(sim_core::pool::StepPool::new(want)));
                    world.set_step_pool(step_pool.clone());
                    cur_threads = want;
                }
            }
        }
        // Race control, authority, delivery (production orchestration).
        let snapshots: Vec<CarSnapshot> = world
            .vehicles()
            .iter()
            .map(|e| CarSnapshot {
                laps: e.laps_completed,
                s: e.coord.s,
            })
            .collect();
        let retired_before: Vec<bool> = (0..N).map(|i| rc.is_retired(i)).collect();
        rc.update(tick, &snapshots);
        // Retirements by race control's own rule (the stall rule), logged with their tick
        // (6C Open 6; read-only).
        for i in (0..N).filter(|&i| !retired_before[i] && rc.is_retired(i)) {
            writeln!(
                log,
                "tick {tick}: car {i} retired by race control (stall), s {:.1}",
                snapshots[i].s
            )
            .unwrap();
        }
        if atk_trace && rc.state() == RaceState::Green {
            for i in 0..N {
                let Some(d) = world.driver(VehicleId(i)) else {
                    continue;
                };
                let st = d.engagement_status();
                let dec = st.decision;
                if dec != atk_prev[i]
                    && matches!(
                        dec,
                        "attack_committed"
                            | "setup_committed"
                            | "loss_committed"
                            | "alongside_entered"
                            | "pass_completed"
                            | "abort_anomalous"
                            | "abort_ownership"
                            | "abort_turn_in"
                            | "abort_conflict"
                            | "abort_returned"
                            | "abort_wait_return"
                    )
                {
                    let ego = &world.vehicles()[i];
                    let (gap, dv) = st.decision_opponent.map_or((f64::NAN, f64::NAN), |j| {
                        let o = &world.vehicles()[j as usize];
                        (
                            world.track().signed_delta_s(ego.coord.s, o.coord.s),
                            ego.vehicle.state().forward_speed() - o.vehicle.state().forward_speed(),
                        )
                    });
                    // Commit classification (read-only): the per-driver dive counter moves on a
                    // dive-window commit; the set-up decision is the last set-up evaluation.
                    let dive_n = st.counters.dive_entries;
                    let dive = dive_n != atk_dive_prev[i];
                    atk_dive_prev[i] = dive_n;
                    println!("ATK {tick} car {i} {dec} opp {:?} ds {gap:.1} dv {dv:+.2} s {:.0} v {:.1} kind {:?} dive {} setup {} own {} xrem {:.1} tgt {:.2}", st.decision_opponent, ego.coord.s, ego.vehicle.state().forward_speed(), st.attack_kind, u8::from(dive), st.setup_decision, st.own_phase.map_or("-", |p| p.label()), st.conflict_remaining_m.unwrap_or(f64::NAN), st.target_offset.unwrap_or(f64::NAN));
                }
                atk_prev[i] = dec;
            }
        }
        // Read-only Go -> give-up trace (AO1 audit design review): `PB2_OWN_TRACE = 1` prints every
        // tick of a Go (and the tick it is given up) with the held predictions.
        if own_trace && rc.state() == RaceState::Green {
            for i in 0..N {
                let Some(d) = world.driver(VehicleId(i)) else {
                    continue;
                };
                let st = d.engagement_status();
                let ph = st.own_phase.map_or("-", |p| p.label());
                let going = ph.starts_with("go");
                if going || (ph == "gave_up" && own_prev[i]) {
                    let ego = &world.vehicles()[i];
                    let (gap, dv) = st.decision_opponent.map_or((f64::NAN, f64::NAN), |j| {
                        let o = &world.vehicles()[j as usize];
                        (
                            world.track().signed_delta_s(ego.coord.s, o.coord.s),
                            ego.vehicle.state().forward_speed() - o.vehicle.state().forward_speed(),
                        )
                    });
                    let f = |o: Option<sim_driver::Ownership>| {
                        o.map_or("nan nan nan".to_string(), |o| format!("{:.2} {:.2} {:.2}{} [{} {} {} {:.2} {:.2} {:.1} {:.1} {:.2} {:.2} {}]", o.m_meet, o.m_apex, o.sigma, if o.entry_in_path { "/E" } else { "" }, o.dbg.k_entry, o.dbg.k_meet, o.dbg.k_apex, o.dbg.sep, o.dbg.reach, o.dbg.x_ego, o.dbg.x_opp, o.dbg.t_e, o.dbg.t_o, u8::from(o.dbg.clamped)))
                    };
                    let (n, dv_, fu, age) = st.ownership.map_or(
                        (
                            "nan nan nan".to_string(),
                            "nan nan nan".to_string(),
                            "nan nan nan".to_string(),
                            u64::MAX,
                        ),
                        |t| {
                            (
                                f(t.normal),
                                f(t.dive),
                                f(t.full),
                                tick.saturating_sub(t.tick),
                            )
                        },
                    );
                    // Both relative to the ego's racing line (the line the prediction uses).
                    let line = world.racing_line_of_spec(&ego.vehicle.params().name);
                    let lt = |x: f64| line.map_or(f64::NAN, |l| l.trajectory().t_at(x));
                    let (t_o, t_o_line) = st.decision_opponent.map_or((f64::NAN, f64::NAN), |j| {
                        let o = &world.vehicles()[j as usize];
                        (o.coord.t, o.coord.t - lt(o.coord.s))
                    });
                    println!("OWNT {tick} car {i} opp {:?} {ph} ds {gap:.2} dv {dv:+.2} s {:.0} normal {n} dive {dv_} full {fu} age {age} dec {} t_e {:.2} t_e_line {:.2} t_o {t_o:.2} t_o_line {t_o_line:.2} tgt {:.2} sx {:.3} so {:.3} v {:.3} thr {:.2} brk {:.2} lim {} vlim {:.2} vfree {:.2} x1n {:.3} x1d {:.3}", st.decision_opponent, ego.coord.s, st.decision, ego.coord.t, ego.coord.t - lt(ego.coord.s), st.target_offset.unwrap_or(f64::NAN), ego.coord.s, st.decision_opponent.map_or(f64::NAN, |j| world.vehicles()[j as usize].coord.s), ego.vehicle.state().forward_speed(), d.last_input().throttle, d.last_input().brake, d.limiter_debug().0, d.limiter_debug().1, d.limiter_debug().2, st.ownership.and_then(|t| t.normal).map_or(f64::NAN, |o| o.dbg.x1), st.ownership.and_then(|t| t.dive).map_or(f64::NAN, |o| o.dbg.x1));
                }
                own_prev[i] = going;
            }
        }
        // Read-only trace for diagnosis: PB2_FIELD_TRACE = "from,to,every".
        if let Some((from, to, every)) = trace {
            if tick >= from && tick <= to && (tick - from) % every == 0 {
                let mut row = format!("TRACE {tick}");
                for (i, e) in world.vehicles().iter().enumerate() {
                    row += &format!(
                        " {i}:{:.0},{:.1},{:.1},{}",
                        e.coord.s,
                        e.coord.t,
                        e.vehicle.state().forward_speed(),
                        e.laps_completed
                    );
                }
                println!("{row}");
            }
        }
        if overtake_trace && rc.state() == RaceState::Green {
            let cars = world.vehicles();
            for (i, ego) in cars.iter().enumerate() {
                let Some(driver) = world.driver(VehicleId(i)) else {
                    continue;
                };
                let status = driver.engagement_status();
                let speed = ego.vehicle.state().forward_speed();
                let nearest = cars
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i && !rc.is_retired(*j))
                    .map(|(j, car)| (j, world.track().signed_delta_s(ego.coord.s, car.coord.s)))
                    .filter(|&(_, ds)| ds > 0.0 && ds <= speed.max(20.0))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(j, _)| j);
                let opponent = status.decision_opponent.map(|j| j as usize);
                let phase = status.belief.map(|b| b.phase);
                let key = (
                    nearest,
                    opponent,
                    phase,
                    status.decision,
                    status.setup_decision,
                    status.return_decision,
                    status.mirror_seen,
                    status.own_phase.map(|p| p.label()),
                );
                let old = overtake_previous[i].replace(key);
                let in_attack = phase.is_some_and(|phase| phase.in_attack());
                let was_in_attack =
                    old.is_some_and(|old| old.2.is_some_and(|phase| phase.in_attack()));
                let in_release = status.decision.starts_with("release_");
                let was_in_release = old.is_some_and(|old| old.3.starts_with("release_"));
                if tick % 60 != 0
                    && nearest.is_none()
                    && !in_attack
                    && !was_in_attack
                    && !in_release
                    && !was_in_release
                    && old.is_none_or(|old| old.0.is_none())
                {
                    continue;
                }
                if old == Some(key) && tick % 60 != 0 {
                    continue;
                }
                let (ds, dv, dt) = opponent.or(nearest).and_then(|j| cars.get(j)).map_or(
                    (f64::NAN, f64::NAN, f64::NAN),
                    |car| {
                        (
                            world.track().signed_delta_s(ego.coord.s, car.coord.s),
                            speed - car.vehicle.state().forward_speed(),
                            ego.coord.t - car.coord.t,
                        )
                    },
                );
                let (vfree, vgap) = driver.gap_speeds();
                let (vsafe, safe_car) = driver.safe_bound();
                println!(
                    "OVERTAKE {tick} {i} {} {} {} {:.2} {ds:.2} {dv:.2} {speed:.2} {vfree:.2} {vgap:.2} {vsafe:.2} {} {phase:?} {} {} {} {:.2} {dt:.2} {:.2} {:.2} {} own {:.2} {:.2} {:.2} {:.2} ownphase {} go {} nogo {} giveup {} refused {} concede {} {} {}",
                    nearest.map_or(-1, |j| j as i64),
                    opponent.map_or(-1, |j| j as i64),
                    ego.laps_completed,
                    ego.coord.s,
                    safe_car.map_or(-1, i64::from),
                    status.decision,
                    status.setup_decision,
                    status.return_decision,
                    ego.coord.t,
                    status.target_offset.unwrap_or(f64::NAN),
                    status.conflict_remaining_m.unwrap_or(f64::NAN),
                    status.mirror_seen,
                    status.ownership.and_then(|o| o.dive).map_or(f64::NAN, |m| m.m_meet),
                    status.ownership.and_then(|o| o.dive).map_or(f64::NAN, |m| m.m_apex),
                    status.ownership.and_then(|o| o.normal).map_or(f64::NAN, |m| m.m_meet),
                    status.ownership.and_then(|o| o.normal).map_or(f64::NAN, |m| m.m_apex),
                    status.own_phase.map_or("-", |p| p.label()),
                    status.counters.ownership_go,
                    status.counters.ownership_no_go,
                    status.counters.ownership_give_up,
                    status.counters.ownership_refused,
                    u8::from(status.conceding),
                    status.counters.concede,
                    status.counters.no_concede,
                );
            }
        }
        // Read-only diagnosis (overtaking v3 step 7): commit evaluations by station.
        // PB2_REFUSE_MAP = 1.
        if refuse_on {
            for (i, e) in world.vehicles().iter().enumerate() {
                let Some(d) = world.driver(VehicleId(i)) else {
                    continue;
                };
                let c = d.engagement_status().counters;
                let now = [
                    c.refused_not_in_tow,
                    c.refused_no_advantage,
                    c.refused_window,
                    c.refused_not_two_wide,
                    c.refused_bailout_infeasible,
                    c.side_blocked_geometry,
                    c.side_blocked_traffic,
                    c.attack_entries,
                    c.setup_refusals[0],
                    c.setup_refusals[1],
                    c.setup_refusals[2],
                    c.setup_refusals[3],
                    c.setup_refusals[4],
                    c.setup_refusals[5],
                ];
                let bin = (e.coord.s / 50.0) as usize;
                let pressing = d
                    .engagement()
                    .is_some_and(|b| format!("{:?}", b.phase) == "Pressure");
                let row = refuse_map.entry(bin).or_insert([0u64; 15]);
                for k in 0..14 {
                    row[k] += u64::from(now[k].saturating_sub(refuse_prev[i][k]));
                }
                row[14] += u64::from(pressing);
                refuse_prev[i] = now;
            }
            if tick + 1 == opts.ticks as u64 {
                for (b, r) in &refuse_map {
                    println!("REFUSE s {} pressure_ticks {} tow {} adv {} window {} 2wide {} bail {} geom {} traffic {} attacks {} setup {:?}", b * 50, r[14], r[0], r[1], r[2], r[3], r[4], r[5], r[6], r[7], &r[8..14]);
                }
            }
        }
        // Read-only diagnosis (overtaking v3 step 7): what limits a close follower on the main
        // straight. PB2_BIND_TRACE = "from,to,every" [ticks].
        if let Some((from, to, every)) = bind_trace {
            if tick >= from && tick <= to && (tick - from) % every == 0 {
                let vs = world.vehicles();
                for (i, e) in vs.iter().enumerate() {
                    if !bind_all && !(250.0..=1010.0).contains(&e.coord.s) {
                        continue;
                    }
                    let Some(d) = world.driver(VehicleId(i)) else {
                        continue;
                    };
                    let ahead = vs
                        .iter()
                        .enumerate()
                        .filter(|&(j, o)| {
                            j != i && !rc.is_retired(j) && o.vehicle.state().forward_speed() > 20.0
                        })
                        .map(|(j, o)| (j, world.track().signed_delta_s(e.coord.s, o.coord.s)))
                        .filter(|&(_, ds)| ds > 0.0 && ds < 35.0)
                        .min_by(|a, b| a.1.total_cmp(&b.1));
                    let Some((j, ds)) = ahead else { continue };
                    let (o, inp) = (&vs[j], d.last_input());
                    let (vf, vg) = d.gap_speeds();
                    let (vs_, vs_car) = d.safe_bound();
                    println!(
                        "BIND {tick} {i} {j} s {:.0} g {:.2} dt {:.2} v {:.2} dv {:.2} thr {:.2} brk {:.2} vfree {vf:.2} vgap {vg:.2} vsafe {vs_:.2} car {} cd {:.3} mode {:?} phase {:?} lo {:.2}",
                        e.coord.s,
                        ds - e.vehicle.params().dimensions.length,
                        e.coord.t - o.coord.t,
                        e.vehicle.state().forward_speed(),
                        e.vehicle.state().forward_speed() - o.vehicle.state().forward_speed(),
                        inp.throttle,
                        inp.brake,
                        vs_car.map_or(-1, |c| c as i64),
                        world.aero_wake(VehicleId(i)).map_or(1.0, |w| w.cd_mult),
                        d.intent().mode,
                        d.engagement().map(|b| b.phase),
                        world.driver(VehicleId(j)).map_or(1.0, |l| l.last_input().throttle),
                    );
                }
            }
        }
        if green_tick.is_none() && rc.state() == RaceState::Green {
            green_tick = Some(tick);
            writeln!(log, "tick {tick}: green flag").unwrap();
        }
        // Phase 6B: Beached -> DNF on that tick, then the pit calls and releases.
        if let Some(p) = pit_wiring.as_mut() {
            for i in 0..N {
                if !rc.is_retired(i)
                    && world
                        .driver(VehicleId(i))
                        .is_some_and(|d| d.beached().is_some())
                {
                    rc.retire(i);
                    dnf_log.push((tick, i));
                    writeln!(log, "tick {tick}: car {i} Beached, recorded DNF").unwrap();
                }
            }
            let retired: Vec<bool> = (0..N).map(|i| rc.is_retired(i)).collect();
            if let Some(w) = strategy_wiring.as_mut() {
                w.update(&mut world, p, green_tick, &|i| retired[i]);
            }
            p.race_running = rc.state().race_runs();
            p.update(&mut world, green_tick, &|i| retired[i]);
            if green_tick.is_some_and(|g| tick == g + 1490 * 60) {
                rank_pre = Some(rank_order(&world));
            }
            if green_tick.is_some_and(|g| tick == g + 2220 * 60) {
                rank_post = Some(rank_order(&world));
            }
            for (i, what) in p.race_control(&mut world, &mut rc, tick) {
                writeln!(log, "tick {tick}: car {i} {what}").unwrap();
                if what == "retired" {
                    pit_stuck.push((tick, i));
                }
            }
        }
        let mut batch = wiring.signals(&world, &rc);
        // Phase 6B: no blue flag for or about a car on its pit stop (the wiring's job).
        if let Some(p) = pit_wiring.as_ref() {
            for i in 0..N {
                if p.holds_call(i) || batch[i].is_some_and(|f| p.holds_call(f.passer as usize)) {
                    batch[i] = None;
                }
            }
        }
        world.set_blue_flags(&batch).expect("valid authority batch");

        // Flags issued: the first tick on which the authority flags a car with a new episode.
        let mut active_episode: [Option<u64>; N] = [None; N];
        for (i, sig) in batch.iter().enumerate() {
            if let Some(sig) = sig {
                active_episode[i] = Some(sig.episode);
                if last_episode[i] != Some(sig.episode) {
                    last_episode[i] = Some(sig.episode);
                    stats.flags_issued += 1;
                    flag_log.push((tick, i));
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
                    windows.push(Window::new(
                        i,
                        sig.passer as usize,
                        sig.episode,
                        tick,
                        e.coord.s,
                        false,
                    ));
                }
            }
        }
        if wiring.errors.last().is_some_and(|(t, _)| *t == tick) {
            stats.authority_errors_cleared_ticks += 1;
        }

        let overrides: Vec<Option<ControlInput>> = (0..N)
            .map(|i| rc.is_held(i).then_some(STATIONARY_HOLD))
            .collect();
        let diag_tick = world.sim_tick();
        sim_core::prof::time(sim_core::prof::Slot::Harness0, || {
            world.step_sim_tick_with_overrides(&overrides)
        });
        ticks_run += 1;
        if let Some(d) = diag6a.as_mut() {
            // Observes the state after the step, labelled with the pre-step tick (the
            // integrity log's tick numbering).
            d.observe(&world, diag_tick);
        }
        if let Some(d) = diag_d3.as_mut() {
            d.observe(&world, diag_tick);
        }
        if let Some(d) = rejoin_iso.as_mut() {
            d.observe(&world, diag_tick);
        }
        if let Some(d) = rejoin_d1.as_mut() {
            d.observe(&world, diag_tick);
        }
        rejoin_watch.observe(&world, diag_tick);
        if let Some(p) = pit_wiring.as_ref() {
            for i in 0..N {
                let e = &world.vehicles()[i];
                if e.laps_completed != lap_last[i] {
                    lap_last[i] = e.laps_completed;
                    lap_marks[i].push(diag_tick);
                }
                let gone = world.is_withdrawn(VehicleId(i));
                let def = crate::phase6b::pit_def();
                let v = e.vehicle.state().forward_speed().abs();
                if !gone && v < 0.1 && e.coord.t < 17.5 && def.in_limit_zone(e.coord.s, length) {
                    f2_run[i] += 1;
                    if f2_run[i] == 3601 {
                        f2_events.push((diag_tick, i, e.coord.s, e.coord.t));
                    }
                } else {
                    f2_run[i] = 0;
                }
                if p.ctl.is_released(i) {
                    let (box_s, _) = p.ctl.box_of(i);
                    let d = world.track().signed_delta_s(e.coord.s, box_s);
                    if d < -45.0 && def.in_limit_zone(e.coord.s, length) {
                        lane_dev_far = lane_dev_far.max((e.coord.t - def.lane_t).abs());
                    }
                }
                for j in i + 1..N {
                    if !(p.holds_call(i) || p.holds_call(j))
                        || gone
                        || world.is_withdrawn(VehicleId(j))
                    {
                        continue;
                    }
                    let o = &world.vehicles()[j];
                    let pit_surface = |x: &sim_core::VehicleEntry| {
                        world.track().surface_at(x.coord) == sim_track::SurfaceKind::PitLane
                    };
                    if !(pit_surface(e) || pit_surface(o)) || !crate::phase6b::bodies_overlap(e, o)
                    {
                        continue;
                    }
                    let last = pair_last.insert((i, j), diag_tick);
                    if last.is_none_or(|l| diag_tick - l > 60) {
                        let closing =
                            (e.vehicle.state().velocity - o.vehicle.state().velocity).length();
                        pit_contacts.push((diag_tick, i, j, e.coord.s, e.coord.t, closing));
                        if closing >= 12.0 {
                            f6_events += 1;
                        }
                    }
                }
                if !p.holds_call(i)
                    && !gone
                    && world.track().surface_at(e.coord) == sim_track::SurfaceKind::PitLane
                {
                    overlay_run[i] += 1;
                    if overlay_run[i] == 121 {
                        let rejoining = world
                            .driver(VehicleId(i))
                            .is_some_and(|d| d.rejoin_status().0);
                        if rejoining {
                            overlay_rejoin.push((diag_tick, i));
                        } else {
                            overlay_misuse.push((diag_tick, i));
                        }
                    }
                } else {
                    overlay_run[i] = 0;
                }
            }
        }
        if let Some(w) = watch.as_mut() {
            w.observe(&world, ticks_run);
        }

        let statuses: Vec<YieldStatus> = (0..N).map(|i| status_of(&world, i)).collect();

        // Digest: the full trace of the fixtures plus the yielding status and the batch.
        sim_core::prof::time(sim_core::prof::Slot::Harness2, || {
            match piped.as_ref() {
                Some(piped) => {
                    // docs/sim-speedup.md section 9: the same texts, formatted on the pool (or
                    // in order without one) and hashed in order on the hasher thread.
                    let nv = world.vehicles().len();
                    let mut bufs = piped.buffers();
                    bufs.resize_with(nv + 1, String::new);
                    {
                        let (cars, rest) = bufs.split_at_mut(nv);
                        let text = |i: usize, b: &mut String| {
                            crate::blue_flag_b2::baseline::trace_text(&world, i, b)
                        };
                        match step_pool.as_deref() {
                            Some(pool) => pool.run_slots(cars, &text),
                            None => cars.iter_mut().enumerate().for_each(|(i, b)| text(i, b)),
                        }
                        rest[0].clear();
                        write!(rest[0], "{:?}|{:?}", batch, statuses).expect("String");
                    }
                    piped.push(bufs);
                }
                None => {
                    fold_trace(&world, &mut hash);
                    // docs/sim-speedup.md O2: the same bytes as `format!("{:?}|{:?}", batch, statuses)`.
                    write!(FnvSink(&mut hash), "{:?}|{:?}", batch, statuses).expect("FnvSink");
                }
            }
        });
        // docs/sim-speedup.md section 8: `PB2_HASH_EVERY = n` prints the running digest every
        // n ticks (read-only; for finding where two runs part).
        if let Some(every) = hash_every {
            if tick % every == 0 {
                println!("HASHAT {tick} {hash:#018x}");
            }
        }

        // Phase 6B procedure diagnostics D1-D3 (read-only; contract 10.1):
        // PB2_6B_DIAG = "t0,t1,range_m,car,car,..."
        if let Some(v) = diag_6b.as_ref() {
            if tick >= v[0] && tick <= v[1] {
                let l = world.track().length();
                for &c in &v[3..] {
                    let c = c as usize;
                    let e = &world.vehicles()[c];
                    let d = world.driver(VehicleId(c)).expect("driver");
                    let st = e.vehicle.state();
                    let u = d.last_input();
                    let (ps, sf, dh) = d.steer_state();
                    let g = d.gap_speeds();
                    // The white-line guard of the exit give-way, for the audit's finding 1.
                    let line_t = world
                        .racing_line_of_spec(&e.vehicle.params().name)
                        .map(|l| l.trajectory().t_at(e.coord.s));
                    eprintln!(
                        "G {tick} c{c} line_t {:?} width_left {:.2}",
                        line_t,
                        world.track().frame_at(e.coord.s).width_left
                    );
                    // The true heading error against the racing line (the perceived one is `he`):
                    // body yaw - track tangent yaw - the line's heading offset at s.
                    let psi_true = {
                        let s = world.track().wrap_s(e.coord.s);
                        let tan = world.track().frame_at(s).tangent;
                        let off = world
                            .racing_line_of_spec(&e.vehicle.params().name)
                            .map_or(0.0, |l| l.trajectory().heading_offset_at(s));
                        sim_math::wrap_angle(st.yaw() - (-tan.z).datan2(tan.x) - off)
                    };
                    eprintln!(
                        "D {tick} c{c} gw {:?} s {:.2} t {:.3} v {:.2} he {:.3} psi_true {:.3} st {:.4} sr {:.4} sf {:.4} dh {:.4} th {:.2} br {:.2} slipR {:.3} rej {:?} phase {:?} ctl {:?} mode {:?} gs ({:.1},{:.1}) gap {:?} av {:?}",
                        d.pit_give_way(), e.coord.s, e.coord.t, st.forward_speed(),
                        d.perceived().heading_error, psi_true,
                        u.steer, ps, sf, dh, u.throttle, u.brake,
                        st.wheels[sim_vehicle::WheelIndex::RearLeft as usize].slip_ratio,
                        d.rejoin_status(), d.pit_phase(),
                        pit_wiring.as_ref().map(|p| p.ctl.state(c)),
                        d.intent().mode, g.0, g.1, d.gap().map(|x| x.gap_s),
                        d.intent().avoidance.map(|a| a.lateral_target),
                    );
                    for o in 0..N {
                        if o == c {
                            continue;
                        }
                        let oe = &world.vehicles()[o];
                        let ds = (oe.coord.s - e.coord.s).rem_euclid(l);
                        let ds = if ds > 0.5 * l { ds - l } else { ds };
                        if ds.abs() <= v[2] as f64 {
                            let touching = crate::phase6b::bodies_overlap(e, oe);
                            eprintln!(
                                "  N {tick} c{c} o{o} ds {ds:.1} s {:.1} t {:.2} v {:.2} touch {touching} pit {:?} rel {:?} stint {:?} mode {:?}",
                                oe.coord.s, oe.coord.t, oe.vehicle.state().forward_speed(),
                                pit_wiring.as_ref().map(|p| p.ctl.state(o)),
                                pit_wiring.as_ref().and_then(|p| p.ctl.released_tick(o)),
                                world.dash(VehicleId(o)).map(|x| x.stint_laps),
                                world.driver(VehicleId(o)).unwrap().intent().mode,
                            );
                        }
                    }
                }
            }
        }
        // Overtaking v3 step 1 (read-only): `PB2_PHASELOG = 1` prints every change of a car's
        // engagement phase, with its mode, station and the centre distance to the opponent; and
        // the next 3 s of each Pressure exit: braking ticks while Following with `v_G < v_free`.
        if phase_log {
            for (c, e) in world.vehicles().iter().enumerate() {
                let d = world.driver(VehicleId(c)).expect("driver");
                let ph = d.engagement().map(|b| (b.phase, b.opponent));
                if phase_prev.len() <= c {
                    phase_prev.resize(c + 1, None);
                    exit_watch.resize(c + 1, None);
                }
                if ph.map(|p| p.0) != phase_prev[c].map(|p: (sim_core::EngagementPhase, u32)| p.0) {
                    let ds = ph.map(|(_, o)| {
                        track_for_trace(&world, e.coord.s, world.vehicles()[o as usize].coord.s)
                    });
                    eprintln!(
                        "PH {tick} c{c} {:?} -> {:?} mode {:?} s {:.0} v {:.1} ds {:?} avoid {} held {:?}",
                        phase_prev[c].map(|p| p.0), ph.map(|p| p.0), d.intent().mode, e.coord.s,
                        e.vehicle.state().forward_speed(), ds.map(|x| (x * 10.0).round() / 10.0),
                        d.intent().avoidance.is_some(), d.engagement_status().held_up_fraction,
                    );
                    if phase_prev[c].map(|p| p.0) == Some(sim_core::EngagementPhase::Pressure)
                        && ph.map(|p| p.0) == Some(sim_core::EngagementPhase::Assess)
                    {
                        exit_watch[c] = Some((tick, 0u32, 0u32));
                    }
                }
                phase_prev[c] = ph;
                if let Some((t0, bound, braking)) = exit_watch[c] {
                    let (vf, vg) = d.gap_speeds();
                    let b = d.intent().mode == sim_core::DriverMode::Following && vg < vf;
                    let nb = (
                        bound + u32::from(b),
                        braking + u32::from(b && d.last_input().brake > 0.05),
                    );
                    if tick >= t0 + 180 {
                        eprintln!("PX {t0} c{c} bound_ticks {} braking_ticks {}", nb.0, nb.1);
                        exit_watch[c] = None;
                    } else {
                        exit_watch[c] = Some((t0, nb.0, nb.1));
                    }
                }
            }
        }
        if avoid_log {
            let n = world.vehicles().len();
            avoid_ep.resize(n, None);
            for c in 0..n {
                let Some(d) = world.driver(VehicleId(c)) else {
                    continue;
                };
                let (vf, vg) = d.gap_speeds();
                let (vs, lead) = d.safe_bound();
                let other = vf.min(vg).min(vs);
                let bind = d.avoid_gap_speed().filter(|&a| a < other - 0.1);
                let v = world.vehicles()[c].vehicle.state().forward_speed();
                match (avoid_ep[c], bind) {
                    (None, Some(a)) => {
                        avoid_ep[c] = Some((tick, v));
                        eprintln!(
                            "AVOIDGAP start {tick} c{c} lead {lead:?} eng {:?} v {v:.2} target {a:.2} other {other:.2} s {:.1}",
                            d.engagement().map(|b| (b.phase, b.opponent)),
                            world.vehicles()[c].coord.s
                        );
                    }
                    (Some((t0, v0)), None) => {
                        avoid_ep[c] = None;
                        eprintln!(
                            "AVOIDGAP end {tick} c{c} dur {} dv {:.2}",
                            tick - t0,
                            v - v0
                        );
                    }
                    _ => {}
                }
            }
        }
        // Overtaking v3 step 1 (read-only): `PB2_PAIR = "a,b,t0,t1"` prints cars a and b every
        // 15 ticks between t0 and t1: station, speed, the free target's parts, grip, tyres.
        if let Some(v) = pair_spec.as_ref() {
            if tick >= v[2] && tick <= v[3] && tick % 15 == 0 {
                for &c in &v[..2] {
                    let c = c as usize;
                    let e = &world.vehicles()[c];
                    let d = world.driver(VehicleId(c)).expect("driver");
                    let st = e.vehicle.state();
                    let (gmin, tmean, wear) =
                        st.consumables.as_ref().map_or((1.0, 0.0, 0.0), |k| {
                            (
                                k.tyres.iter().map(|x| x.grip_factor).fold(1.0, f64::min),
                                k.tyres.iter().map(|x| x.temp_c).sum::<f64>() / 4.0,
                                k.tyres.iter().map(|x| x.wear).sum::<f64>() / 4.0,
                            )
                        });
                    eprintln!(
                        "PAIR {tick} c{c} lap {} s {:.1} v {:.2} parts {:?} conf {:.3} gmin {gmin:.4} temp {tmean:.1} wear {wear:.4} th {:.2} br {:.2} mode {:?} gplan {:?} feel {:.3} usage {:.3} vt {:.2}",
                        e.laps_completed, e.coord.s, st.forward_speed(),
                        d.free_parts().map(|x| (x * 100.0).round() / 100.0),
                        d.confidence(), d.last_input().throttle, d.last_input().brake, d.intent().mode,
                        d.perceived_grip(), d.grip_feel(),
                        st.wheels.iter().map(|w| w.grip_usage).fold(0.0, f64::max),
                        d.plan().v_target,
                    );
                }
            }
        }
        // Overtaking v3 step 1 evidence (read-only): `PB2_GAPLOG=1` prints, every 30 ticks after
        // tick 12000, each car in Pressure: its opponent, the bumper gap, the speeds and whether
        // the gap regulation binds (`v_G < v_free`).
        if gap_log && tick > 12000 && tick % 30 == 0 {
            for (c, e) in world.vehicles().iter().enumerate() {
                let d = world.driver(VehicleId(c)).expect("driver");
                // A free-air control row (no belief, FreeAir, nobody within 150 m ahead).
                let free = d.engagement().is_none()
                    && d.intent().mode == sim_core::DriverMode::FreeAir
                    && world.vehicles().iter().enumerate().all(|(j, x)| {
                        j == c || {
                            let ds = track_for_trace(&world, e.coord.s, x.coord.s);
                            !(0.0..150.0).contains(&ds)
                        }
                    });
                if free {
                    let (v_free, _) = d.gap_speeds();
                    eprintln!(
                        "FREE {tick} c{c} spec {} s {:.0} v {:.2} vfree {v_free:.2} parts {:?}",
                        e.vehicle.params().name,
                        e.coord.s,
                        e.vehicle.state().forward_speed(),
                        d.free_parts().map(|x| (x * 10.0).round() / 10.0),
                    );
                }
                let Some(b) = d.engagement() else { continue };
                if b.phase != sim_core::EngagementPhase::Pressure {
                    continue;
                }
                let o = b.opponent as usize;
                let oe = &world.vehicles()[o];
                let ds = track_for_trace(&world, e.coord.s, oe.coord.s);
                let bumper = ds
                    - 0.5 * e.vehicle.params().dimensions.length
                    - 0.5 * oe.vehicle.params().dimensions.length;
                let (v_free, v_g) = d.gap_speeds();
                let v = e.vehicle.state().forward_speed();
                eprintln!(
                    "GAP {tick} c{c} o{o} spec {} {} s {:.0} bumper {bumper:.2} tgap {:.3} v {v:.2} vo {:.2} vfree {v_free:.2} vg {v_g:.2} bind {} vsafe {:.2} by {:?} parts {:?} th {:.2} br {:.2}",
                    e.vehicle.params().name,
                    oe.vehicle.params().name,
                    e.coord.s,
                    bumper / v.max(1.0),
                    oe.vehicle.state().forward_speed(),
                    u8::from(v_g < v_free),
                    d.safe_bound().0,
                    d.safe_bound().1,
                    d.free_parts().map(|x| (x * 10.0).round() / 10.0),
                    d.last_input().throttle,
                    d.last_input().brake,
                );
            }
        }
        if let Some(v) = trace_cars.as_ref() {
            // "t0,t1,c1,c2,..."
            if tick >= v[0] && tick <= v[1] {
                for &c in &v[2..] {
                    let c = c as usize;
                    let e = &world.vehicles()[c];
                    let d = world.driver(VehicleId(c)).expect("driver");
                    let st = e.vehicle.state();
                    eprintln!(
                        "TR {tick} c{c} s {:.2} t {:.3} v {:.2} mode {:?} eng {:?} gs {:?} vs {:?} ctl {:?}",
                        e.coord.s,
                        e.coord.t,
                        st.forward_speed(),
                        d.intent().mode,
                        d.engagement().map(|b| (b.phase, b.opponent)),
                        d.gap_speeds(),
                        d.safe_bound(),
                        d.last_input()
                    );
                    // Read-only: the line, the planned offset and the nearest cars.
                    let line_t = world
                        .racing_line_of(VehicleId(c))
                        .map(|l| l.trajectory().t_at(e.coord.s));
                    let mut near: Vec<(f64, f64, usize)> = world
                        .vehicles()
                        .iter()
                        .enumerate()
                        .filter(|(j, _)| *j != c)
                        .map(|(j, o)| {
                            (
                                track_for_trace(&world, e.coord.s, o.coord.s),
                                o.coord.t - e.coord.t,
                                j,
                            )
                        })
                        .filter(|x| x.0.abs() < 40.0)
                        .collect();
                    near.sort_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
                    near.truncate(3);
                    let seen: Vec<u32> = d
                        .traffic()
                        .cars()
                        .iter()
                        .filter(|n| n.id as usize != c)
                        .map(|n| n.id as u32)
                        .collect();
                    let snap: Vec<u32> = d
                        .traffic_snapshot()
                        .cars()
                        .iter()
                        .filter(|n| n.id as usize != c)
                        .map(|n| n.id as u32)
                        .collect();
                    eprintln!(
                        "TN {tick} c{c} line_t {:.2?} t_offset {:?} near {:.1?} view {:?} snap {:?} pit {:?}",
                        line_t,
                        d.plan().offset.map(|o| (o.owner, o.aim_t)),
                        near,
                        seen,
                        snap,
                        world.pit_call(VehicleId(c)).map(|p| p.released)
                    );
                    let y = d.blue_flag_status().yielding;
                    eprintln!(
                        "TY {tick} c{c} state {:?} note {:?} side {:?} passer {:?} ep {:?} cap {:?}                          vsep {:?} s_r {:?} s_dead {:?} blocked_after {}",
                        y.state,
                        y.note,
                        y.side,
                        y.passer,
                        y.episode,
                        y.cap_speed,
                        y.v_sep,
                        y.return_station,
                        y.deadline_station,
                        y.counters.return_blocked_after_release
                    );
                }
            }
        }
        // PB-2 extras.
        {
            let in_start = green_tick.is_none_or(|g| tick < g + START_PHASE_TICKS);
            for i in 0..N {
                let drv = world.driver(VehicleId(i)).expect("driver");
                let ps = drv.predictive_status();
                if let Some(b) = drv.engagement() {
                    *phase_ticks.entry(format!("{:?}", b.phase)).or_insert(0) += 1;
                }
                if ps.anomalous_now > 0 {
                    anomalous_car_ticks += 1;
                }
                pair_ticks += ps.anomalous_now as u64;
                for k in 0..4 {
                    latched_reason_ticks[k] += ps.latched_by_reason[k] as u64;
                }
                if let Some(b) = drv.engagement() {
                    if b.phase == sim_core::EngagementPhase::Pressure {
                        let o = b.opponent as usize;
                        let ei = &world.vehicles()[i];
                        let eo = &world.vehicles()[o];
                        let d = world.track().signed_delta_s(ei.coord.s, eo.coord.s);
                        if d > 0.0 {
                            let gap = d - half_len[i] - half_len[o];
                            let dt = (ei.coord.t - eo.coord.t).abs();
                            pr_samples += 1;
                            if gap < pr_min {
                                pr_min = gap;
                                pr_min_info = format!(
                                    "tick {tick} car {i} behind {o} s {:.1} |dt| {dt:.2} v {:.1}",
                                    ei.coord.s,
                                    ei.vehicle.state().forward_speed()
                                );
                            }
                            if dt < 2.5 && gap < pr_min_same {
                                pr_min_same = gap;
                            }
                            if gap < 2.0 {
                                pr_below_2 += 1;
                            }
                            if gap < 1.0 {
                                pr_below_1 += 1;
                                if pr_below_1_info.len() < 40 {
                                    pr_below_1_info.push(format!(
                                        "tick {tick} car {i} behind {o} gap {gap:.3} s {:.1} |dt| {dt:.2} start_phase {in_start}",
                                        ei.coord.s
                                    ));
                                }
                            }
                        }
                    }
                }
                if !in_start {
                    let e = &world.vehicles()[i];
                    let v = e.vehicle.state().forward_speed();
                    if world.track().is_within_limits(e.coord) && !rc.is_held(i) && v < 2.0 {
                        dl_slow[i] += 1;
                        if dl_slow[i] == 301 {
                            dl_events += 1;
                        }
                    } else {
                        dl_slow[i] = 0;
                    }
                    if world.track().is_within_limits(e.coord) && v < dl_slowest.0 && tick > 0 {
                        dl_slowest = (v, i, e.coord.s);
                    }
                }
            }
        }

        // Non-finite state of any car (counted; the run goes on).
        let finite: Vec<bool> = world.vehicles().iter().map(finite_car).collect();
        for (i, ok) in finite.iter().enumerate() {
            if !*ok {
                mon_in.non_finite += 1;
                integ.non_finite_car_ticks += 1;
                integ.note(format!("tick {tick} car {i}: non-finite state"));
            }
        }

        // Machine events -> windows.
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
                        windows.push(Window::new(
                            i,
                            passer,
                            statuses[i].episode.unwrap_or(0),
                            tick,
                            e.coord.s,
                            true,
                        ));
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
                if !finite[w.yielder] {
                    continue;
                }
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
                    let cl = metrics::limit_clearance(world.track(), coord);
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
        // B2 exclusion (criteria 2 and 3): Outward start .. conclusion (conclusion included).
        let mut contact_p = [false; N];
        let mut monitor_p = [false; N];
        let mut b2_excl = [false; N];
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
            if w.started.is_some() && in_contact {
                for p in w.participants().into_iter().flatten().filter(|p| *p < N) {
                    b2_excl[p] = true;
                }
            }
        }

        // Modes, start phase.
        let modes: Vec<DriverMode> = (0..N)
            .map(|i| {
                world
                    .driver(VehicleId(i))
                    .map_or(DriverMode::FreeAir, |d| d.intent().mode)
            })
            .collect();
        let avoiding: Vec<bool> = modes.iter().map(|m| *m == DriverMode::Avoiding).collect();
        let start_phase = green_tick.is_none_or(|g| tick < g + START_PHASE_TICKS);

        // Follow intervals (criterion 3 and the gap reports).
        for i in 0..N {
            if !finite[i] {
                continue;
            }
            let e = &world.vehicles()[i];
            let driver = world.driver(VehicleId(i));
            let lead = find_lead(&world, i);
            let (lead_id, gap_m) = match lead {
                Some((j, centre)) => (Some(j), centre - half_len[i] - half_len[j]),
                None => (None, f64::NAN),
            };
            let (target_gap, perceived_speed, perceived_gap) = driver
                .map_or((id::TARGET_GAP_TIME_CAUTIOUS_S, 0.0, None), |d| {
                    (d.intent().target_gap, d.perceived().speed, d.gap())
                });
            let exit_range = metrics::exit_range_m(target_gap, perceived_speed);
            // An engagement pair following (criterion 3 is not judged within a pair).
            let pair_follow = lead_id.is_some_and(|j| pair_with(&world, i, j));
            if pair_follow {
                let centre = lead.map_or(f64::INFINITY, |(_, c)| c);
                pair_min_centre = pair_min_centre.min(centre);
                if centre < 6.0 {
                    pair_close_ticks += 1;
                    pair_close_run[i] += 1;
                    if pair_close_run[i] == 61 {
                        pair_close_episodes += 1;
                    }
                } else {
                    pair_close_run[i] = 0;
                }
            } else {
                pair_close_run[i] = 0;
            }
            let excl_fo = start_phase || avoiding[i] || b2_excl[i] || pair_follow;
            let excl_pair = excl_fo || lead_id.is_some_and(|j| avoiding[j] || b2_excl[j]);
            let old_lead = trackers[i].lead().map(|j| OldLead {
                centre_gap_m: world
                    .track()
                    .signed_delta_s(e.coord.s, world.vehicles()[j].coord.s),
                speed: world.vehicles()[j].vehicle.state().forward_speed(),
            });
            let obs = TickObs {
                tick,
                s: e.coord.s,
                following: modes[i] == DriverMode::Following,
                avoiding: avoiding[i],
                lead: lead_id,
                gap_m,
                centre_gap_m: lead.map_or(f64::NAN, |(_, centre)| centre),
                speed: e.vehicle.state().forward_speed(),
                excluded: excl_pair,
                excluded_follower_only: excl_fo,
                cl_front_mult: world
                    .aero_wake(VehicleId(i))
                    .map_or(1.0, |w| w.cl_front_mult),
                perceived_beyond_exit: perceived_gap.map(|g| g.gap_s > exit_range),
                exit_range_m: exit_range,
                old_lead,
            };
            trackers[i].step(&obs, &mut agg);
        }

        if ledger_on {
            ledger_step(
                &world,
                tick,
                &finite,
                &mut ledger_hist,
                &mut ledger_prev,
                &mut ledger_open,
                &mut ledger_rows,
            );
        }
        // Contacts between any two cars (SAT on the footprints).
        let obbs: Vec<Obb> = world.vehicles().iter().map(obb_of).collect();
        let mut tick_contacts: Vec<ContactTick> = Vec::new();
        for a in 0..N {
            for b in (a + 1)..N {
                if !finite[a] || !finite[b] || (obbs[a].c - obbs[b].c).length() > 8.0 {
                    continue;
                }
                let Some((depth, axis)) = metrics::sat_min(&obbs[a], &obbs[b]) else {
                    continue;
                };
                let k = a * N + b;
                let new_run = last_contact_tick[k] == u64::MAX || last_contact_tick[k] + 1 != tick;
                last_contact_tick[k] = tick;
                // Rear-end: a Following car whose front half overlaps the rear half of a
                // car ahead of it.
                let mut rear_follower: Option<usize> = None;
                for (f, l) in [(a, b), (b, a)] {
                    if modes[f] == DriverMode::Following
                        && world.track().signed_delta_s(
                            world.vehicles()[f].coord.s,
                            world.vehicles()[l].coord.s,
                        ) > 0.0
                        && metrics::halves_overlap(&obbs[f], &obbs[l])
                    {
                        rear_follower = Some(f);
                        break;
                    }
                }
                let kind = metrics::contact_kind(start_phase, rear_follower.is_some(), axis);
                // An engagement pair: judged under the incident bands, not criterion 2.
                let pair_contact = pair_with(&world, a, b) || pair_with(&world, b, a);
                let excl_pair = start_phase
                    || avoiding[a]
                    || avoiding[b]
                    || b2_excl[a]
                    || b2_excl[b]
                    || pair_contact;
                let excl_fo = match rear_follower {
                    Some(f) => start_phase || avoiding[f] || b2_excl[f] || pair_contact,
                    None => excl_pair,
                };
                contacts.record(kind, new_run, excl_pair, excl_fo);
                if c2_trace && new_run && !excl_pair {
                    if let Some(f) = rear_follower {
                        let l = if f == a { b } else { a };
                        let desc = |c: usize| {
                            let v = world.vehicles()[c].vehicle.state().forward_speed();
                            let acc = (v - c2_prev_v[c]) / sim_core::SIM_DT;
                            let (ph, dec, opp, own) = world.driver(VehicleId(c)).map_or(
                                ("-".to_string(), "-", None, "-"),
                                |d| {
                                    let st = d.engagement_status();
                                    (
                                        st.belief.map_or("-".to_string(), |bb| {
                                            format!("{:?}", bb.phase)
                                        }),
                                        st.decision,
                                        st.decision_opponent,
                                        st.own_phase.map_or("-", |p| p.label()),
                                    )
                                },
                            );
                            format!(
                                "car {c} mode {:?} v {v:.1} a {acc:+.1} t {:.2} phase {ph} dec {dec} opp {opp:?} own {own}",
                                modes[c],
                                world.vehicles()[c].coord.t
                            )
                        };
                        println!(
                            "C2 {tick} s {:.0} depth {depth:.3} follower [{}] lead [{}]",
                            world.vehicles()[f].coord.s,
                            desc(f),
                            desc(l)
                        );
                    }
                }
                // The engagement pair: one car attacks the other (its latched opponent in an
                // attack phase).
                let mut engaged: Option<(usize, u32)> = None;
                for (c, other) in [(a, b), (b, a)] {
                    if let Some(d) = world.driver(VehicleId(c)) {
                        if d.engagement().is_some_and(|bel| {
                            bel.phase.in_attack() && bel.opponent as usize == other
                        }) {
                            engaged = Some((c, d.engagement_status().counters.attack_entries));
                            break;
                        }
                    }
                }
                tick_contacts.push(ContactTick {
                    a,
                    b,
                    engaged,
                    excluded: excl_pair,
                    pair_following: pair_contact,
                });
                for c in [a, b] {
                    if let Some(d) = world.driver(VehicleId(c)) {
                        if d.engagement().is_some_and(|bel| bel.phase.in_attack()) {
                            att_contact_ticks[kind.index()] += 1;
                            if new_run {
                                att_contact_runs[kind.index()] += 1;
                                if att_contact_log.len() < 100 {
                                    att_contact_log.push(format!(
                                        "tick {tick}: cars {a}-{b} {} (car {c} in {:?}) depth {depth:.3} s={:.1}",
                                        kind.name(),
                                        d.engagement().map(|x| x.phase),
                                        world.vehicles()[a].coord.s
                                    ));
                                }
                            }
                            att_contact_eps
                                .insert((c, d.engagement_status().counters.attack_entries));
                        }
                    }
                }
                let attributable = contact_p[a] || contact_p[b];
                if new_run && contacts.log.len() < 400 {
                    contacts.log.push(format!(
                        "tick {tick}: cars {a}-{b} {} depth {depth:.3} axis {axis} at s={:.1} modes \
                         {:?}/{:?} excluded {excl_pair} attributable {attributable} (within limits {}/{})",
                        kind.name(),
                        world.vehicles()[a].coord.s,
                        modes[a],
                        modes[b],
                        world.track().is_within_limits(world.vehicles()[a].coord),
                        world.track().is_within_limits(world.vehicles()[b].coord)
                    ));
                }
                if attributable {
                    stats.attributable_contact_ticks += 1;
                    if new_run {
                        stats.attributable_contact_runs += 1;
                        if stats.attributable_log.len() < 100 {
                            stats.attributable_log.push(format!(
                                "tick {tick}: attributable contact cars {a}-{b} depth {depth:.3} \
                                 at s={:.1} (participants {}{})",
                                world.vehicles()[a].coord.s,
                                if contact_p[a] { "a" } else { "-" },
                                if contact_p[b] { "b" } else { "-" }
                            ));
                        }
                    }
                }
            }
        }
        if c2_trace {
            for (c, pv) in c2_prev_v.iter_mut().enumerate() {
                *pv = world.vehicles()[c].vehicle.state().forward_speed();
            }
        }

        // A+B+R: incidents (minor / major), stranded cars, overtakes.
        {
            let track = world.track();
            let off: Vec<bool> = world
                .vehicles()
                .iter()
                .map(|e| !track.is_within_limits(e.coord))
                .collect();
            incident_tracker.tick(tick, &tick_contacts, &off, &mut |i| {
                let e = &world.vehicles()[i];
                (heading_error(track, e), wheel_beyond(track, e))
            });
            let laps: Vec<u32> = world.vehicles().iter().map(|e| e.laps_completed).collect();
            let ss: Vec<f64> = world.vehicles().iter().map(|e| e.coord.s).collect();
            let excluded: Vec<bool> = (0..N)
                .map(|i| {
                    off[i]
                        || start_phase
                        || batch[i].is_some()
                        || statuses[i].episode.is_some()
                        || world
                            .driver(VehicleId(i))
                            .is_some_and(|d| d.rejoin_status().0)
                        // In the pit procedure (called or released): not an on-track pass.
                        || pit_wiring.as_ref().is_some_and(|p| {
                            matches!(
                                p.ctl.state(i),
                                sim_race::PitState::Called | sim_race::PitState::Released
                            )
                        })
                })
                .collect();
            overtake_detector.braking_now = (0..N)
                .map(|i| {
                    world
                        .driver(VehicleId(i))
                        .is_some_and(|d| d.last_input().brake > 0.05)
                })
                .collect();
            overtake_detector.tick(tick, track, &laps, &ss, &excluded);
        }

        // Monitors: in window for the participants of a started episode, otherwise out of
        // window; the integrity counters cover every car on every tick.
        for (i, in_window) in monitor_p.iter().enumerate() {
            if !finite[i] {
                continue;
            }
            if *in_window {
                monitor_car(
                    &world,
                    i,
                    tick,
                    &mut prev_recovered,
                    &mut mon_in,
                    &mut integ,
                );
            } else {
                monitor_car(
                    &world,
                    i,
                    tick,
                    &mut prev_recovered,
                    &mut mon_out,
                    &mut integ,
                );
            }
        }

        // Lock onsets, passes.
        for i in 0..N {
            if !finite[i] {
                continue;
            }
            let st = world.vehicles()[i].vehicle.state();
            for (k, wheel) in st.wheels.iter().enumerate().take(4) {
                let lk = wheel.slip_ratio < id::LOCK_SLIP_RATIO
                    && st.forward_speed() > id::LOCK_MIN_SPEED_MPS;
                if lk && !locked[i][k] {
                    if k < 2 {
                        lock.front_onsets += 1;
                    } else {
                        lock.rear_onsets += 1;
                    }
                    lock.per_car[i] += 1;
                }
                locked[i][k] = lk;
            }
        }
        for a in 0..N {
            for b in (a + 1)..N {
                let d = world
                    .track()
                    .signed_delta_s(world.vehicles()[a].coord.s, world.vehicles()[b].coord.s);
                if let Some((passer, passed)) = detector.update(a, b, d) {
                    passes.total += 1;
                    if start_phase {
                        passes.in_start_phase += 1;
                    } else {
                        passes.after_start_phase += 1;
                    }
                    if passes.log.len() < 300 {
                        passes.log.push(format!(
                            "tick {tick}: car {passer} passed car {passed} at s={:.1}{}",
                            world.vehicles()[passer].coord.s,
                            if start_phase { " (start phase)" } else { "" }
                        ));
                    }
                }
            }
        }

        if tick % 6000 == 0 {
            let started = windows.iter().filter(|w| w.started.is_some()).count();
            let done = windows
                .iter()
                .filter(|w| matches!(w.concluded, Some((_, End::Completed))))
                .count();
            let msg = format!(
                "progress tick {tick} ({:.0} s sim, {:.0} s wall): flags {} started {} completed {} \
                 contacts attributable {} (kinds {:?}) integrity failures {} monitors in {} out {}",
                tick as f64 / 60.0,
                started_at.elapsed().as_secs_f64(),
                stats.flags_issued,
                started,
                done,
                stats.attributable_contact_ticks,
                contacts.ticks_by_kind,
                integ.failures(),
                mon_in.events(),
                mon_out.events()
            );
            writeln!(log, "{msg}").unwrap();
            log.flush().unwrap();
            println!("{msg}");
        }
    }
    if let Some(p) = piped.take() {
        hash = p.finish();
    }
    for t in trackers.iter_mut() {
        t.finish(world.sim_tick(), &mut agg);
    }
    let wall = started_at.elapsed().as_secs_f64();
    if sim_core::prof::ENABLED {
        // docs/sim-speedup.md: harness0 = the whole World step, harness2 = the digest fold.
        for (name, ns, calls) in sim_core::prof::snapshot() {
            println!(
                "PROF {name} {:.3} s calls {calls} ({:.1} us/call, {:.1}% of wall)",
                ns as f64 * 1e-9,
                if calls > 0 {
                    ns as f64 * 1e-3 / calls as f64
                } else {
                    0.0
                },
                ns as f64 * 1e-7 / wall
            );
        }
    }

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

    // ------------------------------------------------------------------ criteria
    let mut criteria = Vec::new();
    criteria.push(Criterion {
        number: 1,
        name: if integ.split_1a_1b {
            "1a integrity (zero tolerance)"
        } else {
            "integrity"
        },
        pass: integ.failures() == 0,
        detail: format!(
            "non-finite car-ticks {}; recoveries {}; Suspect lap crossings {}; wheel points more \
             than {} m beyond the limits {} (car-ticks {}; worst {:?}); on-track reference \
             projections with |g| > {:e} m {} (max on-track |g| {:.3e} m)",
            integ.non_finite_car_ticks,
            integ.recovery_events,
            integ.suspect_car_ticks,
            id::WHEEL_BEYOND_LIMITS_M,
            integ.wheel_beyond_wheel_ticks,
            integ.wheel_beyond_car_ticks,
            integ.worst_beyond,
            id::PROJECTION_G_M,
            integ.ref_g_violations,
            integ.max_ref_g_on_track
        ) + &format!(
            "; beyond car-ticks by lateral owner {:?}",
            integ.beyond_by_owner
        ),
    });
    if integ.split_1a_1b {
        // 1b (Amendment 3d): excursion episodes, a rate. <= 6 episodes per 60-min race, each
        // ended within 60 s, none open at the finish. Car-ticks and worst distance are information.
        let eps = integ.all_episodes();
        // REJOIN fix 10.4: a Beached car's episodes are excluded from the open / duration rows
        // (they are judged by criterion 12); an episode in which the car entered Crawl may last
        // 120 s. The count (<= 6) stays over all episodes; R1 reports it.
        let is_r1 = opts.label.ends_with("r1");
        let beached_set = rejoin_watch.beached_cars();
        let crawled = |c: usize, st: u64, d: u64| {
            rejoin_watch.cars[c]
                .crawl_ticks
                .iter()
                .any(|&k| k + 1 >= st && k <= st + d + u64::from(EPISODE_END_TICKS))
        };
        let judged: Vec<&(usize, u64, f64, u64, bool)> =
            eps.iter().filter(|e| !beached_set.contains(&e.0)).collect();
        let open = judged.iter().filter(|e| e.4).count();
        let too_long = judged
            .iter()
            .filter(|e| {
                let limit = if crawled(e.0, e.1, e.3) {
                    2 * EPISODE_MAX_TICKS
                } else {
                    EPISODE_MAX_TICKS
                };
                e.3 > limit
            })
            .count();
        let list: Vec<String> = eps
            .iter()
            .map(|(c, t, s0, d, o)| {
                format!(
                    "car {c} tick {t} s {s0:.1} dur {:.1}s{}",
                    *d as f64 / 60.0,
                    if *o { " OPEN" } else { "" }
                )
            })
            .collect();
        criteria.push(Criterion {
            number: 11,
            name: "1b excursion episodes (<= 6, each <= 60 s, none open)",
            pass: (is_r1 || eps.len() <= 6) && too_long == 0 && open == 0,
            detail: format!(
                "episodes {} (gate <= 6, R1 report only); longer than 60 s (120 s after a Crawl) {}; open at the finish {} (Beached cars excluded); [{}];                  information: wheel points beyond {} (car-ticks {}; worst {:?})",
                eps.len(),
                too_long,
                open,
                list.join("; "),
                integ.wheel_beyond_wheel_ticks,
                integ.wheel_beyond_car_ticks,
                integ.worst_beyond
            ),
        });
        // Criterion 12: the REJOIN fix rows of docs/rejoin-fix.md 10.4.
        let deep_eps = eps
            .iter()
            .filter(|e| {
                integ.deep.iter().any(|&(c, k)| {
                    c == e.0 && k + u64::from(EPISODE_END_TICKS) >= e.1 && k <= e.1 + e.3 + 60
                })
            })
            .count();
        let mut why: Vec<String> = Vec::new();
        let mut info: Vec<String> = Vec::new();
        for (i, cw) in rejoin_watch.cars.iter().enumerate() {
            if cw.stop_longest.0 > OFF_TRACK_STOP_TICKS {
                why.push(format!(
                    "car {i} off track with v < 1 m/s for {:.1} s (ended tick {}) without the flag",
                    cw.stop_longest.0 as f64 / 60.0,
                    cw.stop_longest.1
                ));
            }
            if let Some(b) = &cw.beached {
                info.push(format!(
                    "BEACHED car {i}: tick {} (first Crawl {}), s {:.1}, on gravel {}, d_in {:.2} m, rear g {:?}, lowest g {:?}, v after {:.3} m/s, unlatched {}",
                    b.tick, b.first_crawl_tick, b.s, b.on_gravel, b.d_in, b.rear_g, b.min_g, b.v_after_max, cw.unlatched
                ));
                if !b.on_gravel {
                    why.push(format!("Beached car {i} not on gravel"));
                }
                // Section 12.4 (RELAXED): d_in <= 0.3 only for a second Crawl; listed.
                if b.d_in <= 0.3 {
                    if cw.crawls_prev >= 2 {
                        info.push(format!(
                            "car {i} Beached at d_in {:.2} after {} Crawls (12.4)",
                            b.d_in, cw.crawls_prev
                        ));
                    } else {
                        why.push(format!("Beached car {i} d_in {:.2} <= 0.3", b.d_in));
                    }
                }
                if b.v_after_max >= 0.1 {
                    why.push(format!(
                        "Beached car {i} v {:.3} >= 0.1 after the latch",
                        b.v_after_max
                    ));
                }
                if cw.unlatched {
                    why.push(format!("Beached car {i} lost the latch"));
                }
                match b.rear_g {
                    Some(g) if g < BEACHED_MAX_REAR_G => {}
                    Some(g) => why.push(format!("Beached car {i} rear-axle g {g:.3} >= 0.90")),
                    None => info.push(format!("car {i}: rear g unknown (no consumables)")),
                }
            }
        }
        let n_beached = rejoin_watch.beached_cars().len();
        if !is_r1 && n_beached > 1 {
            why.push(format!("Beached count {n_beached} > 1"));
        }
        if !is_r1 && deep_eps > 1 {
            why.push(format!(
                "{deep_eps} episodes with a peak beyond > 8 m (gate <= 1)"
            ));
        }
        let beached_flags: Vec<String> = flag_log
            .iter()
            .filter(|(_, c)| rejoin_watch.cars[*c].beached.is_some())
            .map(|(t, c)| format!("tick {t} car {c}"))
            .collect();
        let crawl_starts: usize = rejoin_watch.cars.iter().map(|c| c.crawl_ticks.len()).sum();
        criteria.push(Criterion {
            number: 12,
            name: "REJOIN fix rows (stops off track, Beached, peak > 8 m)",
            pass: why.is_empty(),
            detail: format!(
                "Beached cars {n_beached} (R1 report only); episodes with a peak > 8 m {deep_eps} (R1 report only); Crawls started {crawl_starts}; flags issued to Beached cars (excluded from the blue-flag judgement, listed) [{}]; {}; failures [{}]",
                beached_flags.join("; "),
                info.join(" | "),
                why.join("; ")
            ),
        });
    }
    criteria.push(Criterion {
        number: 2,
        name: "no rear-end contact outside the excluded windows",
        pass: contacts.rear_end_ticks_outside == 0,
        detail: format!(
            "rear-end contact ticks outside the excluded windows {} (runs {}); sensitivity with \
             the follower's own exclusion only: {} ticks",
            contacts.rear_end_ticks_outside,
            contacts.rear_end_runs_outside,
            contacts.rear_end_ticks_outside_follower_only
        ),
    });
    criteria.push(Criterion {
        number: 3,
        name: "no unnatural bunching (centre gap)",
        pass: agg.centre_bunches.is_empty(),
        detail: format!(
            "Follow intervals with the CENTRE arc gap below {} m for more than {} s: {} (longest {} ticks); follower-only exclusion sensitivity {}; (information: bumper-gap intervals {})",
            id::MIN_GAP_M,
            id::BUNCHING_MAX_S,
            agg.centre_bunches.len(),
            agg.centre_bunches.iter().map(|b| b.ticks).max().unwrap_or(0),
            agg.centre_bunches_follower_only.len(),
            agg.bunches.len()
        ),
    });
    if let Some(p) = pit_wiring.as_ref() {
        let ctl = &p.ctl;
        use sim_race::{PitViolation as PV, StopOutcome as SO};
        let open_stops: Vec<usize> = (0..N)
            .filter(|&i| !rc.is_retired(i) && ctl.outcome(i).is_none())
            .collect();
        let count = |k: PV| ctl.violations().iter().filter(|v| v.2 == k).count();
        let rows: Vec<String> = (0..N)
            .map(|i| {
                let marks = &lap_marks[i];
                let mut laps: Vec<u64> = marks.windows(2).map(|w| w[1] - w[0]).collect();
                let slowest = laps.iter().copied().max().unwrap_or(0);
                laps.sort_unstable();
                let median = laps.get(laps.len() / 2).copied().unwrap_or(0);
                format!(
                    "car {i} {:?} stops {} called {:?} released {:?} forced {} stationary {:.1} s max zone {:.2} m/s loss about {:.1} s",
                    ctl.outcome(i),
                    ctl.stops(i),
                    ctl.called_tick(i),
                    ctl.released_tick(i),
                    ctl.forced_release(i),
                    ctl.stationary_s(i),
                    ctl.max_zone_speed(i),
                    slowest.saturating_sub(median) as f64 / 60.0,
                )
            })
            .collect();
        let n_outcome = |k: SO| (0..N).filter(|&i| ctl.outcome(i) == Some(k)).count();
        let off_mark = n_outcome(SO::ServedOffMark);
        let unserved = n_outcome(SO::Unserved);
        let unsafe_rel = count(PV::UnsafeRelease);
        let forced = (0..N).filter(|&i| ctl.forced_release(i)).count();
        criteria.push(Criterion {
            number: 6,
            name: "pit stops (one ended stop each, called in the window, lane only for called cars)",
            pass: open_stops.is_empty() && count(PV::MissedWindow) == 0 && overlay_misuse.is_empty(),
            detail: format!(
                "cars with an open stop {:?}; MissedWindow {}; uncalled cars on the lane over 2 s {:?}; rejoining cars across the lane over 2 s (stage C, incidents) {:?}; first call tick {:?}; largest |t - lane| 45 m past the box {:.2}; [{}]",
                open_stops,
                count(PV::MissedWindow),
                overlay_misuse,
                overlay_rejoin,
                (0..N).filter_map(|i| ctl.called_tick(i)).min(),
                lane_dev_far,
                rows.join("; ")
            ),
        });
        criteria.push(Criterion {
            number: 13,
            name: "forbidden F1 F2 F5 F6 (F3 is 1a, F4 is the T1 rerun)",
            pass: open_stops.is_empty()
                && f2_events.is_empty()
                && count(PV::Speeding) == 0
                && f6_events == 0,
            detail: format!(
                "F1 {:?}; F2 {:?}; F5 Speeding {}; F6 {}; contacts (tick, a, b, s, t, closing) {:?}; PitStuck {:?}",
                open_stops,
                f2_events,
                count(PV::Speeding),
                f6_events,
                pit_contacts,
                pit_stuck
            ),
        });
        let per_run_ok = off_mark <= 3
            && unserved <= 1
            && unsafe_rel <= 1
            && pit_contacts.len() <= 1
            && forced <= 1;
        // The named regression check has no rated rows (contract 10.5).
        let rated = opts.label != "6b_reg";
        criteria.push(Criterion {
            number: 14,
            name: "rated rows, per run",
            pass: per_run_ok || !rated,
            detail: format!(
                "ServedOffMark {off_mark} (<= 3); Unserved {unserved} (<= 1); UnsafeRelease {unsafe_rel} (<= 1); pit contact events {} (<= 1); forced {forced} (<= 1){}; StoppedOutsideBox {}; StopUnserved {}",
                pit_contacts.len(),
                if rated { "" } else { " (report only on REG)" },
                count(PV::StoppedOutsideBox),
                count(PV::StopUnserved),
            ),
        });
        let dir_for_row = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .join(opts.dir);
        std::fs::create_dir_all(&dir_for_row).unwrap();
        std::fs::write(
            dir_for_row.join(format!("{}.pitrow", opts.label)),
            format!(
                "{off_mark} {unserved} {unsafe_rel} {} {forced} {}\n",
                pit_contacts.len(),
                (0..N).filter(|&i| ctl.outcome(i).is_some()).count()
            ),
        )
        .unwrap();
        // Phase 6C: the strategy report (read by the pool, whatever the arm).
        let mut r = String::new();
        let fin = rank_order(&world);
        let pos = |o: &[usize], i: usize| o.iter().position(|&x| x == i).map_or(-1, |k| k as i64);
        for i in 0..N {
            let called = p.ctl.called_tick(i);
            let call_zone = match (called, p.ctl.zone_entered_tick(i)) {
                (Some(a), Some(b)) => b.saturating_sub(a) as f64 / 60.0,
                _ => -1.0,
            };
            writeln!(
                r,
                "CAR {i} arm {} called {} call_zone {call_zone:.2} laps {} pre {} post {} final {} modes {:?}",
                u8::from(opts.strategy.has(i)),
                called.map_or(-1, |t| t as i64),
                world.vehicles()[i].laps_completed,
                rank_pre.as_ref().map_or(-1, |o| pos(o, i)),
                rank_post.as_ref().map_or(-1, |o| pos(o, i)),
                pos(&fin, i),
                strategy_wiring.as_ref().map_or([0; 3], |w| w.mode_laps[i]),
            )
            .unwrap();
        }
        if let Some(w) = strategy_wiring.as_ref() {
            for d in w.ai.decisions() {
                writeln!(
                    r,
                    "BOX car {} lap {} tick {} reason {:?} gap {:.2} delays {}",
                    d.car, d.lap, d.tick, d.reason, d.gap_s, d.delays
                )
                .unwrap();
            }
            for (a, b, ok) in w.ai.undercut_outcomes() {
                writeln!(r, "UNDERCUT car {a} rival {b} worked {ok}").unwrap();
            }
        }
        let _ = std::fs::write(dir_for_row.join(format!("{}.strat", opts.label)), r);
        let retired: Vec<usize> = (0..N).filter(|&i| rc.is_retired(i)).collect();
        let no_record: Vec<usize> = retired
            .iter()
            .copied()
            .filter(|&i| rejoin_watch.cars[i].beached.is_none())
            .collect();
        criteria.push(Criterion {
            number: 7,
            name: "DNF (at most 3, each Beached)",
            pass: retired.len() <= 3 && no_record.is_empty(),
            detail: format!(
                "retired {retired:?}; retired without a Beached record {no_record:?}; DNF log {dnf_log:?}"
            ),
        });
    }
    let in_window_events = mon_in.events();
    let exposure_ok =
        !opts.require_exposure || (stats.flags_issued >= 1 && ordinary_or_deadline >= 1);
    criteria.push(Criterion {
        number: 4,
        name: "blue flag",
        pass: exposure_ok && stats.attributable_contact_ticks == 0 && in_window_events == 0,
        detail: format!(
            "flags {}; episodes started {} completed {} (ordinary or deadline Return {}){}; \
             attributable contact ticks {}; in-window monitor events {}; (Stage C criterion 5, the \
             flag-free digest, is checked by the regular suite)",
            stats.flags_issued,
            started_windows.len(),
            completed_windows.len(),
            ordinary_or_deadline,
            if opts.require_exposure {
                " (R1 requires >= 1 flag and >= 1 such Return)"
            } else if started_windows.is_empty() {
                " (zero episodes: reported, not a failure)"
            } else {
                ""
            },
            stats.attributable_contact_ticks,
            in_window_events
        ),
    });

    let mut consumables_info = String::new();
    if let Some(d) = &diag6a {
        d.finish();
    }
    if let Some(d) = &diag_d3 {
        d.finish(opts.label);
    }
    if let Some(d) = &rejoin_iso {
        d.finish();
    }
    if let Some(d) = &rejoin_d1 {
        d.finish();
    }
    if let Some(w) = &watch {
        let (c5, info) = w.finish(&world);
        criteria.push(c5);
        consumables_info = info;
    }

    let follow = metrics::follow_report(&mut agg, id::TICKS_PER_S as f64);

    let mut s = String::new();
    writeln!(s, "label {}", opts.label).unwrap();
    writeln!(s, "seed {:#x}", opts.seed).unwrap();
    writeln!(s, "registered on head {}", id::REGISTERED_ON_HEAD).unwrap();
    writeln!(s, "head {}", git_line(&["rev-parse", "HEAD"])).unwrap();
    writeln!(
        s,
        "uncommitted source changes {:?}",
        git_line(&[
            "status",
            "--porcelain",
            "--",
            "crates",
            "assets",
            "Cargo.lock"
        ])
    )
    .unwrap();
    writeln!(s, "ticks_requested {}", opts.ticks).unwrap();
    writeln!(s, "ticks_run {ticks_run}").unwrap();
    writeln!(s, "sim_seconds_run {:.2}", ticks_run as f64 / 60.0).unwrap();
    writeln!(s, "wall_seconds {wall:.1}").unwrap();
    writeln!(s, "digest {hash:#018x}").unwrap();
    writeln!(s, "green flag tick {green_tick:?}").unwrap();
    writeln!(s, "== criteria ==").unwrap();
    for c in &criteria {
        writeln!(
            s,
            "criterion {} ({}): {} -- {}",
            c.number,
            c.name,
            if c.pass { "PASS" } else { "FAIL" },
            c.detail
        )
        .unwrap();
    }
    if !consumables_info.is_empty() {
        writeln!(s, "== consumables (Phase 6A) ==").unwrap();
        s.push_str(&consumables_info);
    }
    writeln!(s, "== integrity (criterion 1) ==").unwrap();
    writeln!(s, "{integ:#?}").unwrap();
    writeln!(s, "== contacts ==").unwrap();
    for kind in ContactKind::ALL {
        let k = kind.index();
        writeln!(
            s,
            "  {}: ticks {} runs {} (inside excluded windows: ticks {} runs {})",
            kind.name(),
            contacts.ticks_by_kind[k],
            contacts.runs_by_kind[k],
            contacts.excluded_ticks_by_kind[k],
            contacts.excluded_runs_by_kind[k]
        )
        .unwrap();
    }
    writeln!(
        s,
        "  rear-end outside the excluded windows: ticks {} runs {}; follower-only exclusion: ticks {}",
        contacts.rear_end_ticks_outside,
        contacts.rear_end_runs_outside,
        contacts.rear_end_ticks_outside_follower_only
    )
    .unwrap();
    writeln!(s, "contact log (first 400 runs):").unwrap();
    for l in &contacts.log {
        writeln!(s, "  {l}").unwrap();
    }
    writeln!(s, "== Follow behaviour ==").unwrap();
    s.push_str(&follow);
    writeln!(
        s,
        "criterion 3 violations (bumper gap below {} m for more than {} s):",
        id::MIN_GAP_M,
        id::BUNCHING_MAX_S
    )
    .unwrap();
    for b in agg.bunches.iter().take(100) {
        writeln!(
            s,
            "  car {} behind {} from tick {} s={:.1} for {} ticks ({:.2} s)",
            b.follower,
            b.lead,
            b.start_tick,
            b.start_s,
            b.ticks,
            b.ticks as f64 / 60.0
        )
        .unwrap();
    }
    writeln!(
        s,
        "criterion 3 corrected (CENTRE arc gap below {} m for more than {} s): violations {}          (longest {} ticks); follower-only exclusion sensitivity {}",
        id::MIN_GAP_M,
        id::BUNCHING_MAX_S,
        agg.centre_bunches.len(),
        agg.centre_bunches.iter().map(|b| b.ticks).max().unwrap_or(0),
        agg.centre_bunches_follower_only.len()
    )
    .unwrap();
    for b in agg.centre_bunches.iter().take(100) {
        writeln!(
            s,
            "  car {} behind {} from tick {} s={:.1} for {} ticks ({:.2} s)",
            b.follower,
            b.lead,
            b.start_tick,
            b.start_s,
            b.ticks,
            b.ticks as f64 / 60.0
        )
        .unwrap();
    }
    writeln!(
        s,
        "centre-gap detail of the Follow intervals of car 22 behind 21 with s in [3300, 3350]:"
    )
    .unwrap();
    for c in agg
        .centre_stats
        .iter()
        .filter(|c| c.follower == 22 && c.lead == 21 && (3300.0..=3350.0).contains(&c.start_s))
    {
        let n = c.n.max(1) as f64;
        writeln!(
            s,
            "  ticks {}-{} start_s {:.1} samples {} centre gap mean {:.2} min {:.2} m, follower speed mean {:.2} m/s,              time gap bumper/speed mean {:.3} s, centre/speed mean {:.3} s",
            c.start_tick,
            c.end_tick,
            c.start_s,
            c.n,
            c.centre_sum / n,
            c.centre_min,
            c.speed_sum / n,
            c.timegap_sum / c.timegap_n.max(1) as f64,
            c.centre_timegap_sum / c.timegap_n.max(1) as f64
        )
        .unwrap();
    }
    writeln!(
        s,
        "== lock onsets (slip ratio < {} at > {} m/s) ==",
        id::LOCK_SLIP_RATIO,
        id::LOCK_MIN_SPEED_MPS
    )
    .unwrap();
    writeln!(
        s,
        "front {} rear {} per car {:?}",
        lock.front_onsets, lock.rear_onsets, lock.per_car
    )
    .unwrap();
    writeln!(s, "== overtakes (position swaps of near pairs) ==").unwrap();
    for &(i, j, t0, at, b) in &overtake_detector.located {
        writeln!(s, "OVT cars {i}-{j} began tick {t0} s {at:.1} braking {b}").unwrap();
    }
    writeln!(
        s,
        "total {} (start phase {}, after {})",
        passes.total, passes.in_start_phase, passes.after_start_phase
    )
    .unwrap();
    for l in &passes.log {
        writeln!(s, "  {l}").unwrap();
    }
    writeln!(s, "== blue flag ==").unwrap();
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
    for l in &stats.attributable_log {
        writeln!(s, "  {l}").unwrap();
    }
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
    // PB-2 extras.
    {
        let mut onsets = 0u32;
        let mut by_reason = [0u32; 4];
        let mut per_car: Vec<(usize, u32)> = Vec::new();
        let mut pr_entries = 0u32;
        let mut pr_per_car: Vec<(usize, u32)> = Vec::new();
        for i in 0..N {
            let d = world.driver(VehicleId(i)).expect("driver");
            let a = d.predictive_status().anomaly_onsets;
            onsets += a;
            for k in 0..4 {
                by_reason[k] += d.predictive_status().onsets_by_reason[k];
            }
            if a > 0 {
                per_car.push((i, a));
            }
            let e = d.engagement_status().counters.pressure_entries;
            pr_entries += e;
            if e > 0 {
                pr_per_car.push((i, e));
            }
        }
        {
            let mut tot = sim_core::EngagementCounters::default();
            for i in 0..N {
                if let Some(d) = world.driver(VehicleId(i)) {
                    let c = d.engagement_status().counters;
                    tot.pressure_entries += c.pressure_entries;
                    tot.attack_entries += c.attack_entries;
                    tot.attack_straight_entries += c.attack_straight_entries;
                    tot.attack_braking_entries += c.attack_braking_entries;
                    tot.alongside_entries += c.alongside_entries;
                    tot.completions += c.completions;
                    tot.aborts += c.aborts;
                    tot.attacks_suppressed += c.attacks_suppressed;
                    tot.attacks_lost += c.attacks_lost;
                    tot.attack_ticks += c.attack_ticks;
                    tot.alongside_ticks += c.alongside_ticks;
                    tot.return_blocked_ticks += c.return_blocked_ticks;
                    tot.side_blocked_geometry += c.side_blocked_geometry;
                    tot.side_blocked_traffic += c.side_blocked_traffic;
                    tot.refused_not_in_tow += c.refused_not_in_tow;
                    tot.refused_no_advantage += c.refused_no_advantage;
                    tot.refused_window += c.refused_window;
                    tot.refused_not_two_wide += c.refused_not_two_wide;
                    tot.refused_bailout_infeasible += c.refused_bailout_infeasible;
                    tot.v_x_binding_ticks += c.v_x_binding_ticks;
                    tot.mirror_pair_ticks += c.mirror_pair_ticks;
                    tot.q_reached += c.q_reached;
                    tot.ownership_refused += c.ownership_refused;
                    tot.ownership_go += c.ownership_go;
                    tot.ownership_go_dive += c.ownership_go_dive;
                    tot.ownership_no_go += c.ownership_no_go;
                    tot.ownership_give_up += c.ownership_give_up;
                    tot.ownership_give_up_late += c.ownership_give_up_late;
                    tot.ownership_offset_insufficient += c.ownership_offset_insufficient;
                    tot.dive_entries += c.dive_entries;
                    tot.setup_entries += c.setup_entries;
                    tot.m_reached += c.m_reached;
                    tot.aborts_turn_in += c.aborts_turn_in;
                    tot.attack_own_refused += c.attack_own_refused;
                    tot.attack_own_entries += c.attack_own_entries;
                    tot.attack_own_no_go_aborts += c.attack_own_no_go_aborts;
                    tot.concede += c.concede;
                    tot.concede_released += c.concede_released;
                    tot.no_concede += c.no_concede;
                    tot.room_obligation_ticks += c.room_obligation_ticks;
                    tot.room_conflicts += c.room_conflicts;
                    tot.abort_min_gap_m = match (tot.abort_min_gap_m, c.abort_min_gap_m) {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        (a, b) => a.or(b),
                    };
                }
            }
            writeln!(s, "SCRATCH attack counters (all cars): {tot:?}").unwrap();
            writeln!(s, "SCRATCH belief phase ticks (all cars): {phase_ticks:?}").unwrap();
            {
                // A+B+R race metrics (Amendment R / R.1a). Definitions: phase5_incidents/mod.rs.
                let report = incident_tracker.finish(ticks_run);
                let (pair_n, pair_minor, pair_major) = report.pair_counts();
                let ep_inc = report.episodes_with_incident();
                let nonpair = report.non_pair_outside_excluded();
                let race_hours = ticks_run as f64 / 60.0 / 3600.0;
                let failing: Vec<String> = criteria
                    .iter()
                    .filter(|c| !c.pass)
                    .map(|c| c.number.to_string())
                    .collect();
                writeln!(
                    s,
                    "SCRATCH A+B+R race metrics [{}]: engagement-pair incidents {pair_n} (minor {pair_minor}, major {pair_major}); attack entries {}; attack episodes with a pair incident {ep_inc}; per-attack contact rate {:.4}; contacts NOT involving an engagement pair outside the excluded windows (incidents) {nonpair}; stranded cars {}; completions {}; overtakes {} (most swaps of one pair within two laps {}); Q reached {}; mirror-pair ticks {}; pair centre gap below 6 m: {} episodes over 1 s, {} ticks, minimum centre gap {:.2} m; race hours {race_hours:.3}; criteria failing [{}]; deadlock events {dl_events}",
                    opts.label,
                    tot.attack_entries,
                    if tot.attack_entries > 0 { ep_inc as f64 / tot.attack_entries as f64 } else { f64::NAN },
                    report.stranded.len(),
                    tot.completions,
                    overtake_detector.count,
                    overtake_detector.max_pair_swaps_in_window(),
                    tot.q_reached,
                    tot.mirror_pair_ticks,
                    pair_close_episodes,
                    pair_close_ticks,
                    pair_min_centre,
                    failing.join(",")
                )
                .unwrap();
                for inc in &report.incidents {
                    writeln!(
                        s,
                        "SCRATCH incident cars {}-{} ticks {}..{} {} pair {} outside-excluded {} (heading {} wheel {} stranded {})",
                        inc.a,
                        inc.b,
                        inc.start,
                        inc.last,
                        if inc.is_major() { "MAJOR" } else { "minor" },
                        inc.is_pair(),
                        inc.outside_excluded,
                        inc.heading_major,
                        inc.wheel_major,
                        inc.stranded_major
                    )
                    .unwrap();
                }
                for (car, from, len) in &report.stranded {
                    writeln!(s, "SCRATCH stranded: car {car} off the limits from tick {from} for {len} ticks").unwrap();
                }
                let abr = format!(
                    "label={}\nticks={ticks_run}\nrace_hours={race_hours}\nattack_entries={}\ncompletions={}\novertakes={}\nmax_pair_swaps={}\nq_reached={}\nmirror_pair_ticks={}\npair_close_episodes={}\npair_close_ticks={}\npair_min_centre={}\npair_incidents={pair_n}\npair_minor={pair_minor}\npair_major={pair_major}\nepisodes_with_incident={ep_inc}\nnonpair_outside_excluded={nonpair}\nstranded={}\ncriteria_failing={}\ndeadlock_events={dl_events}\n",
                    opts.label,
                    tot.attack_entries,
                    tot.completions,
                    overtake_detector.count,
                    overtake_detector.max_pair_swaps_in_window(),
                    tot.q_reached,
                    tot.mirror_pair_ticks,
                    pair_close_episodes,
                    pair_close_ticks,
                    pair_min_centre,
                    report.stranded.len(),
                    failing.join(",")
                );
                std::fs::write(dir.join(format!("{}.abr", opts.label)), abr).expect("abr file");
            }
            writeln!(s, "SCRATCH contacts during Attack/Alongside/Complete/Abort by kind [start, rear-end, side, other]: ticks {att_contact_ticks:?} runs {att_contact_runs:?}; attack episodes with a contact {} of {} attack episodes (rate {:.4})", att_contact_eps.len(), tot.attack_entries, if tot.attack_entries > 0 { att_contact_eps.len() as f64 / tot.attack_entries as f64 } else { f64::NAN }).unwrap();
            if ledger_on {
                let mut csv = String::from("car,opp,entry,exit,s,kind,gap,gap_prev,v,v_opp,a_str,c_corner,in_zone,d_brake,dive,q,complete,abort,min_ds,dt_at_min,contact
");
                for r in &ledger_rows {
                    let f: Vec<&str> = r.split(',').collect();
                    let car: usize = f[0].parse().unwrap();
                    let ent: u32 = f[f.len() - 1].parse().unwrap();
                    let body = f[..f.len() - 1].join(",");
                    csv.push_str(&format!(
                        "{body},{}
",
                        u8::from(att_contact_eps.contains(&(car, ent)))
                    ));
                }
                std::fs::write(dir.join(format!("{}.ledger.csv", opts.label)), csv)
                    .expect("ledger file");
            }
            for l in &att_contact_log {
                writeln!(s, "SCRATCH attack contact: {l}").unwrap();
            }
        }
        writeln!(s, "== PB-2 extras ==").unwrap();
        writeln!(
            s,
            "anomaly onsets (all observers, per observer-car pair latch rising edges) {onsets}; observers with onsets {per_car:?}; \
             observer ticks with a latched anomaly {anomalous_car_ticks}"
        )
        .unwrap();
        writeln!(
            s,
            "anomaly onsets by first criterion [decel, speed, stop/spin, outside] {by_reason:?}; observer-car pair ticks latched {pair_ticks} of {} ({:.4}); by criterion that set the latch {latched_reason_ticks:?}; observer ticks with any car latched {anomalous_car_ticks} of {}",
            N as u64 * (N as u64 - 1) * ticks_run,
            pair_ticks as f64 / (N as f64 * (N as f64 - 1.0) * ticks_run as f64),
            N as u64 * ticks_run
        )
        .unwrap();
        writeln!(
            s,
            "Pressure entries {pr_entries} {pr_per_car:?}; Pressure samples (opponent ahead) {pr_samples}"
        )
        .unwrap();
        writeln!(
            s,
            "min bumper gap of a Pressure follower (any lateral offset) {pr_min:.3} m ({pr_min_info}); same lane (|dt| < 2.5 m) {pr_min_same:.3} m; ticks below 2.0 m {pr_below_2}; ticks below 1.0 m (d_pred) {pr_below_1}"
        )
        .unwrap();
        for l in &pr_below_1_info {
            writeln!(s, "  below d_pred: {l}").unwrap();
        }
        writeln!(
            s,
            "deadlock (on track, not held, < 2 m/s for > 300 ticks, outside the first 30 s) events {dl_events}; slowest on-track car {:.2} m/s (car {} at s {:.1})",
            dl_slowest.0, dl_slowest.1, dl_slowest.2
        )
        .unwrap();
    }
    log.flush().unwrap();

    let mut csv = String::from(
        "follower,lead,start_tick,end_tick,start_s,end_s,ticks,samples,mean_gap_m,std_gap_m,min_gap_m,end_class,drop_off\n",
    );
    for i in &agg.intervals {
        writeln!(
            csv,
            "{},{},{},{},{:.2},{:.2},{},{},{:.3},{:.3},{:.3},{},{}",
            i.follower,
            i.lead,
            i.start_tick,
            i.end_tick,
            i.start_s,
            i.end_s,
            i.ticks,
            i.samples,
            i.mean_gap,
            i.std_gap,
            i.min_gap,
            i.end.name(),
            i.drop_off
        )
        .unwrap();
    }
    std::fs::write(dir.join(format!("{}.intervals.csv", opts.label)), csv).expect("intervals csv");
    std::fs::write(dir.join(format!("{}.summary.txt", opts.label)), &s).expect("summary file");
    std::fs::write(
        dir.join(format!("{}.digest", opts.label)),
        format!("{hash:#018x} {ticks_run}\n"),
    )
    .expect("digest file");

    RunResult {
        digest: hash,
        ticks_run,
        criteria,
        summary: s,
    }
}

/// Reads `<label>.digest` written by an earlier run.
pub fn read_digest(dir: &str, label: &str) -> Option<(String, u64)> {
    let text = std::fs::read_to_string(evidence_dir(dir).join(format!("{label}.digest"))).ok()?;
    let mut it = text.split_whitespace();
    Some((it.next()?.to_string(), it.next()?.parse().ok()?))
}

pub fn read_text(dir: &str, name: &str) -> Option<String> {
    std::fs::read_to_string(evidence_dir(dir).join(name)).ok()
}

pub fn write_text(dir: &str, name: &str, text: &str) {
    std::fs::write(evidence_dir(dir).join(name), text).expect("evidence file");
}

/// One open attack episode of the ledger (6.17 step 1).
#[derive(Clone)]
struct LedgerEp {
    opp: usize,
    head: String,
    q0: u32,
    c0: u32,
    a0: u32,
    entries: u32,
    min_ds: f64,
    dt_at_min: f64,
}

/// Distance to the next braking zone of the reference profile and whether `s` is in one
/// (mirrors `sim_driver::attack::braking_ahead`, scan step 5 m).
fn ledger_braking(world: &World, s: f64) -> (bool, f64) {
    let track = world.track();
    let prof = world.racing_line().expect("line").speed_profile();
    let dec = |x: f64| prof.v_at(track.wrap_s(x + 5.0)) < prof.v_at(track.wrap_s(x)) - 1.0e-6;
    let in_zone = dec(s);
    let steps = (track.length() / 5.0).ceil() as usize;
    let mut prev = in_zone;
    for k in 1..=steps {
        let d = k as f64 * 5.0;
        let cur = dec(s + d);
        if cur && !prev {
            return (in_zone, d);
        }
        prev = cur;
    }
    (in_zone, f64::NAN)
}

#[allow(clippy::too_many_arguments)]
fn ledger_step(
    world: &World,
    tick: u64,
    finite: &[bool],
    hist: &mut std::collections::VecDeque<Vec<f64>>,
    prev: &mut [(u32, u32, u32, u32)],
    open: &mut [Option<LedgerEp>],
    rows: &mut Vec<String>,
) {
    let track = world.track();
    let vs = world.vehicles();
    let now: Vec<f64> = vs.iter().map(|v| v.coord.s).collect();
    hist.push_back(now);
    if hist.len() > 31 {
        hist.pop_front();
    }
    let old = &hist[0];
    for c in 0..vs.len() {
        let Some(d) = world.driver(VehicleId(c)) else {
            continue;
        };
        let st = d.engagement_status();
        let k = st.counters;
        let in_att = d.engagement().filter(|b| b.phase.in_attack());
        // Close an open episode when the attack ends or its opponent changes.
        let close = match (&open[c], in_att) {
            (Some(ep), Some(b)) => b.opponent as usize != ep.opp,
            (Some(_), None) => true,
            _ => false,
        };
        if close {
            let ep = open[c].take().unwrap();
            rows.push(format!(
                "{},{},{},{},{:.3},{:.3},{}",
                ep.head.replacen("EXIT", &tick.to_string(), 1),
                k.q_reached > ep.q0,
                k.completions > ep.c0,
                k.aborts > ep.a0,
                ep.min_ds,
                ep.dt_at_min,
                ep.entries
            ));
        }
        if let (Some(ep), true) = (open[c].as_mut(), finite[c]) {
            let o = ep.opp;
            if o < vs.len() {
                let ds = track.signed_delta_s(vs[c].coord.s, vs[o].coord.s);
                if ds.abs() < ep.min_ds.abs() {
                    ep.min_ds = ds;
                    ep.dt_at_min = vs[c].coord.t - vs[o].coord.t;
                }
            }
        }
        if k.attack_entries > prev[c].0 {
            if let Some(b) = in_att {
                let o = b.opponent as usize;
                if o < vs.len() {
                    let gap = track.signed_delta_s(vs[c].coord.s, vs[o].coord.s);
                    let gap_prev = track.signed_delta_s(old[c], old[o]);
                    let (in_zone, d_brake) = ledger_braking(world, vs[c].coord.s);
                    let head = format!(
                        "{c},{o},{tick},EXIT,{:.1},{:?},{gap:.3},{gap_prev:.3},{:.3},{:.3},{:.3},{:.3},{},{:.1},{}",
                        vs[c].coord.s,
                        st.attack_kind,
                        vs[c].vehicle.state().forward_speed(),
                        vs[o].vehicle.state().forward_speed(),
                        st.a_str.unwrap_or(f64::NAN),
                        st.c_corner,
                        in_zone,
                        d_brake,
                        k.dive_entries > prev[c].1,
                    );
                    open[c] = Some(LedgerEp {
                        opp: o,
                        head,
                        q0: k.q_reached,
                        c0: k.completions,
                        a0: k.aborts,
                        entries: k.attack_entries,
                        min_ds: gap,
                        dt_at_min: vs[c].coord.t - vs[o].coord.t,
                    });
                }
            }
        }
        prev[c] = (k.attack_entries, k.dive_entries, k.q_reached, k.completions);
    }
}
