//! Unit tests of the P5-B attack: the commit, Alongside, Complete, Abort and their rules
//! (`docs/phase-5-overtaking.md`, `docs/phase-5-overtaking-redesign.md`).

use super::*;
use crate::attack::{braking_ahead, conflict_station, corner_ahead, power_limited};
use crate::interaction::Q_OVERLAP_M;
use crate::perception::NeighbourTruth;
use crate::predictive::LeadModel;
use crate::snapshot::SnapshotBuffer;
use crate::traffic_view::TrafficNoise;
use sim_math::Rng;
use sim_track::load_track;
use sim_vehicle::VehicleParams;
use std::sync::OnceLock;

const SPEC_JSON: &str = include_str!("../../../../assets/vehicles/gt_proto_a.spec.json");
const HL: f64 = 2.4;
const HW: f64 = 0.95;
const V: f64 = 60.0;
/// `0.95 + 0.95 + 0.6`: the lateral distance of the attack line from the lead.
const REQUIRED: f64 = 2.5;
const AGGRESSION: f64 = 0.5;
/// The ego's deliverable braking and reaction lag the conflict bound reads.
const A_BRAKE: f64 = 8.0;
const TAU: f64 = 0.4;
const REACTION: f64 = 0.25;
/// The tow scene's centre gap: a 7.2 m bumper gap, inside `g_tow + 5 m` = 10 m at 60 m/s.
const TOW_DS: f64 = 12.0;
/// `g_pair = d0 + h_pair v` at 60 m/s and `r = 0` (`h_pair = 0.20 s`).
const G_TOW: f64 = 14.0;
/// The felt Cd multiplier of the scenes (inside a wake: the tow run is on).
const CD_WAKE: f64 = 0.90;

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

    /// The production transition length for the attack offset of a lead on the racing line.
    fn l_trans(&self) -> f64 {
        offset_transition_length(REQUIRED, V, REACTION, &self.envelope)
    }

    /// Gate G (realised path) for the attack line `sign * 2.5 m` from the reference line (a
    /// lead on the racing line) at `s`, as the machine checks it: the transition and the hold to
    /// the corner exit.
    fn side_passes(&self, s: f64, sign: f64) -> bool {
        use crate::lateral::{GeometryCtx, KnotTable};
        let a = braking_ahead(&self.track, &self.profile, s);
        let (Some(d0), Some(d1)) = (a.start, a.end) else {
            return false;
        };
        let c = corner_ahead(&self.track, &self.trajectory, s, d0, d1);
        let offset = sign * REQUIRED;
        let l = offset_transition_length(offset, V, REACTION, &self.envelope);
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
        attack_geometry_ok(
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

    /// A station (1 m grid) outside a braking zone whose next braking point is `lo..=hi`
    /// metres ahead.
    fn station_with_start(&self, lo: f64, hi: f64) -> Option<f64> {
        (0..self.track.length() as usize)
            .map(|k| k as f64)
            .find(|&s| {
                let a = braking_ahead(&self.track, &self.profile, s);
                !a.in_zone
                    && a.start.is_some_and(|d| (lo..=hi).contains(&d))
                    && power_limited(&self.track, &self.trajectory, &self.profile, s)
            })
    }

    /// The first tow scene (22 m centre gap, the lead 2 m/s slower) at a station outside a
    /// braking zone, with the next braking point in the commit window, where `pred(inside
    /// passes gate G, the other side passes gate G)` holds and the attack commits.
    fn commit_scene_where(&self, pred: impl Fn(bool, bool) -> bool) -> Option<Scene> {
        for s in self.stations() {
            let a = braking_ahead(&self.track, &self.profile, s);
            let Some(d0) = a.start else {
                continue;
            };
            if a.in_zone
                || !(100.0..=600.0).contains(&d0)
                || !power_limited(&self.track, &self.trajectory, &self.profile, s)
            {
                continue;
            }
            let inside = self.inside_sign(s);
            if !pred(self.side_passes(s, inside), self.side_passes(s, -inside)) {
                continue;
            }
            let sc = Scene::tow(s, TOW_DS, 2.0);
            if attack_run(self, &sc).1.is_some() {
                return Some(sc);
            }
        }
        None
    }

    /// A car `ds` ahead of the ego, `t_rel` from the racing line at its station.
    fn lead_car(&self, id: u32, ego_s: f64, ds: f64, t_rel: f64, speed: f64) -> NeighbourTruth {
        let s = self.track.wrap_s(ego_s + ds);
        NeighbourTruth {
            withdrawn: false,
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
    /// Override (car id, track-relative yaw, lateral velocity).
    peer_motion: Option<(u32, f64, f64)>,
    ego_heading_error: f64,
    cars: Vec<(u32, f64, f64, f64)>,
    lateral: Option<(PathOwner, LateralPath)>,
    fresh: bool,
    suppressed: bool,
    brake_hazard: Option<u32>,
    scenario_move: bool,
    on_track: bool,
    snap_age: u64,
    view_missing: bool,
    opponent_laps_down: bool,
    /// The Planner's free target [m/s]: `A_str` is `v_free - v` while `opp_bound`.
    v_free: f64,
    /// The binding limiter of the previous tick was the opponent's bound.
    opp_bound: bool,
    /// The ego's deliverable braking [m/s^2].
    a_brake: f64,
    /// The ego's and the lead's half widths [m].
    ego_hw: f64,
    lead_hw: f64,
    /// The ego's track-local lateral position [m].
    ego_t: f64,
    /// When set: the ego's lateral distance from the lead's line (overrides `ego_t`).
    ego_dt: Option<f64>,
    /// The felt Cd multiplier (the previous tick's wake).
    cd_mult: f64,
    /// The attacker's risk appetite.
    risk: f64,
}

impl Scene {
    /// The lead (id 1) `ds` ahead on the racing line, `closing` slower than the ego; the held
    /// surplus `A_str` is 2 m/s.
    fn tow(ego_s: f64, ds: f64, closing: f64) -> Scene {
        Scene {
            ego_s,
            v: V,
            peer_motion: None,
            ego_heading_error: 0.0,
            cars: vec![(1, ds, 0.0, V - closing)],
            lateral: None,
            fresh: true,
            suppressed: false,
            brake_hazard: None,
            scenario_move: false,
            on_track: true,
            snap_age: 0,
            view_missing: false,
            opponent_laps_down: false,
            v_free: V + 2.0,
            opp_bound: true,
            a_brake: A_BRAKE,
            ego_hw: HW,
            lead_hw: HW,
            ego_t: 0.0,
            ego_dt: None,
            cd_mult: CD_WAKE,
            risk: 0.0,
        }
    }
}

struct Run<'a> {
    fx: &'a Fx,
    m: EngagementMachine,
    model: LeadModel,
    tick: u64,
    last: Option<Pressure>,
}

impl<'a> Run<'a> {
    fn new(fx: &'a Fx) -> Run<'a> {
        Run {
            fx,
            m: EngagementMachine::new(),
            model: LeadModel::new(),
            tick: 0,
            last: None,
        }
    }

    /// A machine already in Pressure on car 1 (entered long ago), so a scene is evaluated for
    /// the commit as soon as its windows are full.
    fn in_pressure(fx: &'a Fx) -> Run<'a> {
        Run::pressure_only(fx)
    }

    /// A machine in Pressure on car 1 (entered long ago).
    fn pressure_only(fx: &'a Fx) -> Run<'a> {
        let mut r = Run::new(fx);
        r.m.belief = Some(EngagementBelief {
            role: EngagementRole::Attacker,
            opponent: 1,
            phase: EngagementPhase::Pressure,
            phase_entered_at: 0,
        });
        r.m.follow = Some((1, 0));
        r.tick = 1000;
        r
    }

    fn step(&mut self, sc: &Scene) -> Option<Pressure> {
        self.step_mode(sc, DriverMode::Following)
    }

    fn step_mode(&mut self, sc: &Scene, mode: DriverMode) -> Option<Pressure> {
        self.step_mode_in_field(sc, mode, false)
    }

    fn step_mode_in_field(
        &mut self,
        sc: &Scene,
        mode: DriverMode,
        early_field: bool,
    ) -> Option<Pressure> {
        let fx = self.fx;
        let cars: Vec<NeighbourTruth> = sc
            .cars
            .iter()
            .map(|&(id, ds, t, speed)| {
                let mut c = fx.lead_car(id, sc.ego_s, ds, t, speed);
                if id == 1 {
                    c.half_width = sc.lead_hw;
                }
                if let Some((_, yaw, velocity)) = sc.peer_motion.filter(|m| m.0 == id) {
                    c.yaw_rel = yaw;
                    c.t_dot = velocity;
                }
                c
            })
            .collect();
        let mut buf = SnapshotBuffer::new(sc.snap_age as usize);
        if !sc.view_missing {
            buf.push(self.tick - sc.snap_age, 0, cars.len() as u32 + 1, &cars);
            if sc.snap_age != 0 {
                buf.push(self.tick, 0, cars.len() as u32 + 1, &cars);
            }
        }
        let view = TrafficNoise::new([0.0; 5]).perceive(
            &buf.snapshot(self.tick),
            sc.ego_s,
            &fx.track,
            &mut Rng::from_seed(1),
        );
        let ego_t = match (sc.ego_dt, cars.first()) {
            (Some(dt), Some(lead)) => lead.t + dt,
            _ => sc.ego_t,
        };
        let perceived = PerceivedSelf {
            s: sc.ego_s,
            t: ego_t,
            speed: sc.v,
            heading_error: sc.ego_heading_error,
            within_limits: sc.on_track,
            ..PerceivedSelf::zeroed()
        };
        let pred = PredictCtx {
            model: &self.model,
            profile: &fx.profile,
            envelope: &fx.envelope,
            trajectory: &fx.trajectory,
        };
        let out = self.m.step_with_brake_hazard(
            sc.brake_hazard,
            &EngagementInput {
                tick: self.tick,
                early_field,
                mode,
                lead: Some(1),
                suppressed: sc.suppressed,
                scenario_move: sc.scenario_move,
                view: &view,
                perceived: &perceived,
                track: &fx.track,
                speed_profile: &fx.profile,
                gap_speeds: (sc.v_free, 30.0),
                held_up_speeds: (sc.v_free, 30.0),
                opp_bound: sc.opp_bound,
                law_h: 0.0,
                cd_mult: sc.cd_mult,
                opponent_laps_down: &|id| id == 1 && sc.opponent_laps_down,
                attack: Some(AttackEnv {
                    corridor: &fx.corridor,
                    trajectory: &fx.trajectory,
                    envelope: &fx.envelope,
                    reaction_time: REACTION,
                    aggression: AGGRESSION,
                    ego_half_length: HL,
                    ego_half_width: sc.ego_hw,
                    scenario_offset: 0.0,
                    lateral: sc.lateral,
                    view_fresh: sc.fresh,
                    pred: &pred,
                    a_brake: sc.a_brake,
                    tau: TAU,
                    risk: sc.risk,
                    own: crate::ownership::OwnEgo {
                        braking_skill: 0.5,
                        skill_plan: 0.9,
                        speed_scale: 0.97,
                        flat_out: false,
                        late_factor: 1.0,
                        dive_f: 1.0,
                        read_hot: false,
                    },
                }),
            },
        );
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

/// A reference run: a machine in Pressure looks for the commit on the scene.
fn attack_run<'a>(fx: &'a Fx, sc: &Scene) -> (Run<'a>, Option<u64>) {
    let mut r = Run::in_pressure(fx);
    let began = r.run_for(sc, CLOSING_1S_TICKS as u64 + 40);
    (r, began)
}

/// The default scene: a station at which the commit holds (cached: the search is slow).
fn commit_scene(fx: &Fx) -> Scene {
    static STATION: OnceLock<f64> = OnceLock::new();
    let s = *STATION.get_or_init(|| {
        fx.commit_scene_where(|_, _| true)
            .expect("the circuit has a station at which the committed pass starts")
            .ego_s
    });
    Scene::tow(s, TOW_DS, 2.0)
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
fn the_commit_starts_an_attack_after_the_dwell_in_pressure() {
    let fx = Fx::new();
    let sc = commit_scene(&fx);
    // Pressure was (re)entered now with a full `A_str` window: the first commit tick is exactly
    // one dwell later.
    let mut r = Run::in_pressure(&fx);
    r.m.belief.as_mut().unwrap().phase_entered_at = r.tick;
    for _ in 0..CLOSING_1S_TICKS {
        r.m.surplus.push_back(2.0);
    }
    for _ in 0..T_CLOSE_TICKS {
        r.m.closing.push_back(2.0);
    }
    let entered = r.tick;
    let began = r
        .run_for(&sc, 600)
        .expect("the conditions hold: an attack starts");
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
    // The bound is armed with the conflict station as the abort station.
    let st = r.m.attack.unwrap();
    let req = r.m.conflict().expect("v_X is armed from the commit");
    assert_eq!(req.opp_id, 1);
    assert!(st.armed && st.abort_remaining > 0.0);
    assert!((req.s_x - fx.track.wrap_s(sc.ego_s + st.abort_remaining)).abs() < 1e-9);
}

#[test]
fn the_target_is_a_constant_offset_one_clearance_beside_the_lead() {
    let fx = Fx::new();
    let sc = commit_scene(&fx);
    let (r, began) = attack_run(&fx, &sc);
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
    let (r2, began2) = attack_run(&fx, &off_line);
    if began2.is_some() {
        let o2 = r2.m.target_offset().unwrap();
        assert!(
            (o2.abs() - (REQUIRED + 0.3 * o2.signum())).abs() < 1e-9,
            "{o2}"
        );
    }
}

/// The abort station of the attack is the conflict station: recomputed here from the attack
/// line and the lead's expected line, it is the distance the machine counts down.
#[test]
fn the_abort_station_is_the_conflict_station_of_the_realised_attack_line() {
    let fx = Fx::new();
    let sc = commit_scene(&fx);
    let (r, began) = attack_run(&fx, &sc);
    assert!(began.is_some());
    let offset = r.m.target_offset().unwrap();
    let st = r.m.attack.unwrap();
    let a = braking_ahead(&fx.track, &fx.profile, sc.ego_s);
    let (d_start, d_end) = (a.start.unwrap(), a.end.unwrap());
    let corner = corner_ahead(&fx.track, &fx.trajectory, sc.ego_s, d_start, d_end);
    assert!(
        st.abort_remaining >= d_start && st.abort_remaining <= corner.exit + HOLD_PROBE_M,
        "{} not in [{d_start}, {}]",
        st.abort_remaining,
        corner.exit + HOLD_PROBE_M
    );
    let path = OffsetPath {
        start_s: sc.ego_s,
        start_offset: 0.0,
        target: offset,
        l_trans: offset_transition_length(offset, V, REACTION, &fx.envelope),
    };
    let t_attack = |x: f64| {
        crate::planner::clamp_target(
            &fx.corridor,
            Some(HW),
            x,
            fx.trajectory.t_at(x) + path.dt(&fx.track, x),
        )
    };
    let t_lead = |x: f64| fx.corridor.clamp_limits(x, fx.trajectory.t_at(x));
    let d = conflict_station(
        &fx.track,
        sc.ego_s,
        d_start,
        corner.exit + HOLD_PROBE_M,
        REQUIRED,
        &t_attack,
        &t_lead,
    );
    assert_eq!(st.abort_remaining, d);
    assert_eq!(r.m.conflict().unwrap().s_x, fx.track.wrap_s(sc.ego_s + d));
}

#[test]
fn every_commit_condition_is_needed_and_each_refusal_is_counted() {
    let fx = Fx::new();
    let base = commit_scene(&fx);
    let none = |sc: &Scene| attack_run(&fx, sc).1.is_none();
    // The premise: a felt wake on a power-limited straight at `r = 0`.
    assert!(attack_run(&fx, &base).1.is_some());
    // (1) Out of the tow: the bumper gap above g_tow + 5 m (g_pair = 14 m at r = 0).
    let mut sc = base.clone();
    sc.cars[0].1 = 2.0 * HL + G_TOW + TOW_MARGIN_M + 1.0;
    let (r, began) = attack_run(&fx, &sc);
    assert!(began.is_none(), "gap above g_tow + 5 m");
    assert!(r.m.status().counters.refused_not_in_tow > 0);
    // A non-positive bumper gap is not a tow either.
    let mut sc = base.clone();
    sc.cars[0].1 = 2.0 * HL - 0.1;
    assert!(none(&sc), "bumper gap below zero");
    // At the edge of the tow it is still on.
    let mut sc = base.clone();
    sc.cars[0].1 = 2.0 * HL + G_TOW + TOW_MARGIN_M - 0.5;
    assert!(!none(&sc), "gap just inside g_tow + 5 m");
    // No felt wake: nothing starts, however close and fast; the edge is `cd_mult <= 0.97`.
    let mut sc = base.clone();
    sc.cd_mult = 1.0;
    assert!(none(&sc), "no wake");
    sc.cd_mult = COMMIT_CD_MAX + 1e-6;
    assert!(none(&sc), "a wake of 0.970001 is not enough");
    sc.cd_mult = COMMIT_CD_MAX;
    assert!(!none(&sc), "0.97 is");
    // (2) The drive `M = max(closing_05, A_str) >= 1.0`: 0.9 refused and counted, 1.0 admitted.
    let drive = |closing: f64, a_str: f64, opp_bound: bool| {
        let mut sc = base.clone();
        sc.cars[0].3 = V - closing;
        sc.v_free = V + a_str;
        sc.opp_bound = opp_bound;
        attack_run(&fx, &sc)
    };
    let (r, began) = drive(0.9, 0.9, true);
    assert!(began.is_none(), "M = 0.9 m/s");
    assert!(r.m.status().counters.refused_no_advantage > 0);
    assert!(drive(1.0, 0.0, true).1.is_some(), "closing_05 = 1.0 m/s");
    assert!(drive(0.0, 1.0, true).1.is_some(), "A_str = 1.0 m/s");
    // A surplus held by the profile (not the opponent) is no drive at all.
    assert!(
        drive(0.0, 5.0, false).1.is_none(),
        "surplus not bound by the opponent"
    );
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
    // Deep inside a braking zone (beyond the dive window) there is no commit.
    let in_zone = fx
        .stations()
        .find(|&s| {
            braking_ahead(&fx.track, &fx.profile, s).in_zone
                && crate::attack::dive_window(&fx.track, &fx.profile, s, V).is_none()
        })
        .expect("a braking zone beyond the dive window");
    let sc = Scene::tow(in_zone, TOW_DS, 2.0);
    let (r, began) = attack_run(&fx, &sc);
    assert!(began.is_none(), "in a braking zone");
    assert_eq!(r.m.status().counters.attack_entries, 0);
}

/// The label follows the larger drive: `Straight` if `closing_05 >= A_str`, else `Braking`.
#[test]
fn the_label_follows_the_larger_drive() {
    let fx = Fx::new();
    let base = commit_scene(&fx);
    let label = |closing: f64, a_str: f64| {
        let mut sc = base.clone();
        sc.cars[0].3 = V - closing;
        sc.v_free = V + a_str;
        let (r, began) = attack_run(&fx, &sc);
        assert!(began.is_some(), "closing {closing} A_str {a_str}");
        let c = r.m.status().counters;
        (
            r.m.status().attack_kind,
            c.attack_straight_entries,
            c.attack_braking_entries,
        )
    };
    assert_eq!(label(2.0, 0.5), (Some(AttackKind::Straight), 1, 0));
    assert_eq!(label(0.5, 3.0), (Some(AttackKind::Braking), 0, 1));
    assert_eq!(
        label(2.0, 2.0),
        (Some(AttackKind::Straight), 1, 0),
        "a tie is Straight"
    );
}

/// U2 (A+B): the commit window is `d_start(C) >= l_trans + v * 1.0` with no upper bound.
#[test]
fn the_commit_window_has_a_lower_edge_and_no_upper_bound() {
    let fx = Fx::new();
    let lo = fx.l_trans() + V * T_COMMIT_MIN_S;
    let refused = |s: f64| {
        let sc = Scene::tow(s, TOW_DS, 2.0);
        let (r, began) = attack_run(&fx, &sc);
        assert!(began.is_none(), "s {s}: refused");
        r.m.status().counters.refused_window > 0
    };
    let admitted_window = |s: f64| {
        let sc = Scene::tow(s, TOW_DS, 2.0);
        let (r, _) = attack_run(&fx, &sc);
        // Whatever else may refuse it, not the window.
        r.m.status().counters.refused_window == 0
    };
    // Below the lower edge (the braking point too close for the transition and one second).
    let s = fx
        .station_with_start(lo - 9.0, lo - 1.0)
        .expect("a station just short of the lower edge");
    assert!(refused(s), "d_start below l_trans + v * 1.0");
    // Just above it.
    let s = fx
        .station_with_start(lo + 1.0, lo + 9.0)
        .expect("a station just inside the lower edge");
    assert!(admitted_window(s), "d_start above l_trans + v * 1.0");
    // Far beyond the old six-second bound (6 v = 360 m): no upper bound, and such an exit
    // commit starts an attack.
    let beyond = fx.stations().find(|&s| {
        let a = braking_ahead(&fx.track, &fx.profile, s);
        !a.in_zone
            && a.start.is_some_and(|d| d > V * 6.0 + 20.0 && d <= 600.0)
            && attack_run(&fx, &Scene::tow(s, TOW_DS, 2.0)).1.is_some()
    });
    let s = beyond.expect("an exit commit with the braking point beyond six seconds starts");
    let a = braking_ahead(&fx.track, &fx.profile, s);
    assert!(
        a.start.unwrap() > V * 6.0,
        "d_start {:?} beyond 6 v",
        a.start
    );
}

#[test]
fn a_side_blocked_by_traffic_is_refused_and_counted() {
    let fx = Fx::new();
    // Only the inside passes gate G here.
    let base = fx
        .commit_scene_where(|inside, other| inside && !other)
        .expect("a station with room on the inside only");
    let s = base.ego_s;
    let (r, began) = attack_run(&fx, &base);
    assert!(began.is_some());
    let inside = r.m.target_offset().unwrap().signum();
    assert_eq!(inside, fx.inside_sign(s));

    // A third car on the inside, 12 m ahead of the ego (inside gate T's box): gate T
    // refuses that side, and the other has no room.
    let mut blocked = base.clone();
    blocked.cars.push((2, 12.0, inside * REQUIRED, V));
    let (r2, began2) = attack_run(&fx, &blocked);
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
    let sc = fx
        .commit_scene_where(|inside, other| !inside && other)
        .expect("a station with room on the other side only");
    let (r, began) = attack_run(&fx, &sc);
    assert!(began.is_some());
    assert_eq!(
        r.m.target_offset().unwrap().signum(),
        -fx.inside_sign(sc.ego_s)
    );
    // Neither side has room: no attack, counted as a geometry block.
    let s = fx
        .stations()
        .find(|&s| {
            let a = braking_ahead(&fx.track, &fx.profile, s);
            let inside = fx.inside_sign(s);
            !a.in_zone
                && a.start.is_some_and(|d| (100.0..=600.0).contains(&d))
                && power_limited(&fx.track, &fx.trajectory, &fx.profile, s)
                && !fx.side_passes(s, inside)
                && !fx.side_passes(s, -inside)
        })
        .expect("a station with room on neither side");
    let (r, began) = attack_run(&fx, &Scene::tow(s, TOW_DS, 2.0));
    assert!(began.is_none());
    let c = r.m.status().counters;
    assert!(c.side_blocked_geometry > 0 && c.side_blocked_traffic == 0);
}

/// Starts an attack in the commit scene and returns the run with the state it left.
fn attacking(fx: &Fx) -> (Run<'_>, Scene, f64) {
    let sc = commit_scene(fx);
    let (r, began) = attack_run(fx, &sc);
    assert!(began.is_some());
    let offset = r.m.target_offset().unwrap();
    (r, sc, offset)
}

/// The scene `m` metres on: the pull-out has finished by then, the ego holds the attack line
/// there (the conflict station must still be ahead).
fn after_pullout(r: &Run<'_>, sc: &Scene, offset: f64, m: f64) -> Scene {
    assert!(
        r.m.attack.unwrap().abort_remaining > m + 20.0,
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

const JUMP_M: f64 = 40.0;

#[test]
fn alongside_begins_at_zero_bumper_gap_and_complete_when_ahead_by_the_pass_distance() {
    let fx = Fx::new();
    let (mut r, sc, offset) = attacking(&fx);
    let sum_hl = 2.0 * HL;
    let mut at = after_pullout(&r, &sc, offset, JUMP_M);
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
    assert_eq!(r.m.conflict(), None, "disarmed with the belief");
}

#[test]
fn the_return_waits_for_a_moving_path_and_for_every_other_car() {
    let fx = Fx::new();
    let (mut r, sc, offset) = attacking(&fx);
    let mut at = after_pullout(&r, &sc, offset, JUMP_M);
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
    // Car 2 on the racing line `ds` ahead; the return must also account for closing.
    let released = |ds: f64, speed: f64| {
        let (mut r, sc, offset) = attacking(&fx);
        let mut at = after_pullout(&r, &sc, offset, JUMP_M);
        at.cars[0].1 = -30.0;
        at.cars.push((2, ds, 0.0, speed));
        r.step(&at);
        r.m.target_offset().is_none()
    };
    // The car must remain clear throughout the sweep, including prediction uncertainty.
    assert!(
        !released(edge + 1e-6, V),
        "uncertainty can reach the return path"
    );
    assert!(released(40.0, V), "well ahead");
    assert!(!released(edge + 1e-6, V - 5.0), "closing during the return");
    // Just inside the edge it is still a conflict, as are alongside and behind.
    assert!(!released(edge - 0.05, V), "just inside the edge");
    assert!(!released(0.0, V), "alongside");
    assert!(!released(-8.0, V), "behind");
}

#[test]
fn delayed_return_cannot_ignore_a_car_alongside_or_behind() {
    let fx = Fx::new();
    for age in [0, 12, 21] {
        for ds in [0.0, -4.0, -8.0] {
            let (mut r, sc, offset) = attacking(&fx);
            let mut at = after_pullout(&r, &sc, offset, JUMP_M);
            at.cars[0].1 = -30.0;
            at.snap_age = age;
            at.cars.push((2, ds, 0.0, V));
            r.step(&at);
            assert_eq!(r.m.target_offset(), Some(offset), "age {age}, gap {ds}");
        }
    }
}

#[test]
fn alongside_keeps_its_opponent_when_the_ego_crosses_the_lap_line_first() {
    let fx = Fx::new();
    let (mut r, sc, offset) = attacking(&fx);
    let mut at = after_pullout(&r, &sc, offset, JUMP_M);
    at.cars[0].1 = -1.0;
    r.step(&at);
    assert_eq!(r.m.belief().unwrap().phase, EngagementPhase::Alongside);
    at.opponent_laps_down = true;
    r.step(&at);
    assert_eq!(
        r.m.belief().map(|b| b.phase),
        Some(EngagementPhase::Alongside)
    );
    assert_eq!(r.m.target_offset(), Some(offset));
    at.opponent_laps_down = false;
    r.step(&at);
    assert_eq!(r.m.belief().unwrap().phase, EngagementPhase::Alongside);
}

#[test]
fn lost_opponent_does_not_force_a_return_into_a_third_car_after_the_timeout() {
    let fx = Fx::new();
    let (mut r, sc, offset) = attacking(&fx);
    let mut at = after_pullout(&r, &sc, offset, JUMP_M);
    at.cars[0].1 = -(OPPONENT_RANGE_M - 5.0);
    at.cars.push((2, 0.0, 0.0, V));
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Complete));
    at.cars[0].1 = -(OPPONENT_RANGE_M + 5.0);
    for _ in 0..=ABORT_DWELL_TICKS {
        r.step(&at);
        assert_eq!(r.m.target_offset(), Some(offset));
    }
    assert!(r.m.abort_speed_cap().is_some_and(|cap| cap < V));
    at.cars.pop();
    at.view_missing = true;
    r.step(&at);
    assert_eq!(
        r.m.target_offset(),
        Some(offset),
        "incomplete view cannot clear the return"
    );
    assert_eq!(r.m.status().return_decision, "view_incomplete");
    at.view_missing = false;
    r.step(&at);
    assert_eq!(r.m.target_offset(), None);
}

/// Audit of the F1-F7 fixes, finding 1: a retire or a pit call (a scenario move) ends the release
/// hold at once; another suppression keeps it.
#[test]
fn a_scenario_move_ends_the_release_hold() {
    let fx = Fx::new();
    let (mut r, sc, offset) = attacking(&fx);
    let mut at = after_pullout(&r, &sc, offset, JUMP_M);
    at.cars[0].1 = -(OPPONENT_RANGE_M - 5.0);
    at.cars.push((2, 0.0, 0.0, V));
    r.step(&at);
    at.cars[0].1 = -(OPPONENT_RANGE_M + 5.0);
    r.step(&at);
    assert_eq!(r.m.target_offset(), Some(offset), "the hold runs");
    at.suppressed = true;
    r.step(&at);
    assert_eq!(
        r.m.target_offset(),
        Some(offset),
        "a plain suppression keeps the hold"
    );
    at.scenario_move = true;
    r.step(&at);
    assert_eq!(r.m.target_offset(), None, "a retire or pit call ends it");
}

#[test]
fn the_same_braking_zone_has_one_patience_key() {
    let fx = Fx::new();
    let s = fx.station_with_start(130.0, 150.0).unwrap();
    let key = |s| {
        let start = braking_ahead(&fx.track, &fx.profile, s).start.unwrap();
        braking_zone_key(&fx.track, &fx.profile, s + start)
    };
    for k in 0..20 {
        assert_eq!(key(s + 0.25 * f64::from(k)), key(s));
    }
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
fn at_the_abort_station_only_a_qualifying_overlap_keeps_the_attack() {
    let fx = Fx::new();
    let sum_hl = 2.0 * HL;
    // On the attack line, 2.5 m beside the lead (laterally separated): Q needs the nose at least
    // 1 m past the lead's tail, `ds <= sum_hl - 1`.
    let at_station = |ds: f64, dt: Option<f64>| {
        let (mut r, sc, offset) = attacking(&fx);
        let mut at = at_abort_station(&r, &sc);
        at.lateral = held(&fx, &at, offset);
        at.cars[0].1 = ds;
        at.ego_dt = Some(dt.unwrap_or(offset));
        r.step(&at);
        (
            r.phase(),
            r.m.status().counters.aborts,
            r.m.status().counters.q_reached,
        )
    };
    // `sum_hl - 1.0` qualifies (a hair inside: the perceived gap is rounded).
    assert_eq!(
        at_station(sum_hl - Q_OVERLAP_M - 1e-6, None),
        (Some(EngagementPhase::Alongside), 0, 1)
    );
    // `sum_hl - 0.9` does not: Abort at the station (a half-car overlap no longer keeps it).
    assert_eq!(
        at_station(sum_hl - 0.9, None),
        (Some(EngagementPhase::Abort), 1, 0)
    );
    assert_eq!(
        at_station(sum_hl - HL, None).0,
        Some(EngagementPhase::Alongside),
        "deeper still qualifies"
    );
    // The lateral half of Q: bodies overlapping laterally (1.0 m < 1.9 m) do not qualify.
    assert_eq!(
        at_station(sum_hl - 2.0, Some(1.0)),
        (Some(EngagementPhase::Abort), 1, 0)
    );
    // Ahead by the pass distance at the station is Complete, never Abort.
    let (mut r2, sc2, off2) = attacking(&fx);
    let mut at2 = at_abort_station(&r2, &sc2);
    at2.lateral = held(&fx, &at2, off2);
    at2.cars[0].1 = -(sum_hl + COMPLETE_MARGIN_M) - 1.0;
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
    // After the station Q is needed on every tick: it lost, the attack aborts.
    let (mut r4, sc4, off4) = attacking(&fx);
    let mut at4 = at_abort_station(&r4, &sc4);
    at4.lateral = held(&fx, &at4, off4);
    at4.ego_dt = Some(off4);
    at4.cars[0].1 = sum_hl - 2.0;
    r4.step(&at4);
    assert_eq!(r4.phase(), Some(EngagementPhase::Alongside));
    at4.cars[0].1 = sum_hl - 0.5;
    r4.step(&at4);
    assert_eq!(r4.phase(), Some(EngagementPhase::Abort));
}

/// The abort rule does not depend on the label of the drive.
#[test]
fn a_braking_labelled_pass_aborts_at_the_conflict_station_like_any_other() {
    let fx = Fx::new();
    let mut sc = commit_scene(&fx);
    sc.cars[0].3 = V - 0.5;
    sc.v_free = V + 3.0;
    let (mut r, began) = attack_run(&fx, &sc);
    assert!(began.is_some());
    assert_eq!(r.m.status().attack_kind, Some(AttackKind::Braking));
    let offset = r.m.target_offset().unwrap();
    let mut at = at_abort_station(&r, &sc);
    at.lateral = held(&fx, &at, offset);
    at.ego_dt = Some(offset);
    at.cars[0].1 = 2.0 * HL - Q_OVERLAP_M - 1e-6;
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Alongside));
    at.cars[0].1 = 2.0 * HL - 0.5;
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Abort));
    assert_eq!(r.m.status().counters.aborts, 1);
}

#[test]
fn an_abort_keeps_the_side_while_overlapping_then_returns_behind_and_dwells() {
    let fx = Fx::new();
    let (mut r, sc, offset) = attacking(&fx);
    let mut at = at_abort_station(&r, &sc);
    at.lateral = held(&fx, &at, offset);
    let sum_hl = 2.0 * HL;
    at.cars[0].1 = sum_hl + 1.0;
    // On the attack line the cars are 2.5 m apart laterally: beside each other, no bumper gap
    // is recorded (Amendment 1 item 4).
    at.ego_dt = Some(offset);
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Abort));
    assert_eq!(r.m.status().counters.abort_min_gap_m, None);
    // A tick on which the bodies overlap laterally records the realised bumper gap.
    at.ego_dt = Some(0.0);
    r.step(&at);
    let g = r.m.status().counters.abort_min_gap_m.expect("recorded");
    assert!((g - 1.0).abs() < 1e-6, "{g}");
    at.ego_dt = Some(offset);
    // The bound stays armed through the Abort while the lead is ahead.
    assert!(r.m.conflict().is_some());
    // The lead is ahead by less than the half lengths plus 2 m: it still overlaps, the
    // side is kept.
    assert_eq!(r.m.target_offset(), Some(offset));
    at.cars[0].1 = sum_hl + ABORT_RETURN_MARGIN_M - 0.1;
    r.step(&at);
    assert_eq!(r.m.target_offset(), Some(offset), "still overlapping");
    // Behind it by the half lengths plus 2 m (a hair more: the perceived gap is rounded), still
    // in the corner: gate G refuses the return from there. The pass is not given up: the side is
    // kept and the bound stays armed.
    at.cars[0].1 = sum_hl + ABORT_RETURN_MARGIN_M + 1e-6;
    r.step(&at);
    assert_eq!(
        r.m.target_offset(),
        Some(offset),
        "gate G refuses in the corner"
    );
    assert_eq!(r.m.status().counters.return_blocked_ticks, 1);
    assert!(r.m.conflict().is_some(), "armed until the return releases");
    // 100 m on, out of the corner: the lead is entirely ahead, gate T ignores it, but a car
    // alongside on the line is refused.
    at.ego_s = fx.track.wrap_s(at.ego_s + 100.0);
    at.lateral = held(&fx, &at, offset);
    at.cars.push((2, 0.0, 0.0, V));
    r.step(&at);
    assert_eq!(
        r.m.target_offset(),
        Some(offset),
        "gate T refuses with a car alongside"
    );
    assert_eq!(r.m.status().counters.return_blocked_ticks, 2);
    assert!(r.m.conflict().is_some(), "armed until the return releases");
    // The car leaves. Overtaking v2 R1 (docs/overtaking-v2.md 6.9): while the attacker still
    // closes on the lead (2 m bumper gap, faster by more than 0.5 m/s and under 2 s to
    // contact) the return is held and counted as blocked; once it no longer closes, the checked
    // return is released. (Before R1 the return was released here while still closing.)
    at.cars.pop();
    let closing = at.v - at.cars[0].3;
    assert!(
        closing > ABORT_RETURN_CLOSING_MPS,
        "the scene closes: {closing}"
    );
    r.step(&at);
    assert_eq!(r.m.target_offset(), Some(offset), "held while closing (R1)");
    assert_eq!(r.m.status().counters.return_blocked_ticks, 3);
    at.cars[0].3 = at.v;
    r.step(&at);
    assert_eq!(
        r.m.status().return_decision,
        "traffic",
        "equal speed alone is insufficient"
    );
    assert_eq!(r.m.target_offset(), Some(offset));
    at.cars[0].1 = 40.0;
    r.step(&at);
    assert_eq!(r.m.target_offset(), None, "returned behind the lead");
    assert_eq!(r.phase(), Some(EngagementPhase::Abort));
    assert_eq!(r.m.conflict(), None, "disarmed once the return released");
    // The minimum gap is the smallest seen (the first Abort tick).
    let g = r.m.status().counters.abort_min_gap_m.unwrap();
    assert!((g - 1.0).abs() < 1e-6, "{g}");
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

/// U4/U5 (machine part): the conflict bound is waived by the qualifying overlap Q
/// (`ds <= sum_hl - 1 m`, laterally separated) and re-armed only at a positive bumper gap
/// (`ds > sum_hl`).
#[test]
fn the_conflict_bound_is_waived_by_q_and_rearmed_only_at_a_positive_gap() {
    let fx = Fx::new();
    let (mut r, sc, offset) = attacking(&fx);
    assert_eq!(r.m.conflict().map(|c| c.opp_id), Some(1));
    let mut at = after_pullout(&r, &sc, offset, JUMP_M);
    at.ego_dt = Some(offset);
    let sum_hl = 2.0 * HL;
    let armed = |r: &Run<'_>| r.m.conflict().is_some();
    // Just short of Q (0.9 m past the tail only): still armed. The old half-car overlap is not
    // enough any more.
    at.cars[0].1 = sum_hl - 0.9;
    r.step(&at);
    assert!(armed(&r), "less than Q");
    at.cars[0].1 = sum_hl - HL;
    r.step(&at);
    assert!(!armed(&r), "a half car overlapped qualifies");
    // Re-arm: not before the bumper gap is positive. Hysteresis: deeper, level, and up to a hair
    // short of `sum_hl` stays waived (A hair short: the perceived gap is rounded).
    for ds in [0.0, sum_hl - HL + 0.01, sum_hl - 0.5, sum_hl - 1e-6] {
        at.cars[0].1 = ds;
        r.step(&at);
        assert!(!armed(&r), "waived at ds {ds}");
    }
    at.cars[0].1 = sum_hl + 0.01;
    r.step(&at);
    assert!(armed(&r), "re-armed at ds > sum_hl");
    // The lateral half of Q: overlapping laterally never waives.
    at.cars[0].1 = sum_hl - 2.0;
    at.ego_dt = Some(1.0);
    r.step(&at);
    assert!(armed(&r), "not laterally separated: no Q");
    at.ego_dt = Some(offset);
    r.step(&at);
    assert!(!armed(&r), "Q again");
    // It is never armed after Complete.
    at.cars[0].1 = -(sum_hl + COMPLETE_MARGIN_M) - 1e-6;
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Complete));
    assert!(!armed(&r), "disarmed at Complete");
    at.cars[0].1 = sum_hl + 5.0;
    r.step(&at);
    assert!(!armed(&r), "Complete never re-arms it");
}

/// An anomalous opponent ends the pass at once (the bound is then the worst case, see the
/// interaction tests).
#[test]
fn an_anomalous_opponent_aborts_the_pass_at_once() {
    let fx = Fx::new();
    let (mut r, sc, offset) = attacking(&fx);
    let mut at = after_pullout(&r, &sc, offset, JUMP_M);
    at.cars[0].1 = 2.0 * HL + 5.0;
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Attack), "normal: no abort");
    r.model.force_anomalous(1);
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Abort));
    assert_eq!(r.m.status().counters.aborts, 1);
    assert_eq!(r.m.target_offset(), Some(offset), "keeps the side");
    assert!(r.m.conflict().is_some(), "still bounded until the return");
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
    assert_eq!(r.m.conflict(), None);
    assert_eq!(r.m.status().counters.attacks_suppressed, 1);
    assert_eq!(r.m.status().attack_kind, None);

    let (mut r, sc, _) = attacking(&fx);
    let mut gone = sc.clone();
    gone.cars[0].1 = OPPONENT_RANGE_M + 5.0;
    r.step(&gone);
    assert_eq!(r.phase(), None);
    assert_eq!(r.m.target_offset(), None);
    assert_eq!(r.m.conflict(), None);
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
    let sc = commit_scene(&fx);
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
            early_field: false,
            mode: DriverMode::Following,
            lead: Some(1),
            suppressed: false,
            scenario_move: false,
            view: &view,
            perceived: &perceived,
            track: &fx.track,
            speed_profile: &fx.profile,
            gap_speeds: (80.0, 30.0),
            held_up_speeds: (80.0, 30.0),
            opp_bound: true,
            law_h: 0.0,
            cd_mult: 1.0,
            opponent_laps_down: &|_| false,
            attack: None,
        });
    }
    assert_eq!(r.phase(), Some(EngagementPhase::Pressure));
    assert_eq!(r.m.target_offset(), None);
    assert_eq!(r.m.conflict(), None);
}

/// Condition 7: committing must never demand braking. A lead expected to run well below the
/// ego's profile (pace 0.8) and a weak brake make `v_X < v` at the commit: refused and counted.
/// Each of the two alone does not.
#[test]
fn a_commit_that_would_demand_braking_is_refused_as_bailout_infeasible() {
    let fx = Fx::new();
    let from = fx.l_trans() + V * T_COMMIT_MIN_S + 1.0;
    let s = fx
        .station_with_start(from, from + 25.0)
        .expect("a station just inside the lower edge of the window");
    let mut weak = Scene::tow(s, 7.0, 0.0);
    weak.a_brake = 1.0;
    let mut r = Run::in_pressure(&fx);
    r.model.force_pace(1, 0.8);
    assert!(r.run_for(&weak, 100).is_none(), "v_X < v: no commit");
    let c = r.m.status().counters;
    assert!(c.refused_bailout_infeasible > 0 && c.attack_entries == 0);
    assert_eq!(r.m.conflict(), None);
    // The normal pace estimate with the same weak brake commits ...
    let mut r = Run::in_pressure(&fx);
    assert!(r.run_for(&weak, 100).is_some());
    assert_eq!(r.m.status().counters.refused_bailout_infeasible, 0);
    // ... and so does the slow lead with a normal brake.
    let strong = Scene::tow(s, 7.0, 0.0);
    let mut r = Run::in_pressure(&fx);
    r.model.force_pace(1, 0.8);
    assert!(r.run_for(&strong, 100).is_some());
}

// ------------------------------------------------------- risk appetite (Amendment R1)

/// The attacker's Q threshold is `1.0 m (1 - 0.6 r)`: at `r = 1` a nose 0.6 m past the tail
/// qualifies for the attacker (the defender's room trigger keeps 1.0 m, see the room tests),
/// at `r = 0` it aborts. The `v_X` margin follows `r` too and is bitwise at `r = 0`.
#[test]
fn the_attackers_q_threshold_and_v_x_margin_scale_with_its_risk() {
    let fx = Fx::new();
    let sum_hl = 2.0 * HL;
    let at_station = |risk: f64, ds: f64| {
        let mut base = commit_scene(&fx);
        base.risk = risk;
        let (mut r, began) = attack_run(&fx, &base);
        assert!(began.is_some(), "risk {risk}: the attack commits");
        let d_pred = r.m.conflict().unwrap().d_pred;
        let offset = r.m.target_offset().unwrap();
        let mut at = at_abort_station(&r, &base);
        at.lateral = held(&fx, &at, offset);
        at.cars[0].1 = ds;
        at.ego_dt = Some(offset);
        r.step(&at);
        (r.phase(), r.m.status().counters.q_reached, d_pred)
    };
    // 0.5 m past the tail.
    let (phase, q, d_pred) = at_station(1.0, sum_hl - 0.5);
    assert_eq!(
        (phase, q),
        (Some(EngagementPhase::Alongside), 1),
        "r = 1 qualifies"
    );
    assert!(
        (d_pred - 0.3).abs() < 1e-12,
        "v_X margin at r = 1: {d_pred}"
    );
    let (phase, q, d_pred) = at_station(0.0, sum_hl - 0.5);
    assert_eq!(
        (phase, q),
        (Some(EngagementPhase::Abort), 0),
        "r = 0 aborts"
    );
    assert_eq!(d_pred.to_bits(), 1.0_f64.to_bits(), "bitwise at r = 0");
    // The edge of each threshold: r = 1 needs 0.4 m, r = 0.5 needs 0.7 m.
    assert_eq!(
        at_station(1.0, sum_hl - 0.4 - 1e-6).0,
        Some(EngagementPhase::Alongside)
    );
    assert_eq!(
        at_station(1.0, sum_hl - 0.3).0,
        Some(EngagementPhase::Abort)
    );
    assert_eq!(
        at_station(0.5, sum_hl - 0.7 - 1e-6).0,
        Some(EngagementPhase::Alongside)
    );
    assert_eq!(
        at_station(0.5, sum_hl - 0.6).0,
        Some(EngagementPhase::Abort)
    );
}

/// G1/G2 exposure: the machine names the pair in Pressure, Attack, Alongside and Abort only
/// (Assess and Complete: none), and the conflict request carries the attacker's mirror factor.
#[test]
fn the_pair_is_exposed_across_the_engagement_and_carries_the_mirror_factor() {
    let fx = Fx::new();
    let sc = commit_scene(&fx);
    // No belief, then Assess: no pair.
    let mut r = Run::new(&fx);
    assert_eq!(r.m.pair_opponent(), None);
    r.reach_pressure(&sc);
    assert_eq!(r.m.pair_opponent(), Some(1), "Pressure");
    // Attack, Alongside, Abort keep it (and the Pressure request that selects the pair gap law).
    let (mut r, sc, offset) = attacking(&fx);
    assert_eq!(r.phase(), Some(EngagementPhase::Attack));
    assert_eq!(r.m.pair_opponent(), Some(1));
    assert_eq!(
        r.last.map(|p| p.opponent),
        Some(1),
        "the request is on in Attack"
    );
    let sum_hl = 2.0 * HL;
    let mut at = at_abort_station(&r, &sc);
    at.lateral = held(&fx, &at, offset);
    at.ego_dt = Some(offset);
    at.cars[0].1 = sum_hl - 2.0;
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Alongside));
    assert_eq!(r.m.pair_opponent(), Some(1));
    assert_eq!(
        r.last.map(|p| p.opponent),
        Some(1),
        "the request is on in Alongside"
    );
    at.cars[0].1 = sum_hl - 0.5;
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Abort));
    assert_eq!(r.m.pair_opponent(), Some(1));
    assert_eq!(
        r.last.map(|p| p.opponent),
        Some(1),
        "the request is on in Abort"
    );
    // Complete: the passed car is behind, no pair.
    let (mut r, sc, offset) = attacking(&fx);
    let mut at = after_pullout(&r, &sc, offset, JUMP_M);
    at.cars[0].1 = -(sum_hl + COMPLETE_MARGIN_M) - 1e-6;
    r.step(&at);
    assert_eq!(r.phase(), Some(EngagementPhase::Complete));
    assert_eq!(r.m.pair_opponent(), None);
    // The mirror factor of the conflict request: 0.8 at r = 0, 1.0 at r = 1.
    for (risk, k_b) in [(0.0, 0.8), (1.0, 1.0)] {
        let mut base = commit_scene(&fx);
        base.risk = risk;
        let (r, began) = attack_run(&fx, &base);
        assert!(began.is_some());
        assert!(
            (r.m.conflict().unwrap().k_b - k_b).abs() < 1e-12,
            "risk {risk}"
        );
    }
}

// ----------------------------------------------------------- the dive window (GT Amendment 1)

impl Fx {
    /// A station (5 m grid) outside a braking zone whose next braking point is within 2.5 m of
    /// `ahead` metres, and which `pred` accepts.
    fn station_before_zone(&self, ahead: f64, pred: impl Fn(f64) -> bool) -> Option<f64> {
        self.stations().find(|&s| {
            let a = braking_ahead(&self.track, &self.profile, s);
            !a.in_zone && a.start.is_some_and(|d| (d - ahead).abs() <= 2.5) && pred(s)
        })
    }
}

/// A scene at speed `v` with a wake-free car (the straight interval cannot apply).
fn dive_scene(s: f64, v: f64) -> Scene {
    let mut sc = Scene::tow(s, TOW_DS, 2.0);
    sc.v = v;
    sc.v_free = v + 2.0;
    sc.cars[0].3 = v - 2.0;
    sc.cd_mult = 1.0;
    sc
}

#[test]
fn the_live_dive_records_a_failed_run_to_overlap() {
    let fx = Fx::new();
    let v = 40.0;
    let station = fx
        .station_before_zone(0.5 * v, |s| attack_run(&fx, &dive_scene(s, v)).1.is_some())
        .unwrap();
    let mut r = Run::in_pressure(&fx);
    r.m.set_live_abort(true);
    let scene = dive_scene(station, v);
    assert!(r.run_for(&scene, CLOSING_1S_TICKS as u64 + 40).is_none());
    let status = r.m.status();
    assert_eq!(status.decision, "insufficient_run");
    assert_eq!(status.decision_opponent, Some(1));
    assert!(status.counters.refused_no_advantage > 0);
}

/// GT Amendment 1 (1): inside `[s_brake - v 1 s, s_brake + 0.3 L]` the straight, wake and
/// not-in-a-zone conditions and the `d_start` window are replaced by the fit; a dive commit is
/// labelled `Braking`; the other checks (tow, drive, side, gates, `v_X`) still apply.
#[test]
fn a_dive_window_commit_is_admitted_half_a_second_before_the_braking_point() {
    let fx = Fx::new();
    let v = 40.0;
    let s = fx
        .station_before_zone(0.5 * v, |s| attack_run(&fx, &dive_scene(s, v)).1.is_some())
        .expect("a station 0.5 v before a braking point where the dive fits");
    let (r, began) = attack_run(&fx, &dive_scene(s, v));
    assert!(began.is_some());
    let c = r.m.status().counters;
    assert_eq!(
        (c.dive_entries, c.attack_entries, c.attack_braking_entries),
        (1, 1, 1)
    );
    assert_eq!(r.m.status().attack_kind, Some(AttackKind::Braking));
    assert!(r.m.conflict().is_some(), "v_X is armed as for any commit");
    // No felt wake and no straight needed: the same scene with a wake is the same dive.
    let mut wake = dive_scene(s, v);
    wake.cd_mult = CD_WAKE;
    assert_eq!(attack_run(&fx, &wake).0.m.status().counters.dive_entries, 1);
    // The other checks still apply: out of the tow, no drive, a stale view.
    let mut far = dive_scene(s, v);
    far.cars[0].1 = 2.0 * HL + 14.0 + TOW_MARGIN_M + 5.0;
    let (r, began) = attack_run(&fx, &far);
    assert!(
        began.is_none() && r.m.status().counters.refused_not_in_tow > 0,
        "tow"
    );
    let mut slow = dive_scene(s, v);
    slow.cars[0].3 = v;
    slow.v_free = v;
    slow.opp_bound = false;
    let (r, began) = attack_run(&fx, &slow);
    assert!(
        began.is_none() && r.m.status().counters.refused_no_advantage > 0,
        "drive"
    );
    let mut stale = dive_scene(s, v);
    stale.fresh = false;
    assert!(attack_run(&fx, &stale).1.is_none(), "stale view");
    // The corner advantage `A_cor` counts in the dive window.
    let mut r = Run::in_pressure(&fx);
    let mut began = None;
    for _ in 0..(CLOSING_1S_TICKS + 40) {
        r.m.corner_closing.push_back((r.tick, 2.0));
        r.step(&slow);
        if r.phase().is_some_and(|p| p.in_attack()) {
            began = Some(r.tick);
            break;
        }
    }
    assert!(began.is_some(), "A_cor = 2 m/s commits a dive");
}

/// The fit: `l_trans + 10 m` must fit before `s_x`. At 60 m/s the long move does not fit where it
/// does at 40 m/s; the refusal is counted as a window refusal.
#[test]
fn a_dive_is_refused_when_the_fit_fails_and_outside_the_window() {
    let fx = Fx::new();
    let fast = 60.0;
    let s = fx
        .station_before_zone(0.5 * fast, |s| {
            let (r, began) = attack_run(&fx, &dive_scene(s, fast));
            began.is_none() && r.m.status().counters.refused_window > 0
        })
        .expect("a station where the 60 m/s dive does not fit");
    let (r, began) = attack_run(&fx, &dive_scene(s, fast));
    assert!(began.is_none());
    let c = r.m.status().counters;
    assert!(c.refused_window > 0 && c.dive_entries == 0 && c.attack_entries == 0);
    // Slower, the same station fits (the move is shorter).
    let (_, slow) = attack_run(&fx, &dive_scene(s, 40.0));
    assert!(slow.is_some(), "the 40 m/s dive from the same station fits");
    // Before the window (1.5 s out) there is no dive and, without a wake, no straight commit.
    let early = fx
        .station_before_zone(1.5 * 40.0, |_| true)
        .expect("a station 1.5 s before a braking point");
    let (r, began) = attack_run(&fx, &dive_scene(early, 40.0));
    assert!(began.is_none() && r.m.status().counters.dive_entries == 0);
    // Past the window into the zone (beyond 0.3 L): no dive either.
    let deep = fx
        .stations()
        .find(|&s| {
            let a = braking_ahead(&fx.track, &fx.profile, s);
            a.in_zone && crate::attack::dive_window(&fx.track, &fx.profile, s, 40.0).is_none()
        })
        .expect("a station deep in a braking zone");
    let (r, began) = attack_run(&fx, &dive_scene(deep, 40.0));
    assert!(began.is_none() && r.m.status().counters.dive_entries == 0);
}

/// The straight interval is untouched: wherever it admits (the braking point beyond `l_trans + v`)
/// the dive window is closed, so the commit path (and with it the S-09 and S-10 runs, which commit
/// only there) is the one of the GT-style run 1.
#[test]
fn the_straight_interval_is_unchanged_and_the_dive_window_is_closed_there() {
    let fx = Fx::new();
    let sc = commit_scene(&fx);
    let (r, began) = attack_run(&fx, &sc);
    assert!(began.is_some());
    assert_eq!(r.m.status().counters.dive_entries, 0);
    let a = braking_ahead(&fx.track, &fx.profile, sc.ego_s);
    assert!(a.start.unwrap() >= fx.l_trans() + V * T_COMMIT_MIN_S);
    for s in fx.stations() {
        let a = braking_ahead(&fx.track, &fx.profile, s);
        if !a.in_zone
            && a.start
                .is_some_and(|d| d >= fx.l_trans() + V * T_COMMIT_MIN_S)
        {
            assert!(
                crate::attack::dive_window(&fx.track, &fx.profile, s, V).is_none(),
                "s {s}"
            );
        }
    }
}

// ------------------------------------------------------------- overtaking v3 G2 (ownership)

use crate::ownership::Ownership;

/// The sigma of the synthetic predictions below [m].
const OWN_TEST_SIGMA: f64 = 2.0;

fn pred(m_meet: f64, m_apex: f64) -> Option<Ownership> {
    Some(Ownership {
        m_meet,
        m_apex,
        sigma: OWN_TEST_SIGMA,
        entry_in_path: false,
        dbg: crate::ownership::MeetDbg::default(),
    })
}

impl Fx {
    /// A station outside a braking zone whose next braking point is `lo..=hi` metres ahead (no
    /// other condition), `skip` stations of that kind skipped.
    fn onset_station(&self, lo: f64, hi: f64, skip: usize) -> f64 {
        self.onset_stations_all(lo, hi)
            .into_iter()
            .nth(skip)
            .expect("a station just before a braking point")
    }

    /// One station per heavy braking zone (the first of its run).
    fn onset_stations(&self, lo: f64, hi: f64) -> Vec<f64> {
        let mut out: Vec<f64> = Vec::new();
        for s in self.onset_stations_all(lo, hi) {
            if out.last().is_none_or(|&p| s - p > 30.0) {
                out.push(s);
            }
        }
        out
    }

    fn onset_stations_all(&self, lo: f64, hi: f64) -> Vec<f64> {
        (0..self.track.length() as usize)
            .map(|k| k as f64)
            .filter(|&s| {
                let a = braking_ahead(&self.track, &self.profile, s);
                // A heavy zone: the profile falls by at least `HEAVY_DROP_MPS` within 400 m.
                let low = (0..80)
                    .map(|k| self.profile.v_at(self.track.wrap_s(s + 5.0 * f64::from(k))))
                    .fold(f64::INFINITY, f64::min);
                !a.in_zone
                    && a.start.is_some_and(|d| (lo..=hi).contains(&d))
                    && self.profile.v_at(s) - low >= HEAVY_DROP_MPS
            })
            .collect()
    }
}

/// A running set-up attack on car 1 at the braking onset: the machine in `Attack` with the state
/// `own`, the lead `ds` ahead on the racing line, the ego `offset` inside.
fn own_run<'a>(
    fx: &'a Fx,
    ownership: bool,
    own: OwnPhase,
    ego_s: f64,
    ds: f64,
) -> (Run<'a>, Scene) {
    let mut r = Run::in_pressure(fx);
    r.m.live_abort = true;
    r.m.ownership = ownership;
    let sign = fx.inside_sign(ego_s);
    let offset = 3.0 * sign;
    r.m.belief = Some(EngagementBelief {
        role: EngagementRole::Attacker,
        opponent: 1,
        phase: EngagementPhase::Attack,
        phase_entered_at: r.tick - 30,
    });
    r.m.attack = Some(AttackState {
        kind: AttackKind::Braking,
        offset,
        abort_remaining: 400.0,
        s_x: fx.track.wrap_s(ego_s + 400.0),
        d_pred: 0.5,
        k_b: 0.9,
        armed: false,
        m_seen: false,
        setup: true,
        s_d: fx.track.wrap_s(ego_s + 120.0),
        ti_abort: false,
        zone_key: 7,
        q_seen: false,
        last_s: ego_s,
        returned_at: None,
        own,
        // The lead's braking already measured (amendment 4 B); `go_waits_*` sets it to 0.
        own_lead_braking_ticks: OWN_GO_SETTLE_TICKS,
        dive_hold: None,
    });
    let mut sc = Scene::tow(ego_s, ds, 0.0);
    sc.ego_t = fx.trajectory.t_at(ego_s) + offset;
    sc.risk = 0.5;
    (r, sc)
}

/// Seeds the held predictions the next step reads (the machine holds one for 6 ticks).
fn hold(
    r: &mut Run<'_>,
    normal: Option<Ownership>,
    dive: Option<Ownership>,
    full: Option<Ownership>,
) {
    r.m.own_last = Some(OwnTelemetry {
        tick: r.tick,
        opponent: 1,
        normal,
        dive,
        full,
        cf: [None; 6],
    });
}

fn own_of(r: &Run<'_>) -> OwnPhase {
    r.m.attack.expect("an attack").own
}

#[test]
fn go_waits_until_the_leads_braking_is_measured() {
    // Amendment 4 B: at the onset with predictions that own, but the lead not yet seen braking,
    // the attack stays Pending (no Go, no no-Go).
    let fx = Fx::new();
    let s = fx.onset_station(2.0, 14.0, 0);
    let (mut r, sc) = own_run(&fx, true, OwnPhase::Pending, s, 12.0);
    r.m.attack.as_mut().unwrap().own_lead_braking_ticks = 0;
    hold(&mut r, pred(2.0, 2.0), pred(3.0, 3.0), pred(-9.0, -9.0));
    r.step(&sc);
    assert_eq!(own_of(&r).label(), "pending");
    let c = r.m.status().counters;
    assert_eq!((c.ownership_go, c.ownership_no_go), (0, 0));
}

#[test]
fn go_needs_the_threshold_z_sigma_and_the_dive_only_when_normal_does_not_own() {
    let fx = Fx::new();
    let s = fx.onset_station(2.0, 14.0, 0);
    // r = 0.5: z = 0.5, threshold 1.0 m (sigma 2). The Pending attack decides at the onset.
    let cases = [
        // (normal, dive) -> expected
        (pred(0.2, 0.2), pred(1.5, 1.5), "go_dive"),
        (pred(1.0, 1.0), pred(0.0, 0.0), "go"), // the threshold itself owns; Normal needs no dive
        (pred(0.99, 1.2), pred(1.5, 0.99), "no_go"), // m_apex below the threshold: not owned
        (pred(0.0, 3.0), pred(1.5, 1.0), "go_dive"), // m_meet below on Normal only
        (None, pred(2.0, 2.0), "go_dive"),
        (pred(2.0, 2.0), None, "go"),
        (None, None, "no_go"),
    ];
    for (k, (normal, dive, want)) in cases.into_iter().enumerate() {
        let (mut r, sc) = own_run(&fx, true, OwnPhase::Pending, s, 12.0);
        hold(&mut r, normal, dive, pred(-9.0, -9.0));
        r.step(&sc);
        assert_eq!(own_of(&r).label(), want, "case {k}");
        let c = r.m.status().counters;
        match want {
            "no_go" => {
                assert_eq!((c.ownership_go, c.ownership_no_go), (0, 1));
                // `v_X` is armed at once, nothing is waived and the dive is off.
                assert!(
                    r.m.attack.unwrap().armed && r.m.conflict().is_some(),
                    "case {k}"
                );
                assert_eq!(
                    (r.m.ownership_waiver(), r.m.dive_brake_scale().is_some()),
                    (None, false)
                );
            }
            _ => {
                assert_eq!((c.ownership_go, c.ownership_no_go), (1, 0));
                assert_eq!(c.ownership_go_dive, u32::from(want == "go_dive"));
                assert_eq!(r.m.ownership_waiver(), Some(1), "case {k}");
                assert_eq!(
                    r.m.dive_brake_scale().is_some(),
                    want == "go_dive",
                    "case {k}"
                );
                // `v_X` stays disarmed through the waiver.
                assert!(r.m.conflict().is_none(), "case {k}");
            }
        }
    }
    // The threshold scales with `1 - r`: at r = 1 the threshold is 0, at r = 0 it is the full sigma.
    for (risk, dive_m, want) in [
        (1.0, 0.0, "go_dive"),
        (0.0, 1.9, "no_go"),
        (0.0, 2.0, "go_dive"),
    ] {
        let (mut r, mut sc) = own_run(&fx, true, OwnPhase::Pending, s, 12.0);
        sc.risk = risk;
        hold(
            &mut r,
            pred(-1.0, -1.0),
            pred(dive_m, dive_m),
            pred(-9.0, -9.0),
        );
        r.step(&sc);
        assert_eq!(own_of(&r).label(), want, "risk {risk} dive {dive_m}");
    }
    // Before the onset nothing is decided; with the switch off nothing is ever decided.
    let early = fx.onset_station(200.0, 260.0, 0);
    let (mut r, sc) = own_run(&fx, true, OwnPhase::Pending, early, 12.0);
    hold(&mut r, pred(5.0, 5.0), pred(5.0, 5.0), pred(5.0, 5.0));
    r.step(&sc);
    assert_eq!(own_of(&r), OwnPhase::Pending);
    assert_eq!(r.m.ownership_waiver(), None);
    let (mut r, sc) = own_run(&fx, false, OwnPhase::Off, s, 12.0);
    hold(&mut r, pred(5.0, 5.0), pred(5.0, 5.0), pred(5.0, 5.0));
    r.step(&sc);
    assert_eq!(own_of(&r), OwnPhase::Off);
    assert_eq!(
        (r.m.ownership_waiver(), r.m.dive_brake_scale().is_some()),
        (None, false)
    );
    assert_eq!(r.m.status().counters.ownership_go, 0);
}

/// A prediction whose paths were already closer than `reach` when the cars entered the window.
fn pred_in_path(m_meet: f64, m_apex: f64) -> Option<Ownership> {
    pred(m_meet, m_apex).map(|o| Ownership {
        entry_in_path: true,
        ..o
    })
}

#[test]
fn a_dive_in_the_opponents_path_at_the_window_entry_is_no_go_offset_insufficient() {
    // Amendment 3: however large `M` is, a prediction in path at the entry is not owned.
    let fx = Fx::new();
    let s = fx.onset_station(2.0, 14.0, 0);
    let (mut r, sc) = own_run(&fx, true, OwnPhase::Pending, s, 12.0);
    hold(
        &mut r,
        pred_in_path(9.0, 9.0),
        pred_in_path(9.0, 9.0),
        pred(-9.0, -9.0),
    );
    r.step(&sc);
    assert_eq!(own_of(&r), OwnPhase::NoGo);
    let c = r.m.status().counters;
    assert_eq!(
        (
            c.ownership_go,
            c.ownership_no_go,
            c.ownership_offset_insufficient
        ),
        (0, 1, 1)
    );
    // The same numbers with the paths falling into conflict inside the window: Go.
    let (mut r, sc) = own_run(&fx, true, OwnPhase::Pending, s, 12.0);
    hold(&mut r, pred(9.0, 9.0), pred(9.0, 9.0), pred(-9.0, -9.0));
    r.step(&sc);
    assert_eq!(own_of(&r).label(), "go");
    assert_eq!(r.m.status().counters.ownership_offset_insufficient, 0);
    // A no-Go for the plain reason (`M` too small) is not counted as an insufficient offset.
    let (mut r, sc) = own_run(&fx, true, OwnPhase::Pending, s, 12.0);
    hold(&mut r, pred(-9.0, -9.0), pred(-9.0, -9.0), pred(-9.0, -9.0));
    r.step(&sc);
    assert_eq!(r.m.status().counters.ownership_offset_insufficient, 0);
}

#[test]
fn the_dive_brakes_at_the_baked_limit_of_its_zone_and_at_one_without_an_entry() {
    let fx = Fx::new();
    let s = fx.onset_station(2.0, 14.0, 0);
    // The attack's zone key is 7 (`own_run`).
    for (entries, want) in [
        (vec![(7, 1.17), (9, 1.03)], 1.17),
        (vec![(9, 1.03)], 1.00),
        (vec![], 1.00),
    ] {
        let (mut r, sc) = own_run(&fx, true, OwnPhase::Pending, s, 12.0);
        r.m.set_dive_limits(crate::dive_limits::DiveLimits::new(entries));
        hold(&mut r, pred(0.2, 0.2), pred(1.5, 1.5), pred(-9.0, -9.0));
        r.step(&sc);
        assert_eq!(own_of(&r).label(), "go_dive");
        assert_eq!(r.m.dive_brake_scale(), Some(want));
        assert_eq!(r.m.status().dive_brake_scale, Some(want));
    }
    // No Go with the dive: no scale, whatever the table says.
    let (mut r, sc) = own_run(&fx, true, OwnPhase::Pending, s, 12.0);
    r.m.set_dive_limits(crate::dive_limits::DiveLimits::new(vec![(7, 1.17)]));
    hold(&mut r, pred(0.2, 0.2), pred(0.0, 0.0), pred(-9.0, -9.0));
    r.step(&sc);
    assert_eq!(own_of(&r).label(), "no_go");
    assert_eq!(r.m.dive_brake_scale(), None);
}

#[test]
fn the_real_prediction_gives_go_for_a_close_follower_and_no_go_for_a_far_one() {
    let fx = Fx::new();
    let (mut go, mut no_go) = (0, 0);
    for s in fx.onset_stations(2.0, 14.0) {
        for closing in [4.0, 10.0] {
            for k in 0..30 {
                let ds = 4.0 + f64::from(k);
                let (mut r, mut sc) = own_run(&fx, true, OwnPhase::Pending, s, ds);
                // The lead is slower than the ego (the closing that made the attack); the ego holds the
                // set-up line (Amendment 3: a car on the lead's own line is in its path at the entry).
                sc.cars[0].3 = V - closing;
                sc.lateral = held(&fx, &sc, 3.0 * fx.inside_sign(s));
                r.step(&sc);
                let t = r.m.own_last.expect("the prediction ran");
                let z = 1.0 - sc.risk;
                let meets = |o: Option<Ownership>| o.is_some_and(|o| o.at_least(z * o.sigma));
                let want_go = meets(t.normal) || meets(t.dive);
                match own_of(&r) {
                    OwnPhase::Go { dive, .. } => {
                        assert!(want_go && dive == !meets(t.normal), "s {s} ds {ds}: {t:?}");
                        go += 1;
                    }
                    OwnPhase::NoGo => {
                        assert!(!want_go, "s {s} ds {ds}: {t:?}");
                        no_go += 1;
                    }
                    other => panic!("s {s} ds {ds}: {other:?}"),
                }
            }
        }
    }
    assert!(
        go > 0 && no_go > 0,
        "both outcomes occur over the gaps: go {go}, no go {no_go}"
    );
}

#[test]
fn the_give_up_before_the_point_of_no_return_rearms_v_x_and_aborts() {
    let fx = Fx::new();
    let s = fx.onset_station(2.0, 14.0, 0);
    let s_a = ownership::apex_station(&fx.track, &fx.profile, s).unwrap();
    for plan_dive in [true, false] {
        let (mut r, sc) = own_run(
            &fx,
            true,
            OwnPhase::Go {
                dive: plan_dive,
                s_a,
            },
            s,
            8.0,
        );
        // The plan in force lost the apex (`m_apex < 0`); full braking would still stay behind.
        let bad = pred(0.5, -0.1);
        let ok = pred(3.0, 3.0);
        let (normal, dive) = if plan_dive { (ok, bad) } else { (bad, ok) };
        hold(&mut r, normal, dive, pred(-6.0, -6.0));
        r.step(&sc);
        assert_eq!(r.m.status().decision, "abort_ownership", "dive {plan_dive}");
        assert_eq!(r.phase(), Some(EngagementPhase::Abort));
        assert_eq!(own_of(&r), OwnPhase::GaveUp);
        let c = r.m.status().counters;
        assert_eq!(
            (c.ownership_give_up, c.ownership_give_up_late, c.aborts),
            (1, 0, 1)
        );
        // `v_X` is re-armed; the waivers are gone; the patience counts it like a turn-in abort.
        assert!(r.m.attack.unwrap().armed && r.m.conflict().is_some());
        assert!(!r.m.attack.unwrap().ti_abort);
        assert_eq!(
            (r.m.ownership_waiver(), r.m.dive_brake_scale().is_some()),
            (None, false)
        );
        assert_eq!((r.m.patience.len(), r.m.setup_aborts.len()), (1, 1));
        assert_eq!(c.aborts_turn_in, 0);
    }
}

#[test]
fn after_the_point_of_no_return_the_attacker_holds_its_side_capped_below_the_opponent() {
    let fx = Fx::new();
    let s = fx.onset_station(2.0, 14.0, 0);
    let s_a = ownership::apex_station(&fx.track, &fx.profile, s).unwrap();
    // Even full braking can no longer put the ego behind (`m_meet >= -1`), yet the dive lost the apex.
    let (mut r, sc) = own_run(&fx, true, OwnPhase::Go { dive: true, s_a }, s, 4.0);
    hold(&mut r, pred(-0.5, -0.5), pred(0.2, -0.3), pred(-1.0, -0.5));
    r.step(&sc);
    assert_eq!(r.m.status().decision, "abort_ownership");
    let c = r.m.status().counters;
    assert_eq!((c.ownership_give_up, c.ownership_give_up_late), (1, 1));
    let st = r.m.attack.unwrap();
    // `v_X` stays off (a bound that demands more than the car can brake); the turn-in cap applies.
    assert!(!st.armed && st.ti_abort && r.m.conflict().is_none());
    let side = st.offset;
    r.step(&sc);
    assert_eq!(
        r.m.target_offset(),
        Some(side),
        "it holds its side, it does not steer out"
    );
    let lead_speed = V;
    assert_eq!(
        r.m.abort_speed_cap(),
        Some(lead_speed - ABORT_DROP_TURN_IN_MPS),
        "capped below the opponent while overlapped"
    );
    assert_eq!(r.phase(), Some(EngagementPhase::Abort));
}

#[test]
fn a_prediction_that_cannot_be_made_gives_up_but_an_opponent_already_passed_does_not() {
    let fx = Fx::new();
    let s = fx.onset_station(2.0, 14.0, 0);
    let s_a = ownership::apex_station(&fx.track, &fx.profile, s).unwrap();
    let (mut r, sc) = own_run(&fx, true, OwnPhase::Go { dive: true, s_a }, s, 8.0);
    hold(&mut r, None, None, None);
    r.step(&sc);
    assert_eq!(r.m.status().decision, "abort_ownership");
    // The ego already beside or past the opponent's centre owns it whatever the prediction says.
    let (mut r, sc) = own_run(&fx, true, OwnPhase::Go { dive: true, s_a }, s, -1.0);
    hold(&mut r, None, pred(-5.0, -5.0), None);
    r.step(&sc);
    assert_eq!(own_of(&r).label(), "go_dive");
    assert_eq!(r.m.ownership_waiver(), Some(1));
}

#[test]
fn ownership_replaces_the_turn_in_and_lines_met_aborts_until_the_apex_only() {
    let fx = Fx::new();
    let s = fx.onset_station(2.0, 14.0, 0);
    let s_a = ownership::apex_station(&fx.track, &fx.profile, s).unwrap();
    let past_apex = fx.track.wrap_s(s - 1.0);
    let good = pred(3.0, 3.0);
    // The conflict station is reached (`abort_remaining <= 0`), the lines have met (2.0 m apart
    // laterally) and Q does not hold; the lead's turn-in station is already behind the lead.
    let scene = |own: OwnPhase| {
        let (mut r, mut sc) = own_run(&fx, true, own, s, 12.0);
        sc.ego_t = fx.trajectory.t_at(s) + 2.0 * fx.inside_sign(s);
        {
            let st = r.m.attack.as_mut().unwrap();
            st.abort_remaining = -1.0;
            st.s_d = fx.track.wrap_s(s - 20.0);
        }
        hold(&mut r, good, good, pred(-9.0, -9.0));
        r.step(&sc);
        r
    };
    // Without ownership the same state aborts at once (the turn-in, which comes first).
    let r = scene(OwnPhase::Off);
    assert_eq!(r.phase(), Some(EngagementPhase::Abort));
    assert_eq!(r.m.status().decision, "abort_turn_in");
    // A Go before the apex neither turns in nor ends at the conflict station.
    let r = scene(OwnPhase::Go { dive: true, s_a });
    assert_eq!(r.phase(), Some(EngagementPhase::Attack));
    assert_eq!(r.m.status().counters.aborts, 0);
    assert_eq!(r.m.ownership_waiver(), Some(1));
    // Past the apex the waivers are gone and the existing aborts apply again.
    let r = scene(OwnPhase::Go {
        dive: true,
        s_a: past_apex,
    });
    assert_eq!(r.phase(), Some(EngagementPhase::Abort));
    assert_eq!(r.m.ownership_waiver(), None);
    // The anomalous-opponent abort is never waived.
    let (mut r, sc) = own_run(&fx, true, OwnPhase::Go { dive: true, s_a }, s, 12.0);
    r.model.force_anomalous(1);
    hold(&mut r, good, good, good);
    r.step(&sc);
    assert_eq!(r.m.status().decision, "abort_anomalous");
}

#[test]
fn a_body_overlap_now_lifts_the_waiver_without_ending_the_attack() {
    let fx = Fx::new();
    let s = fx.onset_station(2.0, 14.0, 0);
    let s_a = ownership::apex_station(&fx.track, &fx.profile, s).unwrap();
    let good = pred(3.0, 3.0);
    let (mut r, mut sc) = own_run(&fx, true, OwnPhase::Go { dive: true, s_a }, s, 2.0);
    sc.ego_t = fx.trajectory.t_at(s) + 0.5 * fx.inside_sign(s);
    hold(&mut r, good, good, good);
    r.step(&sc);
    assert_eq!(r.m.ownership_waiver(), None, "the bodies overlap now");
    assert_eq!(own_of(&r).label(), "go_dive");
    assert_eq!(r.m.status().counters.ownership_give_up, 0);
}

#[test]
fn the_waiver_is_for_the_opponent_only() {
    use crate::interaction::{
        assess, assess_with, pair_without_waived, without_waived, PairReq, PathCtx,
    };
    use crate::perception::PerceivedCar;
    use crate::predictive::PairExpect;
    let fx = Fx::new();
    let car = |id: u32, ds: f64, t: f64, v: f64| PerceivedCar {
        id,
        ds,
        t,
        s_dot: v,
        t_dot: 0.0,
        yaw_rel: 0.0,
        half_length: HL,
        half_width: HW,
    };
    let s0 = 1000.0;
    let ctx = PathCtx {
        track: &fx.track,
        ego_s: s0,
        ego_t: 0.0,
        ego_speed: 50.0,
        ego_half_length: HL,
        ego_half_width: HW,
        planned_t: &|_| 0.0,
        line_t: &|_| 0.0,
        transition_len: &|_| 5.0,
        release_predicted: None,
    };
    // The opponent (id 1) and another car (id 2) both in path and slower.
    let cars = [car(1, 14.0, 0.0, 30.0), car(2, 90.0, 0.0, 45.0)];
    let run = |cars: Vec<PerceivedCar>| assess(cars.into_iter(), 50.0, 8.0, 8.0, 0.4, &ctx);
    let all = run(cars.to_vec());
    let only_other = run(vec![cars[1]]);
    let only_opp = run(vec![cars[0]]);
    let waived = run(without_waived(cars.into_iter(), Some(1)).collect());
    // The opponent bound is gone; the other car's bound is exactly what it was without the opponent.
    assert_eq!(waived.v_safe.to_bits(), only_other.v_safe.to_bits());
    assert_eq!(waived.lead.map(|l| l.id), Some(2));
    assert!(
        only_opp.v_safe < waived.v_safe,
        "the opponent alone would have bound lower"
    );
    assert!(all.v_safe <= waived.v_safe);
    // Nobody waived: every car stays; waiving a car that is not there changes nothing.
    let none = run(without_waived(cars.into_iter(), None).collect());
    assert_eq!(none.v_safe.to_bits(), all.v_safe.to_bits());
    let other = run(without_waived(cars.into_iter(), Some(9)).collect());
    assert_eq!(other.v_safe.to_bits(), all.v_safe.to_bits());
    // The pair: dropped for the waived opponent, kept for any other.
    let pair = PairReq {
        opp_id: 1,
        expect: PairExpect {
            k_b: 0.9,
            d_pair: 0.5,
        },
    };
    assert_eq!(pair_without_waived(Some(pair), Some(1)), None);
    assert_eq!(pair_without_waived(Some(pair), Some(2)), Some(pair));
    assert_eq!(pair_without_waived(Some(pair), None), Some(pair));
    // `assess_with` still applies the mirror pair expectation to a car that is not waived.
    let pred_model = LeadModel::new();
    let pctx = PredictCtx {
        model: &pred_model,
        profile: &fx.profile,
        envelope: &fx.envelope,
        trajectory: &fx.trajectory,
    };
    let with_pair = assess_with(
        cars.into_iter(),
        50.0,
        8.0,
        8.0,
        0.4,
        &ctx,
        Some(&pctx),
        None,
        pair_without_waived(Some(pair), Some(2)).as_ref(),
    );
    assert!(with_pair.mirror_pair);
    let waived_pair = assess_with(
        without_waived(cars.into_iter(), Some(1)),
        50.0,
        8.0,
        8.0,
        0.4,
        &ctx,
        Some(&pctx),
        None,
        pair_without_waived(Some(pair), Some(1)).as_ref(),
    );
    assert!(!waived_pair.mirror_pair);
    // A tick of the machine waives the id of its opponent and nobody else.
    let s = fx.onset_station(2.0, 14.0, 0);
    let s_a = ownership::apex_station(&fx.track, &fx.profile, s).unwrap();
    let (mut r, mut sc) = own_run(&fx, true, OwnPhase::Go { dive: false, s_a }, s, 12.0);
    sc.cars.push((2, 40.0, 0.0, 30.0));
    hold(&mut r, pred(3.0, 3.0), pred(3.0, 3.0), pred(3.0, 3.0));
    r.step(&sc);
    assert_eq!(r.m.ownership_waiver(), Some(1));
}

/// The set-up commit with the switch on or off: `Some(setup_decision)` of the run, `None` when it
/// committed.
fn setup_run(fx: &Fx, ownership: bool, s: f64, ds: f64, closing: f64) -> (Run<'_>, bool) {
    let mut r = Run::in_pressure(fx);
    r.m.live_abort = true;
    r.m.ownership = ownership;
    let sc = Scene::tow(s, ds, closing);
    let _ = r.run_for(&sc, CLOSING_1S_TICKS as u64 + 90);
    let committed = r.m.status().counters.setup_entries == 1;
    (r, committed)
}

#[test]
fn position_commits_a_set_up_attack_only_where_the_dive_is_predicted_to_own_the_apex() {
    let fx = Fx::new();
    let (mut both, mut refused, mut seen) = (0, 0, 0);
    for s in (0..fx.track.length() as usize)
        .step_by(23)
        .map(|k| k as f64)
    {
        let a = braking_ahead(&fx.track, &fx.profile, s);
        if a.in_zone || !a.start.is_some_and(|d| (2.5 * V..=3.4 * V).contains(&d)) {
            continue;
        }
        if !power_limited(&fx.track, &fx.trajectory, &fx.profile, s) {
            continue;
        }
        for ds in [8.0, 16.0] {
            for closing in [2.0, 8.0] {
                let (_, base) = setup_run(&fx, false, s, ds, closing);
                if !base {
                    continue;
                }
                seen += 1;
                let (r, with) = setup_run(&fx, true, s, ds, closing);
                let c = r.m.status().counters;
                if with {
                    both += 1;
                    assert_eq!(own_of(&r), OwnPhase::Pending);
                    assert_eq!(c.ownership_refused, 0);
                } else {
                    // Refused for the ownership alone: the same scene committed without it.
                    refused += 1;
                    assert!(c.ownership_refused > 0, "s {s} ds {ds} closing {closing}");
                    let why = r.m.status().setup_decision;
                    assert!(
                        matches!(why, "no_ownership" | "offset_insufficient"),
                        "{why}"
                    );
                    assert_eq!(
                        c.ownership_offset_insufficient > 0,
                        why == "offset_insufficient"
                    );
                    assert!(r.m.attack.is_none());
                }
            }
        }
    }
    assert!(
        seen > 0,
        "some scene commits a set-up attack without the switch"
    );
    assert!(
        both > 0 && refused > 0,
        "committed {both}, refused {refused}"
    );
}

#[test]
fn the_ownership_switch_is_off_by_default_and_not_part_of_the_coupled_switch() {
    assert!(!AttackOptions::default().ownership);
    assert!(!AttackOptions::coupled(true).ownership);
    assert!(!AttackOptions::coupled(false).ownership);
}

#[test]
fn the_go_is_decided_before_the_turn_in_abort_can_end_the_attack() {
    let fx = Fx::new();
    // Far from the braking onset, but the lead has passed its turn-in station.
    let early = fx.onset_station(200.0, 260.0, 0);
    let good = pred(3.0, 3.0);
    let (mut r, sc) = own_run(&fx, true, OwnPhase::Pending, early, 12.0);
    r.m.attack.as_mut().unwrap().s_d = fx.track.wrap_s(early - 20.0);
    hold(&mut r, good, good, good);
    r.step(&sc);
    assert_eq!(
        own_of(&r).label(),
        "go",
        "decided at the turn-in, not at the onset"
    );
    assert_eq!(
        r.phase(),
        Some(EngagementPhase::Attack),
        "the turn-in abort is waived by the Go"
    );
    // A no-Go at that moment lets the abort end the attack, as before.
    let bad = pred(-3.0, -3.0);
    let (mut r, sc) = own_run(&fx, true, OwnPhase::Pending, early, 12.0);
    r.m.attack.as_mut().unwrap().s_d = fx.track.wrap_s(early - 20.0);
    hold(&mut r, bad, bad, bad);
    r.step(&sc);
    assert_eq!(own_of(&r), OwnPhase::NoGo);
    assert_eq!(r.m.status().decision, "abort_turn_in");
}

/// Contract AO1: `own_run` as a plain (not set-up) attack, with the AO1 switch `ao`.
fn plain_own_run<'a>(fx: &'a Fx, ao: bool, own: OwnPhase, ego_s: f64, ds: f64) -> (Run<'a>, Scene) {
    let (mut r, sc) = own_run(fx, true, own, ego_s, ds);
    r.m.attack_own = ao;
    let st = r.m.attack.as_mut().unwrap();
    st.setup = false;
    st.armed = true;
    (r, sc)
}

#[test]
fn ao1_a_plain_attack_with_ownership_goes_and_dives_with_v_x_waived() {
    let fx = Fx::new();
    let s = fx.onset_station(2.0, 14.0, 0);
    let (mut r, sc) = plain_own_run(&fx, true, OwnPhase::Pending, s, 12.0);
    hold(&mut r, pred(0.2, 0.2), pred(1.5, 1.5), pred(-9.0, -9.0));
    r.step(&sc);
    assert_eq!(own_of(&r).label(), "go_dive");
    assert_eq!(r.m.status().counters.ownership_go_dive, 1);
    assert!(r.m.dive_brake_scale().is_some(), "the dive brakes late");
    assert_eq!(r.m.ownership_waiver(), Some(1));
    assert!(r.m.conflict().is_none(), "v_X is waived through the Go");
    assert!(r.phase().is_some_and(|p| p.in_attack()));
}

#[test]
fn ao1_a_plain_no_go_ends_the_attack_at_once_but_a_set_up_no_go_does_not() {
    let fx = Fx::new();
    let s = fx.onset_station(2.0, 14.0, 0);
    let (mut r, sc) = plain_own_run(&fx, true, OwnPhase::Pending, s, 12.0);
    hold(&mut r, pred(-3.0, -3.0), pred(-3.0, -3.0), pred(-9.0, -9.0));
    r.step(&sc);
    assert_eq!(own_of(&r), OwnPhase::NoGo);
    assert_eq!(r.phase(), Some(EngagementPhase::Abort));
    assert_eq!(r.m.status().decision, "abort_ownership");
    assert_eq!(r.m.status().counters.attack_own_no_go_aborts, 1);
    // The set-up attack with the same predictions keeps running to its turn-in (TI).
    let (mut r, sc) = own_run(&fx, true, OwnPhase::Pending, s, 12.0);
    hold(&mut r, pred(-3.0, -3.0), pred(-3.0, -3.0), pred(-9.0, -9.0));
    r.step(&sc);
    assert_eq!(own_of(&r), OwnPhase::NoGo);
    assert_eq!(r.phase(), Some(EngagementPhase::Attack));
    assert_eq!(r.m.status().counters.attack_own_no_go_aborts, 0);
}

#[test]
fn ao1_a_plain_attack_without_the_ownership_logic_is_unchanged() {
    // `own` Off (every plain commit without the switch): no Go, no dive, no waiver, v_X armed.
    let fx = Fx::new();
    let s = fx.onset_station(2.0, 14.0, 0);
    let (mut r, sc) = plain_own_run(&fx, false, OwnPhase::Off, s, 12.0);
    hold(&mut r, pred(5.0, 5.0), pred(5.0, 5.0), pred(5.0, 5.0));
    r.step(&sc);
    assert_eq!(own_of(&r), OwnPhase::Off);
    assert_eq!(
        (r.m.ownership_waiver(), r.m.dive_brake_scale().is_some()),
        (None, false)
    );
    assert!(r.m.conflict().is_some(), "v_X armed");
    let c = r.m.status().counters;
    assert_eq!(
        (c.ownership_go, c.ownership_no_go, c.attack_own_no_go_aborts),
        (0, 0, 0)
    );
    assert!(r.phase().is_some_and(|p| p.in_attack()));
}

/// Audit F2: the dive-window commit itself through `try_attack`. Without the switch (or without
/// ownership) the commit is as before (`own` Off, `s_d` and `zone_key` 0); with both, it either is
/// refused by the Position check (counted, no attack) or enters `Pending` with the zone's key and
/// turn-in, and the counters add up.
#[test]
fn ao1_the_plain_commit_runs_the_position_check_only_with_the_switch_and_ownership() {
    let fx = Fx::new();
    let v = 40.0;
    let s = fx
        .station_before_zone(0.5 * v, |s| attack_run(&fx, &dive_scene(s, v)).1.is_some())
        .expect("a dive-window station");
    let sc = dive_scene(s, v);
    for (ao, own) in [(false, false), (true, false), (false, true)] {
        let mut r = Run::in_pressure(&fx);
        r.m.attack_own = ao;
        r.m.ownership = own;
        assert!(
            r.run_for(&sc, 400).is_some(),
            "ao {ao} own {own}: the old commit"
        );
        let st = r.m.attack.expect("attack");
        assert_eq!(
            (st.own, st.s_d, st.zone_key),
            (OwnPhase::Off, 0.0, 0),
            "ao {ao} own {own}"
        );
        let c = r.m.status().counters;
        assert_eq!((c.attack_own_refused, c.attack_own_entries), (0, 0));
    }
    let (mut refused, mut entered) = (0, 0);
    for ds in [8.0, 10.0, 14.0, 18.0] {
        for closing in [2.0, 6.0, 12.0] {
            let mut sc = dive_scene(s, v);
            sc.cars[0].1 = 2.0 * HL + ds;
            sc.cars[0].3 = v - closing;
            let mut r = Run::in_pressure(&fx);
            r.m.attack_own = true;
            r.m.ownership = true;
            let began = r.run_for(&sc, 400);
            let c = r.m.status().counters;
            match began {
                Some(_) => {
                    let st = r.m.attack.expect("attack");
                    assert_eq!(st.own, OwnPhase::Pending, "ds {ds} closing {closing}");
                    assert!(!st.setup);
                    assert_ne!(st.zone_key, 0, "the zone's key");
                    assert!(st.s_d != 0.0, "the lead's turn-in");
                    assert_eq!(c.attack_own_entries, 1);
                    let (_, m_apex) = r.m.own_position.expect("the Position check ran");
                    assert!(
                        m_apex >= 0.0,
                        "entered only when the dive owns the apex: {m_apex}"
                    );
                    entered += 1;
                }
                None => {
                    if c.attack_own_refused > 0 {
                        assert_eq!(c.attack_own_entries, 0);
                        let d = r.m.status().decision;
                        assert!(
                            d == "attack_no_ownership" || d == "attack_offset_insufficient",
                            "{d}"
                        );
                        let (_, m_apex) = r.m.own_position.expect("the Position check ran");
                        assert!(
                            d == "attack_offset_insufficient" || m_apex < 0.0,
                            "{m_apex}"
                        );
                        refused += 1;
                    }
                }
            }
        }
    }
    assert!(refused > 0, "some dives are predicted not to own the apex");
    let _ = entered;
}

/// Audit F2 (contract AA2): in an Abort with the nose ahead (ds < 0) the drop-behind cap is lifted
/// only with the switch; with the nose behind it is kept either way.
#[test]
fn aa2_lifts_the_abort_cap_only_with_the_nose_ahead() {
    let fx = Fx::new();
    let sum_hl = 2.0 * HL;
    let cap_at = |aa2: bool, ds: f64| {
        let (mut r, sc, offset) = attacking(&fx);
        r.m.abort_nose_ahead_free = aa2;
        let mut at = at_abort_station(&r, &sc);
        at.lateral = held(&fx, &at, offset);
        at.ego_dt = Some(offset);
        at.cars[0].1 = sum_hl + 1.0;
        r.step(&at);
        assert_eq!(r.phase(), Some(EngagementPhase::Abort));
        // The cap is a live-abort rule: on from here.
        r.m.live_abort = true;
        at.cars[0].1 = ds;
        r.step(&at);
        assert_eq!(
            r.phase(),
            Some(EngagementPhase::Abort),
            "still aborting at ds {ds}"
        );
        (
            r.m.abort_speed_cap(),
            r.m.status().counters.abort_nose_ahead_free_ticks,
        )
    };
    assert!(
        cap_at(false, -0.5).0.is_some(),
        "the old cap with the nose ahead"
    );
    assert_eq!(
        cap_at(true, -0.5),
        (None, 1),
        "AA2 lifts it and counts the tick"
    );
    assert!(cap_at(true, 0.5).0.is_some(), "nose behind: capped");
    assert_eq!(cap_at(true, 0.5).1, 0);
}

#[test]
fn ao1_is_off_by_default() {
    let fx = Fx::new();
    let r = Run::in_pressure(&fx);
    assert!(!r.m.attack_own);
    assert!(!r.m.meet_margin && r.m.meet_margin_m() == 0.0);
}

/// A prediction with a meet at step `k_meet` (`-1`: none) and the apex at `k_apex`.
fn pred_k(m_meet: f64, m_apex: f64, k_meet: i32, k_apex: i32) -> Option<Ownership> {
    pred(m_meet, m_apex).map(|mut o| {
        o.dbg.k_meet = k_meet;
        o.dbg.k_apex = k_apex;
        o
    })
}

#[test]
fn mj1_a_meet_is_jumped_only_more_than_three_steps_before_the_continuation() {
    let o = |k| pred_k(-3.0, 2.0, k, 30).unwrap();
    let prev = pred_k(2.0, 3.0, 20, 31).unwrap();
    // Continuation of 20 is 19; 15 is 4 steps earlier (a jump), 16 is 3 (not).
    assert!(meet_jumped(&o(15), &prev));
    assert!(!meet_jumped(&o(16), &prev));
    assert!(!meet_jumped(&o(19), &prev));
    // No meet before: the reference is the previous apex step.
    let no_meet = pred_k(3.0, 3.0, -1, 31).unwrap();
    assert!(meet_jumped(&o(26), &no_meet) && !meet_jumped(&o(27), &no_meet));
    // No meet now: nothing jumped.
    assert!(!meet_jumped(&o(-1), &prev));
}

#[test]
fn mj1_a_jumped_meet_does_not_give_up_the_go_but_a_lost_apex_or_a_continued_meet_does() {
    let fx = Fx::new();
    let s = fx.onset_station(2.0, 14.0, 0);
    let s_a = ownership::apex_station(&fx.track, &fx.profile, s).unwrap();
    let ok = pred_k(3.0, 3.0, 25, 30);
    let prev = |r: &mut Run<'_>| {
        r.m.own_prev = Some(OwnTelemetry {
            tick: r.tick,
            opponent: 1,
            normal: ok,
            dive: ok,
            full: pred(-6.0, -6.0),
            cf: [None; 6],
        });
    };
    // (gap, guard, prediction, gives up, kept ticks)
    let cases = [
        (8.0, true, pred_k(-4.0, 3.0, 10, 30), false, 1), // jumped: kept
        (8.0, false, pred_k(-4.0, 3.0, 10, 30), true, 0), // switch off: as before
        (8.0, true, pred_k(-0.5, 3.0, 23, 30), true, 0),  // continued meet, negative: given up
        (8.0, true, pred_k(-4.0, -0.2, 10, 30), true, 0), // jumped, but the apex is lost
        (-1.0, true, pred_k(-4.0, 3.0, 10, 30), false, 0), // already ahead: no give-up to prevent
    ];
    for (gap, guard, now, gives_up, expected_kept) in cases {
        let (mut r, sc) = own_run(&fx, true, OwnPhase::Go { dive: false, s_a }, s, gap);
        r.m.set_meet_jump_guard(guard);
        hold(&mut r, now, ok, pred(-6.0, -6.0));
        prev(&mut r);
        r.step(&sc);
        assert_eq!(
            own_of(&r) == OwnPhase::GaveUp,
            gives_up,
            "guard {guard} {now:?}"
        );
        let kept = r.m.status().counters.meet_jump_kept_ticks;
        assert_eq!(kept, expected_kept, "gap {gap} guard {guard} {now:?}");
    }
}

#[test]
fn mj1_is_off_by_default() {
    let fx = Fx::new();
    let r = Run::in_pressure(&fx);
    assert!(!r.m.meet_jump_guard && r.m.own_prev.is_none());
}

/// Contract DI1-B: the dive hold widens the offset (never narrows it) so that the path is at the
/// inside engagement bound less `SIDE_CLEARANCE_M` at the entry station; nothing without an entry.
#[test]
fn the_dive_hold_reaches_the_inside_bound_at_the_entry_and_never_narrows() {
    let fx = Fx::new();
    let hw = 0.95;
    let mut checked = 0;
    for s in fx.stations() {
        let (right, left) = crate::lateral::engagement_bounds(&fx.corridor, s, hw);
        let line = fx.trajectory.t_at(s);
        for side in [1.0f64, -1.0] {
            let t_lim = if side > 0.0 {
                left - SIDE_CLEARANCE_M
            } else {
                right + SIDE_CLEARANCE_M
            };
            for offset in [side * 0.5, side * 3.0, side * 30.0] {
                let h =
                    dive_inside_offset(&fx.corridor, &fx.trajectory, hw, &fx.track, 3, s, offset)
                        .expect("an entry and a side give a hold");
                assert!(
                    side * h >= side * offset - 1e-12,
                    "narrowed: s {s} offset {offset} hold {h}"
                );
                if side * (t_lim - line) > side * offset {
                    assert!(
                        (line + h - t_lim).abs() < 1e-9,
                        "not at the bound: s {s} {h}"
                    );
                } else {
                    assert_eq!(h, offset);
                }
                checked += 1;
            }
        }
        assert_eq!(
            dive_inside_offset(&fx.corridor, &fx.trajectory, hw, &fx.track, -1, s, 3.0),
            None
        );
        assert_eq!(
            dive_inside_offset(&fx.corridor, &fx.trajectory, hw, &fx.track, 3, s, 0.0),
            None
        );
    }
    assert!(checked > 100);
}

/// Contract DI1-B: the switch is off by default (the existing paths, bitwise).
#[test]
fn the_dive_hold_is_off_by_default() {
    let fx = Fx::new();
    let r = Run::new(&fx);
    assert!(!r.m.dive_inside_hold);
}

/// The aborted attack's opponent is already ahead and gone. A different
/// car is catching the queue from behind on the return side. Advancing
/// along our current path and merging back are independent decisions.
#[test]
fn release_maintains_its_line_without_giving_way_to_a_separated_follower() {
    let fx = Fx::new();
    for side in [-1.0, 1.0] {
        let s = fx
            .stations()
            .find(|&s| {
                fx.profile.v_at(s) >= 42.0
                    && fx.trajectory.t_at(s).abs() < 2.0
                    && [s - 6.0, s + 5.5, s + 9.0].iter().all(|&x| {
                        (fx.trajectory.t_at(fx.track.wrap_s(x)) - fx.trajectory.t_at(s)).abs() < 0.8
                    })
            })
            .expect("a straight with room either side");
        let offset = side * 1.0;
        let mut sc = Scene::tow(s, 90.0, 0.0);
        sc.ego_t = fx.trajectory.t_at(s) + offset;
        sc.v = 16.0;
        sc.snap_age = 16;
        sc.lateral = Some((
            PathOwner::Engagement,
            LateralPath::Offset(OffsetPath {
                start_s: s - 12.0,
                start_offset: offset,
                target: offset * 0.9,
                l_trans: 80.0,
            }),
        ));
        sc.cars.push((2, -6.0, -offset, 14.0));
        sc.cars.push((3, -17.0, 0.0, 14.0));
        let evaluate = |sc: &Scene, mode, opponent, enabled| {
            let mut r = Run::new(&fx);
            r.tick = 1200;
            r.m.set_ownership(true);
            r.m.clear_road_release = enabled;
            r.m.release = Some((offset, 10, opponent));
            r.step_mode(sc, mode);
            assert_eq!(r.m.target_offset(), Some(offset));
            assert_eq!(r.m.status().return_decision, "path_in_motion");
            r.m.abort_speed_cap()
        };
        let check = |sc: &Scene, mode, opponent| evaluate(sc, mode, opponent, true);
        assert_eq!(evaluate(&sc, DriverMode::FreeAir, 1, false), Some(15.0));
        assert_eq!(check(&sc, DriverMode::FreeAir, 1), None);
        for (ds, speed) in [(5.5, 9.0), (-1.5, 14.0), (-6.0, 20.0)] {
            let mut risk = sc.clone();
            risk.cars[1] = (2, ds, -offset, speed);
            assert!(check(&risk, DriverMode::FreeAir, 1).is_some());
        }
        assert!(check(&sc, DriverMode::Recovering, 1).is_some());
        assert!(check(&sc, DriverMode::FreeAir, 2).is_some());
        sc.fresh = false;
        assert!(check(&sc, DriverMode::FreeAir, 1).is_some());
        sc.fresh = true;
        sc.cars.push((4, 9.0, 0.0, 8.0));
        assert!(check(&sc, DriverMode::FreeAir, 1).is_some());
    }
}

/// Freeze the observed relative formation, as when two drivers are slowing
/// for each other instead of maintaining pace in two clear corridors.
fn release_scene(fx: &Fx, offset: f64) -> Scene {
    let s = fx
        .stations()
        .find(|&s| {
            fx.profile.v_at(s) >= 42.0
                && fx.trajectory.t_at(s).abs() < 2.0
                && [-8.0, 5.5, 12.0].iter().all(|&ds| {
                    (fx.trajectory.t_at(fx.track.wrap_s(s + ds)) - fx.trajectory.t_at(s)).abs()
                        < 0.25
                })
        })
        .expect("a straight with room either side");
    let mut sc = Scene::tow(s, 90.0, 0.0);
    sc.ego_t = fx.trajectory.t_at(s) + offset;
    sc.v = 16.0;
    sc.snap_age = 16;
    sc.lateral = Some((
        PathOwner::Engagement,
        LateralPath::Offset(OffsetPath {
            start_s: fx.track.wrap_s(s - 12.0),
            start_offset: offset,
            target: offset * 0.9,
            l_trans: 80.0,
        }),
    ));
    sc.cars.push((2, -3.5, -offset, 14.0));
    sc
}

fn held_release(fx: &Fx, offset: f64, opponent: u32) -> Run<'_> {
    let mut r = Run::new(fx);
    r.tick = 1200;
    r.m.set_ownership(true);
    r.m.release = Some((offset, 10, opponent));
    r
}

#[test]
fn a_blocked_release_keeps_the_completed_safety_adjustment_but_not_an_inflight_cut() {
    let fx = Fx::new();
    for side in [-1.0, 1.0] {
        let (initial, endpoint) = (side * 3.0, side * 1.6);
        for (age_m, owner, fresh, expected) in [
            (100.0, PathOwner::Engagement, true, endpoint),
            (12.0, PathOwner::Engagement, true, initial),
            (100.0, PathOwner::SideClearance, true, initial),
            (100.0, PathOwner::Engagement, false, initial),
        ] {
            let mut sc = release_scene(&fx, endpoint);
            sc.cars[1] = (2, -1.5, 0.0, 15.0);
            sc.fresh = fresh;
            sc.lateral = Some((
                owner,
                LateralPath::Offset(OffsetPath {
                    start_s: fx.track.wrap_s(sc.ego_s - age_m),
                    start_offset: initial,
                    target: endpoint,
                    l_trans: 80.0,
                }),
            ));
            for calibrated_pace in [false, true] {
                let mut r = held_release(&fx, initial, 1);
                r.m.clear_road_release = calibrated_pace;
                r.step_mode(&sc, DriverMode::FreeAir);
                assert_eq!(r.m.target_offset(), Some(expected));
                assert_eq!(r.m.release, Some((expected, 10, 1)));
                assert!(r.m.abort_speed_cap().is_some());
            }
        }
    }
}

#[test]
fn trailing_queue_does_not_grant_a_merge_or_bid_down_the_speed() {
    let fx = Fx::new();
    for offset in [-1.6, 1.6] {
        let mut sc = release_scene(&fx, offset);
        let mut r = held_release(&fx, offset, 1);
        r.step_mode(&sc, DriverMode::FreeAir);
        assert_eq!(r.m.abort_speed_cap(), Some(15.0));
        for _ in 0..18 {
            r.step_mode(&sc, DriverMode::FreeAir);
            assert_eq!(r.m.target_offset(), Some(offset));
            assert_eq!(r.m.status().return_decision, "path_in_motion");
        }
        assert_eq!(r.m.abort_speed_cap(), None);
        assert_eq!(r.m.status().decision, "release_rear_progress");

        // Discontinuous evidence cannot inherit the old proof.
        sc.fresh = false;
        r.step_mode(&sc, DriverMode::FreeAir);
        assert_eq!(r.m.abort_speed_cap(), Some(15.0));
        sc.fresh = true;
        r.step_mode(&sc, DriverMode::FreeAir);
        assert_eq!(r.m.abort_speed_cap(), Some(15.0));

        // At the end of the offset transition a follower obstructs
        // the return. It still must not obstruct progress along our side.
        let mut blocked = held_release(&fx, offset, 1);
        sc.lateral = Some((
            PathOwner::Engagement,
            LateralPath::Offset(OffsetPath {
                start_s: fx.track.wrap_s(sc.ego_s - 100.0),
                start_offset: offset,
                target: offset,
                l_trans: 80.0,
            }),
        ));
        sc.cars[1] = (2, -6.5, 0.0, 15.0);
        for _ in 0..18 {
            blocked.step_mode(&sc, DriverMode::FreeAir);
        }
        assert_eq!(blocked.m.status().return_decision, "traffic");
        assert_eq!(blocked.m.target_offset(), Some(offset));
        assert_eq!(blocked.m.abort_speed_cap(), None);
    }
}

/// A following pair can have the same closing speed, but only the nearer
/// one can actually catch us across the perception and reaction windows.
#[test]
fn a_second_catching_car_is_checked_by_distance_as_well_as_speed() {
    let fx = Fx::new();
    for offset in [-1.6, 1.6] {
        let mut sc = release_scene(&fx, offset);
        sc.v = 18.0;
        sc.cars[1] = (2, -7.5, -offset, 18.5);
        sc.cars.push((3, -16.5, -offset, 20.5));
        let mut r = held_release(&fx, offset, 1);
        for _ in 0..18 {
            r.step_mode(&sc, DriverMode::FreeAir);
        }
        assert_eq!(r.m.status().return_decision, "path_in_motion");
        assert_eq!(r.m.target_offset(), Some(offset));
        assert_eq!(r.m.abort_speed_cap(), None);

        // The same second car can now reach our rear. The nearest peer
        // is still #2. This must revoke proof immediately, not after a dwell.
        sc.cars[2].1 = -9.0;
        r.step_mode(&sc, DriverMode::FreeAir);
        assert_eq!(r.m.abort_speed_cap(), Some(17.5));
        sc.cars[2].1 = -16.5;
        r.step_mode(&sc, DriverMode::FreeAir);
        assert_eq!(r.m.abort_speed_cap(), Some(17.5));
        for _ in 0..18 {
            r.step_mode(&sc, DriverMode::FreeAir);
        }
        assert_eq!(r.m.abort_speed_cap(), None);
        sc.suppressed = true;
        r.step_mode(&sc, DriverMode::FreeAir);
        assert_eq!(r.m.status().decision, "release_suppressed");
        sc.suppressed = false;
        r.step_mode(&sc, DriverMode::FreeAir);
        assert_eq!(r.m.abort_speed_cap(), Some(17.5));
    }
}

#[test]
fn a_legal_kerb_is_not_a_license_to_accelerate_further_off_the_road() {
    let fx = Fx::new();
    let s = 3720.0;
    let frame = fx.track.frame_at(s);
    let mut sc = Scene::tow(s, 90.0, 0.0);
    sc.v = 16.0;
    sc.snap_age = 16;
    sc.ego_t = frame.width_left - 0.65;
    let offset = sc.ego_t - fx.trajectory.t_at(s);
    sc.lateral = Some((
        PathOwner::Engagement,
        LateralPath::Offset(OffsetPath {
            start_s: s - 12.0,
            start_offset: offset,
            target: offset - 0.1,
            l_trans: 80.0,
        }),
    ));
    sc.cars
        .push((2, -8.5, 3.5 - fx.trajectory.t_at(s - 8.5), 14.0));
    let mut r = held_release(&fx, offset, 1);
    sc.ego_heading_error = 0.02 - fx.trajectory.heading_offset_at(s);
    for _ in 0..20 {
        r.step_mode(&sc, DriverMode::FreeAir);
        assert_eq!(r.m.abort_speed_cap(), Some(15.0));
    }
    sc.ego_heading_error = -0.02 - fx.trajectory.heading_offset_at(s);
    for _ in 0..20 {
        r.step_mode(&sc, DriverMode::FreeAir);
    }
    assert_eq!(r.m.abort_speed_cap(), None);
    assert_eq!(r.m.target_offset(), Some(offset));

    // Once separation is established a drift pauses acceleration, not
    // a renewed bid against the slower rear car. A real overlap supersedes it.
    sc.ego_heading_error = 0.02 - fx.trajectory.heading_offset_at(s);
    r.step_mode(&sc, DriverMode::FreeAir);
    assert_eq!(r.m.abort_speed_cap(), Some(sc.v));
    sc.cars[1].1 = -1.5;
    r.step_mode(&sc, DriverMode::FreeAir);
    assert_eq!(r.m.abort_speed_cap(), Some(15.0));
}

/// A fraction of a fast section's reference pace can still be race
/// speed. Require a plausible approach to the yield floor at current grip.
#[test]
fn a_slow_fraction_of_a_fast_profile_does_not_establish_a_queue() {
    let fx = Fx::new();
    for offset in [-1.6, 1.6] {
        let mut sc = release_scene(&fx, offset);
        sc.v = 23.0;
        // A Formula car could physically brake this hard, but the
        // distance to the floor at ordinary approach braking is too long.
        sc.a_brake = 14.0;
        sc.cars[1] = (2, -8.0, -offset, 22.0);
        assert!(sc.v < fx.profile.v_at(sc.ego_s) * 0.6);
        let mut r = held_release(&fx, offset, 1);
        for _ in 0..24 {
            r.step_mode(&sc, DriverMode::FreeAir);
            assert_eq!(r.m.abort_speed_cap(), Some(21.0));
        }

        // At the same speed and gaps a driver with little deliverable
        // braking cannot yet reach the floor within one response horizon.
        sc.v = 18.0;
        sc.cars[1].3 = 17.0;
        sc.a_brake = 2.0;
        for _ in 0..24 {
            r.step_mode(&sc, DriverMode::FreeAir);
            assert_eq!(r.m.abort_speed_cap(), Some(16.0));
        }
        sc.a_brake = A_BRAKE;
        for _ in 0..24 {
            r.step_mode(&sc, DriverMode::FreeAir);
        }
        assert_eq!(r.m.abort_speed_cap(), None);

        // Once the two drivers have begun to escape, do not re-create
        // the reciprocal cap when crossing the recognition threshold.
        sc.v = 23.0;
        sc.cars[1].3 = 22.0;
        r.step_mode(&sc, DriverMode::FreeAir);
        assert_eq!(r.m.abort_speed_cap(), None);
        assert_eq!(r.m.target_offset(), Some(offset));
    }
}

#[test]
fn a_transition_with_space_behind_is_not_a_rolling_queue() {
    let fx = Fx::new();
    for offset in [-1.6, 1.6] {
        let mut sc = release_scene(&fx, offset);
        let mut r = held_release(&fx, offset, 1);
        sc.cars[1].1 = -13.0;
        for _ in 0..20 {
            r.step_mode(&sc, DriverMode::FreeAir);
            assert_eq!(r.m.status().return_decision, "path_in_motion");
            assert_eq!(r.m.status().decision, "release_yield");
            assert_eq!(r.m.abort_speed_cap(), Some(15.0));
        }
        // A genuine following gap is required across the confirmation,
        // not just for one noisy observation.
        sc.cars[1].1 = -6.6;
        for _ in 0..8 {
            r.step_mode(&sc, DriverMode::FreeAir);
        }
        sc.cars[1].1 = -13.0;
        r.step_mode(&sc, DriverMode::FreeAir);
        sc.cars[1].1 = -6.6;
        for _ in 0..8 {
            r.step_mode(&sc, DriverMode::FreeAir);
            assert_eq!(r.m.abort_speed_cap(), Some(15.0));
        }
        for _ in 0..10 {
            r.step_mode(&sc, DriverMode::FreeAir);
        }
        assert_eq!(r.m.abort_speed_cap(), None);
        // An established escape must not re-lock as the gap opens.
        sc.cars[1].1 = -13.0;
        r.step_mode(&sc, DriverMode::FreeAir);
        assert_eq!(r.m.status().decision, "release_rear_progress");
        assert_eq!(r.m.abort_speed_cap(), None);
        assert_eq!(r.m.target_offset(), Some(offset));
    }
}

#[test]
fn a_still_moving_lateral_path_needs_the_full_clear_road_buffer() {
    let fx = Fx::new();
    let mut sc = release_scene(&fx, 1.6);
    sc.cars.push((3, 24.0, 0.0, 22.0));
    let mut r = held_release(&fx, 1.6, 1);
    for _ in 0..20 {
        r.step_mode(&sc, DriverMode::FreeAir);
        assert_eq!(r.m.status().return_decision, "path_in_motion");
        assert_eq!(r.m.abort_speed_cap(), Some(15.0));
    }
    sc.cars[2].1 = 35.0;
    for _ in 0..20 {
        r.step_mode(&sc, DriverMode::FreeAir);
    }
    assert_eq!(r.m.abort_speed_cap(), None);
    sc.cars[2].1 = 24.0;
    r.step_mode(&sc, DriverMode::FreeAir);
    assert_eq!(r.m.abort_speed_cap(), Some(15.0));
    assert_eq!(r.m.target_offset(), Some(1.6));
}

#[test]
fn release_preserves_actual_threats_even_after_a_long_hold() {
    let fx = Fx::new();
    for offset in [-1.6, 1.6] {
        let sc = release_scene(&fx, offset);
        let check = |sc: &Scene, mode, opponent| {
            let mut r = held_release(&fx, offset, opponent);
            for _ in 0..45 {
                r.step_mode(sc, mode);
                assert_eq!(r.m.target_offset(), Some(offset));
                assert_eq!(r.m.status().decision, "release_yield");
                assert!(r.m.abort_speed_cap().is_some());
            }
        };
        check(&sc, DriverMode::Recovering, 1);
        check(&sc, DriverMode::FreeAir, 2);
        for (ds, t, v) in [
            (6.0, 0.0, 0.0),       // stopped car ahead
            (-1.0, -offset, 14.0), // still alongside
            (-3.5, 0.0, 14.0),     // bodies overlap
            (-6.0, 0.0, 19.0),     // closing during delay
        ] {
            let mut risk = sc.clone();
            risk.cars[1] = (2, ds, t, v);
            check(&risk, DriverMode::FreeAir, 1);
        }
        for (yaw, lateral_speed) in [(0.8, 0.0), (0.0, offset * 3.0)] {
            let mut risk = sc.clone();
            risk.peer_motion = Some((2, yaw, lateral_speed));
            check(&risk, DriverMode::FreeAir, 1);
        }
        let mut edge = sc.clone();
        let (right, left) = fx.corridor.limit_bounds(sc.ego_s);
        edge.ego_t = if offset > 0.0 {
            left - HW / 2.0
        } else {
            right + HW / 2.0
        };
        check(&edge, DriverMode::FreeAir, 1);
        let mut blocked = sc.clone();
        blocked.cars.push((3, 9.0, offset, 2.0));
        check(&blocked, DriverMode::FreeAir, 1);
        let mut stale = sc.clone();
        stale.snap_age = 30;
        check(&stale, DriverMode::FreeAir, 1);
    }
}

#[test]
fn pit_box_neighbour_is_not_a_speed_reference_but_a_merge_or_crossing_is() {
    let mut fx = Fx::new();
    let pit = sim_track::PitLaneDef::from_json_str(include_str!(
        "../../../../assets/tracks/aoyama_ring.pit.json"
    ))
    .expect("bundled pit lane loads");
    fx.track.attach_pit_lane(pit);
    let separated = |s, t, v, lateral_v| {
        let mut c = fx.lead_car(2, 3900.0, 0.0, 0.0, v);
        c.s = s;
        c.t = t;
        c.t_dot = lateral_v;
        super::release_pace::separated_pit_traffic(&fx.track, &fx.corridor, &c, 0.25)
    };
    assert!(separated(3924.85, 19.89, 0.0, 0.0));
    assert!(separated(3927.14, 15.3, 9.42, -1.33));
    assert!(!separated(3745.0, 13.0, 16.0, 0.0));
    assert!(!separated(115.0, 15.0, 16.0, 0.0));
    assert!(!separated(3900.0, 15.0, 16.0, -8.0));
    assert!(!separated(3900.0, 4.5, 16.0, 0.0));

    // The stationary neighbour in the box must not impose its 15 m/s
    // release floor. Keep the on-track peer and the blocked offset.
    let mut sc = Scene::tow(3918.0, 90.0, 0.0);
    sc.ego_t = 3.5;
    sc.v = 46.0;
    sc.snap_age = 15;
    sc.lateral = Some((
        PathOwner::Engagement,
        LateralPath::Offset(OffsetPath {
            start_s: 3906.0,
            start_offset: -0.2,
            target: -0.2,
            l_trans: 80.0,
        }),
    ));
    sc.cars
        .push((2, 6.85, 19.89 - fx.trajectory.t_at(3924.85), 0.0));
    sc.cars
        .push((3, -9.0, 4.0 - fx.trajectory.t_at(3909.0), 44.0));
    let mut r = held_release(&fx, -0.2, 1);
    r.step(&sc);
    assert_eq!(r.m.abort_speed_cap(), Some(43.0));
    assert_eq!(r.m.target_offset(), Some(-0.2));
    sc.cars[1].2 = 4.5 - fx.trajectory.t_at(3924.85);
    r.step(&sc);
    assert_eq!(r.m.abort_speed_cap(), Some(15.0));
}

#[test]
fn changing_the_nearest_peer_restarts_confirmation() {
    let fx = Fx::new();
    let mut sc = release_scene(&fx, 1.6);
    sc.cars.push((3, -55.0, -1.6, 14.0));
    let mut r = held_release(&fx, 1.6, 1);
    for _ in 0..18 {
        r.step_mode(&sc, DriverMode::FreeAir);
    }
    assert_eq!(r.m.abort_speed_cap(), None);
    sc.cars[1].1 = -55.0;
    sc.cars[2].1 = -3.5;
    r.step_mode(&sc, DriverMode::FreeAir);
    assert_eq!(r.m.abort_speed_cap(), Some(15.0));
    for _ in 0..18 {
        r.step_mode(&sc, DriverMode::FreeAir);
    }
    assert_eq!(r.m.abort_speed_cap(), None);
    sc.cars[1].1 = -5.0;
    sc.cars[1].2 = 1.4;
    sc.cars[1].3 = 19.5;
    r.step_mode(&sc, DriverMode::FreeAir);
    assert_eq!(r.m.status().decision, "release_yield");
    assert!(r.m.abort_speed_cap().is_some());
}

#[test]
fn a_fully_trailing_former_opponent_does_not_set_pace_on_a_settled_line() {
    let fx = Fx::new();
    for offset in [-1.6, 1.6] {
        let mut sc = release_scene(&fx, offset);
        sc.lateral = Some((
            PathOwner::Engagement,
            LateralPath::Offset(OffsetPath {
                start_s: fx.track.wrap_s(sc.ego_s - 100.0),
                start_offset: offset,
                target: offset,
                l_trans: 80.0,
            }),
        ));
        sc.cars[1] = (2, -6.5, 0.0, 15.0);
        let mut r = held_release(&fx, offset, 2);
        for _ in 0..18 {
            r.step_mode(&sc, DriverMode::FreeAir);
        }
        assert_eq!(r.m.status().return_decision, "traffic");
        assert_eq!(r.m.abort_speed_cap(), None);
        assert_eq!(r.m.target_offset(), Some(offset));

        // Escaping the artificially low speed does not relock the same
        // peer. The swept-body and obstruction gates still run.
        sc.v = 18.0;
        sc.cars[1].3 = 17.0;
        r.step_mode(&sc, DriverMode::FreeAir);
        assert_eq!(r.m.abort_speed_cap(), None);
        assert_eq!(r.m.target_offset(), Some(offset));

        // Another car can still block progress; this never gives a return.
        sc.cars.push((3, 6.0, 0.0, 0.0));
        r.step_mode(&sc, DriverMode::FreeAir);
        assert!(r.m.abort_speed_cap().is_some());
        assert_eq!(r.m.target_offset(), Some(offset));
        sc.cars.pop();
        sc.cars[1] = (2, -2.0, 0.0, 19.0);
        for _ in 0..18 {
            r.step_mode(&sc, DriverMode::FreeAir);
            assert!(r.m.abort_speed_cap().is_some());
        }
    }
}

#[test]
fn formula_shoulder_clip_does_not_reverse_a_blocked_release() {
    let fx = Fx::new();
    for side in [-1.0, 1.0] {
        let offset = side * 1.6;
        let mut sc = release_scene(&fx, offset);
        let mut r = held_release(&fx, offset, 1);
        r.m.formula_release = true;
        r.step_mode(&sc, DriverMode::FreeAir);
        assert_eq!(r.m.status().return_decision, "path_in_motion");
        assert!(!r.m.protects_formula_release(0.1 * side, side));

        sc.lateral = Some((
            PathOwner::Engagement,
            LateralPath::Offset(OffsetPath {
                start_s: fx.track.wrap_s(sc.ego_s - 100.0),
                start_offset: offset,
                target: offset,
                l_trans: 80.0,
            }),
        ));
        sc.cars[1] = (2, -6.5, 0.0, 15.0);
        r.step_mode(&sc, DriverMode::FreeAir);
        assert_eq!(r.m.status().return_decision, "traffic");
        assert!(r.m.protects_formula_release(0.1 * side, side));
        assert!(!r.m.protects_formula_release(-0.1 * side, side));
        assert!(!r.m.protects_formula_release(0.1 * side, -side));
        assert!(!r.m.protects_formula_release(0.1 * side, 0.0));
        assert!(r.m.abort_speed_cap().is_some());
        assert_eq!(r.m.target_offset(), Some(offset));
        r.m.formula_release = false;
        assert!(!r.m.protects_formula_release(0.1 * side, side));
        r.m.formula_release = true;
        r.m.release = None;
        assert!(!r.m.protects_formula_release(0.1 * side, side));
    }
}

#[test]
fn formula_alignment_opens_pace_but_keeps_the_held_line() {
    let fx = Fx::new();
    for offset in [-1.6, 1.6] {
        let mut sc = release_scene(&fx, offset);
        sc.cars[1] = (2, -9.0, -offset, 14.0);
        let mut r = held_release(&fx, offset, 2);
        r.m.formula_release = true;
        for k in 0..20 {
            r.step_mode_in_field(&sc, DriverMode::FreeAir, true);
            if k < 12 {
                assert_eq!(r.m.abort_speed_cap(), Some(15.0));
            }
        }
        assert_eq!(r.m.abort_speed_cap(), None);
        assert_eq!(r.m.status().decision, "release_rear_progress");
        assert_eq!(r.m.status().return_decision, "path_in_motion");
        assert_eq!(r.m.target_offset(), Some(offset * 0.9));
        sc.v = 24.0;
        sc.cars[1] = (2, -14.0, -offset, 22.0);
        r.step_mode_in_field(&sc, DriverMode::FreeAir, true);
        assert_eq!(r.m.abort_speed_cap(), None);
        // The driver has not started a merge. A different follower cannot inherit proof.
        sc.cars[0].0 = 2;
        sc.cars[1].0 = 1;
        r.step_mode_in_field(&sc, DriverMode::FreeAir, true);
        assert!(r.m.abort_speed_cap().is_some());
        assert_eq!(r.m.target_offset(), Some(offset * 0.9));
    }
}

#[test]
fn formula_alignment_preserves_side_threats_and_the_road_edge() {
    let fx = Fx::new();
    for offset in [-1.6, 1.6] {
        let check = |sc: &Scene, enabled| {
            let mut r = held_release(&fx, offset, 2);
            r.m.formula_release = enabled;
            for _ in 0..22 {
                r.step_mode_in_field(sc, DriverMode::FreeAir, true);
                assert!(r.m.abort_speed_cap().is_some());
                assert_eq!(r.m.target_offset(), Some(offset));
            }
        };
        let mut sc = release_scene(&fx, offset);
        sc.cars[1] = (2, -9.0, -offset, 14.0);
        check(&sc, false);
        let held = sc.lateral;
        if let Some((_, LateralPath::Offset(path))) = &mut sc.lateral {
            // A significant second transition is pending. An apparently
            // clear first segment must not certify the complete motion.
            path.target = offset + offset.signum() * 0.5;
        }
        check(&sc, true);
        sc.lateral = held;
        sc.fresh = false;
        check(&sc, true);
        sc.fresh = true;
        sc.cars[1].1 = -1.0;
        check(&sc, true);
        // Despite enough lateral space, a car in the side keep-out
        // zone is not a fully trailing peer during a transition.
        sc.cars[1].1 = -(2.0 * HL + 1.0);
        check(&sc, true);
        sc.cars[1].1 = -9.0;
        sc.cars.push((3, 9.0, 0.0, 14.0));
        check(&sc, true);
        sc.cars.pop();
        let frame = fx.track.frame_at(sc.ego_s);
        sc.ego_t = if offset > 0.0 {
            frame.width_left - HW
        } else {
            -frame.width_right + HW
        };
        check(&sc, true);
    }
}

#[test]
fn formula_alignment_rechecks_the_same_follower_before_accelerating() {
    let fx = Fx::new();
    for offset in [-1.6, 1.6] {
        let mut sc = release_scene(&fx, offset);
        sc.cars[1] = (2, -9.0, -offset, 14.0);
        let mut r = held_release(&fx, offset, 2);
        r.m.formula_release = true;
        let step = |r: &mut Run<'_>, sc: &Scene| {
            r.step_mode_in_field(sc, DriverMode::FreeAir, true);
            r.m.abort_speed_cap()
        };
        for _ in 0..20 {
            step(&mut r, &sc);
        }
        assert!(r.m.aligning());
        let held = offset * 0.9;
        sc.lateral = Some((
            PathOwner::Engagement,
            LateralPath::Offset(OffsetPath {
                start_s: fx.track.wrap_s(sc.ego_s - 100.0),
                start_offset: held,
                target: held,
                l_trans: 80.0,
            }),
        ));
        sc.v = 24.0;
        sc.cars[1] = (2, -10.0, -offset, 22.0);
        sc.fresh = false;
        assert_eq!(step(&mut r, &sc), Some(21.0));
        sc.fresh = true;
        assert_eq!(step(&mut r, &sc), Some(sc.v));
        assert_eq!(r.m.status().return_decision, "traffic");
        // A caught rear quarter revokes provisional hold, too.
        sc.cars[1].1 = -1.0;
        assert_eq!(step(&mut r, &sc), Some(21.0));
        sc.cars[1].1 = -10.0;
        for _ in 0..12 {
            assert_eq!(step(&mut r, &sc), Some(sc.v));
        }
        assert_eq!(step(&mut r, &sc), None);
        assert_eq!(r.m.target_offset(), Some(held));
        r.m.release = Some((offset, r.tick - super::ABORT_DWELL_TICKS, 2));
        assert!(!r.m.aligning());
        assert_eq!(step(&mut r, &sc), Some(21.0));
    }
}

#[test]
fn formula_alignment_tracks_one_return_not_the_next_owner() {
    use crate::planner::PlanOffset;
    let fx = Fx::new();
    let mut r = held_release(&fx, 1.6, 2);
    r.m.formula_release = true;
    r.m.alignment = Some(super::release_pace::Alignment {
        since: 10,
        peer: 2,
        trimmed: false,
    });
    let path = OffsetPath {
        start_s: 100.0,
        start_offset: 1.6,
        target: 0.0,
        l_trans: 80.0,
    };
    let mut active = PlanOffset {
        owner: PathOwner::Engagement,
        lateral: LateralPath::Offset(path),
        path,
        aim_t: 0.0,
    };
    assert!(r.m.protect_alignment(Some(&active)));
    r.m.release = None;
    active.owner = PathOwner::Scenario;
    assert!(r.m.protect_alignment(Some(&active)));
    active.owner = PathOwner::Avoidance;
    assert!(!r.m.protect_alignment(Some(&active)));
    active.owner = PathOwner::Scenario;
    assert!(!r.m.protect_alignment(Some(&active)));
}

/// A blocked re-entry is distinct from keeping the complete occupied route.
/// Exercise the native release machine with exactly the same snapshot and
/// approach shape for every one of the proof ticks.
#[test]
fn completed_gt3_hold_can_keep_pace_but_never_grants_return() {
    let fx = Fx::new();
    let signed = |side: f64, s: f64| {
        let f = fx.track.frame_at(s);
        (if side > 0.0 {
            f.width_left
        } else {
            f.width_right
        }) - side * fx.trajectory.t_at(s)
    };
    for side in [-1.0, 1.0] {
        let (s, edge_inner) = fx
            .stations()
            .find_map(|s| {
                let min = (0..=70)
                    .map(|i| signed(side, fx.track.wrap_s(s + f64::from(i))))
                    .fold(f64::INFINITY, f64::min);
                (fx.profile.v_at(s) >= 42.0 && min > 2.8 && signed(side, s) - min > 0.6)
                    .then_some((s, min))
            })
            .expect("a fast approach with sufficient current room and an inward edge ahead");
        let offset = side;
        let mut sc = Scene::tow(s, 90.0, 0.0);
        sc.v = 20.0;
        sc.snap_age = 16;
        sc.ego_t = fx.trajectory.t_at(s) + offset;
        sc.cars = vec![(1, 200.0, 0.0, 35.0), (2, -9.0, -offset, 19.0)];
        sc.lateral = Some((
            PathOwner::Engagement,
            LateralPath::Offset(OffsetPath {
                start_s: fx.track.wrap_s(s - 90.0),
                start_offset: offset,
                target: offset,
                l_trans: 80.0,
            }),
        ));
        let run = |sc: &Scene, enabled: bool| {
            let mut r = held_release(&fx, offset, 1);
            r.m.clear_road_release = enabled;
            for _ in 0..24 {
                r.step_mode_in_field(sc, DriverMode::FreeAir, true);
            }
            (
                r.m.target_offset(),
                r.m.abort_speed_cap(),
                r.m.status().return_decision,
                r.m.status().decision,
            )
        };
        let positive = run(&sc, true);
        assert_eq!(
            positive,
            (Some(offset), None, "traffic", "continued_held_route"),
            "side {side}"
        );
        assert!(run(&sc, false).1.is_some(), "dry route policy must opt in");

        let mut occupant = sc.clone();
        occupant.cars.push((3, 10.0, offset, 10.0));
        let a = run(&occupant, true);
        assert_eq!(a.2, "traffic");
        assert!(a.1.is_some(), "ahead car");
        let mut approaching = sc.clone();
        approaching.cars[1].3 = 26.0;
        let r = run(&approaching, true);
        assert_eq!(r.2, "traffic");
        assert!(r.1.is_some(), "approaching rear car");
        let mut paint = sc.clone();
        paint.ego_t = fx.trajectory.t_at(s) + side * (edge_inner - paint.ego_hw + 0.05);
        assert!(signed(side, s) - (paint.ego_t - fx.trajectory.t_at(s)).abs() > paint.ego_hw);
        let q = run(&paint, true);
        assert_eq!(q.2, "traffic");
        assert!(q.1.is_some(), "paint disappears ahead");
    }
}

/// Translated and mirrored versions of a corner exit: the live planner is
/// already correcting the aborted request inward. The rival is entirely
/// behind but within an ordinary response gap, not the pressure gap.
fn trimmed_exit(fx: &Fx, side: f64) -> Scene {
    let mut sc = release_scene(fx, side * 1.6);
    sc.v = 15.0;
    sc.cars[1] = (2, -11.1, -side, 14.7);
    sc.lateral = Some((
        PathOwner::Engagement,
        LateralPath::Offset(OffsetPath {
            start_s: fx.track.wrap_s(sc.ego_s - 12.0),
            start_offset: side * 1.6,
            target: side * 0.9,
            l_trans: 48.0,
        }),
    ));
    sc
}

#[test]
fn gt3_trim_needs_continuous_evidence_and_keeps_the_same_lane() {
    let fx = Fx::new();
    for side in [-1.0, 1.0] {
        let sc = trimmed_exit(&fx, side);
        let mut r = held_release(&fx, side * 1.6, 2);
        r.m.clear_road_release = true;
        for _ in 0..12 {
            r.step_mode_in_field(&sc, DriverMode::FreeAir, true);
            assert_eq!(r.m.abort_speed_cap(), Some(15.0));
            assert_eq!(r.m.target_offset(), Some(side * 1.6));
        }
        for _ in 0..6 {
            r.step_mode_in_field(&sc, DriverMode::FreeAir, true);
            assert_eq!(r.m.target_offset(), Some(side * 0.9));
            assert_eq!(r.m.status().return_decision, "path_in_motion");
            assert_eq!(r.m.status().decision, "release_rear_progress");
            let gain = r.m.abort_speed_cap().unwrap() - sc.v;
            assert!(gain > 0.0 && gain < 2.0);
        }

        // A new front risk vetoes even a continuing proof; the rear car
        // does not get merge permission, and the old request stays retired.
        let mut blocked = sc.clone();
        blocked.cars.push((3, 32.0, 0.0, 0.0));
        r.step_mode_in_field(&blocked, DriverMode::FreeAir, true);
        assert_eq!(r.m.abort_speed_cap(), Some(15.0));
        assert_eq!(r.m.target_offset(), Some(side * 0.9));
        r.step_mode_in_field(&sc, DriverMode::FreeAir, true);
        assert_eq!(r.m.abort_speed_cap(), Some(15.0));
    }
}

#[test]
fn formula_trim_requires_clear_road_ahead_even_when_the_next_car_is_pulling_away() {
    let fx = Fx::new();
    for side in [-1.0, 1.0] {
        let mut sc = trimmed_exit(&fx, side);
        let mut r = held_release(&fx, side * 1.6, 2);
        r.m.formula_release = true;
        let step = |r: &mut Run<'_>, sc: &Scene| {
            r.step_mode_in_field(sc, DriverMode::FreeAir, true);
            r.m.abort_speed_cap().unwrap()
        };
        // Past the nominal 30 m, but not 30 m ahead of our nose.
        sc.cars.push((3, 32.0, 0.0, 32.0));
        for _ in 0..24 {
            assert_eq!(step(&mut r, &sc), 15.0);
            assert_eq!(r.m.target_offset(), Some(side * 1.6));
        }
        sc.cars.pop();
        for _ in 0..12 {
            assert_eq!(step(&mut r, &sc), 15.0);
        }
        for _ in 0..6 {
            let gain = step(&mut r, &sc) - sc.v;
            assert!(gain > 0.0 && gain < 2.0);
            assert_eq!(r.m.target_offset(), Some(side * 0.9));
            assert_eq!(r.m.status().return_decision, "path_in_motion");
        }
        // A previously confirmed trim does not turn into an ordinary,
        // less restrictive held alignment on the next observation.
        sc.cars.push((3, 19.0, 0.0, 32.0));
        for _ in 0..24 {
            assert_eq!(step(&mut r, &sc), 15.0);
            assert_eq!(r.m.target_offset(), Some(side * 0.9));
        }
    }
}

#[test]
fn formula_trim_accepts_only_a_confirmed_rear_gap_with_swept_clearance() {
    let fx = Fx::new();
    for side in [-1.0, 1.0] {
        let mut sc = trimmed_exit(&fx, side);
        let mut r = held_release(&fx, side * 1.6, 2);
        r.m.formula_release = true;
        let step = |r: &mut Run<'_>, sc: &Scene| {
            r.step_mode_in_field(sc, DriverMode::FreeAir, true);
            r.m.abort_speed_cap().unwrap()
        };
        let mut close = sc.clone();
        close.cars[1].1 = -(2.0 * HL + 1.7);
        for _ in 0..24 {
            assert_eq!(step(&mut r, &close), 15.0);
        }
        for _ in 0..13 {
            step(&mut r, &sc);
        }
        assert!(step(&mut r, &close) > sc.v);
        sc.cars[1].1 = -(2.0 * HL + 0.45);
        assert_eq!(step(&mut r, &sc), 15.0);
        assert_eq!(step(&mut r, &close), 15.0);
    }
}

#[test]
fn formula_trim_never_inherits_clearance_from_another_route_or_stale_snapshot() {
    let fx = Fx::new();
    for side in [-1.0, 1.0] {
        let sc = trimmed_exit(&fx, side);
        let mut close = sc.clone();
        close.cars[1].1 = -(2.0 * HL + 1.7);
        let mut changed = close.clone();
        let Some((_, LateralPath::Offset(ref mut route))) = changed.lateral else {
            unreachable!();
        };
        route.l_trans += 8.0;
        let mut stale = close.clone();
        stale.snap_age = 30;
        for hazard in [&changed, &stale] {
            let mut r = held_release(&fx, side * 1.6, 2);
            r.m.formula_release = true;
            for _ in 0..13 {
                r.step_mode_in_field(&sc, DriverMode::FreeAir, true);
            }
            r.step_mode_in_field(&close, DriverMode::FreeAir, true);
            assert_eq!(r.m.status().decision, "release_rear_progress");
            for scene in [hazard, &close] {
                r.step_mode_in_field(scene, DriverMode::FreeAir, true);
                assert_eq!(r.m.abort_speed_cap(), Some(15.0));
                assert_eq!(r.m.status().decision, "release_yield");
            }
        }
    }
}

#[test]
fn gt3_trim_cannot_bypass_traffic_path_ownership_or_preset_gates() {
    let fx = Fx::new();
    for side in [-1.0, 1.0] {
        let sc = trimmed_exit(&fx, side);
        let reject = |scene: &Scene, dry: bool| {
            let mut r = held_release(&fx, side * 1.6, 2);
            r.m.clear_road_release = dry;
            for _ in 0..24 {
                r.step_mode_in_field(scene, DriverMode::FreeAir, true);
                assert_eq!(r.m.status().decision, "release_yield");
                assert_eq!(r.m.target_offset(), Some(side * 1.6));
                assert!(r.m.abort_speed_cap().is_some());
            }
        };
        reject(&sc, false);
        for (ds, speed) in [(4.0, 14.7), (-4.0, 14.7), (-11.1, 15.3), (-13.0, 14.7)] {
            let mut traffic = sc.clone();
            traffic.cars[1] = (2, ds, -side, speed);
            reject(&traffic, true);
        }
        let mut stale = sc.clone();
        stale.snap_age = 30;
        reject(&stale, true);
        let mut leaving = sc.clone();
        leaving.ego_t = side * 7.5;
        reject(&leaving, true);
        for (owner, target) in [
            (PathOwner::SideClearance, 0.9),
            (PathOwner::Scenario, 0.9),
            (PathOwner::Engagement, 2.1),
            (PathOwner::Engagement, -0.9),
            (PathOwner::Engagement, 0.0),
        ] {
            let mut other = sc.clone();
            let Some((_, LateralPath::Offset(mut route))) = sc.lateral else {
                unreachable!();
            };
            route.target = target * side;
            other.lateral = Some((owner, LateralPath::Offset(route)));
            reject(&other, true);
        }
    }
}

#[test]
fn gt3_trim_confirmation_belongs_to_the_physical_route_and_restarts_after_a_block() {
    let fx = Fx::new();
    let mut sc = trimmed_exit(&fx, 1.0);
    let mut r = held_release(&fx, 1.6, 2);
    r.m.clear_road_release = true;
    for _ in 0..12 {
        r.step_mode_in_field(&sc, DriverMode::FreeAir, true);
    }
    // Same peer and side, but the planner has rebuilt the correction. No
    // evidence accumulated on the former trajectory may certify this one.
    let Some((_, LateralPath::Offset(ref mut path))) = sc.lateral else {
        unreachable!();
    };
    path.l_trans += 8.0;
    for _ in 0..12 {
        r.step_mode_in_field(&sc, DriverMode::FreeAir, true);
        assert_eq!(r.m.status().decision, "release_yield");
    }
    r.step_mode_in_field(&sc, DriverMode::FreeAir, true);
    assert_eq!(r.m.status().decision, "release_rear_progress");

    let mut blocked = sc.clone();
    blocked.cars.push((3, 24.0, 0.0, 3.0));
    r.step_mode_in_field(&blocked, DriverMode::FreeAir, true);
    assert_eq!(r.m.status().decision, "release_yield");
    for _ in 0..12 {
        r.step_mode_in_field(&sc, DriverMode::FreeAir, true);
        assert_eq!(r.m.status().decision, "release_yield");
        assert_eq!(r.m.target_offset(), Some(0.9));
    }
    r.step_mode_in_field(&sc, DriverMode::FreeAir, true);
    assert_eq!(r.m.status().decision, "release_rear_progress");
}

fn road_outward_exit(fx: &Fx, side: f64) -> Scene {
    let mut sc = release_scene(fx, side * 1.6);
    sc.v = 18.0;
    let s = fx
        .stations()
        .find(|&s| {
            fx.profile.v_at(s) >= 36.0
                && fx
                    .profile
                    .v_at(fx.track.wrap_s(s + crate::interaction::look_ahead(sc.v)))
                    > fx.profile.v_at(s)
                && fx.trajectory.t_at(s).abs() < 2.0
                && fx.trajectory.heading_offset_at(s).abs() < 0.1
        })
        .expect("rising exit with space");
    sc.ego_s = s;
    sc.ego_t = fx.trajectory.t_at(s) + side * 1.6;
    sc.cars[1] = (2, -6.5, side * 0.5, 17.0);
    sc.lateral = Some((
        PathOwner::Engagement,
        LateralPath::Offset(OffsetPath {
            start_s: fx.track.wrap_s(s - 12.0),
            start_offset: side * 1.6,
            target: side * 2.3,
            l_trans: 90.0,
        }),
    ));
    sc
}

#[test]
fn road_outward_correction_does_not_brake_for_the_follower_slowing_behind() {
    let fx = Fx::new();
    for side in [-1.0, 1.0] {
        let sc = road_outward_exit(&fx, side);
        let mut driver = held_release(&fx, side * 1.6, 1);
        driver.m.production_release = true;
        driver.step_mode_in_field(&sc, DriverMode::FreeAir, false);
        assert_eq!(driver.m.status().decision, "release_rear_progress");
        assert!(driver.m.abort_speed_cap().is_some_and(|cap| cap > sc.v));
        for _ in 0..18 {
            driver.step_mode_in_field(&sc, DriverMode::FreeAir, false);
        }
        assert!(driver.m.abort_speed_cap().is_none_or(|cap| cap >= sc.v));
        assert_eq!(driver.m.target_offset(), Some(side * 1.6));
        assert_eq!(driver.m.status().return_decision, "path_in_motion");
        let mut blocked = sc.clone();
        blocked.cars[0].1 = 10.0;
        driver.step_mode_in_field(&blocked, DriverMode::FreeAir, false);
        assert_eq!(driver.m.abort_speed_cap(), Some(16.0));
    }
}

#[test]
fn road_exit_does_not_steal_a_pass_or_override_the_return_checks() {
    let fx = Fx::new();
    for side in [-1.0, 1.0] {
        let sc = road_outward_exit(&fx, side);
        let check = |scene: &Scene, original, mode, early| {
            let mut driver = held_release(&fx, side * 1.6, original);
            driver.m.production_release = true;
            for _ in 0..20 {
                driver.step_mode_in_field(scene, mode, early);
                assert_eq!(driver.m.status().decision, "release_yield");
                assert_eq!(driver.m.target_offset(), Some(side * 1.6));
                assert!(driver.m.abort_speed_cap().is_some());
            }
        };
        let mut stock = held_release(&fx, side * 1.6, 1);
        stock.step_mode_in_field(&sc, DriverMode::FreeAir, false);
        assert_eq!(stock.m.abort_speed_cap(), Some(16.0));
        check(&sc, 1, DriverMode::Following, false);
        check(&sc, 1, DriverMode::FreeAir, true);
        check(&sc, 2, DriverMode::FreeAir, false);
        for (ds, speed) in [(-1.0, 17.0), (-6.0, 22.0), (2.0, 17.0)] {
            let mut rival = sc.clone();
            rival.cars[1] = (2, ds, side * 0.5, speed);
            check(&rival, 1, DriverMode::FreeAir, false);
        }
        // No licence to sweep into an occupied lane, nor to move on a
        // previous route's evidence. A tiny correction is not a departure.
        for (start, target) in [(1.6, 1.61), (1.6, 0.9), (0.8, 2.3)] {
            let mut other = sc.clone();
            if let Some((_, LateralPath::Offset(ref mut path))) = other.lateral {
                path.start_offset = side * start;
                path.target = side * target;
            }
            let mut r = held_release(&fx, side * 1.6, 1);
            r.m.production_release = true;
            r.step_mode_in_field(&other, DriverMode::FreeAir, false);
            assert_eq!(r.m.abort_speed_cap(), Some(16.0));
        }
        for speed in [16.0, 18.0] {
            let mut slow_front = sc.clone();
            slow_front.cars[0].1 = 24.0;
            slow_front.cars[0].3 = speed;
            check(&slow_front, 1, DriverMode::FreeAir, false);
        }
        let mut stale = sc.clone();
        stale.snap_age = 30;
        check(&stale, 1, DriverMode::FreeAir, false);
    }
}

fn road_kerb_pair(fx: &Fx, side: f64, separation: f64) -> (Scene, f64) {
    let mut sc = road_outward_exit(fx, side);
    let s = sc.ego_s;
    let frame = fx.track.frame_at(s);
    let edge = if side > 0.0 {
        frame.width_left
    } else {
        -frame.width_right
    };
    sc.ego_t = edge - side * (HW - 0.1);
    sc.ego_heading_error = -fx.trajectory.heading_offset_at(s);
    let offset = sc.ego_t - fx.trajectory.t_at(s);
    let rival_s = fx.track.wrap_s(s - 3.6);
    let rival_t = sc.ego_t - side * separation - fx.trajectory.t_at(rival_s);
    sc.cars[1] = (2, -3.6, rival_t, sc.v - 1.0);
    sc.peer_motion = Some((2, side * 0.12, 0.0));
    sc.lateral = Some((
        PathOwner::Engagement,
        LateralPath::Offset(OffsetPath {
            start_s: fx.track.wrap_s(s - 12.0),
            start_offset: offset,
            target: offset + side * 0.01,
            l_trans: 90.0,
        }),
    ));
    (sc, offset)
}

#[test]
fn road_kerb_pair_holds_speed_only_on_continuous_rear_quarter_evidence() {
    let fx = Fx::new();
    for side in [-1.0, 1.0] {
        let (sc, offset) = road_kerb_pair(&fx, side, 2.0 * HW + 0.1);
        let (squeezed, _) = road_kerb_pair(&fx, side, 2.0 * HW - 0.1);
        let mut r = held_release(&fx, offset, 1);
        r.m.production_release = true;
        let mut step = |scene| {
            r.step_mode_in_field(scene, DriverMode::FreeAir, false);
            assert_eq!(r.m.target_offset(), Some(offset));
            assert_eq!(r.m.status().return_decision, "path_in_motion");
            r.m.abort_speed_cap()
        };
        // No prior evidence that the trailing car was in a separate lane.
        assert_eq!(step(&squeezed), Some(16.0));
        assert_eq!(step(&sc), Some(sc.v));
        assert_eq!(step(&squeezed), Some(sc.v));
        let mut blocked = squeezed.clone();
        blocked.cars[0].1 = 6.0;
        assert_eq!(step(&blocked), Some(16.0));
        assert_eq!(step(&squeezed), Some(16.0));
        assert_eq!(step(&sc), Some(sc.v));
        let mut stale = squeezed.clone();
        stale.snap_age = 30;
        assert_eq!(step(&stale), Some(16.0));
        assert_eq!(step(&squeezed), Some(16.0));
    }
}

#[test]
fn road_kerb_pair_keeps_a_real_pass_and_lateral_guards_intact() {
    let fx = Fx::new();
    for side in [-1.0, 1.0] {
        let (sc, offset) = road_kerb_pair(&fx, side, 2.0 * HW + 0.1);
        let check = |scene: &Scene, road: bool, original, early, mode| {
            let mut r = held_release(&fx, offset, original);
            r.m.production_release = road;
            r.step_mode_in_field(scene, mode, early);
            assert_eq!(r.m.abort_speed_cap(), Some(16.0));
            assert_eq!(r.m.status().return_decision, "path_in_motion");
            assert_eq!(r.m.target_offset(), Some(offset));
        };
        check(&sc, false, 1, false, DriverMode::FreeAir);
        check(&sc, true, 2, false, DriverMode::FreeAir);
        check(&sc, true, 1, true, DriverMode::FreeAir);
        check(&sc, true, 1, false, DriverMode::Following);
        let mut level = sc.clone();
        level.cars[1].1 = -1.0;
        check(&level, true, 1, false, DriverMode::FreeAir);
        let mut across = sc.clone();
        across.peer_motion = None;
        check(&across, true, 1, false, DriverMode::FreeAir);
        let mut departing = sc.clone();
        if let Some((_, LateralPath::Offset(ref mut path))) = departing.lateral {
            path.target = offset - side * 1.0;
        }
        check(&departing, true, 1, false, DriverMode::FreeAir);
    }
}

#[test]
fn real_duel_yields_no_anonymous_offset_to_an_independent_braking_hazard() {
    let fx = Fx::new();
    for deny in 0..7 {
        let (mut r, sc, off) = attacking(&fx);
        let mut at = after_pullout(&r, &sc, off, JUMP_M);
        at.ego_dt = Some(4.5);
        at.cars[0].1 = 2.0 * HL - 0.1;
        r.step(&at);
        assert_eq!(r.phase(), Some(EngagementPhase::Alongside));
        at.suppressed = true;
        at.brake_hazard = Some(2);
        match deny {
            1 => at.brake_hazard = Some(1), // actual peer is the emergency
            2 => at.scenario_move = true,   // pit/recovery/another authority
            3 => at.on_track = false,
            4 => at.fresh = false,
            5 => at.ego_dt = Some(0.1), // genuine cut-in
            6 => at.cars[0].1 = -49.0,  // completed, unrelated pass
            _ => (),
        }
        assert_eq!(r.step_mode(&at, DriverMode::Avoiding), None);
        if deny == 0 {
            assert_eq!(r.m.decision, "braking_room_handoff");
            assert!(!r.m.needs_return() && r.m.conflict().is_none());
            assert!(r.m.pair_opponent().is_none() && r.m.target_offset().is_none());
            assert!(r.m.abort_speed_cap().is_none() && r.m.ownership_waiver().is_none());
            // No dormant memory may reactivate on a subsequent recovery.
            at.brake_hazard = None;
            at.scenario_move = true;
            r.step(&at);
            assert!(r.m.belief.is_none_or(|b| !b.phase.in_attack()) && r.m.conflict().is_none());
        } else {
            assert_ne!(r.m.decision, "braking_room_handoff");
        }
    }
}

#[test]
fn handoff_rejects_a_cut_in_after_snapshot_age_and_checks_longitudinal_overlap() {
    assert!(contested_side_open(
        0.0, 0.0, 3.0, -2.0, 4.5, 2.6, 0.10, 0.19
    ));
    assert!(!contested_side_open(
        0.0, 0.0, 3.0, -2.0, 4.5, 2.6, 0.10, 0.22
    ));
    assert!(!contested_side_open(
        -49.0, 0.0, -3.0, 0.0, 4.5, 2.6, 0.01, 0.4
    ));
    assert!(contested_side_open(
        -4.4, -4.0, -3.0, 7.0, 4.5, 2.6, 0.01, 0.4
    ));
    // Observed as alongside, but longitudinally cleared by first actuation.
    assert!(!contested_side_open(3.8, 5.0, 4.0, 0.0, 4.5, 2.6, 0.2, 0.4));
}
