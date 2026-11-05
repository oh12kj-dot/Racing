//! REJOIN fix fixtures (`docs/rejoin-fix.md` ADR-0014, section 10 = Amendment 3, binding).
//!
//! REJOIN fix fixtures (`docs/rejoin-fix.md` ADR-0014: section 10 = Amendment 3 and section 11 =
//! Amendment 4, both binding; section 11 replaces the rows named below).
//!
//! PREREGISTRATION (section 11, committed before any run of the revised fixtures). Every fixture is
//! `#[ignore]` and runs once on the new code and once on the old code (`7e8cb17`, a separate
//! worktree) where section 11 demands it. F-TOUCH counts as PASSED without a rerun (section 11.1: all
//! section 10.4 rows held at all six levels, the old code fails on them); only its set-up check changed.
//!
//! | Fixture | Start | Pass | Old code `7e8cb17` |
//! |---|---|---|---|
//! | F-TOUCH | straight s 330 at 50 m/s, body corner 0.06 / 0.5 / 1.5 m beyond the limit; consumables off and worn (g 0.85) | episodes 0; v >= 0.85 of the unobstructed run for 10 s; all wheels back within 10 s. SET-UP check: body beyond at the release tick within +-0.10 m of the level; peak body beyond is report only | fails (already run) |
//! | F-OFF | s 2055 (grass), 28 m/s, centre 1.5 m beyond the limit, worn | `abs(psi) < 45 deg`; peak beyond <= 8 m; all wheels back <= 20 s | fails (already run) |
//! | S1 | D1 pose, g 0.93 (wear 0.30, T 98 C), 8 cars at 2 s | finished <= 120 s, not Beached; 0 contacts | run once: finishes = non-discriminating |
//! | S2 | D1 pose, g 0.76 (`G_LOW`), 8 cars at 2 s | finished, or Beached <= 95 s; 0 contacts | run once, as S1 |
//! | F-BEACH | ego stopped on gravel s 2392, 6 m outside, heading 0, g 0.93; blocker held at brake 1.0 on the same t, centre 8 m ahead; 8 cars at 2 s, 120 s | Beached <= 95 s; on gravel, `d_in > 0.3`; `v < 0.1` from 5 s after; throttle 0 and brake >= 0.9 to the end; 0 contacts; traffic speed at the station >= 0.9 of a run without these cars | must fail (no Beached state; throttle > 0 or brake < 0.9 at the end) |
//! | D1 pose g 0.60 | D1 pose, g 0.60 | REPORT ONLY: finished or Beached | report |
//! | F-RUN | grass s 2340, 8 m out, 10 m/s, g 0.93, 8 cars at 2 s | never `v < 1` for > 5 s on gravel; finished <= 60 s | passed before: NON-DISCRIMINATING, regression check |
//! | F-RUN g 0.76 | same | REPORT: finished or Beached | passed (7 contact ticks) |
//! | F-DENSE | D1 pose, g 0.93, 23 cars at 1 s | blocked <= 45 s; finished <= 165 s; contacts reported | run once, as S1 |
//! | F-GRASS | stopped on grass s 2340, 6 m out, g 0.76, 8 cars at 2 s | finished <= 60 s; 0 contacts | control, exempt |
//!
//! D1 pose: stopped at s 2388.65, t -13.68, psi -113 deg (placed to +-0.5 m, +-5 deg), then 20 s of
//! scripted controls (steer -1.0, throttle 0.34, clutch 0, gear 1, brake 0; v and travel printed),
//! then released to the Driver, with traffic spawning at the release 250 m behind the station.
//! Whether a stranding fixture discriminates is decided by its single old-code run (section 11.2);
//! the races are the stranding discriminator either way.
//!
//! Every Beached car must also be on gravel with `d_in > 0.3 m`. Times count from the release.
//! Choices the contract leaves open (fixed here, before the run): the s 330 straight for
//! F-TOUCH, the 50 m/s speed, the unobstructed run being the same car on the racing line at
//! the same speed, "stations" being the unobstructed run's `(s, v)` samples interpolated, the
//! grace of 5 s after the Beached latch for the stop, and the F-BEACH baseline being the same traffic
//! with an ego far away and no blocker.
#![allow(dead_code)]

use sim_core::{
    ConsumablesConfig, ControlInput, DriverModel, RacingLine, VehicleEntry, VehicleId, World,
};
use sim_driver::projected_half_extents;
use sim_math::{wrap_angle, Rng, Vec2, Vec3};
use sim_track::{load_track, SurfaceKind, TrackCoord};
use sim_vehicle::WheelIndex;
use std::path::PathBuf;

// ---------------------------------------------------------------------------------------
// Preregistered constants
// ---------------------------------------------------------------------------------------

const SEED: u64 = 0x2E_102;
/// Control ticks per second.
const HZ: u64 = 60;

/// Worn tyres for F-TOUCH / F-OFF: grip factor 0.86 (probe: wear 0.7 at 90 C).
const WORN_WEAR: f64 = 0.7;
const WORN_TEMP_C: f64 = 90.0;

/// Grip targets (the nearest registered tyre state is used and printed).
const G_HIGH: f64 = 0.93;
const G_LOW: f64 = 0.76;
const G_BEACH: f64 = 0.60;

/// F-TOUCH.
const TOUCH_S: f64 = 330.0;
const TOUCH_SPEED_MPS: f64 = 50.0;
const TOUCH_LEVELS_M: [f64; 3] = [0.06, 0.5, 1.5];
const TOUCH_PEAK_TOL_M: f64 = 0.10;
const TOUCH_SPEED_FRACTION: f64 = 0.85;
const TOUCH_WINDOW_S: u64 = 10;
const TOUCH_WHEELS_BACK_S: u64 = 10;

/// F-OFF.
const OFF_S: f64 = 2055.0;
const OFF_SPEED_MPS: f64 = 28.0;
const OFF_CENTRE_BEYOND_M: f64 = 1.5;
const OFF_MAX_PSI_RAD: f64 = std::f64::consts::FRAC_PI_4;
const OFF_MAX_PEAK_M: f64 = 8.0;
const OFF_BACK_S: u64 = 20;

/// F-STRAND / F-BEACH / F-RUN / F-DENSE / F-GRASS.
const STRAND_S: f64 = 2392.0;
const STRAND_OUTSIDE_M: f64 = 6.0;
const GRASS_S: f64 = 2340.0;
const RUN_S: f64 = 2340.0;
const RUN_OUTSIDE_M: f64 = 8.0;
const RUN_SPEED_MPS: f64 = 10.0;
const TRAFFIC_SPEED_MPS: f64 = 50.0;
const TRAFFIC_FIRST_BEHIND_M: f64 = 250.0;
const SPACING_2S_M: f64 = 100.0;
const SPACING_1S_M: f64 = 50.0;
const STRAND_CARS: usize = 8;
const DENSE_CARS: usize = 23;
/// Full lock + throttle ticks that bring the rears to spin at release (start B of G0').
const RELEASE_OVERRIDE_TICKS: usize = 192;
const RELEASE_THROTTLE_FROM: usize = 132;

/// D1 pose (section 11.2): car 22 of the mixed race at tick 139410-141810.
const D1_S: f64 = 2388.65;
const D1_T: f64 = -13.68;
const D1_PSI_RAD: f64 = -113.0 * std::f64::consts::PI / 180.0;
const D1_POS_TOL_M: f64 = 0.5;
const D1_PSI_TOL_RAD: f64 = 5.0 * std::f64::consts::PI / 180.0;
/// 20 s of scripted controls after the placement.
const D1_SCRIPT_TICKS: u64 = 20 * 60;
const D1_STEER: f64 = -1.0;
const D1_THROTTLE: f64 = 0.34;
/// Tyres of S1 / F-DENSE (g about 0.93).
const D1_WEAR: f64 = 0.30;
const D1_TEMP_C: f64 = 98.0;
/// F-BEACH blocker: centre this far ahead of the ego, same t, held at brake 1.0.
const BLOCKER_AHEAD_M: f64 = 8.0;
const BEACH_BRAKE_MIN: f64 = 0.9;
const TOUCH_SETUP_TOL_M: f64 = 0.10;

const S1_FINISH_S: u64 = 120;
const S2_DONE_S: u64 = 95;
const BEACH_BY_S: u64 = 95;
const BEACH_RUN_S: u64 = 120;
const BEACH_STOP_GRACE_S: u64 = 5;
const BEACH_V_MPS: f64 = 0.1;
const BEACH_D_IN_M: f64 = 0.3;
const TRAFFIC_RATIO: f64 = 0.9;
const RUN_FINISH_S: u64 = 60;
const RUN_GRAVEL_STOP_S: u64 = 5;
const DENSE_BLOCKED_S: u64 = 45;
const DENSE_FINISH_S: u64 = 165;
const DENSE_RUN_S: u64 = 175;
const GRASS_FINISH_S: u64 = 60;

// ---------------------------------------------------------------------------------------
// Harness
// ---------------------------------------------------------------------------------------

fn track_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/tracks/aoyama_ring.track.json")
}

fn config(wear: f64, temp_c: f64) -> ConsumablesConfig {
    let mut c = ConsumablesConfig::race_default();
    c.start_tyre_wear = wear;
    c.start_tyre_temp_c = temp_c;
    c
}

fn world(cfg: Option<ConsumablesConfig>) -> World {
    let mut w = World::new(load_track(track_path()).expect("Aoyama loads"));
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    w.set_consumables(cfg);
    w
}

fn model() -> DriverModel {
    DriverModel {
        error_rate: 0.0,
        ..DriverModel::balanced()
    }
}

fn spawn_rolling(w: &mut World, s: f64, t: f64, speed: f64) -> usize {
    let i = w.vehicles().len();
    let race = Rng::from_seed(SEED);
    let id = w
        .spawn_with_driver_rolling(
            sim_core::variants::variant_params(0),
            s,
            t,
            model(),
            sim_core::rng::driver_rng(&race, VehicleId(i)),
            speed,
        )
        .expect("spawn");
    assert_eq!(id, VehicleId(i));
    i
}

fn limits(w: &World, s: f64) -> (f64, f64) {
    w.racing_line().unwrap().corridor().limit_bounds(s)
}

/// Body yaw relative to the track tangent [rad].
fn psi(w: &World, i: usize) -> f64 {
    let e = &w.vehicles()[i];
    let frame = w.track().frame_at(e.coord.s);
    let tan_yaw = (-frame.tangent.z).atan2(frame.tangent.x);
    wrap_angle(e.vehicle.state().yaw() - tan_yaw)
}

fn within(w: &World, i: usize) -> bool {
    let e = &w.vehicles()[i];
    w.track()
        .is_within_limits(TrackCoord::new(e.coord.s, e.coord.t))
}

/// The largest distance any wheel contact point is beyond the limits [m] (negative: all inside).
fn wheel_beyond(w: &World, i: usize) -> f64 {
    let e = &w.vehicles()[i];
    let st = e.vehicle.state();
    let params = e.vehicle.params();
    let mut worst = f64::NEG_INFINITY;
    for wi in WheelIndex::ALL {
        let (centre, _) = e.vehicle.wheel_world_transform(wi);
        let contact = centre - st.up() * params.tyre_radius(wi);
        let (c, _, _) = w.track().world_to_track_checked(contact, Some(e.coord.s));
        let (right, left) = limits(w, c.s);
        worst = worst.max((right - c.t).max(c.t - left));
    }
    worst
}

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

fn contact(a: &VehicleEntry, b: &VehicleEntry) -> bool {
    let (a, b) = (Obb::of(a), Obb::of(b));
    let delta = b.c - a.c;
    [a.f, a.r, b.f, b.r]
        .iter()
        .map(|&axis| delta.dot(axis).abs() - a.radius(axis) - b.radius(axis))
        .fold(f64::NEG_INFINITY, f64::max)
        < 0.0
}

/// The side (`-1` right, `+1` left) on which the run-off at `s` is gravel at 6 m outside.
fn gravel_side(w: &World, s: f64) -> f64 {
    let (right, left) = limits(w, s);
    let on = |t: f64| w.track().surface_at(TrackCoord::new(s, t));
    if on(right - STRAND_OUTSIDE_M) == SurfaceKind::Gravel {
        -1.0
    } else if on(left + STRAND_OUTSIDE_M) == SurfaceKind::Gravel {
        1.0
    } else {
        panic!("no gravel 6 m outside at s {s}");
    }
}

/// Centre `t` at `outside` metres beyond the limit on `side`.
fn t_outside(w: &World, s: f64, side: f64, outside: f64) -> f64 {
    let (right, left) = limits(w, s);
    if side < 0.0 {
        right - outside
    } else {
        left + outside
    }
}

/// How far the innermost body point of car `i` is beyond the limit (`d_in`, true state) [m].
fn d_in(w: &World, i: usize) -> f64 {
    let e = &w.vehicles()[i];
    let d = e.vehicle.params().dimensions;
    let (_, ext) = projected_half_extents(0.5 * d.length, 0.5 * d.width, psi(w, i));
    let (right, left) = limits(w, e.coord.s);
    (right - (e.coord.t + ext)).max((e.coord.t - ext) - left)
}

/// How far the outermost body corner of car `i` is beyond the nearer limit [m].
fn body_beyond(w: &World, i: usize) -> f64 {
    let e = &w.vehicles()[i];
    let d = e.vehicle.params().dimensions;
    let (_, ext) = projected_half_extents(0.5 * d.length, 0.5 * d.width, psi(w, i));
    let (right, left) = limits(w, e.coord.s);
    (right - (e.coord.t - ext)).max((e.coord.t + ext) - left)
}

/// One car's log over a run (ticks count from the release).
#[derive(Default)]
struct Log {
    ticks: u64,
    contacts: u64,
    peak_beyond: f64,
    peak_body: f64,
    max_abs_psi: f64,
    first_back: Option<u64>,
    finished_at: Option<u64>,
    stopped_total: u64,
    stopped_run: u64,
    stopped_longest: u64,
    gravel_stopped_run: u64,
    gravel_stopped_longest: u64,
    blocked_run: u64,
    blocked_longest: u64,
    episodes: u32,
    crawls: u32,
    beached_at: Option<u64>,
    first_crawl_tick_sim: Option<u64>,
    beached_on_gravel: bool,
    beached_d_in: f64,
    /// Largest |v| from `BEACH_STOP_GRACE_S` after the latch.
    v_after_beached_max: f64,
    /// Throttle of the last tick.
    last_throttle: f64,
    /// Brake of the last tick.
    last_brake: f64,
    /// Largest throttle / smallest brake from the Beached latch on.
    max_throttle_after_beached: f64,
    min_brake_after_beached: f64,
    /// Body beyond the limit at the release tick (F-TOUCH set-up check).
    body_at_release: f64,
    speed: Vec<(f64, f64)>,
}

impl Log {
    fn new() -> Log {
        Log {
            peak_beyond: f64::NEG_INFINITY,
            peak_body: f64::NEG_INFINITY,
            min_brake_after_beached: f64::INFINITY,
            ..Default::default()
        }
    }

    fn observe(&mut self, w: &World, i: usize) {
        let k = self.ticks;
        self.ticks += 1;
        let e = &w.vehicles()[i];
        let v = e.vehicle.state().forward_speed();
        let beyond = wheel_beyond(w, i);
        self.peak_beyond = self.peak_beyond.max(beyond);
        self.peak_body = self.peak_body.max(body_beyond(w, i));
        self.max_abs_psi = self.max_abs_psi.max(psi(w, i).abs());
        if beyond <= 0.0 && self.first_back.is_none() {
            self.first_back = Some(k);
        }
        self.last_throttle = e.vehicle.state().last_input.throttle;
        self.last_brake = e.vehicle.state().last_input.brake;
        let d = w.driver(VehicleId(i)).unwrap();
        let (active, episodes) = d.rejoin_status();
        self.episodes = episodes;
        self.crawls = self.crawls.max(d.rejoin_crawls());
        if self.beached_at.is_none() && d.beached().is_some() {
            self.beached_at = Some(k);
            self.first_crawl_tick_sim = d.beached().map(|b| b.first_crawl_tick);
            self.beached_on_gravel = w.track().surface_at(e.coord) == SurfaceKind::Gravel;
            self.beached_d_in = d_in(w, i);
        }
        if self.beached_at.is_some() {
            self.max_throttle_after_beached = self
                .max_throttle_after_beached
                .max(e.vehicle.state().last_input.throttle);
            self.min_brake_after_beached = self
                .min_brake_after_beached
                .min(e.vehicle.state().last_input.brake);
        }
        if let Some(b) = self.beached_at {
            if k >= b + BEACH_STOP_GRACE_S * HZ {
                self.v_after_beached_max = self.v_after_beached_max.max(v.abs());
            }
        }
        if self.finished_at.is_none() && self.beached_at.is_none() {
            if episodes > 0 && !active && within(w, i) {
                self.finished_at = Some(k);
            }
            if v.abs() < 1.0 {
                self.stopped_total += 1;
                self.stopped_run += 1;
                self.stopped_longest = self.stopped_longest.max(self.stopped_run);
                if w.track().surface_at(e.coord) == SurfaceKind::Gravel {
                    self.gravel_stopped_run += 1;
                    self.gravel_stopped_longest =
                        self.gravel_stopped_longest.max(self.gravel_stopped_run);
                } else {
                    self.gravel_stopped_run = 0;
                }
            } else {
                self.stopped_run = 0;
                self.gravel_stopped_run = 0;
            }
            if d.rejoin_telemetry().1 {
                self.blocked_run += 1;
                self.blocked_longest = self.blocked_longest.max(self.blocked_run);
            } else {
                self.blocked_run = 0;
            }
        }
        self.speed.push((e.coord.s, v));
        for j in 0..w.vehicles().len() {
            if j != i && contact(&w.vehicles()[i], &w.vehicles()[j]) {
                self.contacts += 1;
            }
        }
    }

    /// Seconds from the release to `tick`.
    fn secs(t: Option<u64>) -> String {
        t.map_or("never".to_string(), |k| {
            format!("{:.1} s", k as f64 / HZ as f64)
        })
    }
}

fn step_free(w: &mut World) {
    let none: Vec<Option<ControlInput>> = vec![None; w.vehicles().len()];
    w.step_sim_tick_with_overrides(&none);
}

// ---------------------------------------------------------------------------------------
// Scripted set-up
// ---------------------------------------------------------------------------------------

/// Turns the stopped-or-slow car 0 to the track-relative heading `target` (full lock towards
/// the target, launch throttle), then brakes it to a standstill. Car 0 only.
fn scripted_turn(w: &mut World, target: f64) {
    const TOL: f64 = 5.0_f64 * std::f64::consts::PI / 180.0;
    if target.abs() > TOL {
        let steer = if target < 0.0 { 1.0 } else { -1.0 };
        for k in 0..9000 {
            if wrap_angle(psi(w, 0) - target).abs() < TOL {
                break;
            }
            assert!(k < 8999, "scripted turn did not reach {target}");
            w.step_sim_tick_with_overrides(&[Some(ControlInput {
                steer,
                throttle: 0.6,
                brake: 0.0,
                clutch: 0.3,
                gear: 1,
                drs: false,
            })]);
        }
    }
    for k in 0..6000 {
        if w.vehicles()[0].vehicle.state().forward_speed().abs() < 0.3 && k > 10 {
            break;
        }
        w.step_sim_tick_with_overrides(&[Some(ControlInput {
            steer: 0.0,
            throttle: 0.0,
            brake: 1.0,
            clutch: 0.0,
            gear: 1,
            drs: false,
        })]);
    }
}

/// A world with car 0 stopped `outside` metres beyond the limit at `s`, heading `heading`
/// relative to the track. The scripted turn drifts the car sideways, so the spawn offset is
/// corrected (up to ten trials, deterministic) until the turn ends within 0.5 m of the goal.
fn stopped_car(cfg: ConsumablesConfig, s: f64, outside: f64, heading: f64) -> World {
    let probe = world(Some(cfg));
    let side = gravel_side(&probe, s);
    let goal = t_outside(&probe, s, side, outside);
    let mut t0 = goal;
    for trial in 0..10 {
        let mut w = world(Some(cfg));
        spawn_rolling(&mut w, s, t0, 0.0);
        scripted_turn(&mut w, heading);
        let t_end = w.vehicles()[0].coord.t;
        if (t_end - goal).abs() < 0.5 {
            println!(
                "stopped car: heading {heading:.3} at s {:.1}, t {t_end:.2} (goal {goal:.2}) after {trial} corrections, surface {:?}",
                w.vehicles()[0].coord.s,
                w.track().surface_at(w.vehicles()[0].coord)
            );
            return w;
        }
        t0 += goal - t_end;
    }
    panic!("the scripted turn could not be placed at t {goal}");
}

/// Adds `n` Driver cars rolling on the racing line behind station `s_front`, `spacing` apart.
fn add_traffic(w: &mut World, s_front: f64, n: usize, spacing: f64) {
    for k in 0..n {
        let s = w
            .track()
            .wrap_s(s_front - TRAFFIC_FIRST_BEHIND_M - k as f64 * spacing);
        let t = w.racing_line().unwrap().trajectory().t_at(s);
        spawn_rolling(w, s, t, TRAFFIC_SPEED_MPS);
    }
}

// ---------------------------------------------------------------------------------------
// Scenarios
// ---------------------------------------------------------------------------------------

/// The (wear, temp) at wear 0.7 whose grip factor is closest to `target`.
fn state_for_g(target: f64) -> (f64, f64) {
    let c = ConsumablesConfig::race_default().compound.unwrap();
    let mut best = (0.7, 90.0, f64::INFINITY);
    for temp in 30..=95 {
        let t = f64::from(temp);
        let e = (c.grip_factor(t, 0.7) - target).abs();
        if e < best.2 {
            best = (0.7, t, e);
        }
    }
    (best.0, best.1)
}

/// The (wear, temp, g) whose grip factor is closest to `target` (grid: wear 0..0.9, T 30..95 C).
fn state_for_g_any(target: f64) -> (f64, f64, f64) {
    let c = ConsumablesConfig::race_default().compound.unwrap();
    let mut best = (0.0, 90.0, f64::INFINITY);
    for wi in 0..=18 {
        for temp in 30..=95 {
            let (wear, t) = (0.05 * f64::from(wi), f64::from(temp));
            let e = (c.grip_factor(t, wear) - target).abs();
            if e < best.2 - 1e-12 {
                best = (wear, t, e);
            }
        }
    }
    (best.0, best.1, c.grip_factor(best.1, best.0))
}

/// Tyre config for a grip target, printing the state used.
fn cfg_for_g(target: f64) -> ConsumablesConfig {
    let (wear, temp, g) = state_for_g_any(target);
    println!("tyres for g {target}: wear {wear:.2}, T {temp} C, g {g:.4}");
    config(wear, temp)
}

/// Collects checks, prints all of them, and fails at the end if any did not hold.
struct Verdict {
    name: &'static str,
    rows: Vec<(String, bool)>,
}

impl Verdict {
    fn new(name: &'static str) -> Verdict {
        Verdict {
            name,
            rows: Vec::new(),
        }
    }
    fn check(&mut self, what: impl Into<String>, ok: bool) {
        self.rows.push((what.into(), ok));
    }
    /// Prints the table; asserts when `strict`.
    fn finish(self) {
        let all = self.rows.iter().all(|r| r.1);
        for (what, ok) in &self.rows {
            println!("  [{}] {what}", if *ok { "PASS" } else { "FAIL" });
        }
        println!(
            "VERDICT {}: {}",
            self.name,
            if all { "PASS" } else { "FAIL" }
        );
        assert!(all, "{} failed", self.name);
    }
}

fn override_car0(w: &mut World, ctl: ControlInput) {
    let mut o: Vec<Option<ControlInput>> = vec![None; w.vehicles().len()];
    o[0] = Some(ctl);
    w.step_sim_tick_with_overrides(&o);
}

/// How car 0 starts.
#[derive(Clone, Copy)]
enum Start {
    /// At rest `outside` m beyond the limit at `s`, heading along the track; full lock with
    /// the rears spinning for the first 192 ticks (start B), then the Driver.
    RestB { s: f64, outside: f64 },
    /// At rest, released to the Driver at once.
    Rest { s: f64, outside: f64 },
    /// Rolling at `speed`, `outside` m beyond the limit, heading along the track.
    Rolling { s: f64, outside: f64, speed: f64 },
    /// Baseline: on the racing line far from the traffic, at 50 m/s.
    Away { s: f64 },
    /// Section 11.2: stopped at the D1 pose, 20 s of scripted controls, then the Driver.
    D1Pose,
}

struct Scenario {
    cfg: ConsumablesConfig,
    start: Start,
    /// Station of the traffic (cars spawn behind it).
    traffic_s: f64,
    traffic_n: usize,
    spacing: f64,
    seconds: u64,
    /// F-BEACH: a blocker (car 1) held at brake 1.0, `BLOCKER_AHEAD_M` ahead of the ego.
    blocker: bool,
}

struct Outcome {
    log: Log,
    /// Speed of traffic car `k` (index 1 + k) the first time it passes `STRAND_S`.
    pass_speed: Vec<Option<f64>>,
}

fn side_any(w: &World, s: f64) -> f64 {
    let (right, left) = limits(w, s);
    let _ = left;
    // The run-off surface is the same on both sides of a section; use the right side.
    let _ = right;
    -1.0
}

/// A world with only car 0, at the D1 pose after 20 s of scripted controls (printed).
fn d1_pose_world(cfg: ConsumablesConfig) -> World {
    let (mut s0, mut t0) = (D1_S, D1_T);
    for trial in 0..10 {
        let mut w = world(Some(cfg));
        spawn_rolling(&mut w, s0, t0, 0.0);
        scripted_turn(&mut w, D1_PSI_RAD);
        let (s_end, t_end, p_end) = {
            let e = &w.vehicles()[0];
            (e.coord.s, e.coord.t, psi(&w, 0))
        };
        let ds = w.track().signed_delta_s(s_end, D1_S);
        let ok = ds.abs() <= D1_POS_TOL_M
            && (t_end - D1_T).abs() <= D1_POS_TOL_M
            && wrap_angle(p_end - D1_PSI_RAD).abs() <= D1_PSI_TOL_RAD;
        println!(
            "D1 pose trial {trial}: s {s_end:.2} t {t_end:.2} psi {:.1} deg (goal s {D1_S} t {D1_T} psi -113), ok {ok}",
            p_end.to_degrees()
        );
        if ok {
            let start = w.vehicles()[0].vehicle.state().position;
            for k in 0..D1_SCRIPT_TICKS {
                override_car0(
                    &mut w,
                    ControlInput {
                        steer: D1_STEER,
                        throttle: D1_THROTTLE,
                        brake: 0.0,
                        clutch: 0.0,
                        gear: 1,
                        drs: false,
                    },
                );
                if (k + 1) % (5 * HZ) == 0 {
                    let e = &w.vehicles()[0];
                    println!(
                        "D1 script {:>2} s: v {:.3} m/s, travel {:.3} m, s {:.2} t {:.2} psi {:.1} deg",
                        (k + 1) / HZ,
                        e.vehicle.state().forward_speed(),
                        (e.vehicle.state().position - start).length(),
                        e.coord.s,
                        e.coord.t,
                        psi(&w, 0).to_degrees()
                    );
                }
            }
            return w;
        }
        s0 += w.track().signed_delta_s(s_end, D1_S);
        t0 += D1_T - t_end;
    }
    panic!("the D1 pose could not be placed");
}

fn run(sc: &Scenario) -> Outcome {
    let mut w = match sc.start {
        Start::D1Pose => d1_pose_world(sc.cfg),
        _ => world(Some(sc.cfg)),
    };
    match sc.start {
        Start::D1Pose => {}
        Start::RestB { s, outside } | Start::Rest { s, outside } => {
            let side = side_any(&w, s);
            let t = t_outside(&w, s, side, outside);
            spawn_rolling(&mut w, s, t, 0.0);
        }
        Start::Rolling { s, outside, speed } => {
            let side = side_any(&w, s);
            let t = t_outside(&w, s, side, outside);
            spawn_rolling(&mut w, s, t, speed);
        }
        Start::Away { s } => {
            let s = w.track().wrap_s(s);
            let t = w.racing_line().unwrap().trajectory().t_at(s);
            spawn_rolling(&mut w, s, t, TRAFFIC_SPEED_MPS);
        }
    }
    if sc.blocker {
        let s = w.vehicles()[0].coord.s;
        let t = w.vehicles()[0].coord.t;
        let sb = w.track().wrap_s(s + BLOCKER_AHEAD_M);
        spawn_rolling(&mut w, sb, t, 0.0);
    }
    let first_traffic = w.vehicles().len();
    add_traffic(&mut w, sc.traffic_s, sc.traffic_n, sc.spacing);
    if let Start::RestB { .. } = sc.start {
        for k in 0..RELEASE_OVERRIDE_TICKS {
            override_car0(
                &mut w,
                ControlInput {
                    steer: 1.0,
                    throttle: if k >= RELEASE_THROTTLE_FROM { 0.5 } else { 0.0 },
                    brake: 0.0,
                    clutch: 0.0,
                    gear: 1,
                    drs: false,
                },
            );
        }
    }
    let mut log = Log::new();
    let n = w.vehicles().len();
    let mut prev_s: Vec<f64> = w.vehicles().iter().map(|e| e.coord.s).collect();
    let mut pass_speed: Vec<Option<f64>> = vec![None; n - first_traffic];
    for _ in 0..sc.seconds * HZ {
        if sc.blocker {
            let mut o: Vec<Option<ControlInput>> = vec![None; n];
            o[1] = Some(ControlInput {
                steer: 0.0,
                throttle: 0.0,
                brake: 1.0,
                clutch: 0.0,
                gear: 1,
                drs: false,
            });
            w.step_sim_tick_with_overrides(&o);
        } else {
            step_free(&mut w);
        }
        log.observe(&w, 0);
        for j in first_traffic..n {
            let e = &w.vehicles()[j];
            let before = w.track().signed_delta_s(prev_s[j], STRAND_S);
            let after = w.track().signed_delta_s(e.coord.s, STRAND_S);
            if pass_speed[j - first_traffic].is_none()
                && before >= 0.0
                && after <= 0.0
                && before < 50.0
            {
                pass_speed[j - first_traffic] = Some(e.vehicle.state().forward_speed());
            }
            prev_s[j] = e.coord.s;
        }
    }
    Outcome { log, pass_speed }
}

fn report(label: &str, o: &Outcome) {
    let l = &o.log;
    println!(
        "{label}: finished {} | beached {} (first crawl tick {:?}, on gravel {}, d_in {:.2}, v after {:.3}, throttle {:.2}, brake {:.2}, min brake after {:.2}, max throttle after {:.2}) | episodes {} crawls {} | contacts {} | stopped total {:.1} s longest {:.1} s (gravel longest {:.1} s) | blocked longest {:.1} s | peak beyond {:.2} m, |psi| max {:.0} deg, first all wheels back {}",
        Log::secs(l.finished_at),
        Log::secs(l.beached_at),
        l.first_crawl_tick_sim,
        l.beached_on_gravel,
        l.beached_d_in,
        l.v_after_beached_max,
        l.last_throttle,
        l.last_brake,
        l.min_brake_after_beached,
        l.max_throttle_after_beached,
        l.episodes,
        l.crawls,
        l.contacts,
        l.stopped_total as f64 / HZ as f64,
        l.stopped_longest as f64 / HZ as f64,
        l.gravel_stopped_longest as f64 / HZ as f64,
        l.blocked_longest as f64 / HZ as f64,
        l.peak_beyond,
        l.max_abs_psi.to_degrees(),
        Log::secs(l.first_back),
    );
}

fn within_s(t: Option<u64>, s: u64) -> bool {
    t.is_some_and(|k| k <= s * HZ)
}

/// A Beached car must be on gravel, fully outside, stopped, with no throttle.
fn beached_ok(l: &Log) -> bool {
    l.beached_at.is_some()
        && l.beached_on_gravel
        && l.beached_d_in > BEACH_D_IN_M
        && l.v_after_beached_max < BEACH_V_MPS
        && l.last_throttle == 0.0
}

fn strand_scenario(cfg: ConsumablesConfig, n: usize, spacing: f64, seconds: u64) -> Scenario {
    Scenario {
        cfg,
        start: Start::RestB {
            s: STRAND_S,
            outside: STRAND_OUTSIDE_M,
        },
        traffic_s: STRAND_S,
        traffic_n: n,
        spacing,
        seconds,
        blocker: false,
    }
}

/// S1 / S2 / F-DENSE / D1 g 0.60: the D1 pose (section 11.2).
fn d1_scenario(cfg: ConsumablesConfig, n: usize, spacing: f64, seconds: u64) -> Scenario {
    Scenario {
        start: Start::D1Pose,
        ..strand_scenario(cfg, n, spacing, seconds)
    }
}

/// Tyres of S1 / F-DENSE: wear 0.30, T 98 C.
fn d1_cfg_high() -> ConsumablesConfig {
    let c = ConsumablesConfig::race_default().compound.unwrap();
    println!(
        "tyres D1 g 0.93: wear {D1_WEAR}, T {D1_TEMP_C} C, g {:.4}",
        c.grip_factor(D1_TEMP_C, D1_WEAR)
    );
    config(D1_WEAR, D1_TEMP_C)
}

#[test]
#[ignore = "S1 from the D1 pose (docs/rejoin-fix.md 11.4)"]
fn f_strand_s1() {
    let o = run(&d1_scenario(
        d1_cfg_high(),
        STRAND_CARS,
        SPACING_2S_M,
        S1_FINISH_S + 10,
    ));
    report("S1", &o);
    let mut v = Verdict::new("F-STRAND S1");
    v.check(
        format!("back inside and finished <= {S1_FINISH_S} s"),
        within_s(o.log.finished_at, S1_FINISH_S),
    );
    v.check("not Beached", o.log.beached_at.is_none());
    v.check("0 contacts", o.log.contacts == 0);
    v.finish();
}

#[test]
#[ignore = "S2 from the D1 pose (docs/rejoin-fix.md 11.4)"]
fn f_strand_s2() {
    let o = run(&d1_scenario(
        cfg_for_g(G_LOW),
        STRAND_CARS,
        SPACING_2S_M,
        S2_DONE_S + 10,
    ));
    report("S2", &o);
    let mut v = Verdict::new("F-STRAND S2");
    v.check(
        format!("finished <= {S2_DONE_S} s"),
        within_s(o.log.finished_at, S2_DONE_S),
    );
    let beached = within_s(o.log.beached_at, S2_DONE_S);
    v.check(
        format!("or Beached <= {S2_DONE_S} s (on gravel, d_in > 0.3, stopped, throttle 0)"),
        within_s(o.log.finished_at, S2_DONE_S) || (beached && beached_ok(&o.log)),
    );
    v.check("0 contacts", o.log.contacts == 0);
    v.finish();
}

/// Traffic speed at `STRAND_S` of each car with the stranded car, against a run without it.
fn traffic_ratio(with: &Outcome, without: &Outcome) -> (f64, usize) {
    let mut worst = f64::INFINITY;
    let mut n = 0;
    for (a, b) in with.pass_speed.iter().zip(&without.pass_speed) {
        if let (Some(a), Some(b)) = (a, b) {
            worst = worst.min(a / b);
            n += 1;
        }
    }
    (worst, n)
}

#[test]
#[ignore = "F-BEACH (docs/rejoin-fix.md 11.3)"]
fn f_beach() {
    let cfg = cfg_for_g(G_HIGH);
    let mut sc = strand_scenario(cfg, STRAND_CARS, SPACING_2S_M, BEACH_RUN_S);
    sc.start = Start::Rest {
        s: STRAND_S,
        outside: STRAND_OUTSIDE_M,
    };
    sc.blocker = true;
    let o = run(&sc);
    report("F-BEACH", &o);
    let mut base = strand_scenario(cfg, STRAND_CARS, SPACING_2S_M, 60);
    base.start = Start::Away {
        s: STRAND_S + 1500.0,
    };
    let b = run(&base);
    let (ratio, n) = traffic_ratio(&o, &b);
    println!("traffic speed ratio at the station (worst of {n} cars): {ratio:.3}");
    let mut v = Verdict::new("F-BEACH");
    v.check(
        format!("Beached <= {BEACH_BY_S} s"),
        within_s(o.log.beached_at, BEACH_BY_S),
    );
    v.check(
        "on gravel, d_in > 0.3, v < 0.1 from 5 s after, throttle 0 at the end",
        beached_ok(&o.log),
    );
    v.check(
        format!("throttle 0 and brake >= {BEACH_BRAKE_MIN} from the latch to the end"),
        o.log.beached_at.is_some()
            && o.log.max_throttle_after_beached == 0.0
            && o.log.min_brake_after_beached >= BEACH_BRAKE_MIN,
    );
    v.check("0 contacts", o.log.contacts == 0);
    v.check(
        format!("traffic speed at the station >= {TRAFFIC_RATIO} of a run without these cars"),
        n == STRAND_CARS && ratio >= TRAFFIC_RATIO,
    );
    v.finish();
}

/// Report only (section 11.3): the D1 pose at g 0.60 ends finished or Beached.
#[test]
#[ignore = "D1 pose g 0.60, report only (docs/rejoin-fix.md 11.3)"]
fn f_d1_g060_report() {
    let o = run(&d1_scenario(
        cfg_for_g(G_BEACH),
        STRAND_CARS,
        SPACING_2S_M,
        BEACH_RUN_S,
    ));
    report("D1 pose g0.60 (report only)", &o);
}

fn run_scenario(cfg: ConsumablesConfig) -> Scenario {
    Scenario {
        cfg,
        start: Start::Rolling {
            s: RUN_S,
            outside: RUN_OUTSIDE_M,
            speed: RUN_SPEED_MPS,
        },
        traffic_s: RUN_S,
        traffic_n: STRAND_CARS,
        spacing: SPACING_2S_M,
        seconds: RUN_FINISH_S + 20,
        blocker: false,
    }
}

#[test]
#[ignore = "F-RUN g 0.93 (docs/rejoin-fix.md 10.4)"]
fn f_run() {
    let o = run(&run_scenario(cfg_for_g(G_HIGH)));
    report("F-RUN", &o);
    let mut v = Verdict::new("F-RUN");
    v.check(
        format!("never v < 1 for > {RUN_GRAVEL_STOP_S} s on gravel"),
        o.log.gravel_stopped_longest <= RUN_GRAVEL_STOP_S * HZ,
    );
    v.check(
        format!("finished <= {RUN_FINISH_S} s"),
        within_s(o.log.finished_at, RUN_FINISH_S),
    );
    v.finish();
}

#[test]
#[ignore = "F-RUN g 0.76, report (docs/rejoin-fix.md 10.4)"]
fn f_run_g076() {
    let o = run(&run_scenario(cfg_for_g(G_LOW)));
    report("F-RUN g0.76", &o);
    let mut v = Verdict::new("F-RUN g 0.76");
    v.check(
        "outcome finished or Beached",
        o.log.finished_at.is_some() || beached_ok(&o.log),
    );
    v.finish();
}

#[test]
#[ignore = "F-DENSE from the D1 pose (docs/rejoin-fix.md 11.4)"]
fn f_dense() {
    let o = run(&d1_scenario(
        d1_cfg_high(),
        DENSE_CARS,
        SPACING_1S_M,
        DENSE_RUN_S,
    ));
    report("F-DENSE", &o);
    println!("contacts reported: {}", o.log.contacts);
    let mut v = Verdict::new("F-DENSE");
    v.check(
        format!("blocked <= {DENSE_BLOCKED_S} s"),
        o.log.blocked_longest <= DENSE_BLOCKED_S * HZ,
    );
    v.check(
        format!("finished <= {DENSE_FINISH_S} s"),
        within_s(o.log.finished_at, DENSE_FINISH_S),
    );
    v.finish();
}

#[test]
#[ignore = "F-GRASS control (docs/rejoin-fix.md 10.4)"]
fn f_grass() {
    let sc = Scenario {
        cfg: cfg_for_g(G_LOW),
        start: Start::Rest {
            s: GRASS_S,
            outside: STRAND_OUTSIDE_M,
        },
        traffic_s: GRASS_S,
        traffic_n: STRAND_CARS,
        spacing: SPACING_2S_M,
        seconds: GRASS_FINISH_S + 20,
        blocker: false,
    };
    let o = run(&sc);
    report("F-GRASS", &o);
    let mut v = Verdict::new("F-GRASS");
    v.check(
        format!("finished <= {GRASS_FINISH_S} s"),
        within_s(o.log.finished_at, GRASS_FINISH_S),
    );
    v.check("0 contacts", o.log.contacts == 0);
    v.finish();
}

// ---------------------------------------------------------------------------------------
// F-OFF and F-TOUCH
// ---------------------------------------------------------------------------------------

#[test]
#[ignore = "F-OFF (docs/rejoin-fix.md 10.4)"]
fn f_off() {
    let mut w = world(Some(config(WORN_WEAR, WORN_TEMP_C)));
    let side = side_any(&w, OFF_S);
    let hw = 0.5 * sim_core::variants::variant_params(0).dimensions.width;
    // Centre `OFF_CENTRE_BEYOND_M` beyond the limit; the whole body is outside.
    let t = t_outside(&w, OFF_S, side, OFF_CENTRE_BEYOND_M);
    spawn_rolling(&mut w, OFF_S, t, OFF_SPEED_MPS);
    let start_surface = w.track().surface_at(w.vehicles()[0].coord);
    let mut log = Log::new();
    for _ in 0..(OFF_BACK_S + 15) * HZ {
        step_free(&mut w);
        log.observe(&w, 0);
    }
    println!(
        "F-OFF: surface at start {:?}, half width {hw:.3}, peak beyond {:.2} m, |psi| max {:.0} deg, wheels back {}, episodes {}, contacts {}",
        start_surface,
        log.peak_beyond,
        log.max_abs_psi.to_degrees(),
        Log::secs(log.first_back),
        log.episodes,
        log.contacts
    );
    let mut v = Verdict::new("F-OFF");
    v.check(
        "no spin (|psi| < 45 deg)",
        log.max_abs_psi < OFF_MAX_PSI_RAD,
    );
    v.check(
        format!("peak beyond <= {OFF_MAX_PEAK_M} m"),
        log.peak_beyond <= OFF_MAX_PEAK_M,
    );
    v.check(
        format!("all wheels back <= {OFF_BACK_S} s"),
        within_s(log.first_back, OFF_BACK_S),
    );
    v.finish();
}

/// A car on the racing line (baseline) or with the outermost body corner `level` m beyond the
/// limit (aligned with the track), at `TOUCH_S`, 50 m/s.
fn touch_run(cfg: Option<ConsumablesConfig>, level: Option<f64>) -> Log {
    let mut w = world(cfg);
    let t = match level {
        None => w.racing_line().unwrap().trajectory().t_at(TOUCH_S),
        Some(level) => {
            let hw = 0.5 * sim_core::variants::variant_params(0).dimensions.width;
            let (right, _) = limits(&w, TOUCH_S);
            right + hw - level
        }
    };
    spawn_rolling(&mut w, TOUCH_S, t, TOUCH_SPEED_MPS);
    let mut log = Log::new();
    log.body_at_release = body_beyond(&w, 0);
    for _ in 0..(TOUCH_WINDOW_S + 5) * HZ {
        step_free(&mut w);
        log.observe(&w, 0);
    }
    log
}

/// The baseline speed at station `s` (linear interpolation over its samples).
fn speed_at(base: &[(f64, f64)], s: f64) -> f64 {
    let i = base.partition_point(|p| p.0 < s);
    if i == 0 {
        base[0].1
    } else if i >= base.len() {
        base[base.len() - 1].1
    } else {
        let (a, b) = (base[i - 1], base[i]);
        a.1 + (b.1 - a.1) * (s - a.0) / (b.0 - a.0).max(1e-9)
    }
}

#[test]
#[ignore = "F-TOUCH (docs/rejoin-fix.md 10.4)"]
fn f_touch() {
    let mut v = Verdict::new("F-TOUCH");
    for (label, cfg) in [
        ("consumables off", None),
        ("worn g 0.85", Some(config(WORN_WEAR, WORN_TEMP_C))),
    ] {
        let base = touch_run(cfg, None);
        for level in TOUCH_LEVELS_M {
            let l = touch_run(cfg, Some(level));
            let window = (TOUCH_WINDOW_S * HZ) as usize;
            let worst = l
                .speed
                .iter()
                .take(window)
                .map(|&(s, vv)| vv / speed_at(&base.speed, s))
                .fold(f64::INFINITY, f64::min);
            println!(
                "F-TOUCH {label} level {level}: body at release {:.3} m, peak body (report) {:.3} m, episodes {}, worst speed ratio {worst:.3}, wheels back {}, contacts {}",
                l.body_at_release,
                l.peak_body,
                l.episodes,
                Log::secs(l.first_back),
                l.contacts
            );
            v.check(
                format!("{label} {level}: set-up: body beyond at the release tick within {TOUCH_SETUP_TOL_M} m of the level"),
                (l.body_at_release - level).abs() <= TOUCH_SETUP_TOL_M,
            );
            v.check(format!("{label} {level}: episodes 0"), l.episodes == 0);
            v.check(
                format!("{label} {level}: speed >= {TOUCH_SPEED_FRACTION} of unobstructed for {TOUCH_WINDOW_S} s"),
                worst >= TOUCH_SPEED_FRACTION,
            );
            v.check(
                format!("{label} {level}: all wheels back within {TOUCH_WHEELS_BACK_S} s"),
                within_s(l.first_back, TOUCH_WHEELS_BACK_S),
            );
        }
    }
    v.finish();
}

// ---------------------------------------------------------------------------------------
// Probe (set-up check; not a verdict)
// ---------------------------------------------------------------------------------------

#[test]
#[ignore = "probe: prints the grip factor of the registered tyre states"]
fn probe_grip_factors() {
    let c = ConsumablesConfig::race_default().compound.unwrap();
    for w in [0.0, 0.5, 0.7, 0.8, 0.9] {
        for t in [30.0, 35.0, 40.0, 45.0, 50.0, 60.0, 90.0] {
            println!("wear {w} T {t}: g {:.4}", c.grip_factor(t, w));
        }
    }
}

/// Read-only trace of the F-OFF set-up (the user's option 1 after failure 2; no verdict, no
/// production change). `F_OFF_TRACE_FRESH=1` selects unworn tyres, otherwise the F-OFF state.
#[test]
#[ignore = "probe: per-tick trace of the F-OFF set-up (report only)"]
fn probe_f_off_trace() {
    let fresh = std::env::var("F_OFF_TRACE_FRESH").is_ok();
    let cfg = if fresh {
        config(0.0, 90.0)
    } else {
        config(WORN_WEAR, WORN_TEMP_C)
    };
    let mut w = world(Some(cfg));
    let side = side_any(&w, OFF_S);
    let t = t_outside(&w, OFF_S, side, OFF_CENTRE_BEYOND_M);
    spawn_rolling(&mut w, OFF_S, t, OFF_SPEED_MPS);
    println!("side {side:+.0}; t_start {t:.3}");
    println!("k sec s t beyond d_in psi_deg v yaw_rate surf steer thr brk rj ep g_min af_deg ar_deg uf ur");
    let (mut last_active, mut last_ep) = (false, 0);
    for k in 0..(35 * HZ) {
        step_free(&mut w);
        let e = &w.vehicles()[0];
        let st = e.vehicle.state();
        let (active, ep) = w.driver(VehicleId(0)).unwrap().rejoin_status();
        let dense = k < 10 * HZ;
        if k % (if dense { 3 } else { 30 }) == 0 || active != last_active || ep != last_ep {
            let g = st.consumables.as_ref().map_or(1.0, |c| {
                c.tyres.iter().map(|x| x.grip_factor).fold(1.0, f64::min)
            });
            let a = |i: usize| st.wheels[i].slip_angle.to_degrees();
            let u = |i: usize| st.wheels[i].grip_usage;
            println!(
                "{k} {:.2} {:.1} {:.2} {:.2} {:.2} {:.1} {:.2} {:.3} {:?} {:.2} {:.2} {:.2} {} {} {:.3} {:.1} {:.1} {:.2} {:.2}",
                k as f64 / HZ as f64,
                e.coord.s,
                e.coord.t,
                wheel_beyond(&w, 0),
                d_in(&w, 0),
                psi(&w, 0).to_degrees(),
                st.forward_speed(),
                st.angular_velocity.y,
                w.track().surface_at(e.coord),
                st.last_input.steer,
                st.last_input.throttle,
                st.last_input.brake,
                active as u8,
                ep,
                g,
                0.5 * (a(0) + a(1)),
                0.5 * (a(2) + a(3)),
                u(0).max(u(1)),
                u(2).max(u(3)),
            );
        }
        last_active = active;
        last_ep = ep;
    }
}

/// Read-only control for the F-OFF second excursion: the same worn tyres, never placed off the
/// track (racing line, two starts), 35 s. Report only.
#[test]
#[ignore = "probe: F-OFF control from the racing line (report only)"]
fn probe_f_off_control() {
    for (s0, v0) in [(2110.0, 27.0), (2900.0, 50.0)] {
        for (name, cfg) in [
            ("worn", config(WORN_WEAR, WORN_TEMP_C)),
            ("fresh", config(0.0, 90.0)),
        ] {
            let mut w = world(Some(cfg));
            let t = w.racing_line().unwrap().trajectory().t_at(s0);
            spawn_rolling(&mut w, s0, t, v0);
            let (mut first_out, mut peak, mut peak_s, mut max_psi) =
                (None, f64::NEG_INFINITY, 0.0, 0.0_f64);
            let mut brake_s = None;
            for k in 0..(35 * HZ) {
                step_free(&mut w);
                let e = &w.vehicles()[0];
                let b = wheel_beyond(&w, 0);
                if b > 0.0 && first_out.is_none() {
                    first_out = Some((k, e.coord.s, e.vehicle.state().forward_speed()));
                }
                if b > peak {
                    peak = b;
                    peak_s = e.coord.s;
                }
                if e.coord.s > 3150.0
                    && e.coord.s < 3300.0
                    && brake_s.is_none()
                    && e.vehicle.state().last_input.brake > 0.1
                {
                    brake_s = Some((e.coord.s, e.vehicle.state().forward_speed()));
                }
                max_psi = max_psi.max(psi(&w, 0).abs());
            }
            let (_, ep) = w.driver(VehicleId(0)).unwrap().rejoin_status();
            println!(
                "start s {s0} v {v0} {name}: first wheel out {first_out:?}; peak beyond {peak:.2} m at s {peak_s:.0}; |psi| max {:.0} deg; episodes {ep}; braking for s~3300 from {brake_s:?}",
                max_psi.to_degrees()
            );
        }
    }
}
