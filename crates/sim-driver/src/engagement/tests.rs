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
    /// A lead speed 6 m/s below the mean potential speed of the ego on the long
    /// straight: a positive potential gain at a gap of 20 m.
    slow: f64,
    /// A lead speed above every potential speed of the ego: no potential closing.
    fast: f64,
}

/// The confidence the rig feeds the machine.
const CONFIDENCE: f64 = 0.5;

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
        let st = next_straight(&track, &speed_profile, STRAIGHT_S);
        let mean_potential = potential_closing(
            &track,
            &speed_profile,
            &model,
            CONFIDENCE,
            STRAIGHT_S,
            st.length_m,
            0.0,
        );
        let fast =
            crate::planner::potential_speed(speed_profile.max_v(), &model, CONFIDENCE) + 10.0;
        Fx {
            track,
            corridor,
            trajectory,
            speed_profile,
            envelope,
            half_length: 0.5 * params.dimensions.length,
            half_width: 0.5 * params.dimensions.width,
            model,
            slow: mean_potential - 6.0,
            fast,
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
}

impl Tk {
    fn following(lead_gap: f64, lead_q: f64, lead_v: f64) -> Tk {
        Tk {
            mode: DriverMode::Following,
            suppressed: false,
            ego_s: STRAIGHT_S,
            ego_q: 0.0,
            ego_v: 50.0,
            cars: vec![(1, STRAIGHT_S + lead_gap, lead_q, lead_v)],
            gap: true,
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
            gap_s: track.signed_delta_s(k.ego_s, k.cars[0].1),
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
                confidence: CONFIDENCE,
            },
            &self.planner,
        );
        self.tick += 1;
        out
    }

    fn run(&mut self, k: &Tk, ticks: u64) -> EngagementOutput {
        let mut out = EngagementOutput {
            target: None,
            follow_gap_time_cap: None,
        };
        for _ in 0..ticks {
            out = self.step(k);
        }
        out
    }

    fn phase(&self) -> Option<EngagementPhase> {
        self.machine.belief().map(|b| b.phase)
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

#[test]
fn setup_leaves_on_non_positive_gain_only_after_its_dwell() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    let good = Tk::following(20.0, 0.0, fx.slow);
    rig.run(&good, FOLLOW_MIN_TICKS + ASSESS_MIN_DWELL_TICKS + 2);
    assert_eq!(rig.phase(), Some(EngagementPhase::Setup));
    let setup_at = rig.machine.belief().unwrap().phase_entered_at;
    // The lead pulls away: the gain is non-positive from now on.
    let bad = Tk::following(20.0, 0.0, fx.fast);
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
    rig.step(&good);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
}

#[test]
fn losing_following_or_the_lead_drops_the_belief_immediately() {
    let fx = Fx::new();
    let k = Tk::following(20.0, 0.0, fx.slow);
    // Mode is no longer Following.
    let mut rig = Rig::new(&fx);
    rig.run(&k, FOLLOW_MIN_TICKS + 5);
    assert!(rig.machine.belief().is_some());
    let free = Tk {
        mode: DriverMode::FreeAir,
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    assert_eq!(rig.step(&free).target, None);
    assert_eq!(rig.machine.belief(), None);
    assert_eq!(rig.machine.status().counters.beliefs_dropped, 1);
    // The perceived gap is gone.
    let mut rig = Rig::new(&fx);
    rig.run(&k, FOLLOW_MIN_TICKS + 5);
    let no_gap = Tk {
        gap: false,
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    rig.step(&no_gap);
    assert_eq!(rig.machine.belief(), None);
    // The lead leaves the lane (3.0 m away): no lead in the snapshot.
    let mut rig = Rig::new(&fx);
    rig.run(&k, FOLLOW_MIN_TICKS + 5);
    let gone = Tk::following(20.0, 3.0, fx.slow);
    rig.step(&gone);
    assert_eq!(rig.machine.belief(), None);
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
fn a_near_braking_point_blocks_setup() {
    let fx = Fx::new();
    let st = next_straight(&fx.track, &fx.speed_profile, STRAIGHT_S);
    // 40 m before the braking point: less than L_out + d_setup.
    let s = STRAIGHT_S + st.length_m - 40.0;
    let mut rig = Rig::new(&fx);
    let mut k = Tk::following(20.0, 0.0, fx.slow);
    k.ego_s = s;
    k.cars = vec![(1, s + 20.0, 0.0, fx.slow)];
    rig.run(&k, FOLLOW_MIN_TICKS + ASSESS_MIN_DWELL_TICKS + 20);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    let c = rig.machine.status().counters;
    assert_eq!(c.setup_entries, 0);
    // Either the gain is non-positive on the short remainder or the braking point
    // is too near; with 40 m left the gain cannot be positive.
    assert!(rig.machine.status().estimate.unwrap().straight_m <= 40.0);
}

#[test]
fn braking_point_wait_is_counted_when_gain_is_positive_but_the_point_is_near() {
    let fx = Fx::new();
    // A huge closing speed makes the gain positive even on a short remainder.
    let st = next_straight(&fx.track, &fx.speed_profile, STRAIGHT_S);
    let s = STRAIGHT_S + st.length_m - 60.0;
    let mut rig = Rig::new(&fx);
    let mut k = Tk::following(10.0, 0.0, 10.0);
    k.ego_s = s;
    k.cars = vec![(1, s + 10.0, 0.0, 10.0)];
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

// ------------------------------------------------- Amendment 1: potential pace

/// Independent reference of the potential closing: the same sampling written out.
fn reference_closing(fx: &Fx, model: &DriverModel, s0: f64, length: f64, v_lead: f64) -> f64 {
    let n = (length / STRAIGHT_STEP_M).round() as usize;
    let at = |s: f64| {
        let v = fx.speed_profile.v_at(fx.track.wrap_s(s));
        (v.min(v * crate::planner::corner_margin(model))
            .min(v * crate::planner::pace_scale(model, CONFIDENCE))
            - v_lead)
            .max(0.0)
    };
    let mut sum = 0.0;
    for k in 0..n {
        let d = k as f64 * STRAIGHT_STEP_M;
        sum += 0.5 * (at(s0 + d) + at(s0 + d + STRAIGHT_STEP_M));
    }
    sum / n as f64
}

fn closing_of(fx: &Fx, model: &DriverModel, length: f64, v_lead: f64) -> f64 {
    potential_closing(
        &fx.track,
        &fx.speed_profile,
        model,
        CONFIDENCE,
        STRAIGHT_S,
        length,
        v_lead,
    )
}

#[test]
fn potential_closing_is_the_straight_mean_of_the_floored_speed_difference() {
    let fx = Fx::new();
    let st = next_straight(&fx.track, &fx.speed_profile, STRAIGHT_S);
    for v_lead in [0.0, 30.0, fx.slow, 60.0, fx.fast] {
        let c = closing_of(&fx, &fx.model, st.length_m, v_lead);
        let r = reference_closing(&fx, &fx.model, STRAIGHT_S, st.length_m, v_lead);
        assert!((c - r).abs() < 1e-12, "v_lead {v_lead}: {c} vs {r}");
    }
    // A lead faster than every potential speed: no closing, never negative.
    assert_eq!(closing_of(&fx, &fx.model, st.length_m, fx.fast), 0.0);
    // Monotone in the lead speed.
    let c0 = closing_of(&fx, &fx.model, st.length_m, fx.slow);
    let c3 = closing_of(&fx, &fx.model, st.length_m, fx.slow + 3.0);
    let c6 = closing_of(&fx, &fx.model, st.length_m, fx.slow + 6.0);
    assert!(c0 > c3 && c3 > c6 && c6 > 0.0, "{c0} {c3} {c6}");
    // The floor matters: with a lead inside the speed range of the straight, the floored
    // mean exceeds the plain mean difference (the part where the lead is faster counts
    // as zero, not as negative).
    let plain = closing_of(&fx, &fx.model, st.length_m, 0.0) - (fx.slow + 6.0);
    let floored = closing_of(&fx, &fx.model, st.length_m, fx.slow + 6.0);
    assert!(floored > plain + 1e-9, "{floored} vs {plain}");
    // No straight: nothing to close over.
    assert_eq!(closing_of(&fx, &fx.model, 0.0, 10.0), 0.0);
}

#[test]
fn potential_closing_expresses_the_pace_difference_of_the_two_cars() {
    let fx = Fx::new();
    let st = next_straight(&fx.track, &fx.speed_profile, STRAIGHT_S);
    let pace0 = DriverModel {
        pace: 0.0,
        ..fx.model
    };
    let pace1 = DriverModel {
        pace: 1.0,
        ..fx.model
    };
    // The lead drives at the mean potential speed of a pace-0 car on the straight. A
    // pace-1 ego has a larger potential closing than a pace-0 one.
    let v_lead = closing_of(&fx, &pace0, st.length_m, 0.0);
    let c0 = closing_of(&fx, &pace0, st.length_m, v_lead);
    let c1 = closing_of(&fx, &pace1, st.length_m, v_lead);
    assert!(c1 > c0, "{c1} vs {c0}");
    assert!(c1 > 0.0);
}

#[test]
fn assess_closing_is_potential_not_the_measured_closing_speed() {
    let fx = Fx::new();
    // Same lead speed, three different own speeds, hence three different measured
    // closing speeds: the estimate's closing is the same.
    let mut seen = Vec::new();
    for ego_v in [fx.slow, fx.slow + 8.0, fx.slow - 8.0] {
        let mut rig = Rig::new(&fx);
        let mut k = Tk::following(20.0, 0.0, fx.slow);
        k.ego_v = ego_v;
        rig.run(&k, FOLLOW_MIN_TICKS + 2);
        seen.push(rig.machine.status().estimate.expect("estimate").closing);
    }
    assert!(seen[0] > 0.0, "{seen:?}");
    assert_eq!(seen[0], seen[1]);
    assert_eq!(seen[0], seen[2]);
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

// ------------------------------------------------------ Amendment 1: close-up

#[test]
fn setup_on_the_straight_requests_the_closeup_gap_cap_and_releases_it_at_the_braking_point() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    let k = Tk::following(20.0, 0.0, fx.slow);
    // Assess: no cap.
    let out = rig.run(&k, FOLLOW_MIN_TICKS + 2);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    assert_eq!(out.follow_gap_time_cap, None);
    // Setup on the straight: the cap is the Setup gap time, every tick.
    let out = rig.run(&k, ASSESS_MIN_DWELL_TICKS + 1);
    assert_eq!(rig.phase(), Some(EngagementPhase::Setup));
    assert_eq!(out.follow_gap_time_cap, Some(SETUP_GAP_TIME_S));
    assert_eq!(SETUP_GAP_TIME_S, 0.30);
    for _ in 0..10 {
        assert_eq!(rig.step(&k).follow_gap_time_cap, Some(SETUP_GAP_TIME_S));
    }
    let closeup = rig.machine.status().counters.closeup_ticks;
    assert!(closeup >= 11, "{closeup}");
    // At the braking point the straight has length zero: the normal target is restored
    // even though the phase is still Setup (its dwell has not elapsed).
    let st = next_straight(&fx.track, &fx.speed_profile, STRAIGHT_S);
    let s_brake = STRAIGHT_S + st.length_m + 2.0 * STRAIGHT_STEP_M;
    // (The lead stays 6 m ahead: the racing line swings laterally in the braking zone.)
    let mut braking = Tk::following(6.0, 0.0, fx.slow);
    braking.ego_s = s_brake;
    braking.cars = vec![(1, s_brake + 6.0, 0.0, fx.slow)];
    let out = rig.step(&braking);
    assert_eq!(rig.phase(), Some(EngagementPhase::Setup));
    assert_eq!(rig.machine.status().estimate.unwrap().straight_m, 0.0);
    assert_eq!(out.follow_gap_time_cap, None);
    assert_eq!(rig.machine.status().counters.closeup_ticks, closeup);
}

#[test]
fn the_closeup_cap_is_never_requested_outside_setup() {
    let fx = Fx::new();
    // Assess only (a faster lead): never a cap.
    let mut rig = Rig::new(&fx);
    let fast = Tk::following(20.0, 0.0, fx.fast);
    for _ in 0..300 {
        assert_eq!(rig.step(&fast).follow_gap_time_cap, None);
    }
    assert_eq!(rig.machine.status().counters.closeup_ticks, 0);
    // Setup, then suppressed by a higher-priority owner: the cap is released at once.
    let mut rig = Rig::new(&fx);
    let slow = Tk::following(20.0, 0.0, fx.slow);
    let out = rig.run(&slow, FOLLOW_MIN_TICKS + ASSESS_MIN_DWELL_TICKS + 2);
    assert_eq!(out.follow_gap_time_cap, Some(SETUP_GAP_TIME_S));
    let supp = Tk {
        suppressed: true,
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    assert_eq!(rig.step(&supp).follow_gap_time_cap, None);
    // Losing Following drops the belief and the cap.
    let mut rig = Rig::new(&fx);
    rig.run(&slow, FOLLOW_MIN_TICKS + ASSESS_MIN_DWELL_TICKS + 2);
    let free = Tk {
        mode: DriverMode::FreeAir,
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    assert_eq!(rig.step(&free).follow_gap_time_cap, None);
}

/// The Planner's Following target gap under the cap: a car whose gap is below its normal
/// target but above the Setup gap holds the lead's speed without the cap and closes up
/// (a higher target speed) with it. Only the target gap changes.
#[test]
fn the_planner_follows_at_min_of_the_normal_and_the_setup_gap() {
    let fx = Fx::new();
    let v = 40.0;
    // Normal target gap time 0.6 s (desired 30 m); Setup 0.30 s (desired 18 m); the gap
    // is 24 m, between the two. The lead has the ego's speed.
    let target = |cap: Option<f64>, time_gap: f64| -> f64 {
        let mut planner = Planner::new();
        planner.set_follow_gap_time_cap(cap);
        let perceived = PerceivedSelf {
            s: STRAIGHT_S,
            t: fx.trajectory.t_at(STRAIGHT_S),
            speed: v,
            ..PerceivedSelf::zeroed()
        };
        let plan = planner.update(
            &crate::decision::DriverIntent {
                mode: DriverMode::Following,
                target_gap: time_gap,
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
                gap_s: 24.0,
                relative_speed: 0.0,
            }),
            0.0,
            sim_vehicle::AeroWake::NEUTRAL,
        );
        plan.v_target
    };
    let normal = target(None, 0.6);
    let capped = target(Some(SETUP_GAP_TIME_S), 0.6);
    // Without the cap the gap is inside the normal target: hold the lead's speed.
    assert!((normal - v).abs() < 1e-9, "{normal}");
    // With it the gap is outside the Setup target: a higher target speed (closing up).
    assert!(capped > normal + 1.0, "{capped} vs {normal}");
    // The cap only lowers the time gap: a cap above the normal target changes nothing,
    // bitwise, and neither does a cap equal to it.
    assert_eq!(target(Some(1.0), 0.6).to_bits(), normal.to_bits());
    assert_eq!(target(Some(0.6), 0.6).to_bits(), normal.to_bits());
    assert_eq!(
        target(Some(SETUP_GAP_TIME_S), 0.2).to_bits(),
        target(None, 0.2).to_bits()
    );
}
