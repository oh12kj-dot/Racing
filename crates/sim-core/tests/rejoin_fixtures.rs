//! REJOIN-1 fixtures (Phase 5 Amendment 4 §4, `docs/rejoin.md`). Preregistered: committed
//! before their first run.
//!
//! A car is placed 10 m outside the right track limit on a straight. For a heading error a
//! scripted override (the Driver's own longitudinal output, the steering held at full right
//! lock, away from the track) turns it at walking pace; then it is braked to a standstill and
//! released to its Driver. Pass: within 30 s of the release the car is within the limits with
//! the rejoin finished, and no contact occurs. The traffic fixture adds a car on the racing
//! line 120 m behind: the off-track car must not enter the limits before that car is ahead of
//! it, and must rejoin within 30 s after.

use sim_math::DetMath;
use sim_core::{ControlInput, DriverModel, RacingLine, VehicleEntry, VehicleId, World};
use sim_math::{wrap_angle, Rng, Vec2, Vec3};
use sim_track::{load_track, TrackCoord};
use std::path::PathBuf;

const SEED: u64 = 0x2E_101;
/// Distance of the off-track car's centre outside the right limit [m].
const OUTSIDE_M: f64 = 10.0;
/// The rejoin must finish within this after the release [ticks] (30 s).
const REJOIN_DEADLINE_TICKS: u64 = 1800;
/// The traffic car starts this far behind on the racing line [m].
const TRAFFIC_BEHIND_M: f64 = 120.0;
/// Heading tolerance of the scripted turn [rad].
const TURN_TOL_RAD: f64 = 5.0_f64 * std::f64::consts::PI / 180.0;
/// Scripted turn: throttle, clutch, and the speed below which the stop is complete.
const TURN_THROTTLE: f64 = 0.5;
const TURN_CLUTCH: f64 = 0.3;
const STOP_SPEED_MPS: f64 = 0.3;

fn world() -> World {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads");
    let mut w = World::new(track);
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    w
}

/// The first station whose racing line is straight from 50 m behind to 300 m ahead.
fn straight_station(w: &World) -> f64 {
    let line = w.racing_line().unwrap();
    let len = w.track().length();
    (0..(len / 10.0) as usize)
        .map(|k| k as f64 * 10.0)
        .find(|&s| {
            (-5..=30).all(|j| {
                let x = w.track().wrap_s(s + j as f64 * 10.0);
                line.trajectory().curvature_at(x).abs() < 1.0e-3
            })
        })
        .expect("a straight")
}

fn model() -> DriverModel {
    DriverModel {
        error_rate: 0.0,
        ..DriverModel::balanced()
    }
}

fn spawn(w: &mut World, s: f64, t: f64, i: usize) {
    let race = Rng::from_seed(SEED);
    let id = w
        .spawn_with_driver(
            sim_core::variants::variant_params(0),
            s,
            t,
            model(),
            sim_core::rng::driver_rng(&race, VehicleId(i)),
        )
        .expect("spawn");
    assert_eq!(id, VehicleId(i));
}

/// Body yaw relative to the track tangent [rad].
fn psi(w: &World, i: usize) -> f64 {
    let e = &w.vehicles()[i];
    let frame = w.track().frame_at(e.coord.s);
    let tan_yaw = (-frame.tangent.z).datan2(frame.tangent.x);
    wrap_angle(e.vehicle.state().yaw() - tan_yaw)
}

fn within(w: &World, i: usize) -> bool {
    let e = &w.vehicles()[i];
    w.track()
        .is_within_limits(TrackCoord::new(e.coord.s, e.coord.t))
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

/// Turns car 0 to the track-relative heading `target` (full right lock, the Driver's own
/// longitudinal output capped), then stops it. Other cars are held still meanwhile.
fn scripted_turn(w: &mut World, target: f64) {
    let n = w.vehicles().len();
    let hold = |w: &World, i: usize| -> ControlInput {
        let last = w.driver(VehicleId(i)).unwrap().last_input();
        ControlInput {
            throttle: 0.0,
            brake: 1.0,
            ..last
        }
    };
    if target.abs() > TURN_TOL_RAD {
        for k in 0..6000 {
            if wrap_angle(psi(w, 0) - target).abs() < TURN_TOL_RAD {
                break;
            }
            assert!(k < 5999, "scripted turn did not reach {target}");
            // The Driver does not run under an override, so the turn sets every control.
            let mut ov: Vec<Option<ControlInput>> = (0..n).map(|i| Some(hold(w, i))).collect();
            ov[0] = Some(ControlInput {
                steer: 1.0, // full right lock (`ControlInput`: +1 is right)
                throttle: TURN_THROTTLE,
                brake: 0.0,
                clutch: TURN_CLUTCH,
                gear: 1,
                drs: false,
            });
            w.step_sim_tick_with_overrides(&ov);
        }
    }
    for k in 0..6000 {
        if w.vehicles()[0].vehicle.state().forward_speed().abs() < STOP_SPEED_MPS && k > 10 {
            break;
        }
        let ov: Vec<Option<ControlInput>> = (0..n).map(|i| Some(hold(w, i))).collect();
        w.step_sim_tick_with_overrides(&ov);
    }
}

/// Runs until car 0 has rejoined (within the limits, rejoin inactive). Returns the ticks
/// after the release, the first tick car 0 was within the limits, and whether any contact
/// occurred, plus per tick the hook's verdict.
struct Outcome {
    rejoined_after: Option<u64>,
    first_within: Option<u64>,
    contact: bool,
    rejoin_started: u32,
    traffic_ahead_at: Option<u64>,
}

fn run_released(w: &mut World) -> Outcome {
    let n = w.vehicles().len();
    let mut o = Outcome {
        rejoined_after: None,
        first_within: None,
        contact: false,
        rejoin_started: 0,
        traffic_ahead_at: None,
    };
    let none: Vec<Option<ControlInput>> = vec![None; n];
    for k in 0..(REJOIN_DEADLINE_TICKS + 1800) {
        w.step_sim_tick_with_overrides(&none);
        let d = w.driver(VehicleId(0)).unwrap();
        let (active, episodes) = d.rejoin_status();
        o.rejoin_started = episodes;
        if within(w, 0) && o.first_within.is_none() {
            o.first_within = Some(k);
        }
        if n > 1 && o.traffic_ahead_at.is_none() {
            let a = &w.vehicles()[0];
            let b = &w.vehicles()[1];
            if w.track().signed_delta_s(a.coord.s, b.coord.s) > 0.0 {
                o.traffic_ahead_at = Some(k);
            }
        }
        for j in 1..n {
            if contact(&w.vehicles()[0], &w.vehicles()[j]) {
                o.contact = true;
            }
        }
        if o.rejoined_after.is_none() && episodes > 0 && !active && within(w, 0) {
            o.rejoined_after = Some(k);
            if n == 1 {
                break;
            }
        }
        if o.rejoined_after.is_some()
            && o.traffic_ahead_at.is_some()
            && k > o.rejoined_after.unwrap() + 120
        {
            break;
        }
    }
    o
}

/// The released state: `OUTSIDE_M` outside the right limit at `heading`. The scripted turn
/// drifts the car sideways, so the spawn offset is corrected (deterministically, up to ten
/// trials) until the turn ends within 0.5 m of the registered position.
fn solo(heading: f64) -> Outcome {
    let probe = world();
    let s = straight_station(&probe);
    let (right, _) = probe.racing_line().unwrap().corridor().limit_bounds(s);
    let goal = right - OUTSIDE_M;
    let mut t0 = goal;
    for trial in 0..10 {
        let mut w = world();
        spawn(&mut w, s, t0, 0);
        scripted_turn(&mut w, heading);
        let t_end = w.vehicles()[0].coord.t;
        if (t_end - goal).abs() < 0.5 {
            assert!(!within(&w, 0), "the car starts outside the limits");
            println!("heading {heading:.3}: released at t {t_end:.2} (goal {goal:.2}) after {trial} corrections");
            return run_released(&mut w);
        }
        t0 += goal - t_end;
    }
    panic!("the scripted turn could not be placed at {goal}");
}

fn assert_rejoined(o: &Outcome, label: &str) {
    assert!(o.rejoin_started >= 1, "{label}: the rejoin started");
    let k = o
        .rejoined_after
        .unwrap_or_else(|| panic!("{label}: never rejoined"));
    assert!(
        k <= REJOIN_DEADLINE_TICKS,
        "{label}: rejoined after {k} ticks"
    );
    assert!(!o.contact, "{label}: contact");
    println!("{label}: rejoined {k} ticks after the release");
}

#[test]
fn rejoin_from_outside_heading_0() {
    assert_rejoined(&solo(0.0), "heading 0");
}

#[test]
fn rejoin_from_outside_heading_90_away_from_the_track() {
    assert_rejoined(&solo(-std::f64::consts::FRAC_PI_2), "heading -90");
}

#[test]
fn rejoin_from_outside_heading_180() {
    assert_rejoined(&solo(std::f64::consts::PI), "heading 180");
}

#[test]
fn rejoin_waits_for_traffic_approaching_from_behind() {
    let mut w = world();
    let s = straight_station(&w);
    let (right, _) = w.racing_line().unwrap().corridor().limit_bounds(s);
    spawn(&mut w, s, right - OUTSIDE_M, 0);
    let s_b = w.track().wrap_s(s - TRAFFIC_BEHIND_M);
    let t_b = w.racing_line().unwrap().trajectory().t_at(s_b);
    spawn(&mut w, s_b, t_b, 1);
    let o = run_released(&mut w);
    let ahead = o.traffic_ahead_at.expect("the traffic car passes");
    let entered = o.first_within.expect("the car enters the limits");
    assert!(
        entered > ahead,
        "entered the limits at {entered} before the traffic car was ahead at {ahead}"
    );
    let k = o.rejoined_after.expect("rejoined");
    assert!(
        k <= ahead + REJOIN_DEADLINE_TICKS,
        "rejoined {k} ticks, traffic ahead at {ahead}"
    );
    assert!(!o.contact, "contact");
    println!("traffic: ahead at {ahead}, entered at {entered}, rejoined at {k}");
}
