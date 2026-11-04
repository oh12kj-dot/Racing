//! REJOIN fix harness (`docs/rejoin-fix.md`, ADR-0014). Current content: the tyre/probe
//! helpers and the G0 traction-floor measurement (`docs/rejoin-fix-results.md`). The fixtures
//! F-TOUCH, F-OFF, F-STRAND, F-RUN and F-DENSE are NOT written or preregistered yet: the work
//! stopped at G0 (no floor in the contract's set unsticks a car at g 0.60). The constants and
//! the helpers (scripted turn, stopped car, traffic, per-car log) below are set-up code kept
//! for that later preregistration; nothing here is a verdict.
#![allow(dead_code)]

use sim_core::{
    ConsumablesConfig, ControlInput, DriverModel, RacingLine, VehicleEntry, VehicleId, World,
};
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
/// Stranded-car tyres (F-STRAND, F-RUN, F-DENSE): wear 0.7 at 50 C (g about 0.76).
const STRAND_WEAR: f64 = 0.7;
const STRAND_TEMP_C: f64 = 50.0;

/// F-TOUCH levels: the outermost wheel beyond the limit [m].
const TOUCH_LEVELS_M: [f64; 3] = [0.06, 0.5, 1.5];
/// F-TOUCH: accepted band of the measured peak around the level [m].
const TOUCH_PEAK_TOL_M: f64 = 0.10;
/// F-TOUCH: speed fraction of the unobstructed run, over the observation window.
const TOUCH_SPEED_FRACTION: f64 = 0.85;
const TOUCH_WINDOW_S: u64 = 10;
const TOUCH_WHEELS_BACK_S: u64 = 10;

/// F-OFF: station, speed, placement.
const OFF_S: f64 = 2055.0;
const OFF_SPEED_MPS: f64 = 28.0;
/// Centre beyond the limit [m] (the whole body is outside).
const OFF_CENTRE_BEYOND_M: f64 = 1.5;
const OFF_MAX_PSI_RAD: f64 = std::f64::consts::FRAC_PI_4;
const OFF_MAX_PEAK_M: f64 = 8.0;
const OFF_BACK_S: u64 = 20;

/// F-STRAND / F-RUN / F-DENSE.
const STRAND_S: f64 = 2392.0;
const STRAND_OUTSIDE_M: f64 = 6.0;
const RUN_S: f64 = 2340.0;
const RUN_OUTSIDE_M: f64 = 8.0;
const RUN_SPEED_MPS: f64 = 10.0;
const TRAFFIC_SPEED_MPS: f64 = 50.0;
/// Traffic is spawned this far behind the stranded car, then spaced by 2 s (100 m) or 1 s
/// (50 m) at `TRAFFIC_SPEED_MPS`.
const TRAFFIC_FIRST_BEHIND_M: f64 = 250.0;
const SPACING_2S_M: f64 = 100.0;
const SPACING_1S_M: f64 = 50.0;
const STRAND_CARS: usize = 8;
const DENSE_CARS: usize = 23;
const FINISH_S: u64 = 60;
const DENSE_FINISH_S: u64 = 90;
const STOPPED_TOTAL_S: u64 = 15;
const STOPPED_LONGEST_S: u64 = 15;
const DENSE_BLOCKED_S: u64 = 45;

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

/// One car's log over a run.
#[derive(Default)]
struct Log {
    ticks: u64,
    contact: bool,
    peak_beyond: f64,
    max_abs_psi: f64,
    first_back: Option<u64>,
    finished_at: Option<u64>,
    stopped_total: u64,
    stopped_run: u64,
    stopped_longest: u64,
    blocked_run: u64,
    blocked_longest: u64,
    episodes: u32,
    speed: Vec<(f64, f64)>,
    min_speed: f64,
}

impl Log {
    fn new() -> Log {
        Log {
            peak_beyond: f64::NEG_INFINITY,
            min_speed: f64::INFINITY,
            ..Default::default()
        }
    }

    fn observe(&mut self, w: &World, i: usize) {
        let k = self.ticks;
        self.ticks += 1;
        let e = &w.vehicles()[i];
        let v = e.vehicle.state().forward_speed();
        self.min_speed = self.min_speed.min(v);
        let beyond = wheel_beyond(w, i);
        self.peak_beyond = self.peak_beyond.max(beyond);
        self.max_abs_psi = self.max_abs_psi.max(psi(w, i).abs());
        if beyond <= 0.0 && self.first_back.is_none() {
            self.first_back = Some(k);
        }
        let d = w.driver(VehicleId(i)).unwrap();
        let (active, episodes) = d.rejoin_status();
        self.episodes = episodes;
        if self.finished_at.is_none() {
            if episodes > 0 && !active && within(w, i) {
                self.finished_at = Some(k);
            }
            if v.abs() < 1.0 {
                self.stopped_total += 1;
                self.stopped_run += 1;
                self.stopped_longest = self.stopped_longest.max(self.stopped_run);
            } else {
                self.stopped_run = 0;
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
                self.contact = true;
            }
        }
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
// Probes (set-up checks and calibration; not verdicts)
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

// ---------------------------------------------------------------------------------------
// G0 (docs/rejoin-fix.md 3.4): the traction floor. A straight start on gravel at s 2392 with
// the unstick command (steer 0, gear 1, clutch 0, throttle = floor), 30 s, distance covered.
// ---------------------------------------------------------------------------------------

fn g0_distance(wear: f64, temp_c: f64, throttle: f64, seconds: u64) -> (f64, f64) {
    let cfg = config(wear, temp_c);
    let mut w = world(Some(cfg));
    let side = gravel_side(&w, STRAND_S);
    let t = t_outside(&w, STRAND_S, side, STRAND_OUTSIDE_M);
    spawn_rolling(&mut w, STRAND_S, t, 0.0);
    let p0 = w.vehicles()[0].vehicle.state().position;
    let mut peak = 0.0_f64;
    for _ in 0..seconds * HZ {
        w.step_sim_tick_with_overrides(&[Some(ControlInput {
            steer: 0.0,
            throttle,
            brake: 0.0,
            clutch: 0.0,
            gear: 1,
            drs: false,
        })]);
        peak = peak.max(w.vehicles()[0].vehicle.state().forward_speed());
    }
    let p1 = w.vehicles()[0].vehicle.state().position;
    ((p1 - p0).length(), peak)
}

#[test]
#[ignore = "probe: stopped car on gravel under constant controls"]
fn probe_gravel_start() {
    let side_probe = world(None);
    let side = gravel_side(&side_probe, STRAND_S);
    let (wear, temp) = (0.9, 30.0);
    for (throttle, clutch, gear) in [
        (0.5, 0.0, 1),
        (1.0, 0.0, 1),
        (0.5, 0.3, 1),
        (1.0, 0.3, 1),
        (0.5, 0.6, 1),
        (1.0, 0.6, 1),
        (0.5, 0.0, 2),
    ] {
        let mut w = world(Some(config(wear, temp)));
        let t = t_outside(&w, STRAND_S, side, STRAND_OUTSIDE_M);
        spawn_rolling(&mut w, STRAND_S, t, 0.0);
        println!(
            "throttle {throttle} clutch {clutch} gear {gear} surface {:?}",
            w.track().surface_at(w.vehicles()[0].coord)
        );
        for k in 0..(20 * HZ) {
            w.step_sim_tick_with_overrides(&[Some(ControlInput {
                steer: 0.0,
                throttle,
                brake: 0.0,
                clutch,
                gear,
                drs: false,
            })]);
            if k % 120 == 0 {
                let st = w.vehicles()[0].vehicle.state();
                println!(
                    "  k {k} v {:.3} spin_rear {:.2} {:.2} slip_rear {:.3} {:.3} fx_rear {:.0} {:.0} load_rear {:.0}",
                    st.forward_speed(),
                    st.wheels[2].spin,
                    st.wheels[3].spin,
                    st.wheels[2].slip_ratio,
                    st.wheels[3].slip_ratio,
                    st.wheels[2].force_long,
                    st.wheels[3].force_long,
                    st.wheels[2].load,
                );
            }
        }
    }
}

#[test]
#[ignore = "G0 supplement: fine throttle scan around the spin threshold (diagnostic)"]
fn g0_fine_scan() {
    for (label, wear, temp) in [("g0.60", 0.9, 30.0), ("g0.90", 0.5, 90.0)] {
        for k in 0..=12 {
            let throttle = 0.26 + 0.01 * f64::from(k);
            let (d, vmax) = g0_distance(wear, temp, throttle, 30);
            println!("{label} throttle {throttle:.2}: {d:.1} m in 30 s, peak speed {vmax:.2} m/s");
        }
    }
}

#[test]
#[ignore = "G0: traction floor measurement (docs/rejoin-fix.md 3.4)"]
fn g0_straight_start_on_gravel() {
    let c = ConsumablesConfig::race_default().compound.unwrap();
    for (label, wear, temp) in [
        ("g1.00", 0.0, 90.0),
        ("g0.85", WORN_WEAR, WORN_TEMP_C),
        ("g0.70", 0.7, 40.0),
        ("g0.60", 0.9, 30.0),
    ] {
        println!("{label}: g {:.4}", c.grip_factor(temp, wear));
        for throttle in [0.05, 0.10, 0.15, 0.20, 0.25, 0.30, 0.35, 0.40, 0.50] {
            let (d, vmax) = g0_distance(wear, temp, throttle, 30);
            println!("  throttle {throttle:.2}: {d:.1} m in 30 s, peak speed {vmax:.2} m/s");
        }
    }
}

// ---------------------------------------------------------------------------------------
// D2 (docs/rejoin-fix.md 8.3): read-only force balance on gravel. Constant throttle, steer 0,
// gear 1, clutch 0, from rest at s 2392, 6 m outside. Prints once per second the speed, the four
// longitudinal tyre forces, wheel spins, loads, rear slip and the net longitudinal force. It
// decides nothing; the production code is not involved.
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

#[test]
#[ignore = "D2: gravel force balance (docs/rejoin-fix.md 8.3), prints"]
fn d2_gravel_force_balance() {
    let c = ConsumablesConfig::race_default().compound.unwrap();
    let (w75, t75) = state_for_g(0.75);
    println!("G0 trace (probe_gravel_start / g0_fine_scan 'g0.60') tyre state: wear 0.9, T 30 C, g {:.4}", c.grip_factor(30.0, 0.9));
    for (label, wear, temp) in [
        ("g1.00", 0.0, 90.0),
        ("g0.75", w75, t75),
        ("g0.60", 0.9, 30.0),
    ] {
        for throttle in [0.5, 0.30] {
            let mut w = world(Some(config(wear, temp)));
            let side = gravel_side(&w, STRAND_S);
            let t = t_outside(&w, STRAND_S, side, STRAND_OUTSIDE_M);
            spawn_rolling(&mut w, STRAND_S, t, 0.0);
            println!(
                "== {label} (wear {wear}, T {temp}, g {:.4}) throttle {throttle} surface {:?}",
                c.grip_factor(temp, wear),
                w.track().surface_at(w.vehicles()[0].coord)
            );
            let mut v_prev = 0.0;
            for k in 0..(15 * HZ) {
                w.step_sim_tick_with_overrides(&[Some(ControlInput {
                    steer: 0.0,
                    throttle,
                    brake: 0.0,
                    clutch: 0.0,
                    gear: 1,
                    drs: false,
                })]);
                let st = w.vehicles()[0].vehicle.state();
                let v = st.forward_speed();
                if (k + 1) % HZ == 0 {
                    let net: f64 = st.wheels.iter().map(|x| x.force_long).sum();
                    println!(
                        "  t {:>2}s v {:.3} dv/dt {:+.3} net_fx {:+.0} | fx {:+.0} {:+.0} {:+.0} {:+.0} | spin {:.1} {:.1} {:.1} {:.1} | load {:.0} {:.0} {:.0} {:.0} | slip_rear {:.2} {:.2}",
                        (k + 1) / HZ,
                        v,
                        (v - v_prev) * HZ as f64,
                        net,
                        st.wheels[0].force_long,
                        st.wheels[1].force_long,
                        st.wheels[2].force_long,
                        st.wheels[3].force_long,
                        st.wheels[0].spin,
                        st.wheels[1].spin,
                        st.wheels[2].spin,
                        st.wheels[3].spin,
                        st.wheels[0].load,
                        st.wheels[1].load,
                        st.wheels[2].load,
                        st.wheels[3].load,
                        st.wheels[2].slip_ratio,
                        st.wheels[3].slip_ratio,
                    );
                    println!(
                        "      fy {:+.0} {:+.0} {:+.0} {:+.0} | pitch {:+.4} rad, vel ({:+.3} {:+.3} {:+.3}), yaw rate {:+.4}, steer angles {:+.4} {:+.4}",
                        st.wheels[0].force_lat,
                        st.wheels[1].force_lat,
                        st.wheels[2].force_lat,
                        st.wheels[3].force_lat,
                        st.pitch(),
                        st.velocity.x,
                        st.velocity.y,
                        st.velocity.z,
                        st.angular_velocity.y,
                        st.wheels[0].steer_angle,
                        st.wheels[1].steer_angle,
                    );
                }
                v_prev = v;
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// G0' (docs/rejoin-fix.md 8.3): the real Driver (REJOIN slip-regulated unstick) on gravel at
// s 2392, 6 m outside, heading 0, 30 s from release. Start A: wheels straight, at rest.
// Start B: steer at full lock with the rears spinning (overrides for 4 s, longer than the 3 s
// stuck timer), then the Driver alone. Distance = straight-line displacement over the 30 s.
// Requirement: >= 30 m at g 0.93 and g 0.75 for both starts; g 0.60 is report only.
// ---------------------------------------------------------------------------------------

/// The (wear, temp) whose grip factor is closest to `target` (grid: wear 0..0.9, T 30..95 C).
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

/// Returns (distance [m], final speed, episodes, heading at release [rad], peak |yaw rate|
/// over the 30 s [rad/s]).
fn g0p_run(wear: f64, temp: f64, start_b: bool) -> (f64, f64, u32, f64, f64) {
    let mut w = world(Some(config(wear, temp)));
    let side = gravel_side(&w, STRAND_S);
    let t = t_outside(&w, STRAND_S, side, STRAND_OUTSIDE_M);
    spawn_rolling(&mut w, STRAND_S, t, 0.0);
    if start_b {
        // Full lock throughout; throttle only for the last second, so the rears are spinning
        // when Unstick begins (stuck timer 3 s) while the car has hardly yawed.
        for k in 0..(192) {
            w.step_sim_tick_with_overrides(&[Some(ControlInput {
                steer: 1.0,
                throttle: if k >= 132 { 0.5 } else { 0.0 },
                brake: 0.0,
                clutch: 0.0,
                gear: 1,
                drs: false,
            })]);
        }
    }
    let heading = psi(&w, 0);
    let p0 = w.vehicles()[0].vehicle.state().position;
    let mut peak_yaw = 0.0_f64;
    for _ in 0..(30 * HZ) {
        step_free(&mut w);
        peak_yaw = peak_yaw.max(w.vehicles()[0].vehicle.state().angular_velocity.y.abs());
    }
    let st = w.vehicles()[0].vehicle.state();
    let (_, episodes) = w.driver(VehicleId(0)).unwrap().rejoin_status();
    (
        (st.position - p0).length(),
        st.forward_speed(),
        episodes,
        heading,
        peak_yaw,
    )
}

#[test]
#[ignore = "G0': real-Driver slip-regulated unstick on gravel (docs/rejoin-fix.md 8.3), prints"]
fn g0p_unstick_on_gravel() {
    let c = ConsumablesConfig::race_default().compound.unwrap();
    let mut worst_required = f64::INFINITY;
    for (target, required) in [(0.93, true), (0.75, true), (0.60, false)] {
        let (wear, temp, g) = if target > 0.9 || target < 0.7 {
            state_for_g_any(target)
        } else {
            let (w7, t7) = state_for_g(target);
            (w7, t7, c.grip_factor(t7, w7))
        };
        for (name, start_b) in [("A straight", false), ("B full lock, rears spinning", true)] {
            let (d, v, episodes, heading, peak_yaw) = g0p_run(wear, temp, start_b);
            println!(
                "G0' g {g:.3} (wear {wear:.2}, T {temp}) start {name}: {d:.1} m in 30 s, final v {v:.2}, heading at release {:.0} deg, peak |yaw rate| {peak_yaw:.2} rad/s, episodes {episodes}{}",
                heading.to_degrees(),
                if required { "" } else { "  [report only]" }
            );
            if required {
                worst_required = worst_required.min(d);
            }
        }
    }
    println!("G0' worst required distance: {worst_required:.1} m (need >= 30)");
    assert!(worst_required >= 30.0, "G0' fails: {worst_required:.1} m");
}

#[test]
#[ignore = "G0' diagnostic trace (read-only): g 0.75 start A, per second"]
fn g0p_trace_g075_start_a() {
    let (wear, temp) = state_for_g(0.75);
    let mut w = world(Some(config(wear, temp)));
    let side = gravel_side(&w, STRAND_S);
    let t = t_outside(&w, STRAND_S, side, STRAND_OUTSIDE_M);
    spawn_rolling(&mut w, STRAND_S, t, 0.0);
    for k in 0..(30 * HZ) {
        step_free(&mut w);
        if k % 30 == 29 {
            let st = w.vehicles()[0].vehicle.state();
            let (cap, _) = w.driver(VehicleId(0)).unwrap().rejoin_telemetry();
            println!(
                "k {k:>4} v {:+.3} cap {cap:.3} steer_angle {:+.3} spin_rear {:.1} {:.1} slip_rear {:.2} {:.2} fx_rear {:.0} {:.0} yaw {:+.0} deg",
                st.forward_speed(),
                st.wheels[0].steer_angle,
                st.wheels[2].spin,
                st.wheels[3].spin,
                st.wheels[2].slip_ratio,
                st.wheels[3].slip_ratio,
                st.wheels[2].force_long,
                st.wheels[3].force_long,
                psi(&w, 0).to_degrees(),
            );
        }
    }
}

// ---------------------------------------------------------------------------------------
// D3 (docs/rejoin-fix.md 9.4, read-only): g 0.60 (wear 0.9, T 30 C), constant throttle 0.5 in
// gear 1 from rest on gravel. Per second: the world-frame sum of the four tyre forces
// (normal * load + forward * Fx + right * Fy, each wheel's forward/right = the body axes
// rotated by its steer angle, normal = body up: the contact frame is not exposed) plus
// gravity, against m * dv/dt of that tick (aero ignored: v ~ 0). Both steer-angle signs are
// shown; the one that closes is the right one.
// ---------------------------------------------------------------------------------------
#[test]
#[ignore = "D3: world-frame force balance at g 0.60 (docs/rejoin-fix.md 9.4), prints"]
fn d3_world_force_balance() {
    let mut w = world(Some(config(0.9, 30.0)));
    let side = gravel_side(&w, STRAND_S);
    let t = t_outside(&w, STRAND_S, side, STRAND_OUTSIDE_M);
    spawn_rolling(&mut w, STRAND_S, t, 0.0);
    let mut worst_rel = [0.0_f64; 2];
    for k in 0..(15 * HZ) {
        let v0 = w.vehicles()[0].vehicle.state().velocity;
        w.step_sim_tick_with_overrides(&[Some(ControlInput {
            steer: 0.0,
            throttle: 0.5,
            brake: 0.0,
            clutch: 0.0,
            gear: 1,
            drs: false,
        })]);
        let st = w.vehicles()[0].vehicle.state();
        let mass = st.consumables.as_ref().map_or(0.0, |c| c.mass_kg);
        let a = (st.velocity - v0) * HZ as f64;
        let ma = a * mass;
        let mut sums = [Vec3::ZERO; 2];
        let mut abs_sum = 0.0;
        // The state after the step holds this tick's forces; the body axes are the post-step
        // ones (a one-tick difference, negligible at these rates).
        for (idx, sign) in [1.0_f64, -1.0].into_iter().enumerate() {
            let (f, r, u) = (st.forward(), st.right(), st.up());
            let mut sum = Vec3::new(0.0, -mass * 9.81, 0.0);
            for wh in &st.wheels {
                if !wh.grounded {
                    continue;
                }
                let d = sign * wh.steer_angle;
                let fw = f * d.cos() + r * d.sin();
                let rt = r * d.cos() - f * d.sin();
                sum += u * wh.load + fw * wh.force_long + rt * wh.force_lat;
                abs_sum += wh.force_long.abs() + wh.force_lat.abs();
            }
            sums[idx] = sum;
        }
        let abs_sum = abs_sum / 2.0;
        for idx in 0..2 {
            let gap = sums[idx] - ma;
            let horiz = (gap.x * gap.x + gap.z * gap.z).sqrt();
            worst_rel[idx] = worst_rel[idx].max(horiz / abs_sum.max(1.0));
        }
        if (k + 1) % HZ == 0 {
            let h = |v: Vec3| (v.x * v.x + v.z * v.z).sqrt();
            println!(
                "t {:>2}s v_fwd {:+.3} | m*a horiz {:.0} N vert {:+.0} | sum(+steer) horiz {:.0} gap {:.0} | sum(-steer) horiz {:.0} gap {:.0} | sum|Fx|+|Fy| {:.0} | steer {:+.3}",
                (k + 1) / HZ,
                st.forward_speed(),
                h(ma),
                ma.y,
                h(sums[0]),
                h(sums[0] - ma),
                h(sums[1]),
                h(sums[1] - ma),
                abs_sum,
                st.wheels[0].steer_angle,
            );
        }
    }
    println!(
        "D3 worst per-tick horizontal gap / sum|tyre force|: +steer {:.3}, -steer {:.3}",
        worst_rel[0], worst_rel[1]
    );
}
