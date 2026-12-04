//! Unit tests of the room obligation (Phase 5 A+B, B2).

use super::*;
use crate::attack::{braking_ahead, next_corner_exit, power_limited};
use crate::driver::side_clamped;
use crate::interaction::{room_bound, side_clearance_target_with_room, SIDE_CLEARANCE_M};
use crate::risk::PairClearance;
use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile};
use sim_track::load_track;
use sim_vehicle::VehicleParams;

const SPEC_JSON: &str = include_str!("../../../../assets/vehicles/gt_proto_a.spec.json");
const HL: f64 = 2.4;
const HW: f64 = 0.95;
/// `0.95 + 0.95 + 0.6`.
const REQUIRED: f64 = 2.5;
const SUM_HL: f64 = 2.0 * HL;

struct Fx {
    track: Track,
    corridor: Corridor,
    trajectory: Trajectory,
    profile: SpeedProfile,
}

impl Fx {
    fn new() -> Fx {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("tracks")
            .join("aoyama_ring.track.json");
        let track = load_track(path).expect("bundled circuit loads");
        let params = VehicleParams::from_json_str(SPEC_JSON).expect("spec loads");
        let corridor = Corridor::from_track(&track, 2.0, 0.5 * params.dimensions.width, 0.20);
        let trajectory = Trajectory::reference(&corridor, &track, 2.0);
        let envelope = PerformanceEnvelope::from_params(&params);
        let profile = SpeedProfile::generate(&trajectory, &track, &envelope, 2.0);
        Fx {
            track,
            corridor,
            trajectory,
            profile,
        }
    }

    /// A straight station 300 m or more before the next braking point.
    fn station(&self) -> f64 {
        (0..(self.track.length() / 5.0) as usize)
            .map(|k| k as f64 * 5.0)
            .find(|&s| {
                power_limited(&self.track, &self.trajectory, &self.profile, s)
                    && braking_ahead(&self.track, &self.profile, s)
                        .start
                        .is_some_and(|d| d >= 300.0)
            })
            .expect("a straight before a braking zone")
    }

    fn ctx(&self, ego_s: f64) -> RoomCtx<'_> {
        RoomCtx {
            track: &self.track,
            trajectory: &self.trajectory,
            ego_s,
            ego_t: self.trajectory.t_at(ego_s),
            ego: EgoBody {
                half_length: HL,
                half_width: HW,
                yaw_rel: 0.0,
            },
            room_clearance: SIDE_CLEARANCE_M,
        }
    }

    fn exit(&self, s: f64) -> Option<f64> {
        next_corner_exit(&self.track, &self.trajectory, &self.profile, s)
    }
}

/// A car `ds` ahead of the ego and `dt` to its left (relative to the ego's lateral position).
fn car(fx: &Fx, ego_s: f64, id: u32, ds: f64, dt: f64) -> PerceivedCar {
    PerceivedCar {
        id,
        ds,
        t: fx.trajectory.t_at(ego_s) + dt,
        s_dot: 50.0,
        t_dot: 0.0,
        yaw_rel: 0.0,
        half_length: HL,
        half_width: HW,
    }
}

fn run(fx: &Fx, tr: &mut RoomTracker, ego_s: f64, cars: &[PerceivedCar]) -> RoomOut {
    tr.update(cars.iter().copied(), &fx.ctx(ego_s), &|| fx.exit(ego_s))
}

#[test]
fn room_bound_is_the_offset_form_of_the_obligation() {
    // X on the left holding q_X = +3.0: the defender's offset must be <= q_X - required.
    let (lo, hi) = room_bound(1.0, 3.0, 0.4, REQUIRED);
    assert_eq!(lo, f64::NEG_INFINITY);
    assert!((hi - (0.4 + 3.0 - REQUIRED)).abs() < 1e-12);
    // On the right: >= q_X + required.
    let (lo, hi) = room_bound(-1.0, -3.0, 0.4, REQUIRED);
    assert_eq!(hi, f64::INFINITY);
    assert!((lo - (0.4 - 3.0 + REQUIRED)).abs() < 1e-12);
}

/// U5: with X qualified on the left the defender's target is pushed to `q_X - required`; X 0.1 m
/// short of Q leaves no bound.
#[test]
fn a_qualified_attacker_pushes_the_target_and_one_short_of_q_leaves_no_bound() {
    let fx = Fx::new();
    let s = fx.station();
    let t_ego = fx.trajectory.t_at(s);
    let q_edge = SUM_HL - Q_OVERLAP_M;
    // Qualified: the nose 1.2 m past the tail (0.2 m more than needed), 3.0 m to the left.
    let mut tr = RoomTracker::default();
    let x = car(&fx, s, 7, -(q_edge - 0.2), 3.0);
    let out = run(&fx, &mut tr, s, &[x]);
    assert!(out.active);
    assert_eq!(out.bounds.0, f64::NEG_INFINITY);
    let q_x = x.t - fx.trajectory.t_at(fx.track.wrap_s(s + x.ds));
    let want = t_ego + q_x - REQUIRED;
    assert!(
        (out.bounds.1 - want).abs() < 1e-9,
        "{} vs {want}",
        out.bounds.1
    );
    // A target toward X is pushed back to the bound; one away from X is left alone (bitwise).
    let ego = EgoBody {
        half_length: HL,
        half_width: HW,
        yaw_rel: 0.0,
    };
    let toward = side_clearance_target_with_room(
        std::iter::empty(),
        &ego,
        t_ego,
        50.0,
        t_ego + 2.0,
        out.bounds,
        &PairClearance::NONE,
    );
    assert!((toward - want).abs() < 1e-9, "{toward} vs {want}");
    let away = t_ego - 1.0;
    assert_eq!(
        side_clearance_target_with_room(
            std::iter::empty(),
            &ego,
            t_ego,
            50.0,
            away,
            out.bounds,
            &PairClearance::NONE,
        )
        .to_bits(),
        away.to_bits()
    );
    // 0.1 m short of Q: nothing.
    let mut tr = RoomTracker::default();
    let short = car(&fx, s, 7, -(q_edge + 0.1), 3.0);
    let out = run(&fx, &mut tr, s, &[short]);
    assert!(!out.active);
    assert_eq!(out.bounds, (f64::NEG_INFINITY, f64::INFINITY));
    // The lateral half of the trigger: overlapping laterally (1.0 m < 1.9 m): nothing.
    let mut tr = RoomTracker::default();
    let beside = car(&fx, s, 7, -(q_edge - 0.2), 1.0);
    assert!(!run(&fx, &mut tr, s, &[beside]).active);
    // X on the right gives the lower bound.
    let mut tr = RoomTracker::default();
    let right = car(&fx, s, 7, -(q_edge - 0.2), -3.0);
    let out = run(&fx, &mut tr, s, &[right]);
    assert!(out.active && out.bounds.1 == f64::INFINITY && out.bounds.0 > f64::NEG_INFINITY);
}

/// The obligation is held while X stays in the zone and released when X falls back, is ahead by
/// the pass distance, is lost, or the defender passes the corner exit (and then X does not
/// trigger again while it stays beside).
#[test]
fn the_obligation_is_released_on_falling_back_passing_loss_and_the_corner_exit() {
    let fx = Fx::new();
    let s = fx.station();
    let q_edge = SUM_HL - Q_OVERLAP_M;
    let start = |tr: &mut RoomTracker| {
        let x = car(&fx, s, 7, -(q_edge - 0.2), 3.0);
        assert!(run(&fx, &mut *tr, s, &[x]).active);
    };
    // Held while it drifts back inside the hysteresis band (beyond the trigger, inside the
    // release).
    let mut tr = RoomTracker::default();
    start(&mut tr);
    let band = car(&fx, s, 7, -(q_edge + 1.0), 3.0);
    assert!(run(&fx, &mut tr, s, &[band]).active, "held in the band");
    // Falls back beyond sum_hl + 2 m: released.
    let back = car(
        &fx,
        s,
        7,
        -(SUM_HL + SIDE_KEEP_OUT_LONG_MARGIN_M + 0.1),
        3.0,
    );
    let out = run(&fx, &mut tr, s, &[back]);
    assert!(!out.active && out.bounds == (f64::NEG_INFINITY, f64::INFINITY));
    // Ahead by sum_hl + 3 m: released.
    let mut tr = RoomTracker::default();
    start(&mut tr);
    let ahead = car(&fx, s, 7, SUM_HL + COMPLETE_MARGIN_M, 3.0);
    assert!(!run(&fx, &mut tr, s, &[ahead]).active);
    // Lost from the view: released.
    let mut tr = RoomTracker::default();
    start(&mut tr);
    assert!(!run(&fx, &mut tr, s, &[]).active);
    // The defender passes the exit of its next corner plus the probe: released, and the same car
    // still beside does not trigger again.
    let mut tr = RoomTracker::default();
    start(&mut tr);
    let end = fx.exit(s).unwrap() + HOLD_PROBE_M;
    let s2 = fx.track.wrap_s(s + end + 1.0);
    let x2 = car(&fx, s2, 7, -(q_edge - 0.2), 3.0);
    assert!(
        !run(&fx, &mut tr, s2, &[x2]).active,
        "passed the corner exit"
    );
    assert!(
        !run(&fx, &mut tr, s2, &[x2]).active,
        "no immediate re-trigger"
    );
    // A different car triggers normally.
    let y = car(&fx, s2, 8, -(q_edge - 0.2), -3.0);
    assert!(run(&fx, &mut tr, s2, &[x2, y]).active);
}

/// The body-aware limit bound still wins over the room obligation, and that is a conflict.
#[test]
fn the_limit_bound_wins_over_the_room_and_counts_a_conflict() {
    let fx = Fx::new();
    let s = fx.station();
    let (right, left) = fx.corridor.limit_bounds(s);
    // A room bound that would push the target beyond the left limit.
    let room = (left + 3.0, f64::INFINITY);
    let wanted = fx.trajectory.t_at(s);
    let ego = EgoBody {
        half_length: HL,
        half_width: HW,
        yaw_rel: 0.0,
    };
    let clamped = side_clearance_target_with_room(
        std::iter::empty(),
        &ego,
        wanted,
        50.0,
        wanted,
        room,
        &PairClearance::NONE,
    );
    assert_eq!(
        clamped,
        left + 3.0,
        "the side clearance alone obeys the room"
    );
    let (t, _) = side_clamped(&fx.corridor, s, HW, clamped, crate::PathOwner::Scenario);
    assert!(
        t < left - HW,
        "the limit bound keeps the body inside: {t} (left {left})"
    );
    assert!(room_violated(t, room), "the room is overridden");
    assert!(!room_violated(t, (right, left)));
    // A satisfiable room is not violated by the limit bound.
    let room_ok = (right + 1.0, f64::INFINITY);
    assert!(!room_violated(wanted, room_ok));
    // The counter: a machine counts obligation ticks and conflicts.
    let mut m = crate::engagement::EngagementMachine::new();
    m.note_room(false);
    m.note_room(true);
    let c = m.status().counters;
    assert_eq!((c.room_obligation_ticks, c.room_conflicts), (2, 1));
}

/// No cars: nothing is tracked and the bounds are infinite (the solo path is untouched).
#[test]
fn without_cars_there_is_no_bound() {
    let fx = Fx::new();
    let s = fx.station();
    let mut tr = RoomTracker::default();
    for _ in 0..10 {
        let out = run(&fx, &mut tr, s, &[]);
        assert_eq!(
            out,
            RoomOut {
                bounds: (f64::NEG_INFINITY, f64::INFINITY),
                active: false
            }
        );
    }
}

/// Amendment R1: the defender's Q trigger keeps 1.0 m whatever its risk (a nose 0.5 m past the
/// tail triggers nothing: the attacker/defender mismatch), and its squeeze clearance follows
/// its own risk (`Σhw + 0.1 m` at `r = 1`, bitwise `+ 0.6 m` at `r = 0`).
#[test]
fn the_defender_trigger_is_not_scaled_but_its_clearance_follows_its_risk() {
    let fx = Fx::new();
    let s = fx.station();
    // 0.5 m past the tail: the attacker at r = 1 is qualified, the defender is not obliged.
    let mut tr = RoomTracker::default();
    let mismatch = car(&fx, s, 7, -(SUM_HL - 0.5), 3.0);
    assert!(
        !run(&fx, &mut tr, s, &[mismatch]).active,
        "defender keeps the 1.0 m threshold"
    );
    // The bound at the stricter geometry, for the two clearances.
    let bound = |clearance: f64| {
        let mut tr = RoomTracker::default();
        let mut ctx = fx.ctx(s);
        ctx.room_clearance = clearance;
        let x = car(&fx, s, 7, -(SUM_HL - Q_OVERLAP_M - 0.2), 3.0);
        let out = tr.update([x].into_iter(), &ctx, &|| fx.exit(s));
        assert!(out.active);
        out.bounds.1
    };
    let full = bound(crate::risk::room_clearance_m(0.0));
    let risky = bound(crate::risk::room_clearance_m(1.0));
    assert_eq!(
        full.to_bits(),
        bound(SIDE_CLEARANCE_M).to_bits(),
        "bitwise at r = 0"
    );
    assert!(
        (risky - full - 0.5).abs() < 1e-9,
        "the squeeze leaves 0.5 m less: {risky} {full}"
    );
}

#[test]
fn mirror_obligation_has_hysteresis_only_on_release() {
    let fx = Fx::new();
    let s = fx.station();
    let mut tracker = RoomTracker::default();
    tracker.set_mirror_rule(true);
    for (ds, active) in [
        (-MIRROR_MINUS_AXLE_M, true),
        (-MIRROR_MINUS_AXLE_M - 0.3, true),
        (-MIRROR_MINUS_AXLE_M - 0.6, false),
        (-MIRROR_MINUS_AXLE_M - 0.3, false),
    ] {
        assert_eq!(
            run(&fx, &mut tracker, s, &[car(&fx, s, 1, ds, 3.0)]).active,
            active
        );
    }
}
