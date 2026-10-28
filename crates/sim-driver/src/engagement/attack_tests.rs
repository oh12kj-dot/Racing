//! Unit tests of the P5-B attack: trigger, Alongside, Complete, Abort and their rules
//! (`docs/phase-5-overtaking.md`).

use super::*;
use crate::attack::{braking_ahead, corner_ahead, on_straight};
use crate::perception::NeighbourTruth;
use crate::snapshot::SnapshotBuffer;
use crate::traffic_view::TrafficNoise;
use sim_math::Rng;
use sim_track::load_track;
use sim_vehicle::VehicleParams;

const SPEC_JSON: &str = include_str!("../../../../assets/vehicles/gt_proto_a.spec.json");
const HL: f64 = 2.4;
const HW: f64 = 0.95;
const V: f64 = 60.0;
/// Braking-pass scenes: the overlap must be reachable by the braking point at the measured
/// closing (Amendment 5 §1), which stays below the straight trigger.
const BRAKING_DS: f64 = 5.0;
const BRAKING_CLOSING: f64 = 0.9;
/// `0.95 + 0.95 + 0.6`: the lateral distance of the attack line from the lead.
const REQUIRED: f64 = 2.5;
const AGGRESSION: f64 = 0.5;

struct Fx {
    track: Track,
    corridor: Corridor,
    trajectory: Trajectory,
    envelope: PerformanceEnvelope,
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
            envelope,
            profile,
        }
    }

    fn stations(&self) -> impl Iterator<Item = f64> + '_ {
        (0..(self.track.length() / 5.0) as usize).map(|k| k as f64 * 5.0)
    }

    /// Gate G (realised path) for the attack line `sign * 2.5 m` from the reference line (a
    /// lead on the racing line) at `s`, as the machine checks it: the transition and the hold to the
    /// corner exit, with an abort station ahead.
    fn side_passes(&self, s: f64, sign: f64) -> bool {
        use crate::lateral::{GeometryCtx, KnotTable};
        let a = braking_ahead(&self.track, &self.profile, s);
        let (Some(d0), Some(d1)) = (a.start, a.end) else {
            return false;
        };
        let c = corner_ahead(&self.track, &self.trajectory, s, d0, d1);
        let offset = sign * REQUIRED;
        let l = offset_transition_length(offset, V, 0.25, &self.envelope);
        let l_ret = offset_transition_length(-offset, V, 0.25, &self.envelope);
        let path = OffsetPath {
            start_s: s,
            start_offset: 0.0,
            target: offset,
            l_trans: l,
        };
        let table = KnotTable::for_corridor(&self.track, &self.corridor);
        let ctx = GeometryCtx::from_table(
            &self.track,
            &self.corridor,
            &self.trajectory,
            &self.envelope,
            2.0 * HL,
            2.0 * HW,
            &table,
        );
        d1 - l_ret - ABORT_STATION_MARGIN_M > 0.0
            && attack_geometry_ok(
                &ctx,
                V,
                &|x| self.profile.v_at(self.track.wrap_s(x)),
                &path,
                s,
                (c.exit + HOLD_PROBE_M)
                    .min(SPAN_MAX_M)
                    .max(l + HOLD_PROBE_M),
                l + HOLD_PROBE_M,
            )
    }

    /// The side of the inside of the corner after the braking zone ahead of `s` (`+1` left).
    fn inside_sign(&self, s: f64) -> f64 {
        let a = braking_ahead(&self.track, &self.profile, s);
        let c = corner_ahead(
            &self.track,
            &self.trajectory,
            s,
            a.start.unwrap(),
            a.end.unwrap(),
        );
        if c.inside_sign < 0.0 {
            -1.0
        } else {
            1.0
        }
    }

    /// A straight station well before the next braking zone at which `pred(inside passes
    /// gate G, the other side passes gate G)` holds.
    fn straight_station_where(&self, pred: impl Fn(bool, bool) -> bool) -> Option<f64> {
        self.stations().find(|&s| {
            let a = braking_ahead(&self.track, &self.profile, s);
            if !(on_straight(&self.track, &self.trajectory, &a, s) && a.start.is_some()) {
                return false;
            }
            let inside = self.inside_sign(s);
            pred(self.side_passes(s, inside), self.side_passes(s, -inside))
        })
    }

    /// A straight station at which the attack on the inside of the next corner passes
    /// gate G.
    fn straight_station(&self) -> f64 {
        self.straight_station_where(|inside, _| inside)
            .expect("the circuit has a straight with room on the inside")
    }

    /// A station outside a braking zone whose next zone starts within `v * T_OPEN` and
    /// leaves an abort station ahead (`d_end - L_ret - 5 m > 0`).
    fn braking_station(&self) -> f64 {
        self.stations()
            .find(|&s| {
                let a = braking_ahead(&self.track, &self.profile, s);
                match (a.in_zone, a.start, a.end) {
                    (false, Some(d0), Some(_)) if (50.0..=V * T_OPEN_S).contains(&d0) => {
                        self.side_passes(s, 1.0) || self.side_passes(s, -1.0)
                    }
                    _ => false,
                }
            })
            .expect("the circuit has a braking zone with room")
    }

    /// A car `ds` ahead of the ego, `t_rel` from the racing line at its station.
    fn lead_car(&self, id: u32, ego_s: f64, ds: f64, t_rel: f64, speed: f64) -> NeighbourTruth {
        let s = self.track.wrap_s(ego_s + ds);
        NeighbourTruth {
            s,
            t: self.trajectory.t_at(s) + t_rel,
            speed,
            id,
            s_dot: speed,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: HL,
            half_width: HW,
        }
    }
}

/// One tick of the world seen by the ego (id 0): the cars as `(id, ds, t from the racing
/// line, speed)`.
#[derive(Clone)]
struct Scene {
    ego_s: f64,
    v: f64,
    cars: Vec<(u32, f64, f64, f64)>,
    lateral: Option<(PathOwner, LateralPath)>,
    fresh: bool,
    suppressed: bool,
}

impl Scene {
    /// The lead (id 1) `ds` ahead on the racing line, `closing` slower than the ego.
    fn tow(ego_s: f64, ds: f64, closing: f64) -> Scene {
        Scene {
            ego_s,
            v: V,
            cars: vec![(1, ds, 0.0, V - closing)],
            lateral: None,
            fresh: true,
            suppressed: false,
        }
    }
}

struct Run<'a> {
    fx: &'a Fx,
    m: EngagementMachine,
    tick: u64,
    last: Option<Pressure>,
}

impl<'a> Run<'a> {
    fn new(fx: &'a Fx) -> Run<'a> {
        Run {
            fx,
            m: EngagementMachine::new(),
            tick: 0,
            last: None,
        }
    }

    fn step(&mut self, sc: &Scene) -> Option<Pressure> {
        let fx = self.fx;
        let cars: Vec<NeighbourTruth> = sc
            .cars
            .iter()
            .map(|&(id, ds, t, speed)| fx.lead_car(id, sc.ego_s, ds, t, speed))
            .collect();
        let mut buf = SnapshotBuffer::new(0);
        buf.push(self.tick, 0, cars.len() as u32 + 1, &cars);
        let view = TrafficNoise::new([0.0; 5]).perceive(
            &buf.snapshot(self.tick),
            sc.ego_s,
            &fx.track,
            &mut Rng::from_seed(1),
        );
        let perceived = PerceivedSelf {
            s: sc.ego_s,
            speed: sc.v,
            ..PerceivedSelf::zeroed()
        };
        let out = self.m.step(&EngagementInput {
            tick: self.tick,
            mode: DriverMode::Following,
            lead: Some(1),
            suppressed: sc.suppressed,
            view: &view,
            perceived: &perceived,
            track: &fx.track,
            speed_profile: &fx.profile,
            gap_speeds: (80.0, 30.0),
            opponent_laps_down: &|_| false,
            attack: Some(AttackEnv {
                corridor: &fx.corridor,
                trajectory: &fx.trajectory,
                envelope: &fx.envelope,
                reaction_time: 0.25,
                aggression: AGGRESSION,
                pressure_h: 0.3,
                ego_half_length: HL,
                ego_half_width: HW,
                scenario_offset: 0.0,
                lateral: sc.lateral,
                view_fresh: sc.fresh,
            }),
        });
        self.tick += 1;
        self.last = out;
        out
    }

    fn phase(&self) -> Option<EngagementPhase> {
        self.m.belief().map(|b| b.phase)
    }

    /// Steps `sc` until Pressure is entered; returns the tick of the entry.
    fn reach_pressure(&mut self, sc: &Scene) -> u64 {
        for _ in 0..(FOLLOW_MIN_TICKS + CLOSING_WINDOW_TICKS as u64 + 2 * ASSESS_MIN_DWELL_TICKS) {
            self.step(sc);
            if self.phase() == Some(EngagementPhase::Pressure) {
                return self.m.belief().unwrap().phase_entered_at;
            }
        }
        panic!("never entered Pressure");
    }

    /// Steps `sc` for `n` ticks and returns the first tick on which an attack began.
    fn run_for(&mut self, sc: &Scene, n: u64) -> Option<u64> {
        for _ in 0..n {
            self.step(sc);
            if self.phase().is_some_and(|p| p.in_attack()) {
                return Some(self.tick - 1);
            }
        }
        None
    }
}

/// A scene on the straight that triggers (a): bumper gap 17.2 m (`g_des` = 20 m), closing
/// 2 m/s.
fn straight_scene(fx: &Fx) -> Scene {
    Scene::tow(fx.straight_station(), 22.0, 2.0)
}

/// A reference run: Pressure reached with the scene's tow, then the attack looked for.
fn attack_run<'a>(fx: &'a Fx, sc: &Scene) -> (Run<'a>, Option<u64>, u64) {
    let mut r = Run::new(fx);
    let entered = r.reach_pressure(sc);
    let began = r.run_for(sc, 600);
    (r, began, entered)
}

#[test]
fn the_attack_dwell_falls_with_aggression() {
    assert_eq!(attack_dwell_ticks(0.0), 90);
    assert_eq!(attack_dwell_ticks(1.0), 30);
    assert_eq!(attack_dwell_ticks(0.5), 60);
    assert_eq!(attack_dwell_ticks(-3.0), 90);
    assert_eq!(attack_dwell_ticks(7.0), 30);
}

#[test]
fn the_straight_trigger_starts_an_attack_after_the_dwell_in_pressure() {
    let fx = Fx::new();
    let sc = straight_scene(&fx);
    let (r, began, entered) = attack_run(&fx, &sc);
    let began = began.expect("the trigger holds: an attack starts");
    assert_eq!(
        began - entered,
        attack_dwell_ticks(AGGRESSION),
        "the first attack tick is exactly one dwell after Pressure"
    );
    let b = r.m.belief().unwrap();
    assert_eq!(
        (b.phase, b.phase_entered_at),
        (EngagementPhase::Attack, began)
    );
    let c = r.m.status().counters;
    assert_eq!(
        (
            c.attack_entries,
            c.attack_straight_entries,
            c.attack_braking_entries
        ),
        (1, 1, 0)
    );
    assert_eq!(r.m.status().attack_kind, Some(AttackKind::Straight));
    // The Pressure law stays on the lead.
    assert_eq!(r.last.map(|p| p.opponent), Some(1));
}

#[test]
fn the_target_is_a_constant_offset_one_clearance_beside_the_lead() {
    let fx = Fx::new();
    let sc = straight_scene(&fx);
    let (r, began, _) = attack_run(&fx, &sc);
    assert!(began.is_some());
    let offset = r.m.target_offset().expect("the attack asks for a target");
    // The lead is on the racing line (ds 22): the attack line is `+-2.5 m` from it, which is
    // `+-2.5 m` from the reference line.
    assert!((offset.abs() - REQUIRED).abs() < 1e-9, "offset = {offset}");
    // The inside of the next corner is preferred.
    let a = braking_ahead(&fx.track, &fx.profile, sc.ego_s);
    let corner = corner_ahead(
        &fx.track,
        &fx.trajectory,
        sc.ego_s,
        a.start.unwrap(),
        a.end.unwrap(),
    );
    assert!(corner.inside_sign != 0.0, "the next corner has an inside");
    assert_eq!(offset.signum(), corner.inside_sign);
    // A lead off the racing line moves the attack line with it.
    let mut off_line = sc.clone();
    off_line.cars[0].2 = 0.3;
    let (r2, began2, _) = attack_run(&fx, &off_line);
    if began2.is_some() {
        let o2 = r2.m.target_offset().unwrap();
        assert!(
            (o2.abs() - (REQUIRED + 0.3 * o2.signum())).abs() < 1e-9,
            "{o2}"
        );
    }
}

#[test]
fn every_straight_condition_is_needed() {
    let fx = Fx::new();
    let base = straight_scene(&fx);
    let none = |sc: &Scene| attack_run(&fx, sc).1.is_none();
    // Closing below 1.0 m/s: no trigger.
    let mut sc = base.clone();
    sc.cars[0].3 = V - 0.9;
    assert!(none(&sc), "closing 0.9 m/s");
    // Out of the tow: the bumper gap above g_des + 5 m (g_des = 20 m).
    let mut sc = base.clone();
    sc.cars[0].1 = 2.0 * HL + 20.0 + TOW_MARGIN_M + 1.0;
    assert!(none(&sc), "gap above g_des + 5 m");
    // At the edge of the tow it is still on, with the closing that reaches the overlap by
    // the abort station (Amendment 5 §1).
    let mut sc = base.clone();
    sc.cars[0].1 = 2.0 * HL + 20.0 + TOW_MARGIN_M - 0.5;
    sc.cars[0].3 = V - 10.0;
    assert!(!none(&sc), "gap just inside g_des + 5 m");
    // The same gap at 2 m/s closing cannot reach the overlap: refused and counted.
    let mut sc = base.clone();
    sc.cars[0].1 = 2.0 * HL + 20.0 + TOW_MARGIN_M - 0.5;
    let (r, began, _) = attack_run(&fx, &sc);
    assert!(began.is_none(), "overlap unreachable at 2 m/s");
    assert!(r.m.status().counters.overlap_unreachable > 0);
    // Not a fresh view.
    let mut sc = base.clone();
    sc.fresh = false;
    assert!(none(&sc), "stale view");
    // The Planner is still moving a path (it would ignore a new target).
    let mut sc = base.clone();
    sc.lateral = Some((
        PathOwner::Scenario,
        LateralPath::Offset(OffsetPath {
            start_s: base.ego_s - 10.0,
            start_offset: 0.0,
            target: 1.0,
            l_trans: 100.0,
        }),
    ));
    assert!(none(&sc), "path moving");
    // Inside a braking zone the straight trigger does not apply.
    let in_zone = fx
        .stations()
        .find(|&s| braking_ahead(&fx.track, &fx.profile, s).in_zone)
        .expect("a braking zone");
    let sc = Scene::tow(in_zone, 22.0, 2.0);
    assert!(none(&sc), "in a braking zone");
}

#[test]
fn the_braking_trigger_needs_the_corner_closing_and_the_braking_point_in_reach() {
    let fx = Fx::new();
    let s = fx.braking_station();
    // closing_1s below the straight trigger; the corner closing is injected as samples.
    let sc = Scene::tow(s, BRAKING_DS, BRAKING_CLOSING);
    let run_with = |c_corner: f64, sc: &Scene| {
        let mut r = Run::new(&fx);
        let mut began = None;
        r.reach_pressure(sc);
        for _ in 0..600 {
            r.m.corner_closing.push_back((r.tick, c_corner));
            r.step(sc);
            if r.phase().is_some_and(|p| p.in_attack()) {
                began = Some(r.tick);
                break;
            }
        }
        (r, began)
    };
    let (r, began) = run_with(2.0, &sc);
    assert!(began.is_some(), "c_corner 2 m/s: the braking pass starts");
    assert_eq!(r.m.status().attack_kind, Some(AttackKind::Braking));
    let c = r.m.status().counters;
    assert_eq!(
        (c.attack_braking_entries, c.attack_straight_entries),
        (1, 0)
    );
    let (_, began) = run_with(0.9, &sc);
    assert!(began.is_none(), "c_corner 0.9 m/s");

    // The braking point beyond v * T_OPEN: only the straight trigger could start it.
    let far = fx
        .stations()
        .find(|&s| {
            let a = braking_ahead(&fx.track, &fx.profile, s);
            !a.in_zone
                && a.start
                    .is_some_and(|d| d > V * T_OPEN_S + 50.0 && d < 400.0)
        })
        .expect("a station with the braking point out of reach");
    let sc = Scene::tow(far, BRAKING_DS, BRAKING_CLOSING);
    let (_, began) = run_with(2.0, &sc);
    assert!(began.is_none(), "braking point beyond v * T_OPEN");
}

#[test]
fn a_side_blocked_by_traffic_is_refused_and_counted() {
    let fx = Fx::new();
    // Only the inside passes gate G here.
    let s = fx
        .straight_station_where(|inside, other| inside && !other)
        .expect("a station with room on the inside only");
    let base = Scene::tow(s, 22.0, 2.0);
    let (r, began, _) = attack_run(&fx, &base);
    assert!(began.is_some());
    let inside = r.m.target_offset().unwrap().signum();
    assert_eq!(inside, fx.inside_sign(s));

    // A third car on the inside, 12 m ahead of the ego (inside gate T's box): gate T
    // refuses that side, and the other has no room.
    let mut blocked = base.clone();
    blocked.cars.push((2, 12.0, inside * REQUIRED, V));
    let (r2, began2, _) = attack_run(&fx, &blocked);
    assert!(began2.is_none());
    let c = r2.m.status().counters;
    assert!(c.side_blocked_traffic > 0 && c.attack_entries == 0);
    // The same car far back (gate T looks at the transition only) does not block.
    let mut far = base.clone();
    far.cars.push((2, -300.0, inside * REQUIRED, V));
    assert!(attack_run(&fx, &far).1.is_some());
}

#[test]
fn gate_g_picks_the_side_with_room_and_refuses_when_neither_has() {
    let fx = Fx::new();
    // The inside has no room but the other side does: the attack is on the other side.
    let s = fx
        .straight_station_where(|inside, other| !inside && other)
        .expect("a station with room on the other side only");
    let (r, began, _) = attack_run(&fx, &Scene::tow(s, 10.0, 3.0));
    assert!(began.is_some());
    assert_eq!(r.m.target_offset().unwrap().signum(), -fx.inside_sign(s));
    // Neither side has room: no attack, counted as a geometry block.
    let s = fx
        .straight_station_where(|inside, other| !inside && !other)
        .expect("a station with room on neither side");
    let (r, began, _) = attack_run(&fx, &Scene::tow(s, 10.0, 3.0));
    assert!(began.is_none());
    let c = r.m.status().counters;
    assert!(c.side_blocked_geometry > 0 && c.side_blocked_traffic == 0);
}

/// Starts an attack in the straight scene and returns the run with the state it left.
fn attacking(fx: &Fx) -> (Run<'_>, Scene, f64) {
    let sc = straight_scene(fx);
    let (r, began, _) = attack_run(fx, &sc);
    assert!(began.is_some());
    let offset = r.m.target_offset().unwrap();
    (r, sc, offset)
}

/// The scene `m` metres on: the pull-out has finished by then, the ego holds the attack line
/// there (the abort station must still be ahead).
fn after_pullout(r: &Run<'_>, sc: &Scene, offset: f64, m: f64) -> Scene {
    assert!(
        r.m.attack.unwrap().abort_remaining > m + 100.0,
        "the abort station is further than the jump"
    );
    let mut at = sc.clone();
    at.ego_s = r.fx.track.wrap_s(sc.ego_s + m);
    at.lateral = held(r.fx, &at, offset);
    at
}

/// The attack line as the Planner holds it once the pull-out has finished.
fn held(fx: &Fx, sc: &Scene, offset: f64) -> Option<(PathOwner, LateralPath)> {
    Some((
        PathOwner::Engagement,
        LateralPath::Offset(OffsetPath {
            start_s: fx.track.wrap_s(sc.ego_s - 400.0),
            start_offset: 0.0,
            target: offset,
            l_trans: 100.0,
        }),
    ))
}

#[test]
fn alongside_begins_at_zero_bumper_gap_and_complete_when_ahead_by_the_pass_distance() {
    let fx = Fx::new();
    let (mut r, sc, offset) = attacking(&fx);
    let sum_hl = 2.0 * HL;
    let mut at = after_pullout(&r, &sc, offset, 150.0);
    // The lead is still ahead: Attack, the target held.
    at.cars[0].1 = sum_hl + 0.5;
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Attack));
    assert_eq!(r.m.target_offset(), Some(offset));
    // Bumper gap zero: Alongside.
    at.cars[0].1 = sum_hl - 1e-6;
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Alongside));
    assert_eq!(r.m.status().counters.alongside_entries, 1);
    assert_eq!(
        r.m.target_offset(),
        Some(offset),
        "the line is kept alongside"
    );
    // Level and a little ahead: still Alongside.
    at.cars[0].1 = -(sum_hl + COMPLETE_MARGIN_M) + 0.1;
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Alongside));
    // Ahead by the half lengths plus 3 m: Complete. The passed car is close behind, so
    // the checked return is refused and the line is kept.
    at.cars[0].1 = -(sum_hl + COMPLETE_MARGIN_M) - 1e-6;
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Complete));
    assert_eq!(r.m.target_offset(), Some(offset));
    assert_eq!(r.m.status().counters.completions, 0);
    assert!(r.m.status().counters.return_blocked_ticks >= 1);
    // The pass is not given up for being blocked, and no exemption lets the return go
    // while the passed car sits in gate T's box (10 m beyond the half lengths).
    for _ in 0..30 {
        r.step(&at);
        assert_eq!(r.phase(), Some(EngagementPhase::Complete));
        assert_eq!(r.m.target_offset(), Some(offset));
    }
    // Far enough ahead, the return passes: the target is released, the pass counted.
    at.cars[0].1 = -60.0;
    r.step(&at);
    assert_eq!(r.m.target_offset(), None, "return released");
    assert_eq!(r.phase(), None, "belief cleared");
    assert_eq!(r.m.status().counters.completions, 1);
    assert_eq!(r.m.status().counters.aborts, 0);
}

#[test]
fn the_return_waits_for_a_moving_path_and_for_every_other_car() {
    let fx = Fx::new();
    let (mut r, sc, offset) = attacking(&fx);
    let mut at = after_pullout(&r, &sc, offset, 150.0);
    at.cars[0].1 = -30.0;
    // The attack path is still moving: nothing can be returned.
    let settled = at.lateral;
    at.lateral = Some((
        PathOwner::Engagement,
        LateralPath::Offset(OffsetPath {
            start_s: at.ego_s - 10.0,
            start_offset: 0.0,
            target: offset,
            l_trans: 100.0,
        }),
    ));
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Complete));
    assert_eq!(r.m.target_offset(), Some(offset));
    // A different car alongside on the racing line that the return would enter: refused.
    at.lateral = settled;
    at.cars.push((2, 0.0, 0.0, V));
    r.step(&at);
    assert_eq!(r.m.target_offset(), Some(offset), "gate T sees car 2");
    assert_eq!(r.m.status().counters.completions, 0);
    // A car close behind on the line is refused as well (Amendment 3 keeps the full gate T).
    at.cars[1].1 = -8.0;
    r.step(&at);
    assert_eq!(
        r.m.target_offset(),
        Some(offset),
        "gate T sees car 2 behind"
    );
    // It leaves: the return passes.
    at.cars.pop();
    r.step(&at);
    assert_eq!(r.m.target_offset(), None);
    assert_eq!(r.m.status().counters.completions, 1);
}

#[test]
fn the_checked_return_ignores_cars_entirely_ahead_only() {
    let fx = Fx::new();
    let sum_hl = 2.0 * HL;
    let edge = sum_hl + RETURN_AHEAD_MARGIN_M;
    // Car 2 on the racing line `ds` ahead, slower than the ego; the return is released or not.
    let released = |ds: f64| {
        let (mut r, sc, offset) = attacking(&fx);
        let mut at = after_pullout(&r, &sc, offset, 150.0);
        at.cars[0].1 = -30.0;
        at.cars.push((2, ds, 0.0, V - 5.0));
        r.step(&at);
        r.m.target_offset().is_none()
    };
    // Entirely ahead (by the half lengths plus 2 m, at the edge inclusive): ignored.
    assert!(released(edge), "at the edge");
    assert!(released(40.0), "well ahead");
    // Just inside the edge it is still a conflict, as are alongside and behind.
    assert!(!released(edge - 0.05), "just inside the edge");
    assert!(!released(0.0), "alongside");
    assert!(!released(-8.0), "behind");
}

/// Moves the ego to the abort station of the running attack (`abort_remaining <= 0` after the
/// next step).
fn at_abort_station(r: &Run<'_>, sc: &Scene) -> Scene {
    let mut at = sc.clone();
    let remaining = r.m.attack.unwrap().abort_remaining;
    at.ego_s = r.fx.track.wrap_s(sc.ego_s + remaining + 1.0);
    at
}

#[test]
fn at_the_abort_station_a_half_car_overlap_keeps_the_attack() {
    let fx = Fx::new();
    let (mut r, sc, offset) = attacking(&fx);
    let mut at = at_abort_station(&r, &sc);
    at.lateral = held(&fx, &at, offset);
    // Half a car length of overlap: the lead's centre is `sum_hl - hl` = 2.4 m ahead.
    at.cars[0].1 = 2.0 * HL - HL - 1e-6;
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Alongside));
    assert_eq!(r.m.status().counters.aborts, 0);
    // Just under half a car: Abort.
    at.cars[0].1 = 2.0 * HL - HL + 0.01;
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Abort));
    assert_eq!(r.m.status().counters.aborts, 1);
    // Ahead by the pass distance at the station is Complete, never Abort.
    let (mut r2, sc2, off2) = attacking(&fx);
    let mut at2 = at_abort_station(&r2, &sc2);
    at2.lateral = held(&fx, &at2, off2);
    at2.cars[0].1 = -(2.0 * HL + COMPLETE_MARGIN_M) - 1.0;
    r2.step(&at2);
    assert_eq!(r2.phase(), Some(EngagementPhase::Complete));
    assert_eq!(r2.m.status().counters.aborts, 0);
    // Before the station nothing aborts, however far the lead is.
    let (mut r3, sc3, off3) = attacking(&fx);
    let mut at3 = sc3.clone();
    at3.lateral = held(&fx, &at3, off3);
    at3.cars[0].1 = 40.0;
    r3.step(&at3);
    assert_eq!(r3.phase(), Some(EngagementPhase::Attack));
}

#[test]
fn an_abort_keeps_the_side_while_overlapping_then_returns_behind_and_dwells() {
    let fx = Fx::new();
    let (mut r, sc, offset) = attacking(&fx);
    let mut at = at_abort_station(&r, &sc);
    at.lateral = held(&fx, &at, offset);
    let sum_hl = 2.0 * HL;
    at.cars[0].1 = sum_hl + 1.0;
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Abort));
    // The lead is ahead by less than the half lengths plus 2 m: it still overlaps, the
    // side is kept.
    assert_eq!(r.m.target_offset(), Some(offset));
    at.cars[0].1 = sum_hl + ABORT_RETURN_MARGIN_M - 0.1;
    r.step(&at);
    assert_eq!(r.m.target_offset(), Some(offset), "still overlapping");
    // Behind it by the half lengths plus 2 m (a hair more: the perceived gap is rounded): the
    // lead is entirely ahead, gate T ignores it, but a car alongside on the line is refused.
    at.cars[0].1 = sum_hl + ABORT_RETURN_MARGIN_M + 1e-6;
    at.cars.push((2, 0.0, 0.0, V));
    r.step(&at);
    assert_eq!(
        r.m.target_offset(),
        Some(offset),
        "gate T refuses with a car alongside"
    );
    assert!(r.m.status().counters.return_blocked_ticks >= 1);
    // The car leaves: the checked return is released with the lead 5 m ahead.
    at.cars.pop();
    r.step(&at);
    assert_eq!(r.m.target_offset(), None, "returned behind the lead");
    assert_eq!(r.phase(), Some(EngagementPhase::Abort));
    // The 3 s dwell, then Pressure again; the Pressure law stays on throughout.
    for k in 0..(ABORT_DWELL_TICKS - 1) {
        let p = r.step(&at);
        assert_eq!(r.phase(), Some(EngagementPhase::Abort), "dwell tick {k}");
        assert_eq!(p.map(|p| p.opponent), Some(1));
    }
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Pressure));
    assert_eq!(r.m.target_offset(), None);
    assert_eq!(r.m.status().counters.completions, 0);
    assert_eq!(r.m.status().counters.aborts, 1);
}

/// A braking-pass attack (trigger (b)) in a tow, and the scene it began in.
fn braking_attack(fx: &Fx) -> (Run<'_>, Scene, f64) {
    let s = fx.braking_station();
    let sc = Scene::tow(s, BRAKING_DS, BRAKING_CLOSING);
    let mut r = Run::new(fx);
    r.reach_pressure(&sc);
    for _ in 0..600 {
        r.m.corner_closing.push_back((r.tick, 2.0));
        r.step(&sc);
        if r.phase().is_some_and(|p| p.in_attack()) {
            break;
        }
    }
    assert_eq!(r.m.status().attack_kind, Some(AttackKind::Braking));
    let offset = r.m.target_offset().unwrap();
    (r, sc, offset)
}

#[test]
fn a_braking_pass_aborts_at_the_braking_point() {
    let fx = Fx::new();
    let (r, sc, _) = braking_attack(&fx);
    let a = braking_ahead(&fx.track, &fx.profile, sc.ego_s);
    let (d_start, d_end) = (a.start.unwrap(), a.end.unwrap());
    let st = r.m.attack.unwrap();
    // The abort station is the braking point, not `s_brake_exit - L_ret - 5 m`.
    assert!((st.abort_remaining - d_start).abs() < 1e-9, "{st:?}");
    assert!(st.abort_remaining < d_end - 10.0);
}

#[test]
fn a_braking_pass_needs_a_half_car_overlap_by_the_braking_point() {
    let fx = Fx::new();
    // Half a car of overlap at the braking point keeps the attack.
    let (mut r, sc, offset) = braking_attack(&fx);
    let d = r.m.attack.unwrap().abort_remaining;
    let mut at = sc.clone();
    at.ego_s = fx.track.wrap_s(sc.ego_s + d + 1.0);
    at.lateral = held(&fx, &at, offset);
    at.cars[0].1 = 2.0 * HL - HL - 1e-6;
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Alongside));
    assert_eq!(r.m.status().counters.aborts, 0);
    // Just short of half a car: Abort.
    let (mut r, sc, offset) = braking_attack(&fx);
    let d = r.m.attack.unwrap().abort_remaining;
    let mut at = sc.clone();
    at.ego_s = fx.track.wrap_s(sc.ego_s + d + 1.0);
    at.lateral = held(&fx, &at, offset);
    at.cars[0].1 = 2.0 * HL - HL + 0.01;
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Abort));
    assert_eq!(r.m.status().counters.aborts, 1);
    // Before the braking point nothing aborts, however far the lead is.
    let (mut r, sc, offset) = braking_attack(&fx);
    let d = r.m.attack.unwrap().abort_remaining;
    let mut before = sc.clone();
    before.ego_s = fx.track.wrap_s(sc.ego_s + 0.5 * d);
    before.lateral = held(&fx, &before, offset);
    before.cars[0].1 = 40.0;
    r.step(&before);
    assert_eq!(r.phase(), Some(EngagementPhase::Attack));
}

#[test]
fn an_aborted_braking_pass_returns_once_behind_by_the_margin_with_no_corner_hold() {
    let fx = Fx::new();
    let (mut r, sc, offset) = braking_attack(&fx);
    let d = r.m.attack.unwrap().abort_remaining;
    let mut at = sc.clone();
    at.ego_s = fx.track.wrap_s(sc.ego_s + d + 1.0);
    at.lateral = held(&fx, &at, offset);
    let sum_hl = 2.0 * HL;
    // Not half-overlapped at the braking point: Abort.
    at.cars[0].1 = sum_hl + 1.0;
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Abort));
    // Still within the return margin of the lead: the side is kept.
    for _ in 0..5 {
        r.step(&at);
        assert_eq!(
            r.m.target_offset(),
            Some(offset),
            "side kept while overlapping"
        );
    }
    assert!(r.m.attack.unwrap().returned_at.is_none());
    assert_eq!(r.m.status().counters.return_blocked_ticks, 0);
    // Behind by the margin, well before any corner exit: the checked return is attempted (gate
    // T ignores the lead, entirely ahead, but a car alongside blocks it, the side kept) ...
    at.cars[0].1 = sum_hl + ABORT_RETURN_MARGIN_M + 1e-6;
    at.cars.push((2, 0.0, 0.0, V));
    r.step(&at);
    assert_eq!(r.m.status().counters.return_blocked_ticks, 1);
    assert_eq!(r.m.target_offset(), Some(offset));
    // ... and once it passes the target is released and the dwell starts.
    at.cars.pop();
    r.step(&at);
    assert_eq!(r.m.target_offset(), None, "returned behind the lead");
    assert_eq!(r.phase(), Some(EngagementPhase::Abort));
    assert!(r.m.attack.unwrap().returned_at.is_some());
    for _ in 0..ABORT_DWELL_TICKS {
        r.step(&at);
    }
    assert_eq!(r.phase(), Some(EngagementPhase::Pressure));
}

#[test]
fn a_higher_priority_owner_or_a_lost_opponent_ends_the_attack_without_a_return() {
    let fx = Fx::new();
    let (mut r, sc, _) = attacking(&fx);
    let mut at = sc.clone();
    at.suppressed = true;
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Assess));
    assert_eq!(r.m.target_offset(), None);
    assert_eq!(r.m.status().counters.attacks_suppressed, 1);
    assert_eq!(r.m.status().attack_kind, None);

    let (mut r, sc, _) = attacking(&fx);
    let mut gone = sc.clone();
    gone.cars[0].1 = OPPONENT_RANGE_M + 5.0;
    r.step(&gone);
    assert_eq!(r.phase(), None);
    assert_eq!(r.m.target_offset(), None);
    assert_eq!(r.m.status().counters.attacks_lost, 1);

    // The overtaken car behind is tracked, not lost, up to the range.
    let (mut r, sc, off) = attacking(&fx);
    let mut behind = sc.clone();
    behind.lateral = held(&fx, &sc, off);
    behind.cars[0].1 = -(OPPONENT_RANGE_M - 5.0);
    behind.cars.push((2, 0.0, 0.0, V));
    r.step(&behind);
    assert_eq!(r.phase(), Some(EngagementPhase::Complete));
}

#[test]
fn the_attack_stays_off_without_its_inputs() {
    let fx = Fx::new();
    let sc = straight_scene(&fx);
    let mut r = Run::new(&fx);
    r.reach_pressure(&sc);
    // The unit-test machine of the Pressure phase has no attack environment.
    let view = {
        let cars = [fx.lead_car(1, sc.ego_s, 22.0, 0.0, V - 2.0)];
        let mut buf = SnapshotBuffer::new(0);
        buf.push(r.tick, 0, 2, &cars);
        TrafficNoise::new([0.0; 5]).perceive(
            &buf.snapshot(r.tick),
            sc.ego_s,
            &fx.track,
            &mut Rng::from_seed(1),
        )
    };
    let perceived = PerceivedSelf {
        s: sc.ego_s,
        speed: V,
        ..PerceivedSelf::zeroed()
    };
    for k in 0..400 {
        r.m.step(&EngagementInput {
            tick: r.tick + k,
            mode: DriverMode::Following,
            lead: Some(1),
            suppressed: false,
            view: &view,
            perceived: &perceived,
            track: &fx.track,
            speed_profile: &fx.profile,
            gap_speeds: (80.0, 30.0),
            opponent_laps_down: &|_| false,
            attack: None,
        });
    }
    assert_eq!(r.phase(), Some(EngagementPhase::Pressure));
    assert_eq!(r.m.target_offset(), None);
}

#[test]
fn admission_needs_the_overlap_reachable_by_the_abort_station() {
    // Amendment 5 §1: ds0 - c * d_abort / max(v, 1) <= sum_hl - hl_min + E_ADMIT_M.
    use super::{overlap_reachable, E_ADMIT_M};
    let (hl_e, hl_o) = (2.4, 2.2);
    let bound = hl_e + hl_o - hl_o + E_ADMIT_M; // 4.4 m
    // No closing: only a car already within the bound is admitted.
    assert!(!overlap_reachable(20.0, 0.0, 300.0, 60.0, hl_e, hl_o));
    assert!(!overlap_reachable(bound + 0.01, 0.0, 300.0, 60.0, hl_e, hl_o));
    assert!(overlap_reachable(bound, 0.0, 300.0, 60.0, hl_e, hl_o));
    // A negative closing counts as none.
    assert!(!overlap_reachable(bound + 0.01, -5.0, 300.0, 60.0, hl_e, hl_o));
    // 20 m back at 3 m/s with 5 s to the station: 20 - 15 = 5 > 4.4, refused; 4 s more, admitted.
    assert!(!overlap_reachable(20.0, 3.0, 300.0, 60.0, hl_e, hl_o));
    assert!(overlap_reachable(20.0, 3.0, 540.0, 60.0, hl_e, hl_o));
    // The speed floor of 1 m/s keeps t_ab finite.
    assert!(overlap_reachable(20.0, 3.0, 10.0, 0.0, hl_e, hl_o));
}
