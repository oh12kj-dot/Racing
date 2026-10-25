//! Unit tests of the P5-1 engagement machine (phase logic, dwell, gain, gating).

use super::*;
use crate::snapshot::SnapshotBuffer;
use sim_track::load_track;
use sim_vehicle::VehicleParams;

const SPEC_JSON: &str = include_str!("../../../../assets/vehicles/gt_proto_a.spec.json");

struct Fx {
    track: Track,
    corridor: Corridor,
    trajectory: Trajectory,
    speed_profile: SpeedProfile,
    envelope: PerformanceEnvelope,
    half_length: f64,
    half_width: f64,
    model: DriverModel,
    /// A lead speed 6 m/s below the ego's: the rig holds the ego up by 6 m/s
    /// (`v_target_free - v_target_used`), a positive gain at a gap of 20 m.
    slow: f64,
    /// A lead speed above the ego's: the Following term never binds, no deficit.
    fast: f64,
}

/// The confidence the Planner tests feed.
const CONFIDENCE: f64 = 0.5;
/// The ego speed of the rig [m/s].
const EGO_V: f64 = 50.0;
/// The free target speed the rig reports [m/s] (`v_target_free`).
const FREE_V_TARGET: f64 = 60.0;

impl Fx {
    fn new() -> Fx {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json");
        let track = load_track(path).expect("bundled circuit loads");
        let params = VehicleParams::from_json_str(SPEC_JSON).expect("spec loads");
        let corridor = Corridor::from_track(&track, 2.0, 0.5 * params.dimensions.width, 0.20);
        let trajectory = Trajectory::reference(&corridor, &track, 2.0);
        let envelope = PerformanceEnvelope::from_params(&params);
        let speed_profile = SpeedProfile::generate(&trajectory, &track, &envelope, 2.0);
        let model = DriverModel {
            reaction_time: 0.2,
            ..DriverModel::balanced()
        };
        Fx {
            track,
            corridor,
            trajectory,
            speed_profile,
            envelope,
            half_length: 0.5 * params.dimensions.length,
            half_width: 0.5 * params.dimensions.width,
            model,
            slow: EGO_V - 6.0,
            fast: EGO_V + 6.0,
        }
    }
}

/// A station well inside the long straight of Aoyama (about 350 m to 900 m).
const STRAIGHT_S: f64 = 400.0;

struct Rig<'a> {
    fx: &'a Fx,
    machine: EngagementMachine,
    planner: Planner,
    snaps: SnapshotBuffer,
    tick: u64,
    model: DriverModel,
}

/// One tick's inputs.
#[derive(Clone)]
struct Tk {
    mode: DriverMode,
    suppressed: bool,
    ego_s: f64,
    ego_q: f64,
    ego_v: f64,
    /// `(id, s, q, speed)` of the other cars; the lead is the first.
    cars: Vec<(u32, f64, f64, f64)>,
    /// Perceived gap to the first car (`None` omits it).
    gap: bool,
    /// Held-up deficit the ego's Planner reports: `v_target_free - v_target_used` [m/s].
    held_up: f64,
    /// Overrides the perceived gap (the snapshot positions stay): a perception-only change
    /// of the gap the gain uses, so a car can be moved out of reach without leaving the lane.
    perceived_gap: Option<f64>,
}

impl Tk {
    fn following(lead_gap: f64, lead_q: f64, lead_v: f64) -> Tk {
        Tk {
            mode: DriverMode::Following,
            suppressed: false,
            ego_s: STRAIGHT_S,
            ego_q: 0.0,
            ego_v: EGO_V,
            cars: vec![(1, STRAIGHT_S + lead_gap, lead_q, lead_v)],
            gap: true,
            // The Following term binds exactly when the lead is slower than the ego.
            held_up: (EGO_V - lead_v).max(0.0),
            perceived_gap: None,
        }
    }
}

impl Tk {
    fn with_lead_q(mut self, q: f64) -> Tk {
        self.cars[0].2 = q;
        self
    }

    /// The ego at station `s` (on the reference line, `EGO_V`), the lead `gap` m ahead on
    /// the line with the speed `lead_v`.
    fn at(s: f64, gap: f64, lead_v: f64) -> Tk {
        Tk {
            ego_s: s,
            cars: vec![(1, s + gap, 0.0, lead_v)],
            ..Tk::following(gap, 0.0, lead_v)
        }
    }
}

impl<'a> Rig<'a> {
    fn new(fx: &'a Fx) -> Rig<'a> {
        Rig {
            fx,
            machine: EngagementMachine::new(),
            planner: Planner::new(),
            snaps: SnapshotBuffer::new(0),
            tick: 0,
            model: fx.model,
        }
    }

    fn step(&mut self, k: &Tk) -> EngagementOutput {
        let fx = self.fx;
        let track = &fx.track;
        let ego_t = fx.trajectory.t_at(track.wrap_s(k.ego_s)) + k.ego_q;
        let mut truth = vec![NeighbourTruth {
            s: track.wrap_s(k.ego_s),
            t: ego_t,
            speed: k.ego_v,
            id: 0,
            s_dot: k.ego_v,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: fx.half_length,
            half_width: fx.half_width,
        }];
        for &(id, s, q, v) in &k.cars {
            truth.push(NeighbourTruth {
                s: track.wrap_s(s),
                t: fx.trajectory.t_at(track.wrap_s(s)) + q,
                speed: v,
                id,
                s_dot: v,
                t_dot: 0.0,
                yaw_rel: 0.0,
                half_length: fx.half_length,
                half_width: fx.half_width,
            });
        }
        self.snaps.push(self.tick, 0, truth.len() as u32, &truth);
        let tick = self.tick;
        let snaps = &self.snaps;
        let snapshot_fn = move || snaps.snapshot(tick);
        let perceived = PerceivedSelf {
            s: track.wrap_s(k.ego_s),
            t: ego_t,
            speed: k.ego_v,
            heading_error: 0.0,
            sideslip: 0.0,
            ..PerceivedSelf::zeroed()
        };
        let gap = (k.gap && !k.cars.is_empty()).then(|| PerceivedGap {
            gap_s: k
                .perceived_gap
                .unwrap_or_else(|| track.signed_delta_s(k.ego_s, k.cars[0].1)),
            relative_speed: k.cars[0].3 - k.ego_v,
        });
        let out = self.machine.step(
            &EngagementInput {
                tick,
                mode: k.mode,
                suppressed: k.suppressed,
                gap,
                perceived: &perceived,
                snapshot: &snapshot_fn,
                track,
                corridor: &fx.corridor,
                trajectory: &fx.trajectory,
                speed_profile: &fx.speed_profile,
                envelope: &fx.envelope,
                model: &self.model,
                ego_half_length: fx.half_length,
                ego_half_width: fx.half_width,
                target_speeds: (FREE_V_TARGET, FREE_V_TARGET - k.held_up),
            },
            &self.planner,
        );
        self.tick += 1;
        out
    }

    fn run(&mut self, k: &Tk, ticks: u64) -> EngagementOutput {
        let mut out = EngagementOutput {
            target: None,
            setup_hold: None,
            setup_lead: None,
        };
        for _ in 0..ticks {
            out = self.step(k);
        }
        out
    }

    fn phase(&self) -> Option<EngagementPhase> {
        self.machine.belief().map(|b| b.phase)
    }

    /// Drives the ego from `from` to `to` at `EGO_V`, one tick per `EGO_V * SIM_DT`, with the
    /// lead `gap` m ahead at `lead_v` (perceived at `perceived_gap` when given). Calls `each(rig, s, out)` after every tick; stops
    /// early when it returns `false`. Returns the last station.
    fn drive(
        &mut self,
        from: f64,
        to: f64,
        gap: f64,
        perceived_gap: Option<f64>,
        lead_v: f64,
        mut each: impl FnMut(&Rig<'a>, f64, EngagementOutput) -> bool,
    ) -> f64 {
        let mut s = from;
        while s < to {
            let out = self.step(&Tk {
                perceived_gap,
                ..Tk::at(s, gap, lead_v)
            });
            if !each(self, s, out) {
                break;
            }
            s += EGO_V * SIM_DT;
        }
        s
    }
}

// ---------------------------------------------------------------- pure formulas

#[test]
fn margin_commit_and_d_setup_follow_the_contract_endpoints() {
    assert_eq!(margin_commit(1.0), 5.0);
    assert_eq!(margin_commit(0.0), 15.0);
    assert_eq!(margin_commit(0.5), 10.0);
    assert_eq!(d_setup(0.0), 60.0);
    assert_eq!(d_setup(1.0), 30.0);
    assert_eq!(d_setup(0.5), 45.0);
}

#[test]
fn wake_factor_is_zero_outside_the_model_and_bounded_inside() {
    // Beyond the far edge, behind, or too slow a follower: no wake.
    assert_eq!(
        slipstream_wake_factor(SLIPSTREAM_FAR_M, 0.0, 50.0, 50.0),
        0.0
    );
    assert_eq!(slipstream_wake_factor(-3.0, 0.0, 50.0, 50.0), 0.0);
    assert_eq!(slipstream_wake_factor(10.0, 0.0, 0.1, 50.0), 0.0);
    // Beyond the lateral half width: no wake.
    assert_eq!(slipstream_wake_factor(10.0, 3.0, 50.0, 50.0), 0.0);
    // Directly behind at the near edge: full wake; a slower leader scales it.
    let w = slipstream_wake_factor(SLIPSTREAM_NEAR_M, 0.0, 50.0, 50.0);
    assert_eq!(w, 1.0);
    let w_slow = slipstream_wake_factor(SLIPSTREAM_NEAR_M, 0.0, 50.0, 40.0);
    assert_eq!(w_slow, 0.8);
    // Monotone in the gap and in the lateral separation.
    let near = slipstream_wake_factor(10.0, 0.0, 50.0, 50.0);
    let far = slipstream_wake_factor(30.0, 0.0, 50.0, 50.0);
    assert!(near > far && far > 0.0);
    let aligned = slipstream_wake_factor(15.0, 0.2, 50.0, 50.0);
    let offset = slipstream_wake_factor(15.0, 1.0, 50.0, 50.0);
    assert!(aligned > offset);
}

#[test]
fn speed_benefit_is_zero_without_wake_and_follows_the_cube_root_law() {
    assert_eq!(slipstream_speed_benefit(50.0, 0.0), 0.0);
    assert_eq!(slipstream_cd_mult(0.0), 1.0);
    assert_eq!(slipstream_cd_mult(1.0), 0.85);
    let b = slipstream_speed_benefit(50.0, 1.0);
    assert!((b - 50.0 * (0.85_f64.powf(-1.0 / 3.0) - 1.0)).abs() < 1e-12);
    assert!(b > 2.5 && b < 3.0, "{b}");
    // Never negative, even for a negative speed.
    assert_eq!(slipstream_speed_benefit(-5.0, 1.0), 0.0);
}

#[test]
fn next_straight_ends_at_the_first_profile_decrease() {
    let fx = Fx::new();
    let st = next_straight(&fx.track, &fx.speed_profile, STRAIGHT_S);
    assert!(st.length_m > 200.0, "the main straight is long: {st:?}");
    assert_eq!(st.length_m % STRAIGHT_STEP_M, 0.0);
    // The profile never decreases before the braking point and decreases right after.
    let mut d = 0.0;
    while d < st.length_m {
        let v0 = fx.speed_profile.v_at(fx.track.wrap_s(STRAIGHT_S + d));
        let v1 = fx
            .speed_profile
            .v_at(fx.track.wrap_s(STRAIGHT_S + d + STRAIGHT_STEP_M));
        assert!(v1 >= v0 - BRAKE_DROP_EPS_MPS, "d={d}");
        d += STRAIGHT_STEP_M;
    }
    let v0 = fx
        .speed_profile
        .v_at(fx.track.wrap_s(STRAIGHT_S + st.length_m));
    let v1 = fx
        .speed_profile
        .v_at(fx.track.wrap_s(STRAIGHT_S + st.length_m + STRAIGHT_STEP_M));
    assert!(v1 < v0 - BRAKE_DROP_EPS_MPS);
    // The time uses the profile speed: between length/v_max and length/v_min.
    assert!(st.time_s > st.length_m / fx.speed_profile.max_v());
    assert!(st.time_s < st.length_m);
    // Standing inside the braking zone: zero length.
    let in_zone = fx.track.wrap_s(STRAIGHT_S + st.length_m);
    let zone = next_straight(&fx.track, &fx.speed_profile, in_zone);
    assert_eq!(zone.length_m, 0.0);
    assert_eq!(zone.time_s, 0.0);
}

/// Gain inputs with a closing speed of `-relative_speed` (floored at zero) and a lead
/// speed of `50 + relative_speed`.
fn inputs(gap_s: f64, relative_speed: f64, aggression: f64, straight: Straight) -> GainInputs {
    GainInputs {
        gap_s,
        closing: (-relative_speed).max(0.0),
        v_lead: 50.0 + relative_speed,
        v_self: 50.0,
        gap_t: 0.0,
        hl_self: 2.36,
        hl_lead: 2.36,
        aggression,
        straight,
    }
}

#[test]
fn gain_is_closable_distance_minus_needed_distance() {
    let st = Straight {
        length_m: 500.0,
        time_s: 10.0,
    };
    // Lead 3 m/s slower, 20 m ahead: closing 3, wake gives a benefit.
    let e = estimate_gain(&inputs(20.0, -3.0, 0.5, st));
    assert_eq!(e.closing, 3.0);
    // Amendment 1: the wake is evaluated at the Setup gap, not at the present gap.
    let w = slipstream_wake_factor(setup_gap(50.0), 0.0, 50.0, 47.0);
    assert_eq!(e.wake_factor, w);
    assert_eq!(e.benefit, slipstream_speed_benefit(50.0, w));
    assert_eq!(e.needed, 20.0 + 2.36 + 2.36 + 10.0);
    assert_eq!(e.gain, (3.0 + e.benefit) * 10.0 - e.needed);
    assert_eq!(e.straight_m, 500.0);
    assert_eq!(e.straight_s, 10.0);
}

#[test]
fn gain_is_monotone_in_gap_aggression_closing_and_straight_time() {
    let st = Straight {
        length_m: 500.0,
        time_s: 10.0,
    };
    let base = estimate_gain(&inputs(20.0, -3.0, 0.5, st)).gain;
    // A larger gap needs more distance (the wake is that of the Setup gap either way).
    assert!(estimate_gain(&inputs(30.0, -3.0, 0.5, st)).gain < base);
    // A more aggressive driver accepts a smaller margin.
    assert!(estimate_gain(&inputs(20.0, -3.0, 1.0, st)).gain > base);
    assert!(estimate_gain(&inputs(20.0, -3.0, 0.0, st)).gain < base);
    // A lead that pulls away lowers the gain.
    assert!(estimate_gain(&inputs(20.0, 1.0, 0.5, st)).gain < base);
    // A shorter straight gives less time to gain distance.
    let short = Straight {
        length_m: 100.0,
        time_s: 2.0,
    };
    assert!(estimate_gain(&inputs(20.0, -3.0, 0.5, short)).gain < base);
    // No straight left: the gain is exactly minus the needed distance.
    let none = Straight {
        length_m: 0.0,
        time_s: 0.0,
    };
    let e = estimate_gain(&inputs(20.0, -3.0, 0.5, none));
    assert_eq!(e.gain, -e.needed);
}

// ---------------------------------------------------------------- phase logic

#[test]
fn no_belief_before_one_second_of_following_the_same_lead() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    let k = Tk::following(20.0, 0.0, fx.slow);
    for _ in 0..FOLLOW_MIN_TICKS {
        assert_eq!(rig.step(&k).target, None);
        assert_eq!(rig.phase(), None);
    }
    // The 61st tick is 60 ticks after the first: Assess begins.
    rig.step(&k);
    let b = rig.machine.belief().expect("belief after 1.0 s");
    assert_eq!(b.role, EngagementRole::Attacker);
    assert_eq!(b.opponent, 1);
    assert_eq!(b.phase, EngagementPhase::Assess);
    assert_eq!(b.phase_entered_at, FOLLOW_MIN_TICKS);
    assert_eq!(b.side, None);
    assert_eq!(rig.machine.status().counters.assess_entries, 1);
}

#[test]
fn setup_needs_assess_dwell_and_positive_gain() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    let k = Tk::following(20.0, 0.0, fx.slow);
    rig.run(&k, FOLLOW_MIN_TICKS + 1);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    let entered = rig.machine.belief().unwrap().phase_entered_at;
    // Assess dwell: Setup is not entered before ASSESS_MIN_DWELL_TICKS in Assess.
    while rig.tick < entered + ASSESS_MIN_DWELL_TICKS {
        rig.step(&k);
        assert_eq!(
            rig.phase(),
            Some(EngagementPhase::Assess),
            "tick {}",
            rig.tick
        );
    }
    let est = rig.machine.status().estimate.expect("estimate in Assess");
    assert!(est.gain > 0.0, "the scenario has a positive gain: {est:?}");
    rig.step(&k);
    let b = rig.machine.belief().unwrap();
    assert_eq!(b.phase, EngagementPhase::Setup);
    assert_eq!(b.phase_entered_at, rig.tick - 1);
    assert!(b.corner.is_some());
    // Aligned with the lead: no lateral target is requested.
    assert_eq!(rig.machine.status().requested_offset, None);
    assert_eq!(rig.machine.status().counters.lateral_requests, 0);
}

#[test]
fn non_positive_gain_keeps_the_machine_in_assess() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    // A lead that is faster than the ego: negative closing, negative gain.
    let k = Tk::following(20.0, 0.0, fx.fast);
    rig.run(&k, 200);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    assert!(rig.machine.status().estimate.unwrap().gain <= 0.0);
    assert_eq!(rig.machine.status().counters.setup_entries, 0);
}

#[test]
fn setup_requests_a_checked_target_toward_the_leads_line() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    // The lead runs 2.0 m to the left of the reference line; the ego is on it. Both
    // are within the 2.5 m lane width, so the lead is followed.
    let k = Tk::following(20.0, 2.0, fx.slow);
    let out = rig.run(&k, FOLLOW_MIN_TICKS + ASSESS_MIN_DWELL_TICKS + 2);
    assert_eq!(rig.phase(), Some(EngagementPhase::Setup));
    let c = rig.machine.status().counters;
    assert_eq!(c.lateral_requests, 1);
    assert_eq!(
        out.target,
        Some(2.0),
        "target is the lead's offset from the line"
    );
    assert_eq!(rig.machine.status().requested_offset, Some(2.0));
    assert_eq!(c.gate_g_blocked + c.gate_t_blocked + c.gate_incomplete, 0);
}

/// Enters Setup on the long straight (station 400 m); the latched straight is the one
/// after the coming corner (about 1005 m to 1390 m). Returns the rig.
fn rig_in_setup(fx: &Fx) -> Rig<'_> {
    let mut rig = Rig::new(fx);
    rig.run(
        &Tk::following(20.0, 0.0, fx.slow),
        FOLLOW_MIN_TICKS + ASSESS_MIN_DWELL_TICKS + 2,
    );
    assert_eq!(rig.phase(), Some(EngagementPhase::Setup));
    rig
}

#[test]
fn target_straight_is_the_one_after_the_next_braking_point() {
    let fx = Fx::new();
    let cur = next_straight(&fx.track, &fx.speed_profile, STRAIGHT_S);
    let t = target_straight(&fx.track, &fx.speed_profile, STRAIGHT_S).expect("a target");
    // Never the partly consumed current straight: it begins beyond its braking point.
    assert!(t.to_start_m > cur.length_m, "{t:?} {cur:?}");
    assert_eq!(t.start_s, fx.track.wrap_s(STRAIGHT_S + t.to_start_m));
    // The profile decreases at the braking point and does not decrease at the start.
    let v = |d: f64| fx.speed_profile.v_at(fx.track.wrap_s(STRAIGHT_S + d));
    assert!(v(cur.length_m + STRAIGHT_STEP_M) < v(cur.length_m) - BRAKE_DROP_EPS_MPS);
    assert!(v(t.to_start_m + STRAIGHT_STEP_M) >= v(t.to_start_m) - BRAKE_DROP_EPS_MPS);
    assert!(v(t.to_start_m - STRAIGHT_STEP_M) > v(t.to_start_m) + BRAKE_DROP_EPS_MPS);
    // Its length and time are those of the next straight from its start.
    assert_eq!(
        t.straight,
        next_straight(&fx.track, &fx.speed_profile, t.start_s)
    );
    assert!(t.straight.length_m > 300.0);
    // Inside the braking zone the target is the same straight (the corner is not skipped).
    let in_zone = fx
        .track
        .wrap_s(STRAIGHT_S + cur.length_m + 2.0 * STRAIGHT_STEP_M);
    let z = target_straight(&fx.track, &fx.speed_profile, in_zone).expect("a target");
    assert_eq!(z.start_s, t.start_s);
    // Inside the latched straight itself the target is the next one, not this one.
    let inside = fx.track.wrap_s(t.start_s + 2.0 * STRAIGHT_STEP_M);
    let n = target_straight(&fx.track, &fx.speed_profile, inside).expect("a target");
    assert_ne!(n.start_s, t.start_s);
}

#[test]
fn setup_entry_latches_the_straight_after_the_corner() {
    let fx = Fx::new();
    let rig = rig_in_setup(&fx);
    let t = target_straight(&fx.track, &fx.speed_profile, STRAIGHT_S).unwrap();
    let l = rig.machine.latch.expect("latch at Setup entry");
    assert_eq!(l.to_start, t.to_start_m);
    assert_eq!(l.to_end, t.to_start_m + t.straight.length_m);
    assert_eq!(l.straight, t.straight);
    assert!(!l.arrived && !l.decided);
    // The estimate refers to the latched straight, and the corner is its braking point.
    let st = rig.machine.status();
    assert_eq!(st.estimate.unwrap().straight_m, t.straight.length_m);
    assert_eq!(
        st.belief.unwrap().corner,
        Some(fx.track.wrap_s(t.start_s + t.straight.length_m))
    );
}

#[test]
fn setup_persists_through_the_braking_zone_and_the_corner_with_the_closeup() {
    let fx = Fx::new();
    let mut rig = rig_in_setup(&fx);
    let l = rig.machine.latch.unwrap();
    let start = fx.track.wrap_s(STRAIGHT_S + l.to_start);
    let mut corner_ticks = 0;
    // The lead keeps the gain positive (held up by 6 m/s): up to the latched start.
    rig.drive(STRAIGHT_S, start - 1.0, 6.0, None, fx.slow, |r, s, out| {
        assert_eq!(r.phase(), Some(EngagementPhase::Setup), "s={s}");
        assert_eq!(out.setup_hold, Some(SETUP_GAP_TIME_S), "s={s}");
        let v = |x: f64| fx.speed_profile.v_at(fx.track.wrap_s(x));
        if v(s + STRAIGHT_STEP_M) < v(s) - BRAKE_DROP_EPS_MPS {
            corner_ticks += 1;
        }
        true
    });
    assert!(corner_ticks > 10, "braking-zone ticks: {corner_ticks}");
    let c = rig.machine.status().counters;
    assert_eq!(c.setup_entries, 1);
    assert_eq!(c.setup_exits_gain + c.setup_exits_straight_end, 0);
}

#[test]
fn setup_is_re_evaluated_only_at_the_latched_straight_start() {
    let fx = Fx::new();
    let mut rig = rig_in_setup(&fx);
    let l = rig.machine.latch.unwrap();
    let start = fx.track.wrap_s(STRAIGHT_S + l.to_start);
    // The lead is 100 m ahead from now on: the gain is non-positive on every tick, but
    // Setup is not re-evaluated before the latched straight starts.
    let mut exit_at = None;
    rig.drive(
        STRAIGHT_S,
        start + 40.0,
        6.0,
        Some(100.0),
        fx.slow,
        |r, s, out| {
            if r.phase() == Some(EngagementPhase::Setup) {
                assert!(r.machine.status().estimate.unwrap().gain <= 0.0, "s={s}");
                assert_eq!(out.setup_hold, Some(SETUP_GAP_TIME_S));
                true
            } else {
                exit_at = Some(s);
                false
            }
        },
    );
    let s_exit = exit_at.expect("Setup ends at the latched start");
    assert!(
        s_exit >= start && s_exit < start + 2.0,
        "left at {s_exit}, start {start}"
    );
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    let c = rig.machine.status().counters;
    assert_eq!((c.setup_exits_gain, c.setup_exits_straight_end), (1, 0));
    assert!(rig.machine.latch.is_none());
    assert_eq!(rig.machine.status().requested_offset, None);
}

#[test]
fn setup_stays_at_the_latched_start_with_a_positive_gain_and_ends_with_the_straight() {
    let fx = Fx::new();
    let mut rig = rig_in_setup(&fx);
    let l = rig.machine.latch.unwrap();
    let start = fx.track.wrap_s(STRAIGHT_S + l.to_start);
    let end = fx.track.wrap_s(STRAIGHT_S + l.to_end);
    let mut left_at = None;
    rig.drive(STRAIGHT_S, end + 40.0, 6.0, None, fx.slow, |r, s, out| {
        if r.phase() == Some(EngagementPhase::Setup) {
            assert_eq!(out.setup_hold, Some(SETUP_GAP_TIME_S));
            assert!(s < end + 2.0, "still in Setup beyond the straight at {s}");
            true
        } else {
            left_at = Some(s);
            assert_eq!(out.setup_hold, None);
            false
        }
    });
    let s_left = left_at.expect("Setup ends when the latched straight is left");
    assert!(
        s_left >= end && s_left < end + 2.0,
        "left at {s_left}, end {end}"
    );
    assert!(start < end);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    let c = rig.machine.status().counters;
    assert_eq!((c.setup_exits_gain, c.setup_exits_straight_end), (0, 1));
    assert!(rig.machine.latch.is_none());
}

#[test]
fn the_setup_dwell_delays_the_exit_at_the_latched_start() {
    let fx = Fx::new();
    // Enter Setup in the braking zone just before the latched start.
    let t = target_straight(&fx.track, &fx.speed_profile, STRAIGHT_S).unwrap();
    let s0 = fx
        .track
        .wrap_s(STRAIGHT_S + t.to_start_m - 3.0 * STRAIGHT_STEP_M);
    let mut rig = Rig::new(&fx);
    rig.run(
        &Tk::at(s0, 6.0, fx.slow),
        FOLLOW_MIN_TICKS + ASSESS_MIN_DWELL_TICKS + 2,
    );
    assert_eq!(rig.phase(), Some(EngagementPhase::Setup));
    let setup_at = rig.machine.belief().unwrap().phase_entered_at;
    // Arrive at the latched start with a non-positive gain (lead 100 m ahead).
    let bad = Tk {
        perceived_gap: Some(100.0),
        ..Tk::at(fx.track.wrap_s(s0 + 3.2 * STRAIGHT_STEP_M), 6.0, fx.slow)
    };
    while rig.tick < setup_at + SETUP_MIN_DWELL_TICKS {
        rig.step(&bad);
        assert_eq!(
            rig.phase(),
            Some(EngagementPhase::Setup),
            "tick {}",
            rig.tick
        );
        assert!(rig.machine.status().estimate.unwrap().gain <= 0.0);
    }
    rig.step(&bad);
    let b = rig.machine.belief().unwrap();
    assert_eq!(b.phase, EngagementPhase::Assess);
    assert_eq!(b.phase_entered_at, rig.tick - 1);
    assert_eq!(rig.machine.status().counters.setup_exits_gain, 1);
    // And the Assess dwell applies again before a new Setup.
    rig.step(&Tk::at(s0, 6.0, fx.slow));
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
}

#[test]
fn suppression_ends_a_latched_setup_in_the_corner() {
    let fx = Fx::new();
    // Mid-corner (profile decreasing): suppression ends Setup and the latch; the cap goes
    // with it.
    let mut rig = rig_in_setup(&fx);
    let l = rig.machine.latch.unwrap();
    let s = fx
        .track
        .wrap_s(STRAIGHT_S + l.to_start - 3.0 * STRAIGHT_STEP_M);
    rig.step(&Tk::at(s, 6.0, fx.slow));
    assert_eq!(rig.phase(), Some(EngagementPhase::Setup));
    let mut end = Tk::at(s, 6.0, fx.slow);
    end.suppressed = true;
    let out = rig.step(&end);
    assert_eq!(out.setup_hold, None);
    assert_eq!(out.setup_lead, None);
    assert_eq!(out.target, None);
    assert!(rig.machine.latch.is_none());
    assert_ne!(rig.phase(), Some(EngagementPhase::Setup));
}

/// Amendment 5 item 1: Setup keeps its opponent through a loss of the Following mode, of
/// the perceived gap, of the lane and a cut-in, in the corner too, and keeps the
/// longitudinal rule with the gap and speed of the latched opponent from the snapshot.
#[test]
fn setup_survives_the_loss_of_the_following_mode_and_tracks_the_opponent() {
    let fx = Fx::new();
    for case in 0..4 {
        let mut rig = rig_in_setup(&fx);
        let l = rig.machine.latch.unwrap();
        let s = fx
            .track
            .wrap_s(STRAIGHT_S + l.to_start - 3.0 * STRAIGHT_STEP_M);
        rig.step(&Tk::at(s, 9.0, fx.slow));
        assert_eq!(rig.phase(), Some(EngagementPhase::Setup));
        let dropped = rig.machine.status().counters.beliefs_dropped;
        let mut k = Tk::at(s, 9.0, fx.slow);
        match case {
            // The Decision mode left Following (the perceived gap may still exist).
            0 => k.mode = DriverMode::FreeAir,
            // No perceived gap at all.
            1 => {
                k.mode = DriverMode::FreeAir;
                k.gap = false;
            }
            // The opponent moved out of the lane.
            2 => k = k.with_lead_q(3.0),
            // A closer car cut in front of the opponent (the Following lead changes).
            _ => k.cars.insert(0, (2, s + 4.0, 0.0, fx.slow)),
        }
        for _ in 0..30 {
            let out = rig.step(&k);
            assert_eq!(rig.phase(), Some(EngagementPhase::Setup), "case {case}");
            assert_eq!(out.setup_hold, Some(SETUP_GAP_TIME_S), "case {case}");
            // The latched opponent (car 1), not the cut-in car: 9 m ahead, `slow`.
            let lead = out.setup_lead.expect("the opponent gap");
            assert!((lead.gap_s - 9.0).abs() < 1e-9, "case {case}: {lead:?}");
            assert!(
                (lead.relative_speed - (fx.slow - EGO_V)).abs() < 1e-9,
                "case {case}: {lead:?}"
            );
        }
        assert_eq!(
            rig.machine.status().counters.beliefs_dropped,
            dropped,
            "case {case}"
        );
        assert_eq!(rig.machine.belief().unwrap().opponent, 1, "case {case}");
        if case != 3 {
            assert!(
                rig.machine
                    .status()
                    .counters
                    .tracked_without_following_ticks
                    >= 30
            );
        }
    }
}

/// Amendment 5 item 1: a gap above `FOLLOW_SEARCH_MAX_M`, an opponent no longer ahead and
/// an opponent gone from the snapshot each end Setup (and drop the belief); exactly 120 m
/// does not.
#[test]
fn setup_ends_when_the_opponent_is_beyond_120_m_behind_or_gone() {
    let fx = Fx::new();
    for case in 0..4 {
        let mut rig = rig_in_setup(&fx);
        let l = rig.machine.latch.unwrap();
        let s = fx
            .track
            .wrap_s(STRAIGHT_S + l.to_start - 3.0 * STRAIGHT_STEP_M);
        let mut k = Tk::at(s, 9.0, fx.slow);
        k.mode = DriverMode::FreeAir;
        k.gap = false;
        match case {
            0 => k.cars[0].1 = s + FOLLOW_SEARCH_MAX_M + 1.0,
            1 => k.cars[0].1 = s + FOLLOW_SEARCH_MAX_M,
            2 => k.cars[0].1 = s - 5.0,
            _ => k.cars[0].0 = 7,
        }
        let out = rig.step(&k);
        if case == 1 {
            assert_eq!(rig.phase(), Some(EngagementPhase::Setup));
            assert_eq!(out.setup_hold, Some(SETUP_GAP_TIME_S));
            continue;
        }
        assert_eq!(out.setup_hold, None, "case {case}");
        assert_eq!(out.setup_lead, None, "case {case}");
        assert_eq!(out.target, None, "case {case}");
        assert_eq!(rig.machine.belief(), None, "case {case}");
        assert!(rig.machine.latch.is_none(), "case {case}");
        assert_eq!(
            rig.machine.status().counters.beliefs_dropped,
            1,
            "case {case}"
        );
    }
}

#[test]
fn assess_keeps_its_opponent_through_a_following_loss_for_ten_seconds() {
    let fx = Fx::new();
    // A faster lead: Assess stays Assess (no gain), so only the persistence rule is tested.
    let k = Tk::following(40.0, 0.0, fx.fast);
    let free = Tk {
        mode: DriverMode::FreeAir,
        ..k.clone()
    };
    let no_gap = Tk {
        mode: DriverMode::FreeAir,
        gap: false,
        ..k.clone()
    };
    for lost in [&free, &no_gap] {
        let mut rig = Rig::new(&fx);
        rig.run(&k, FOLLOW_MIN_TICKS + 5);
        let b0 = rig.machine.belief().expect("belief");
        assert_eq!(b0.phase, EngagementPhase::Assess);
        // Kept for ASSESS_PERSIST_TICKS ticks after the first lost tick ...
        for n in 0..=ASSESS_PERSIST_TICKS {
            assert_eq!(rig.step(lost).target, None);
            assert_eq!(
                rig.machine.belief().map(|b| (b.opponent, b.phase)),
                Some((1, EngagementPhase::Assess)),
                "tick {n} after the loss"
            );
        }
        assert_eq!(rig.machine.status().counters.beliefs_dropped, 0);
        // ... dropped on the next one.
        rig.step(lost);
        assert_eq!(rig.machine.belief(), None);
        assert_eq!(rig.machine.status().counters.beliefs_dropped, 1);
    }
    // Regaining Following within the window restarts the count.
    let mut rig = Rig::new(&fx);
    rig.run(&k, FOLLOW_MIN_TICKS + 5);
    rig.run(&free, ASSESS_PERSIST_TICKS - 10);
    rig.run(&k, 5);
    rig.run(&free, ASSESS_PERSIST_TICKS - 10);
    assert!(rig.machine.belief().is_some());
    // A gap above 120 m ends it at once; a driver without a belief that is out of
    // Following creates none.
    let mut rig = Rig::new(&fx);
    rig.run(&k, FOLLOW_MIN_TICKS + 5);
    let mut far = free.clone();
    far.cars[0].1 = STRAIGHT_S + FOLLOW_SEARCH_MAX_M + 1.0;
    rig.step(&far);
    assert_eq!(rig.machine.belief(), None);
    let mut rig = Rig::new(&fx);
    rig.run(&free, 200);
    assert_eq!(rig.machine.belief(), None);
    assert_eq!(rig.machine.status().counters.assess_entries, 0);
}

/// Amendment 5 item 3: Assess that lost Following can enter Setup on a positive gain (the
/// opponent comes from the snapshot, there is no Following mode).
#[test]
fn assess_without_following_can_enter_setup() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    rig.run(&Tk::following(20.0, 0.0, fx.slow), FOLLOW_MIN_TICKS + 5);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    // The Following mode is lost; the lead is slow and close: the gain is positive.
    let near = Tk {
        mode: DriverMode::FreeAir,
        gap: false,
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    let out = rig.run(&near, ASSESS_MIN_DWELL_TICKS + 5);
    assert_eq!(rig.phase(), Some(EngagementPhase::Setup));
    assert_eq!(out.setup_hold, Some(SETUP_GAP_TIME_S));
    assert!((out.setup_lead.unwrap().gap_s - 20.0).abs() < 1e-9);
}

#[test]
fn a_new_lead_restarts_the_following_clock() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    let k = Tk::following(20.0, 0.0, fx.slow);
    rig.run(&k, FOLLOW_MIN_TICKS + 5);
    assert_eq!(rig.machine.belief().unwrap().opponent, 1);
    // Car 2 is now the nearest car ahead.
    let mut other = Tk::following(20.0, 0.0, fx.slow);
    other.cars = vec![
        (2, STRAIGHT_S + 15.0, 0.0, fx.slow),
        (1, STRAIGHT_S + 20.0, 0.0, fx.slow),
    ];
    other.gap = true;
    rig.step(&other);
    assert_eq!(rig.machine.belief(), None, "belief ended with the old lead");
    let n = rig.tick;
    rig.run(&other, FOLLOW_MIN_TICKS - 1);
    assert_eq!(
        rig.machine.belief(),
        None,
        "needs a full second with the new lead"
    );
    rig.step(&other);
    let b = rig.machine.belief().unwrap();
    assert_eq!(b.opponent, 2);
    assert_eq!(b.phase_entered_at, n - 1 + FOLLOW_MIN_TICKS);
}

#[test]
fn a_higher_priority_owner_suppresses_setup() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    let k = Tk::following(20.0, 2.0, fx.slow);
    rig.run(&k, FOLLOW_MIN_TICKS + ASSESS_MIN_DWELL_TICKS + 2);
    assert_eq!(rig.phase(), Some(EngagementPhase::Setup));
    assert!(rig.machine.status().requested_offset.is_some());
    let supp = Tk {
        suppressed: true,
        ..Tk::following(20.0, 2.0, fx.slow)
    };
    let out = rig.step(&supp);
    assert_eq!(out.target, None);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    assert_eq!(rig.machine.status().requested_offset, None);
    assert_eq!(rig.machine.status().counters.suppressed_ticks, 1);
    // While suppressed it never re-enters Setup.
    for _ in 0..100 {
        assert_eq!(rig.step(&supp).target, None);
        assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    }
}

#[test]
fn a_short_target_straight_blocks_setup() {
    let fx = Fx::new();
    // Station 2900 m: the next straight after the coming corner is a 5 m plateau of the
    // profile (far shorter than L_out + d_setup, and with a gain that cannot be positive).
    let t = target_straight(&fx.track, &fx.speed_profile, 2900.0).unwrap();
    assert!(t.straight.length_m <= 20.0, "{t:?}");
    let mut rig = Rig::new(&fx);
    let k = Tk::at(2900.0, 20.0, fx.slow);
    rig.run(&k, FOLLOW_MIN_TICKS + ASSESS_MIN_DWELL_TICKS + 20);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    assert_eq!(rig.machine.status().counters.setup_entries, 0);
    assert!(rig.machine.status().estimate.unwrap().gain <= 0.0);
    // The estimate refers to the target straight, not to the straight the ego is on.
    assert_eq!(
        rig.machine.status().estimate.unwrap().straight_m,
        t.straight.length_m
    );
}

#[test]
fn braking_point_wait_is_counted_when_gain_is_positive_but_the_target_straight_is_short() {
    let fx = Fx::new();
    // A huge held-up deficit makes the gain positive even on a 5 m target straight.
    let mut rig = Rig::new(&fx);
    let k = Tk {
        held_up: 400.0,
        ..Tk::at(2900.0, 10.0, 10.0)
    };
    rig.run(&k, FOLLOW_MIN_TICKS + ASSESS_MIN_DWELL_TICKS + 10);
    let est = rig.machine.status().estimate.unwrap();
    assert!(est.gain > 0.0, "{est:?}");
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    let c = rig.machine.status().counters;
    assert!(c.braking_point_waits > 0);
    assert_eq!(c.setup_entries, 0);
}

#[test]
fn gate_g_blocks_a_line_outside_the_track() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    // The lead sits near the left limit of the track (still within the 2.5 m lane
    // width of the ego), so the candidate path to its line leaves the limits.
    let mut k = Tk::following(20.0, 0.0, fx.slow);
    let (_, left) = fx.corridor.limit_bounds(STRAIGHT_S + 20.0);
    let q_wide = left - fx.trajectory.t_at(STRAIGHT_S + 20.0) - 0.2;
    k.cars = vec![(1, STRAIGHT_S + 20.0, q_wide, fx.slow)];
    k.ego_q = q_wide - 2.0;
    rig.run(&k, FOLLOW_MIN_TICKS + ASSESS_MIN_DWELL_TICKS + 30);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    let c = rig.machine.status().counters;
    assert_eq!(c.setup_entries, 0);
    assert_eq!(c.lateral_requests, 0);
    assert!(c.gate_g_blocked > 0, "gate G must reject the target: {c:?}");
}

#[test]
fn gate_t_blocks_a_target_that_runs_into_a_third_car() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    // The lead is 25 m ahead on a line 2.0 m to the left. A third car, faster, sits
    // 8 m behind the ego on that line: moving to the lead's line puts the ego in
    // its way. Cars behind the ego are never the lead.
    let mut k = Tk::following(20.0, 2.0, fx.slow);
    k.cars.push((2, STRAIGHT_S - 8.0, 2.0, 55.0));
    rig.run(&k, FOLLOW_MIN_TICKS + ASSESS_MIN_DWELL_TICKS + 30);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    let c = rig.machine.status().counters;
    assert_eq!(c.lateral_requests, 0);
    assert!(c.gate_t_blocked > 0, "gate T must reject the target: {c:?}");
}

#[test]
fn a_moving_path_defers_the_request_without_dropping_setup_state() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    let k = Tk::following(20.0, 2.0, fx.slow);
    // Start a Scenario path that is still moving: the Planner is busy.
    let mut model = fx.model;
    model.aggression = 0.5;
    rig.planner
        .set_target_owner(crate::lateral::PathOwner::Scenario);
    let perceived = PerceivedSelf {
        s: STRAIGHT_S,
        t: fx.trajectory.t_at(STRAIGHT_S),
        speed: 50.0,
        ..PerceivedSelf::zeroed()
    };
    let _ = rig.planner.update(
        &crate::decision::DriverIntent {
            mode: DriverMode::Following,
            target_gap: 0.5,
            engagement: 0.0,
            risk_budget: 0.5,
            w_reference: 1.0,
            w_defensive: 0.0,
            w_overtake: 0.0,
            avoidance: None,
        },
        &perceived,
        &fx.trajectory,
        &fx.corridor,
        &fx.speed_profile,
        &fx.track,
        &fx.envelope,
        &model,
        0.5,
        None,
        1.5,
        sim_vehicle::AeroWake::NEUTRAL,
    );
    assert!(rig.planner.lateral_path().is_some());
    rig.run(&k, FOLLOW_MIN_TICKS + ASSESS_MIN_DWELL_TICKS + 10);
    // The ego's station is fixed in this rig, so the path never completes.
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    assert!(rig.machine.status().counters.path_busy > 0);
    assert_eq!(rig.machine.status().counters.lateral_requests, 0);
}

#[test]
fn a_car_without_an_opportunity_leaves_the_machine_inert() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    let free = Tk {
        mode: DriverMode::FreeAir,
        gap: false,
        cars: Vec::new(),
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    for _ in 0..500 {
        assert_eq!(rig.step(&free).target, None);
    }
    assert_eq!(rig.machine.belief(), None);
    let s = rig.machine.status();
    assert_eq!(s.counters, EngagementCounters::default());
    assert_eq!(s.estimate, None);
    assert_eq!(s.requested_offset, None);
}

#[test]
fn setup_reissues_the_target_only_when_the_leads_line_moves() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    let k = Tk::following(20.0, 1.5, fx.slow);
    rig.run(&k, FOLLOW_MIN_TICKS + ASSESS_MIN_DWELL_TICKS + 2);
    assert_eq!(rig.machine.status().requested_offset, Some(1.5));
    // The lead's line moves by less than REISSUE_M: the target is kept, no request.
    let near = Tk::following(20.0, 1.5 + REISSUE_M - 0.01, fx.slow);
    let before = rig.machine.status().counters.lateral_requests;
    rig.run(&near, 10);
    assert_eq!(rig.machine.status().counters.lateral_requests, before);
    assert_eq!(rig.machine.status().requested_offset, Some(1.5));
    // More than REISSUE_M (Planner idle in this rig): a new checked target is issued.
    let moved = Tk::following(20.0, 1.5 + REISSUE_M + 0.1, fx.slow);
    rig.step(&moved);
    assert_eq!(rig.machine.status().counters.lateral_requests, before + 1);
    let got = rig.machine.status().requested_offset.expect("issued");
    assert!((got - (1.5 + REISSUE_M + 0.1)).abs() < 1e-9, "{got}");
}

// ------------------------------------------------- Amendment 2: held-up closing

#[test]
fn held_up_deficit_is_the_floored_difference_of_the_free_and_the_used_target() {
    assert_eq!(held_up_deficit((60.0, 54.0)), 6.0);
    assert_eq!(held_up_deficit((60.0, 60.0)), 0.0);
    // Never negative.
    assert_eq!(held_up_deficit((54.0, 60.0)), 0.0);
    assert_eq!(held_up_deficit((f64::NAN, 1.0)), 0.0);
    assert_eq!(held_up_deficit((f64::INFINITY, 1.0)), 0.0);
}

#[test]
fn held_up_window_is_the_mean_of_the_last_five_seconds() {
    assert_eq!(CLOSING_WINDOW_TICKS, 300);
    let mut w = HeldUpWindow::new();
    assert_eq!(w.mean(), 0.0);
    w.push(2.0);
    w.push(4.0);
    assert_eq!(w.sample_count(), 2);
    assert_eq!(w.mean(), 3.0);
    // Fill beyond the window: only the last 300 samples count.
    for _ in 0..CLOSING_WINDOW_TICKS {
        w.push(1.0);
    }
    assert_eq!(w.sample_count(), CLOSING_WINDOW_TICKS);
    assert_eq!(w.mean(), 1.0);
    // 150 old samples of 5.0 followed by 150 of 0.0.
    w.clear();
    for _ in 0..150 {
        w.push(5.0);
    }
    for _ in 0..150 {
        w.push(0.0);
    }
    assert!((w.mean() - 2.5).abs() < 1e-12, "{}", w.mean());
    // One more zero evicts the oldest 5.0.
    w.push(0.0);
    assert!(
        (w.mean() - 5.0 * 149.0 / 300.0).abs() < 1e-12,
        "{}",
        w.mean()
    );
    w.clear();
    assert_eq!(w.sample_count(), 0);
    assert_eq!(w.mean(), 0.0);
}

#[test]
fn assess_closing_is_the_held_up_mean_of_the_last_five_seconds_of_following() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    // 450 ticks held up by 3 m/s, then 150 ticks free: the last 300 hold 150 of each.
    let held = Tk {
        held_up: 3.0,
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    let free = Tk {
        held_up: 0.0,
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    rig.run(&held, 450);
    let c = rig.machine.status().estimate.expect("estimate").closing;
    assert!((c - 3.0).abs() < 1e-12, "{c}");
    rig.run(&free, 150);
    let c = rig.machine.status().estimate.expect("estimate").closing;
    assert!((c - 1.5).abs() < 1e-12, "{c}");
    // The gain uses exactly this closing term.
    let e = rig.machine.status().estimate.unwrap();
    assert_eq!(e.gain, (e.closing + e.benefit) * e.straight_s - e.needed);
}

#[test]
fn assess_closing_ignores_the_measured_closing_speed_and_the_lead_speed() {
    let fx = Fx::new();
    // The same held-up deficit with three different own and lead speeds (hence three
    // different measured closing speeds): the estimate's closing is the same.
    let mut seen = Vec::new();
    for (ego_v, lead_v) in [
        (EGO_V, fx.slow),
        (EGO_V + 8.0, fx.slow),
        (EGO_V - 8.0, 30.0),
    ] {
        let mut rig = Rig::new(&fx);
        let mut k = Tk::following(20.0, 0.0, lead_v);
        k.ego_v = ego_v;
        k.held_up = 4.0;
        rig.run(&k, FOLLOW_MIN_TICKS + 2);
        seen.push(rig.machine.status().estimate.expect("estimate").closing);
    }
    assert!((seen[0] - 4.0).abs() < 1e-12, "{seen:?}");
    assert_eq!(seen[0], seen[1]);
    assert_eq!(seen[0], seen[2]);
    // Without a deficit the closing is zero even for a much slower lead.
    let mut rig = Rig::new(&fx);
    let mut k = Tk::following(20.0, 0.0, 10.0);
    k.held_up = 0.0;
    rig.run(&k, FOLLOW_MIN_TICKS + 2);
    assert_eq!(rig.machine.status().estimate.unwrap().closing, 0.0);
}

#[test]
fn the_held_up_window_restarts_with_a_new_lead_and_when_following_is_lost() {
    let fx = Fx::new();
    // A new lead.
    let mut rig = Rig::new(&fx);
    let held = Tk {
        held_up: 5.0,
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    rig.run(&held, FOLLOW_MIN_TICKS + 5);
    assert!(rig.machine.status().estimate.unwrap().closing > 4.9);
    let mut other = Tk {
        held_up: 0.0,
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    other.cars = vec![
        (2, STRAIGHT_S + 15.0, 0.0, fx.slow),
        (1, STRAIGHT_S + 20.0, 0.0, fx.slow),
    ];
    rig.run(&other, FOLLOW_MIN_TICKS + 5);
    assert_eq!(rig.machine.status().estimate.unwrap().closing, 0.0);
    // Losing Following (free air) forgets the old deficits too.
    let mut rig = Rig::new(&fx);
    rig.run(&held, FOLLOW_MIN_TICKS + 5);
    let air = Tk {
        mode: DriverMode::FreeAir,
        held_up: 0.0,
        ..held.clone()
    };
    // Assess keeps the opponent for ASSESS_PERSIST_TICKS; once it is dropped, the window is empty.
    rig.run(&air, ASSESS_PERSIST_TICKS + 2);
    assert_eq!(rig.machine.belief(), None);
    let freeing = Tk {
        held_up: 0.0,
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    rig.run(&freeing, FOLLOW_MIN_TICKS + 5);
    assert_eq!(rig.machine.status().estimate.unwrap().closing, 0.0);
}

#[test]
fn the_slipstream_benefit_is_evaluated_at_the_setup_gap() {
    let st = Straight {
        length_m: 500.0,
        time_s: 10.0,
    };
    let near = estimate_gain(&inputs(12.0, -3.0, 0.5, st));
    let far = estimate_gain(&inputs(60.0, -3.0, 0.5, st));
    // The wake, hence the benefit, does not depend on the present gap (even one beyond
    // the wake's far edge): it is that of g_setup = MIN_GAP_M + 0.30 s v.
    assert_eq!(near.wake_factor, far.wake_factor);
    assert_eq!(near.benefit, far.benefit);
    assert_eq!(setup_gap(50.0), MIN_GAP_M + 0.30 * 50.0);
    assert!(near.wake_factor > 0.0);
    assert_eq!(
        near.wake_factor,
        slipstream_wake_factor(setup_gap(50.0), 0.0, 50.0, 47.0)
    );
    // Only the needed distance differs with the present gap.
    assert_eq!(far.needed - near.needed, 60.0 - 12.0);
    assert_eq!(far.gain - near.gain, -(60.0 - 12.0));
    // A lateral offset beyond the wake's half width still removes the benefit.
    let off = estimate_gain(&GainInputs {
        gap_t: 3.0,
        ..inputs(12.0, -3.0, 0.5, st)
    });
    assert_eq!(off.benefit, 0.0);
}

// ------------------------------------------------------ Amendment 2: close-up

#[test]
fn setup_requests_the_closeup_gap_cap_in_every_section_until_it_is_left() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    let k = Tk::following(20.0, 0.0, fx.slow);
    // Assess: no cap.
    let out = rig.run(&k, FOLLOW_MIN_TICKS + 2);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    assert_eq!(out.setup_hold, None);
    // Setup on the straight: the cap is the Setup gap time, every tick.
    let out = rig.run(&k, ASSESS_MIN_DWELL_TICKS + 1);
    assert_eq!(rig.phase(), Some(EngagementPhase::Setup));
    assert_eq!(out.setup_hold, Some(SETUP_GAP_TIME_S));
    assert_eq!(SETUP_GAP_TIME_S, 0.30);
    for _ in 0..10 {
        assert_eq!(rig.step(&k).setup_hold, Some(SETUP_GAP_TIME_S));
    }
    let closeup = rig.machine.status().counters.closeup_ticks;
    assert!(closeup >= 11, "{closeup}");
    // The braking point does not release the cap: in the braking zone and the corner the
    // phase is still Setup (latched on the straight after the corner) and the cap stays.
    let l = rig.machine.latch.unwrap();
    let start = fx.track.wrap_s(STRAIGHT_S + l.to_start);
    let mut zone_ticks = 0;
    rig.drive(STRAIGHT_S, start - 1.0, 6.0, None, fx.slow, |r, _, out| {
        assert_eq!(r.phase(), Some(EngagementPhase::Setup));
        assert_eq!(out.setup_hold, Some(SETUP_GAP_TIME_S));
        zone_ticks += 1;
        true
    });
    assert!(zone_ticks > 100);
    assert!(rig.machine.status().counters.closeup_ticks > closeup + 100);
    // It is released on the tick Setup is left, and not before: the lead goes 100 m ahead
    // (non-positive gain) and Setup ends at the latched straight's start.
    let mut released = false;
    rig.drive(
        start - 1.0,
        start + 10.0,
        6.0,
        Some(100.0),
        fx.slow,
        |r, _, out| {
            if r.phase() == Some(EngagementPhase::Setup) {
                assert_eq!(out.setup_hold, Some(SETUP_GAP_TIME_S));
                true
            } else {
                assert_eq!(out.setup_hold, None);
                released = true;
                false
            }
        },
    );
    assert!(released);
    assert_eq!(rig.machine.status().counters.setup_exits_gain, 1);
}

#[test]
fn the_closeup_cap_is_never_requested_outside_setup() {
    let fx = Fx::new();
    // Assess only (a faster lead, no deficit): never a cap.
    let mut rig = Rig::new(&fx);
    let fast = Tk::following(20.0, 0.0, fx.fast);
    for _ in 0..300 {
        assert_eq!(rig.step(&fast).setup_hold, None);
    }
    assert_eq!(rig.machine.status().counters.closeup_ticks, 0);
    // Setup, then suppressed by a higher-priority owner: the cap is released at once.
    let mut rig = Rig::new(&fx);
    let slow = Tk::following(20.0, 0.0, fx.slow);
    let out = rig.run(&slow, FOLLOW_MIN_TICKS + ASSESS_MIN_DWELL_TICKS + 2);
    assert_eq!(out.setup_hold, Some(SETUP_GAP_TIME_S));
    let supp = Tk {
        suppressed: true,
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    assert_eq!(rig.step(&supp).setup_hold, None);
    // Losing the Following mode keeps the belief, Setup and the cap (Amendment 5).
    let mut rig = Rig::new(&fx);
    rig.run(&slow, FOLLOW_MIN_TICKS + ASSESS_MIN_DWELL_TICKS + 2);
    let free = Tk {
        mode: DriverMode::FreeAir,
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    assert_eq!(rig.step(&free).setup_hold, Some(SETUP_GAP_TIME_S));
    // Losing the lead (it goes beyond 120 m) drops the cap.
    let mut rig = Rig::new(&fx);
    rig.run(&slow, FOLLOW_MIN_TICKS + ASSESS_MIN_DWELL_TICKS + 2);
    let mut gone = Tk::following(20.0, 0.0, fx.slow);
    gone.cars[0].1 = STRAIGHT_S + FOLLOW_SEARCH_MAX_M + 1.0;
    assert_eq!(rig.step(&gone).setup_hold, None);
}

/// One `Planner::update` of the fixture straight at ego speed 40 m/s, a normal Following
/// target gap time of 0.6 s, a perceived lead gap `gap_m` and relative speed `rel`.
fn planner_target(fx: &Fx, setup: Option<f64>, mode: DriverMode, gap_m: f64, rel: f64) -> f64 {
    let mut planner = Planner::new();
    planner.set_setup_hold(setup);
    let perceived = PerceivedSelf {
        s: STRAIGHT_S,
        t: fx.trajectory.t_at(STRAIGHT_S),
        speed: 40.0,
        ..PerceivedSelf::zeroed()
    };
    planner
        .update(
            &crate::decision::DriverIntent {
                mode,
                target_gap: 0.6,
                engagement: 1.0,
                risk_budget: 0.5,
                w_reference: 1.0,
                w_defensive: 0.0,
                w_overtake: 0.0,
                avoidance: None,
            },
            &perceived,
            &fx.trajectory,
            &fx.corridor,
            &fx.speed_profile,
            &fx.track,
            &fx.envelope,
            &fx.model,
            CONFIDENCE,
            Some(PerceivedGap {
                gap_s: gap_m,
                relative_speed: rel,
            }),
            0.0,
            sim_vehicle::AeroWake::NEUTRAL,
        )
        .v_target
}

/// Amendment 4 composition in Setup: `v_target = min(v_free, F-1, v_hold)`. A FreeAir
/// update of the same state carries every term except the Following one (F-1 applies in
/// any mode), so the Setup target is exactly `min(that, v_hold)`.
#[test]
fn the_setup_target_is_the_min_of_free_f1_and_hold() {
    let fx = Fx::new();
    let v = 40.0;
    let g_setup = MIN_GAP_M + SETUP_GAP_TIME_S * v; // 18 m
    let setup = Some(SETUP_GAP_TIME_S);
    // Hold binds: inside the band, lead at the ego's speed.
    for (gap, rel) in [(g_setup + 2.0, 0.0), (g_setup - 3.0, 0.0), (g_setup, 0.0)] {
        let base = planner_target(&fx, None, DriverMode::FreeAir, gap, rel);
        let hold = (v + rel) + 0.6 * (gap - g_setup);
        let used = planner_target(&fx, setup, DriverMode::Following, gap, rel);
        assert!(hold < base, "hold must bind: {hold} vs {base}");
        assert_eq!(used.to_bits(), hold.to_bits(), "gap {gap} rel {rel}");
    }
    // Far from g_setup the hold is inactive: the attacker drives at its own pace, which
    // is higher than the normal Following target (gap 24 m inside the 30 m target).
    let own = planner_target(&fx, setup, DriverMode::Following, 24.0 + 1.0e-9, 0.0);
    let base = planner_target(&fx, None, DriverMode::FreeAir, 24.0 + 1.0e-9, 0.0);
    assert_eq!(own.to_bits(), base.to_bits());
    let normal = planner_target(&fx, None, DriverMode::Following, 24.0, 0.0);
    assert!((normal - v).abs() < 1e-9, "{normal}");
    assert!(own > normal + 1.0, "{own} vs {normal}");
}

/// The hold activates at `gap <= g_setup + 5 m` (inclusive) and not beyond it.
#[test]
fn the_setup_hold_activation_boundary_is_inclusive() {
    let fx = Fx::new();
    let v = 40.0;
    let edge = MIN_GAP_M + SETUP_GAP_TIME_S * v + 5.0; // 23 m
    let setup = Some(SETUP_GAP_TIME_S);
    let at = planner_target(&fx, setup, DriverMode::Following, edge, 0.0);
    assert_eq!(at.to_bits(), (v + 0.6 * 5.0_f64).to_bits(), "{at}");
    let just_over = edge + 1.0e-9;
    let over = planner_target(&fx, setup, DriverMode::Following, just_over, 0.0);
    let base = planner_target(&fx, None, DriverMode::FreeAir, just_over, 0.0);
    assert_eq!(over.to_bits(), base.to_bits());
    assert!(over > at + 0.5, "{over} vs {at}");
}

/// The F-1 kinematic cap still binds in Setup: a fast closing on a slow lead, with the
/// gap beyond `g_setup` (so `v_hold` would allow more than the lead's speed).
#[test]
fn the_f1_cap_binds_in_setup() {
    let fx = Fx::new();
    let setup = Some(SETUP_GAP_TIME_S);
    // Ego 40 m/s, lead 5 m/s, gap 22 m (g_setup 18 m): hold = 5 + 0.6 * 4 = 7.4 m/s.
    let (gap, rel) = (22.0, -35.0);
    let hold = 5.0 + 0.6 * (gap - 18.0);
    let f1_only = planner_target(&fx, None, DriverMode::FreeAir, gap, rel);
    let used = planner_target(&fx, setup, DriverMode::Following, gap, rel);
    assert!(f1_only < 40.0, "F-1 must cap this closing: {f1_only}");
    assert_eq!(used.to_bits(), f1_only.min(hold).to_bits());
    // A closing case where F-1 is strictly below the hold target.
    let (gap, rel) = (20.0, -40.0);
    let hold = 0.6 * (gap - 18.0);
    let f1_only = planner_target(&fx, None, DriverMode::FreeAir, gap, rel);
    let used = planner_target(&fx, setup, DriverMode::Following, gap, rel);
    assert!(f1_only < hold, "F-1 {f1_only} must bind below hold {hold}");
    assert_eq!(used.to_bits(), f1_only.to_bits());
}

/// Amendment 5 item 2: the Setup rule applies in every Decision mode, and its `v_lead` and
/// gap come from the Setup opponent (`set_setup_lead`) when given, not from the perceived
/// gap; F-1 also caps against the opponent.
#[test]
fn the_setup_rule_applies_in_every_mode_with_the_opponent_gap() {
    let fx = Fx::new();
    let v = 40.0;
    let g_setup = MIN_GAP_M + SETUP_GAP_TIME_S * v; // 18 m
    let setup = Some(SETUP_GAP_TIME_S);
    // The mode does not matter for the Setup target (FreeAir, Following).
    for (gap, rel) in [(g_setup + 2.0, 0.0), (g_setup - 3.0, -2.0)] {
        let hold = ((v + rel) + 0.6 * (gap - g_setup)).max(0.0);
        let following = planner_target(&fx, setup, DriverMode::Following, gap, rel);
        let free = planner_target(&fx, setup, DriverMode::FreeAir, gap, rel);
        assert_eq!(free.to_bits(), following.to_bits(), "gap {gap} rel {rel}");
        assert_eq!(free.to_bits(), hold.to_bits(), "gap {gap} rel {rel}");
    }
    // With a Setup opponent the hold uses its gap and speed; the perceived gap (far, a
    // different car) does not bind it. FreeAir has no Following term of its own.
    let run = |mode: DriverMode, perceived: Option<PerceivedGap>, lead: Option<PerceivedGap>| {
        let mut planner = Planner::new();
        planner.set_setup_hold(setup);
        planner.set_setup_lead(lead);
        let p = PerceivedSelf {
            s: STRAIGHT_S,
            t: fx.trajectory.t_at(STRAIGHT_S),
            speed: v,
            ..PerceivedSelf::zeroed()
        };
        planner
            .update(
                &crate::decision::DriverIntent {
                    mode,
                    target_gap: 0.6,
                    engagement: 1.0,
                    risk_budget: 0.5,
                    w_reference: 1.0,
                    w_defensive: 0.0,
                    w_overtake: 0.0,
                    avoidance: None,
                },
                &p,
                &fx.trajectory,
                &fx.corridor,
                &fx.speed_profile,
                &fx.track,
                &fx.envelope,
                &fx.model,
                CONFIDENCE,
                perceived,
                0.0,
                sim_vehicle::AeroWake::NEUTRAL,
            )
            .v_target
    };
    let opp = PerceivedGap {
        gap_s: g_setup + 2.0,
        relative_speed: -3.0,
    };
    let hold = (v - 3.0) + 0.6 * 2.0;
    for mode in [DriverMode::FreeAir, DriverMode::Following] {
        // No perceived gap at all: the opponent alone gives the hold.
        assert_eq!(run(mode, None, Some(opp)).to_bits(), hold.to_bits());
        // A far perceived gap (another car) is overridden by the opponent.
        let far = PerceivedGap {
            gap_s: 90.0,
            relative_speed: 10.0,
        };
        assert_eq!(run(mode, Some(far), Some(opp)).to_bits(), hold.to_bits());
    }
}

/// Outside Setup (`None`) Following is bitwise the normal law, whatever the time-gap
/// target; the Setup mode changes only the Setup result.
#[test]
fn following_outside_setup_is_bitwise_unchanged() {
    let fx = Fx::new();
    let v = 40.0;
    for (gap, rel) in [
        (10.0, 0.0),
        (24.0, 0.0),
        (30.0, 2.0),
        (60.0, -5.0),
        (150.0, 0.0),
    ] {
        let used = planner_target(&fx, None, DriverMode::Following, gap, rel);
        // The reference law, written out (the pre-Amendment-4 Following term).
        let v_lead = (v + rel).max(0.0);
        let raw = (v_lead + 0.6 * (gap - (MIN_GAP_M + 0.6 * v))).max(0.0);
        let follow = if gap > MIN_GAP_M {
            raw.max(v_lead)
        } else {
            raw
        };
        let base = planner_target(&fx, None, DriverMode::FreeAir, gap, rel);
        assert_eq!(
            used.to_bits(),
            base.min(follow).to_bits(),
            "gap {gap} rel {rel}"
        );
    }
}

/// `Planner::target_speeds` (Amendment 2): `v_target_used` is the returned target and
/// `v_target_free` the target without the Following gap term.
#[test]
fn the_planner_reports_the_free_and_the_used_target() {
    let fx = Fx::new();
    let v = 40.0;
    let run = |mode: DriverMode, gap_m: f64, cap: Option<f64>| -> (Planner, f64) {
        let mut planner = Planner::new();
        planner.set_setup_hold(cap);
        let perceived = PerceivedSelf {
            s: STRAIGHT_S,
            t: fx.trajectory.t_at(STRAIGHT_S),
            speed: v,
            ..PerceivedSelf::zeroed()
        };
        let plan = planner.update(
            &crate::decision::DriverIntent {
                mode,
                target_gap: 0.6,
                engagement: 1.0,
                risk_budget: 0.5,
                w_reference: 1.0,
                w_defensive: 0.0,
                w_overtake: 0.0,
                avoidance: None,
            },
            &perceived,
            &fx.trajectory,
            &fx.corridor,
            &fx.speed_profile,
            &fx.track,
            &fx.envelope,
            &fx.model,
            CONFIDENCE,
            Some(PerceivedGap {
                gap_s: gap_m,
                relative_speed: 0.0,
            }),
            0.0,
            sim_vehicle::AeroWake::NEUTRAL,
        );
        (planner, plan.v_target)
    };
    assert_eq!(Planner::new().target_speeds(), (0.0, 0.0));
    // The gap (24 m) is inside the normal target (30 m): the Following term binds.
    let (p, used) = run(DriverMode::Following, 24.0, None);
    let (free, reported_used) = p.target_speeds();
    assert_eq!(reported_used.to_bits(), used.to_bits());
    assert!(free > used + 1.0, "free {free} vs used {used}");
    // The free target is what every other term gives: the same car in FreeAir (no
    // Following term at all) targets exactly that.
    let (_, in_free_air) = run(DriverMode::FreeAir, 24.0, None);
    assert_eq!(free.to_bits(), in_free_air.to_bits());
    // The Setup hold changes the used target but not the free one.
    let (pc, used_capped) = run(DriverMode::Following, 24.0, Some(SETUP_GAP_TIME_S));
    assert_eq!(pc.target_speeds().0.to_bits(), free.to_bits());
    assert_eq!(pc.target_speeds().1.to_bits(), used_capped.to_bits());
    assert_ne!(used_capped.to_bits(), used.to_bits());
    // A gap far beyond the target: the Following term does not bind, free == used.
    let (pf, far_used) = run(DriverMode::Following, 150.0, None);
    assert_eq!(pf.target_speeds().0.to_bits(), far_used.to_bits());
    assert_eq!(pf.target_speeds().1.to_bits(), far_used.to_bits());
    // free >= used always.
    for (m, g) in [(DriverMode::Following, 8.0), (DriverMode::FreeAir, 24.0)] {
        let (pp, _) = run(m, g, None);
        let (f, u) = pp.target_speeds();
        assert!(f >= u, "{f} {u}");
    }
}
