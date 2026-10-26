//! Unit tests of the engagement machine (Assess, Pressure and its Setup sub-state,
//! held-up evidence, gain telemetry, gating) and of the Pressure longitudinal rule.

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
    /// (`v_target_free - v_target_following`): the Following term binds.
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
    /// Held-up deficit the ego's Planner reports: `v_target_free - v_target_following` [m/s].
    held_up: f64,
    /// Overrides the perceived gap (the snapshot positions stay): a perception-only change
    /// of the gap the gain uses, so a car can be moved out of reach without leaving the lane.
    perceived_gap: Option<f64>,
    /// The opponent's confirmed laps are below the ego's (Amendment 7).
    lapped: bool,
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
            lapped: false,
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
                held_up_speeds: (FREE_V_TARGET, FREE_V_TARGET - k.held_up),
                opponent_laps_down: &|_| k.lapped,
                scenario_offset: 0.0,
            },
            &mut self.planner,
        );
        self.tick += 1;
        out
    }

    fn run(&mut self, k: &Tk, ticks: u64) -> EngagementOutput {
        let mut out = EngagementOutput::NONE;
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
    // Inside the straight itself the target is the next one, not this one.
    let inside = fx.track.wrap_s(t.start_s + 2.0 * STRAIGHT_STEP_M);
    let n = target_straight(&fx.track, &fx.speed_profile, inside).expect("a target");
    assert_ne!(n.start_s, t.start_s);
}

// ------------------------------------------------- Amendment 6: Pressure (phase logic)

/// Ticks of the rig that fill the 5 s window of the same lead and enter Pressure on the tick
/// of the 300th sample (the belief exists since tick 60 and has dwelled long enough).
const PRESSURE_AT: u64 = CLOSING_WINDOW_TICKS as u64;

/// Runs the held-up lead (a slow lead 20 m ahead, on the ego's line) until Pressure is
/// entered and the Setup sub-state has been reached (the ego is on the long straight).
fn rig_in_pressure(fx: &Fx) -> Rig<'_> {
    let mut rig = Rig::new(fx);
    rig.run(&Tk::following(20.0, 0.0, fx.slow), PRESSURE_AT + 2);
    assert!(rig.phase().is_some_and(EngagementPhase::in_pressure));
    rig
}

#[test]
fn phase_in_pressure_covers_pressure_and_its_setup_substate_only() {
    assert!(EngagementPhase::Pressure.in_pressure());
    assert!(EngagementPhase::Setup.in_pressure());
    for p in [
        EngagementPhase::Assess,
        EngagementPhase::Commit,
        EngagementPhase::Alongside,
        EngagementPhase::Resolve,
        EngagementPhase::Aborted,
    ] {
        assert!(!p.in_pressure());
    }
}

#[test]
fn the_close_up_gap_follows_the_contract() {
    // T_close = 0.20 s + 0.20 s (1 - aggression); g_close = MIN_GAP_M + T_close v.
    assert_eq!(close_gap_time(1.0), 0.20);
    assert!((close_gap_time(0.5) - 0.30).abs() < 1e-12);
    assert_eq!(close_gap_time(0.0), 0.40);
    assert_eq!(close_gap(40.0, 1.0), MIN_GAP_M + 0.20 * 40.0);
    assert_eq!(close_gap(40.0, 0.0), MIN_GAP_M + 0.40 * 40.0);
    assert_eq!(close_gap(-3.0, 0.5), MIN_GAP_M);
    // The aggression is clamped to its range.
    assert_eq!(close_gap_time(2.0), close_gap_time(1.0));
    assert_eq!(close_gap_time(-1.0), close_gap_time(0.0));
    // Monotone: a more aggressive driver closes up more.
    assert!(close_gap(40.0, 1.0) < close_gap(40.0, 0.5));
    assert!(close_gap(40.0, 0.5) < close_gap(40.0, 0.0));
}

#[test]
fn pressure_is_entered_on_held_up_evidence_alone() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    let k = Tk::following(20.0, 0.0, fx.slow);
    for n in 0..PRESSURE_AT - 1 {
        let out = rig.step(&k);
        assert_eq!(out.pressure_hold, None, "tick {n}");
        assert!(!rig.phase().is_some_and(EngagementPhase::in_pressure));
    }
    // The 300th sample: the window holds 5 s of the same lead, all of it held up.
    let out = rig.step(&k);
    assert_eq!(rig.phase(), Some(EngagementPhase::Pressure));
    assert_eq!(
        out.pressure_hold,
        Some(close_gap_time(rig.model.aggression))
    );
    let b = rig.machine.belief().unwrap();
    assert_eq!(b.phase_entered_at, PRESSURE_AT - 1);
    let st = rig.machine.status();
    assert_eq!(st.counters.pressure_entries, 1);
    assert_eq!(st.held_up_fraction, Some(1.0));
}

#[test]
fn pressure_entry_ignores_the_predicted_gain() {
    let fx = Fx::new();
    // The lead is perceived 120 m ahead (far beyond a closable distance) yet the ego is held
    // up on every tick: the gain is hugely negative, and Pressure is entered all the same.
    let mut rig = Rig::new(&fx);
    let far = Tk {
        perceived_gap: Some(100.0),
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    rig.run(&far, PRESSURE_AT);
    assert!(rig.machine.status().estimate.unwrap().gain < 0.0);
    assert_eq!(rig.phase(), Some(EngagementPhase::Pressure));
    // And the converse: a slow lead close ahead but no held-up evidence never enters it.
    let mut rig = Rig::new(&fx);
    let not_held = Tk {
        held_up: 0.0,
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    rig.run(&not_held, 2 * PRESSURE_AT);
    assert_eq!(rig.machine.status().estimate.unwrap().closing, 0.0);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    assert_eq!(rig.machine.status().counters.pressure_entries, 0);
}

#[test]
fn pressure_needs_at_least_half_of_the_last_five_seconds_held_up() {
    let fx = Fx::new();
    let n = CLOSING_WINDOW_TICKS as u64;
    for (held_ticks, enters) in [(149, false), (150, true), (151, true), (0, false)] {
        let mut rig = Rig::new(&fx);
        let held = Tk::following(20.0, 0.0, fx.slow);
        let free = Tk {
            held_up: 0.0,
            ..held.clone()
        };
        rig.run(&held, held_ticks);
        rig.run(&free, n - held_ticks);
        assert_eq!(
            rig.phase().is_some_and(EngagementPhase::in_pressure),
            enters,
            "{held_ticks} of {n} ticks held up"
        );
        assert_eq!(
            rig.machine.status().held_up_fraction,
            Some(held_ticks as f64 / n as f64)
        );
    }
    // The 50% is of the *last* 5 s: 149 held-up ticks at the end of an older free stretch do
    // not count.
    let mut rig = Rig::new(&fx);
    let held = Tk::following(20.0, 0.0, fx.slow);
    let free = Tk {
        held_up: 0.0,
        ..held.clone()
    };
    rig.run(&free, 500);
    rig.run(&held, 149);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    rig.run(&held, 1);
    assert!(rig.phase().is_some_and(EngagementPhase::in_pressure));
}

#[test]
fn the_held_up_evidence_must_come_from_the_same_lead() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    rig.run(&Tk::following(20.0, 0.0, fx.slow), 250);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    // A different car becomes the Following lead: the evidence restarts.
    let mut other = Tk::following(20.0, 0.0, fx.slow);
    other.cars = vec![
        (2, STRAIGHT_S + 15.0, 0.0, fx.slow),
        (1, STRAIGHT_S + 20.0, 0.0, fx.slow),
    ];
    rig.run(&other, PRESSURE_AT - 1);
    assert!(!rig.phase().is_some_and(EngagementPhase::in_pressure));
    assert_eq!(rig.machine.status().held_up_fraction, None);
    rig.step(&other);
    assert!(rig.phase().is_some_and(EngagementPhase::in_pressure));
    assert_eq!(rig.machine.belief().unwrap().opponent, 2);
}

#[test]
fn assess_without_following_can_enter_pressure() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    rig.run(&Tk::following(20.0, 0.0, fx.slow), 250);
    // The Following mode is lost, the opponent stays in the snapshot; the evidence goes on.
    let near = Tk {
        mode: DriverMode::FreeAir,
        gap: false,
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    let out = rig.run(&near, 60);
    assert!(rig.phase().is_some_and(EngagementPhase::in_pressure));
    assert_eq!(
        out.pressure_hold,
        Some(close_gap_time(rig.model.aggression))
    );
    assert!((out.pressure_lead.unwrap().gap_s - 20.0).abs() < 1e-9);
}

#[test]
fn pressure_requests_the_close_up_rule_in_every_section_until_it_is_left() {
    let fx = Fx::new();
    let mut rig = rig_in_pressure(&fx);
    let t_close = close_gap_time(fx.model.aggression);
    // On the straight, the braking zone and the corner after it, up to the next straight:
    // the hold is requested on every tick, with the gap of the opponent.
    let (mut straight, mut corner) = (0, 0);
    let end = fx.track.wrap_s(
        STRAIGHT_S
            + target_straight(&fx.track, &fx.speed_profile, STRAIGHT_S)
                .unwrap()
                .to_start_m,
    );
    rig.drive(STRAIGHT_S, end + 40.0, 6.0, None, fx.slow, |r, s, out| {
        assert!(r.phase().is_some_and(EngagementPhase::in_pressure), "s={s}");
        assert_eq!(out.pressure_hold, Some(t_close), "s={s}");
        assert!(
            (out.pressure_lead.unwrap().gap_s - 6.0).abs() < 1e-9,
            "s={s}"
        );
        let v = |x: f64| fx.speed_profile.v_at(fx.track.wrap_s(x));
        if v(s + STRAIGHT_STEP_M) < v(s) - BRAKE_DROP_EPS_MPS {
            corner += 1;
        } else {
            straight += 1;
        }
        true
    });
    assert!(corner > 10 && straight > 100, "{corner} {straight}");
    let c = rig.machine.status().counters;
    assert_eq!(c.pressure_entries, 1);
    assert_eq!(c.beliefs_dropped, 0);
    assert!(c.pressure_ticks as usize > corner + straight);
}

#[test]
fn pressure_leaves_after_the_held_up_evidence_stays_below_twenty_percent_for_ten_seconds() {
    assert_eq!(PRESSURE_CALM_TICKS, 600);
    assert_eq!(PRESSURE_ENTER_FRACTION, 0.5);
    assert_eq!(PRESSURE_EXIT_FRACTION, 0.20);
    let fx = Fx::new();
    let mut rig = rig_in_pressure(&fx);
    // The window is all held-up. After `n` free ticks 300 - n samples still bind: the
    // fraction is below 20% from n = 241 (59/300 < 0.2; 60/300 is not below), and the calm
    // time of 600 ticks then runs out at n = 840.
    let free = Tk {
        held_up: 0.0,
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    // The two steps of `rig_in_pressure` beyond the 300th sample were held up as well; they
    // are part of the window: after them 302 samples were pushed, the last 300 are held up.
    let calm_from = 241;
    for n in 1..840u64 {
        let out = rig.step(&free);
        let st = rig.machine.status();
        assert!(
            rig.phase().is_some_and(EngagementPhase::in_pressure),
            "left early at {n}"
        );
        assert!(out.pressure_hold.is_some());
        let expect_calm = n.saturating_sub(calm_from - 1);
        assert_eq!(st.calm_ticks, expect_calm, "n={n}");
    }
    let out = rig.step(&free);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    assert_eq!(out.pressure_hold, None);
    assert_eq!(out.pressure_lead, None);
    assert_eq!(out.target, None);
    let c = rig.machine.status().counters;
    assert_eq!(c.pressure_exits_released, 1);
    assert_eq!(c.beliefs_dropped, 0, "the belief (Assess) is kept");
    assert_eq!(rig.machine.status().calm_ticks, 0);
    // And it stays in Assess without evidence.
    rig.run(&free, 400);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
}

#[test]
fn a_burst_of_held_up_ticks_restarts_the_calm_time() {
    let fx = Fx::new();
    let mut rig = rig_in_pressure(&fx);
    let free = Tk {
        held_up: 0.0,
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    let held = Tk::following(20.0, 0.0, fx.slow);
    // The fraction is below 20% from the 241st free tick; 500 calm ticks after it:
    rig.run(&free, 240 + 500);
    assert_eq!(rig.machine.status().calm_ticks, 500);
    // 60 held-up ticks bring the fraction back to 20% (the window then holds 60 of them):
    // not below 20%, so the count restarts.
    rig.run(&held, 60);
    assert_eq!(rig.machine.status().held_up_fraction, Some(0.2));
    assert_eq!(rig.machine.status().calm_ticks, 0);
    assert!(rig.phase().is_some_and(EngagementPhase::in_pressure));
    // The 60 held-up samples leave the window after 240 more free ticks; the calm time
    // then needs the full 600 ticks again.
    rig.run(&free, 240);
    assert_eq!(rig.machine.status().calm_ticks, 0);
    rig.run(&free, 599);
    assert_eq!(rig.machine.status().calm_ticks, 599);
    assert!(rig.phase().is_some_and(EngagementPhase::in_pressure));
    rig.run(&free, 1);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
}

#[test]
fn pressure_ends_when_the_opponent_is_beyond_120_m_behind_or_gone() {
    let fx = Fx::new();
    for case in 0..4 {
        let mut rig = rig_in_pressure(&fx);
        let mut k = Tk::following(20.0, 0.0, fx.slow);
        k.mode = DriverMode::FreeAir;
        k.gap = false;
        match case {
            0 => k.cars[0].1 = STRAIGHT_S + FOLLOW_SEARCH_MAX_M + 1.0,
            1 => k.cars[0].1 = STRAIGHT_S + FOLLOW_SEARCH_MAX_M,
            2 => k.cars[0].1 = STRAIGHT_S - 5.0,
            _ => k.cars[0].0 = 7,
        }
        let out = rig.step(&k);
        if case == 1 {
            // Exactly 120 m is still tracked.
            assert!(rig.phase().is_some_and(EngagementPhase::in_pressure));
            assert!(out.pressure_hold.is_some());
            continue;
        }
        assert_eq!(out.pressure_hold, None, "case {case}");
        assert_eq!(out.pressure_lead, None, "case {case}");
        assert_eq!(out.target, None, "case {case}");
        assert_eq!(rig.machine.belief(), None, "case {case}");
        assert_eq!(
            rig.machine.status().counters.beliefs_dropped,
            1,
            "case {case}"
        );
    }
}

/// Amendment 5 item 1 in Pressure: it keeps its opponent through a loss of the Following
/// mode, of the perceived gap, of the lane and a cut-in, in the corner too, and keeps the
/// longitudinal rule with the gap and speed of the latched opponent from the snapshot.
#[test]
fn pressure_survives_the_loss_of_the_following_mode_and_tracks_the_opponent() {
    let fx = Fx::new();
    for case in 0..4 {
        let mut rig = rig_in_pressure(&fx);
        let dropped = rig.machine.status().counters.beliefs_dropped;
        let mut k = Tk::following(20.0, 0.0, fx.slow);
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
            _ => k.cars.insert(0, (2, STRAIGHT_S + 4.0, 0.0, fx.slow)),
        }
        for _ in 0..30 {
            let out = rig.step(&k);
            assert!(
                rig.phase().is_some_and(EngagementPhase::in_pressure),
                "case {case}"
            );
            assert!(out.pressure_hold.is_some(), "case {case}");
            // The latched opponent (car 1), not the cut-in car: 20 m ahead, `slow`.
            let lead = out.pressure_lead.expect("the opponent gap");
            assert!((lead.gap_s - 20.0).abs() < 1e-9, "case {case}: {lead:?}");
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

#[test]
fn suppression_ends_pressure_and_setup_and_releases_the_requests() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    // A line move is in progress (lead 2.0 m to the left).
    rig.run(&Tk::following(20.0, 2.0, fx.slow), PRESSURE_AT + 2);
    assert_eq!(rig.phase(), Some(EngagementPhase::Setup));
    assert!(rig.machine.status().requested_offset.is_some());
    let supp = Tk {
        suppressed: true,
        ..Tk::following(20.0, 2.0, fx.slow)
    };
    let out = rig.step(&supp);
    assert_eq!(out.target, None);
    assert_eq!(out.pressure_hold, None);
    assert_eq!(out.pressure_lead, None);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    assert_eq!(rig.machine.status().requested_offset, None);
    assert_eq!(rig.machine.status().counters.suppressed_ticks, 1);
    // While suppressed it never re-enters Pressure.
    for _ in 0..100 {
        let o = rig.step(&supp);
        assert_eq!((o.target, o.pressure_hold), (None, None));
        assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    }
    // After a single suppressed tick the evidence is still there: Pressure returns after the
    // Assess dwell (0.5 s) counted from the suppression, not before.
    let mut rig = Rig::new(&fx);
    let k = Tk::following(20.0, 2.0, fx.slow);
    rig.run(&k, PRESSURE_AT + 2);
    let suppressed_at = rig.tick;
    rig.step(&supp);
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
    while rig.tick < suppressed_at + ASSESS_MIN_DWELL_TICKS {
        rig.step(&k);
        assert!(!rig.phase().is_some_and(EngagementPhase::in_pressure));
    }
    rig.step(&k);
    assert!(rig.phase().is_some_and(EngagementPhase::in_pressure));
}

// ------------------------------------------------------------- Setup sub-state

#[test]
fn setup_is_a_substate_of_pressure_on_a_straight_with_room() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    let k = Tk::following(20.0, 0.0, fx.slow);
    rig.run(&k, PRESSURE_AT);
    // Pressure is entered first; the next tick on the straight enters Setup (aligned with the
    // lead: no lateral target).
    assert_eq!(rig.phase(), Some(EngagementPhase::Pressure));
    let out = rig.step(&k);
    assert_eq!(rig.phase(), Some(EngagementPhase::Setup));
    assert_eq!(out.target, None);
    assert!(out.pressure_hold.is_some(), "Pressure's rule stays on");
    let c = rig.machine.status().counters;
    assert_eq!((c.pressure_entries, c.setup_entries), (1, 1));
    assert_eq!(c.lateral_requests, 0);
}

#[test]
fn setup_requests_a_checked_target_toward_the_leads_line() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    // The lead runs 2.0 m to the left of the reference line; the ego is on it. Both are
    // within the 2.5 m lane width, so the lead is followed.
    let k = Tk::following(20.0, 2.0, fx.slow);
    let out = rig.run(&k, PRESSURE_AT + 2);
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
fn setup_ends_at_the_braking_point_and_pressure_goes_on_through_the_corner() {
    let fx = Fx::new();
    let mut rig = rig_in_pressure(&fx);
    assert_eq!(rig.phase(), Some(EngagementPhase::Setup));
    let end = fx
        .track
        .wrap_s(STRAIGHT_S + next_straight(&fx.track, &fx.speed_profile, STRAIGHT_S).length_m);
    let mut left_at = None;
    rig.drive(STRAIGHT_S, end + 30.0, 6.0, None, fx.slow, |r, s, out| {
        assert!(out.pressure_hold.is_some(), "s={s}");
        match r.phase() {
            Some(EngagementPhase::Setup) => {
                assert!(left_at.is_none(), "Setup again after the braking point");
                // The 5 m scan grid starts at the ego's station: allow one step either way.
                assert!(
                    s < end + STRAIGHT_STEP_M + 1.0,
                    "Setup beyond the braking point at {s}"
                );
            }
            Some(EngagementPhase::Pressure) => {
                left_at.get_or_insert(s);
                assert_eq!(out.target, None);
            }
            other => panic!("unexpected phase {other:?} at {s}"),
        }
        true
    });
    let s_left = left_at.expect("Setup ends when the straight is left");
    assert!(
        s_left > end - STRAIGHT_STEP_M - 1.0 && s_left < end + STRAIGHT_STEP_M + 1.0,
        "left {s_left}, end {end}"
    );
    let c = rig.machine.status().counters;
    assert_eq!(c.setup_entries, 1);
    assert_eq!(c.setup_exits_straight_end, 1);
    assert_eq!(c.beliefs_dropped, 0);
    assert_eq!(rig.machine.status().requested_offset, None);
}

#[test]
fn setup_is_not_started_without_room_for_the_line_move() {
    let fx = Fx::new();
    let st = next_straight(&fx.track, &fx.speed_profile, STRAIGHT_S);
    // 20 m before the braking point: far less than `L_out + d_setup`.
    let s0 = STRAIGHT_S + st.length_m - 20.0;
    let mut rig = Rig::new(&fx);
    let k = Tk::at(s0, 20.0, fx.slow);
    let out = rig.run(&k, PRESSURE_AT + 40);
    assert_eq!(rig.phase(), Some(EngagementPhase::Pressure));
    assert!(out.pressure_hold.is_some());
    let c = rig.machine.status().counters;
    assert_eq!(c.setup_entries, 0);
    assert!(c.braking_point_waits > 0);
    // In the braking zone itself (profile decreasing) nothing is counted and Pressure stays.
    let zone = fx
        .track
        .wrap_s(STRAIGHT_S + st.length_m + 2.0 * STRAIGHT_STEP_M);
    let before = c.braking_point_waits;
    rig.run(&Tk::at(zone, 20.0, fx.slow), 40);
    assert_eq!(rig.phase(), Some(EngagementPhase::Pressure));
    assert_eq!(rig.machine.status().counters.braking_point_waits, before);
    assert_eq!(rig.machine.status().counters.setup_entries, 0);
}

#[test]
fn gate_g_blocks_a_line_outside_the_track() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    // The lead sits near the left limit of the track (still within the 2.5 m lane width of
    // the ego), so the candidate path to its line leaves the limits.
    let mut k = Tk::following(20.0, 0.0, fx.slow);
    let (_, left) = fx.corridor.limit_bounds(STRAIGHT_S + 20.0);
    let q_wide = left - fx.trajectory.t_at(STRAIGHT_S + 20.0) - 0.2;
    k.cars = vec![(1, STRAIGHT_S + 20.0, q_wide, fx.slow)];
    k.ego_q = q_wide - 2.0;
    rig.run(&k, PRESSURE_AT + 30);
    // Pressure does not depend on the line move: it is entered, Setup is not.
    assert_eq!(rig.phase(), Some(EngagementPhase::Pressure));
    let c = rig.machine.status().counters;
    assert_eq!(c.setup_entries, 0);
    assert_eq!(c.lateral_requests, 0);
    assert!(c.gate_g_blocked > 0, "gate G must reject the target: {c:?}");
}

#[test]
fn gate_t_blocks_a_target_that_runs_into_a_third_car() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    // The lead is 20 m ahead on a line 2.0 m to the left. A third car, faster, sits 8 m
    // behind the ego on that line: moving to the lead's line puts the ego in its way. Cars
    // behind the ego are never the lead.
    let mut k = Tk::following(20.0, 2.0, fx.slow);
    k.cars.push((2, STRAIGHT_S - 8.0, 2.0, 55.0));
    rig.run(&k, PRESSURE_AT + 30);
    assert_eq!(rig.phase(), Some(EngagementPhase::Pressure));
    let c = rig.machine.status().counters;
    assert_eq!(c.lateral_requests, 0);
    assert!(c.gate_t_blocked > 0, "gate T must reject the target: {c:?}");
}

#[test]
fn a_moving_path_defers_the_request_without_leaving_pressure() {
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
    rig.run(&k, PRESSURE_AT + 10);
    // The ego's station is fixed in this rig, so the path never completes.
    assert_eq!(rig.phase(), Some(EngagementPhase::Pressure));
    assert!(rig.machine.status().counters.path_busy > 0);
    assert_eq!(rig.machine.status().counters.lateral_requests, 0);
}

#[test]
fn setup_reissues_the_target_only_when_the_leads_line_moves() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx);
    let k = Tk::following(20.0, 1.5, fx.slow);
    rig.run(&k, PRESSURE_AT + 2);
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

#[test]
fn a_car_that_is_never_held_up_never_gets_a_pressure_request() {
    let fx = Fx::new();
    // A faster lead: the Following term never binds.
    let mut rig = Rig::new(&fx);
    let fast = Tk::following(20.0, 0.0, fx.fast);
    for _ in 0..(3 * PRESSURE_AT) {
        let out = rig.step(&fast);
        assert_eq!(
            (out.target, out.pressure_hold, out.pressure_lead),
            (None, None, None)
        );
    }
    let c = rig.machine.status().counters;
    assert_eq!(
        (c.pressure_entries, c.pressure_ticks, c.setup_entries),
        (0, 0, 0)
    );
    assert_eq!(rig.phase(), Some(EngagementPhase::Assess));
}

// -------------------------------------------- held-up window (Amendments 2 and 6)

#[test]
fn held_up_window_counts_the_binding_ticks_of_the_last_five_seconds() {
    let mut w = HeldUpWindow::new();
    assert_eq!(w.bound_count(), 0);
    assert_eq!(w.bound_fraction(), None);
    // Not full: no fraction, but the count runs. Zero deficits do not bind.
    for _ in 0..10 {
        w.push(0.0);
    }
    w.push(1.0e-9);
    assert_eq!(w.bound_count(), 1);
    assert_eq!(w.bound_fraction(), None);
    for _ in 0..(CLOSING_WINDOW_TICKS - 11) {
        w.push(0.0);
    }
    assert_eq!(w.sample_count(), CLOSING_WINDOW_TICKS);
    assert_eq!(w.bound_fraction(), Some(1.0 / 300.0));
    // The binding sample (the 11th) is evicted by the 11th further push.
    for _ in 0..10 {
        w.push(0.0);
    }
    assert_eq!(w.bound_count(), 1);
    w.push(0.0);
    assert_eq!(w.bound_count(), 0);
    assert_eq!(w.bound_fraction(), Some(0.0));
    // 150 of 300 is exactly one half.
    w.clear();
    assert_eq!((w.bound_count(), w.bound_fraction()), (0, None));
    for k in 0..300 {
        w.push(if k < 150 { 2.0 } else { 0.0 });
    }
    assert_eq!(w.bound_fraction(), Some(0.5));
    assert!(w.bound_fraction().unwrap() >= PRESSURE_ENTER_FRACTION);
    w.push(0.0);
    assert!(w.bound_fraction().unwrap() < PRESSURE_ENTER_FRACTION);
    // Below 20%: 59 of 300; 60 of 300 is exactly 20% and is not below it.
    w.clear();
    for k in 0..300 {
        w.push(if k < 60 { 1.0 } else { 0.0 });
    }
    assert_eq!(w.bound_fraction(), Some(0.2));
    assert!(w.bound_fraction().unwrap() >= PRESSURE_EXIT_FRACTION);
    w.push(0.0);
    assert!(w.bound_fraction().unwrap() < PRESSURE_EXIT_FRACTION);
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

/// The Pressure time gap the planner tests set directly [s]. The Planner accepts any value;
/// 0.30 s keeps `g_close` at 18 m for the 40 m/s of these tests.
const T_CLOSE: f64 = 0.30;

/// One `Planner::update` of the fixture straight at ego speed 40 m/s, a normal Following
/// target gap time of 0.6 s, a perceived lead gap `gap_m` and relative speed `rel`.
fn planner_target(fx: &Fx, pressure: Option<f64>, mode: DriverMode, gap_m: f64, rel: f64) -> f64 {
    let mut planner = Planner::new();
    planner.set_pressure_hold(pressure);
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

/// Amendment 4 composition in Pressure: `v_target = min(v_free, F-1, v_hold)`. A FreeAir
/// update of the same state carries every term except the Following one (F-1 applies in
/// any mode), so the Pressure target is exactly `min(that, v_hold)`.
#[test]
fn the_pressure_target_is_the_min_of_free_f1_and_hold() {
    let fx = Fx::new();
    let v = 40.0;
    let g_close = MIN_GAP_M + T_CLOSE * v; // 18 m
    let pressure = Some(T_CLOSE);
    // Hold binds: inside the band, lead at the ego's speed.
    for (gap, rel) in [(g_close + 2.0, 0.0), (g_close - 3.0, 0.0), (g_close, 0.0)] {
        let base = planner_target(&fx, None, DriverMode::FreeAir, gap, rel);
        let hold = (v + rel) + 0.6 * (gap - g_close);
        let used = planner_target(&fx, pressure, DriverMode::Following, gap, rel);
        assert!(hold < base, "hold must bind: {hold} vs {base}");
        assert_eq!(used.to_bits(), hold.to_bits(), "gap {gap} rel {rel}");
    }
    // Far from g_close the hold is inactive: the attacker drives at its own pace, which
    // is higher than the normal Following target (gap 24 m inside the 30 m target).
    let own = planner_target(&fx, pressure, DriverMode::Following, 24.0 + 1.0e-9, 0.0);
    let base = planner_target(&fx, None, DriverMode::FreeAir, 24.0 + 1.0e-9, 0.0);
    assert_eq!(own.to_bits(), base.to_bits());
    let normal = planner_target(&fx, None, DriverMode::Following, 24.0, 0.0);
    assert!((normal - v).abs() < 1e-9, "{normal}");
    assert!(own > normal + 1.0, "{own} vs {normal}");
}

/// The hold activates at `gap <= g_close + 5 m` (inclusive) and not beyond it.
#[test]
fn the_pressure_hold_activation_boundary_is_inclusive() {
    let fx = Fx::new();
    let v = 40.0;
    let edge = MIN_GAP_M + T_CLOSE * v + 5.0; // 23 m
    let pressure = Some(T_CLOSE);
    let at = planner_target(&fx, pressure, DriverMode::Following, edge, 0.0);
    assert_eq!(at.to_bits(), (v + 0.6 * 5.0_f64).to_bits(), "{at}");
    let just_over = edge + 1.0e-9;
    let over = planner_target(&fx, pressure, DriverMode::Following, just_over, 0.0);
    let base = planner_target(&fx, None, DriverMode::FreeAir, just_over, 0.0);
    assert_eq!(over.to_bits(), base.to_bits());
    assert!(over > at + 0.5, "{over} vs {at}");
}

/// The F-1 kinematic cap still binds in Pressure: a fast closing on a slow lead, with the
/// gap beyond `g_close` (so `v_hold` would allow more than the lead's speed).
#[test]
fn the_f1_cap_binds_in_pressure() {
    let fx = Fx::new();
    let pressure = Some(T_CLOSE);
    // Ego 40 m/s, lead 5 m/s, gap 22 m (g_close 18 m): hold = 5 + 0.6 * 4 = 7.4 m/s.
    let (gap, rel) = (22.0, -35.0);
    let hold = 5.0 + 0.6 * (gap - 18.0);
    let f1_only = planner_target(&fx, None, DriverMode::FreeAir, gap, rel);
    let used = planner_target(&fx, pressure, DriverMode::Following, gap, rel);
    assert!(f1_only < 40.0, "F-1 must cap this closing: {f1_only}");
    assert_eq!(used.to_bits(), f1_only.min(hold).to_bits());
    // A closing case where F-1 is strictly below the hold target.
    let (gap, rel) = (20.0, -40.0);
    let hold = 0.6 * (gap - 18.0);
    let f1_only = planner_target(&fx, None, DriverMode::FreeAir, gap, rel);
    let used = planner_target(&fx, pressure, DriverMode::Following, gap, rel);
    assert!(f1_only < hold, "F-1 {f1_only} must bind below hold {hold}");
    assert_eq!(used.to_bits(), f1_only.to_bits());
}

/// Amendment 5 item 2: the Pressure rule applies in every Decision mode, and its `v_lead` and
/// gap come from the Pressure opponent (`set_pressure_lead`) when given, not from the perceived
/// gap; F-1 also caps against the opponent.
#[test]
fn the_pressure_rule_applies_in_every_mode_with_the_opponent_gap() {
    let fx = Fx::new();
    let v = 40.0;
    let g_close = MIN_GAP_M + T_CLOSE * v; // 18 m
    let pressure = Some(T_CLOSE);
    // The mode does not matter for the Pressure target (FreeAir, Following).
    for (gap, rel) in [(g_close + 2.0, 0.0), (g_close - 3.0, -2.0)] {
        let hold = ((v + rel) + 0.6 * (gap - g_close)).max(0.0);
        let following = planner_target(&fx, pressure, DriverMode::Following, gap, rel);
        let free = planner_target(&fx, pressure, DriverMode::FreeAir, gap, rel);
        assert_eq!(free.to_bits(), following.to_bits(), "gap {gap} rel {rel}");
        assert_eq!(free.to_bits(), hold.to_bits(), "gap {gap} rel {rel}");
    }
    // With a Pressure opponent the hold uses its gap and speed; the perceived gap (far, a
    // different car) does not bind it. FreeAir has no Following term of its own.
    let run = |mode: DriverMode, perceived: Option<PerceivedGap>, lead: Option<PerceivedGap>| {
        let mut planner = Planner::new();
        planner.set_pressure_hold(pressure);
        planner.set_pressure_lead(lead);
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
        gap_s: g_close + 2.0,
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

/// Outside Pressure (`None`) Following is bitwise the normal law, whatever the time-gap
/// target; the Pressure mode changes only the Pressure result.
#[test]
fn following_outside_pressure_is_bitwise_unchanged() {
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
        planner.set_pressure_hold(cap);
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
    // The Pressure hold changes the used target but not the free one.
    let (pc, used_capped) = run(DriverMode::Following, 24.0, Some(T_CLOSE));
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

/// The Planner after one update of the fixture straight at ego speed 40 m/s (Decision target
/// gap time 0.6 s), with the Pressure rule `pressure` and opponent `lead` set, the Decision
/// `mode` and the perceived Following gap `perceived`.
fn planner_after(
    fx: &Fx,
    pressure: Option<f64>,
    lead: Option<PerceivedGap>,
    mode: DriverMode,
    perceived: Option<PerceivedGap>,
) -> Planner {
    let mut planner = Planner::new();
    planner.set_pressure_hold(pressure);
    planner.set_pressure_lead(lead);
    let p = PerceivedSelf {
        s: STRAIGHT_S,
        t: fx.trajectory.t_at(STRAIGHT_S),
        speed: 40.0,
        ..PerceivedSelf::zeroed()
    };
    let _ = planner.update(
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
    );
    planner
}

/// Amendment 6 item 1: outside Pressure the held-up speeds are bitwise the target speeds
/// (the Following law is the actual law), so measuring "held up" there is unchanged.
#[test]
fn held_up_speeds_are_the_target_speeds_outside_pressure() {
    let fx = Fx::new();
    assert_eq!(Planner::new().held_up_speeds(), (0.0, 0.0));
    for mode in [DriverMode::Following, DriverMode::FreeAir] {
        for gap in [8.0, 24.0, 40.0, 150.0] {
            let g = Some(PerceivedGap {
                gap_s: gap,
                relative_speed: -1.0,
            });
            let p = planner_after(&fx, None, None, mode, g);
            let (f, u) = p.target_speeds();
            let (hf, hu) = p.held_up_speeds();
            assert_eq!((hf.to_bits(), hu.to_bits()), (f.to_bits(), u.to_bits()));
        }
    }
}

/// Amendment 6 item 1: in Pressure the Following law is replaced, so the Planner evaluates
/// it as a counterfactual: the held-up speeds carry what the ordinary law would have given,
/// whatever the Decision mode, while the actual target is the Pressure rule.
#[test]
fn in_pressure_the_held_up_speeds_carry_the_following_law_counterfactual() {
    let fx = Fx::new();
    let near = PerceivedGap {
        gap_s: 24.0,
        relative_speed: 0.0,
    };
    // The ordinary law's target (Following mode, no Pressure) and the free target.
    let ordinary = planner_after(&fx, None, None, DriverMode::Following, Some(near));
    let (free, followed) = ordinary.target_speeds();
    assert!(
        free > followed + 1.0,
        "the Following term binds: {free} {followed}"
    );
    for mode in [DriverMode::Following, DriverMode::FreeAir] {
        let p = planner_after(&fx, Some(T_CLOSE), Some(near), mode, Some(near));
        let (hf, hf_used) = p.held_up_speeds();
        // Free target unchanged; the counterfactual is the ordinary law's target, bitwise.
        assert_eq!(hf.to_bits(), free.to_bits(), "{mode:?}");
        assert_eq!(hf_used.to_bits(), followed.to_bits(), "{mode:?}");
        // The actual target is the Pressure rule, which is not the Following law.
        let (tf, tu) = p.target_speeds();
        assert_eq!(tf.to_bits(), free.to_bits());
        assert_ne!(tu.to_bits(), followed.to_bits(), "{mode:?}");
        // Only the opponent's gap enters the counterfactual: none perceived, same result.
        let alone = planner_after(&fx, Some(T_CLOSE), Some(near), mode, None);
        assert_eq!(alone.held_up_speeds().1.to_bits(), followed.to_bits());
    }
    // A far opponent: the ordinary law would not bind, so there is no held-up evidence.
    let far = PerceivedGap {
        gap_s: 150.0,
        relative_speed: 0.0,
    };
    let p = planner_after(&fx, Some(T_CLOSE), Some(far), DriverMode::FreeAir, None);
    let (hf, hu) = p.held_up_speeds();
    assert_eq!(hf.to_bits(), hu.to_bits());
    // The counterfactual never exceeds the free target.
    for gap in [6.0, 12.0, 24.0, 33.0, 60.0] {
        let g = PerceivedGap {
            gap_s: gap,
            relative_speed: -3.0,
        };
        let p = planner_after(&fx, Some(T_CLOSE), Some(g), DriverMode::FreeAir, None);
        let (a, b) = p.held_up_speeds();
        assert!(a >= b, "gap {gap}: {a} {b}");
    }
}

// ------------------------------------------------- Amendment 7: lapped opponents

#[test]
fn a_lapped_lead_never_starts_an_engagement() {
    let fx = Fx::new();
    // The same held-up lead: not lapped enters Assess and Pressure, lapped never does.
    let mut rig = Rig::new(&fx);
    rig.run(&Tk::following(20.0, 0.0, fx.slow), PRESSURE_AT + 2);
    assert!(rig.phase().is_some_and(EngagementPhase::in_pressure));
    let lapped = Tk {
        lapped: true,
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    let mut rig = Rig::new(&fx);
    for _ in 0..(3 * PRESSURE_AT) {
        let out = rig.step(&lapped);
        assert_eq!(out.target, None);
        assert_eq!(out.pressure_hold, None);
        assert_eq!(out.pressure_lead, None);
    }
    assert_eq!(rig.machine.belief(), None);
    assert_eq!(rig.machine.status().counters, EngagementCounters::default());
}

#[test]
fn a_belief_ends_when_its_opponent_is_lapped_and_no_new_one_forms() {
    let fx = Fx::new();
    let mut rig = rig_in_pressure(&fx);
    let lapped = Tk {
        lapped: true,
        ..Tk::following(20.0, 0.0, fx.slow)
    };
    let out = rig.step(&lapped);
    assert_eq!(rig.machine.belief(), None);
    assert_eq!(out.target, None);
    assert_eq!(out.pressure_hold, None);
    assert_eq!(out.pressure_lead, None);
    assert_eq!(rig.machine.status().counters.beliefs_dropped, 1);
    // While it stays lapped nothing forms again.
    for _ in 0..(2 * PRESSURE_AT) {
        rig.step(&lapped);
    }
    assert_eq!(rig.machine.belief(), None);
    // The flag is per opponent and per tick: once it is no longer lapped a fresh run starts.
    let not_lapped = Tk::following(20.0, 0.0, fx.slow);
    rig.run(&not_lapped, PRESSURE_AT + 2);
    assert!(rig.phase().is_some_and(EngagementPhase::in_pressure));
}

// ======================================================= P5-2: straight-line pass

/// The contract's pure formulas (`docs/phase-5-engagement.md`, P5-2 contract).
#[test]
fn the_commit_numbers_follow_the_contract() {
    // s_min = 0.5 m + 0.5 m (1 - risk_tolerance), clamped.
    assert_eq!(s_min(1.0), 0.5);
    assert_eq!(s_min(0.0), 1.0);
    assert_eq!(s_min(0.5), 0.75);
    assert_eq!(s_min(2.0), s_min(1.0));
    assert_eq!(s_min(-1.0), s_min(0.0));
    // d_complete = 2 sum(hl) + 5 m.
    assert_eq!(d_complete(4.72), 2.0 * 4.72 + 5.0);
    // required = (gap - sum(hl)) + d_complete.
    assert_eq!(
        required_gain(30.0, 4.72),
        (30.0 - 4.72) + (2.0 * 4.72 + 5.0)
    );
    // predicted = closing t_brake - margin (Amendment 1: no slipstream term).
    assert_eq!(predicted_gain(5.0, 8.0, 10.0), 30.0);
    // The comparison is inclusive; NaN is never reachable.
    assert!(gain_reachable(10.0, 10.0));
    assert!(!gain_reachable(10.0 + 1.0e-12, 10.0));
    assert!(!gain_reachable(f64::NAN, 10.0));
    assert!(!gain_reachable(10.0, f64::NAN));
}

#[test]
fn the_abort_cap_ramps_down_at_six_and_stops_at_the_lead_speed_minus_five() {
    let v_lead = 40.0;
    let mut cap = 50.0;
    let mut prev = cap;
    for n in 0..200 {
        cap = abort_cap_next(cap, v_lead);
        assert!(cap <= prev, "the cap never rises (tick {n})");
        let step = prev - cap;
        assert!(
            step <= ABORT_RAMP_MPS2 * SIM_DT + 1e-12,
            "ramp {step} at tick {n}"
        );
        assert!(cap >= v_lead - ABORT_LIFT_MPS, "tick {n}: {cap}");
        prev = cap;
    }
    assert_eq!(cap, v_lead - 5.0);
    // The first step is exactly the ramp.
    assert_eq!(
        abort_cap_next(50.0, v_lead).to_bits(),
        (50.0 - ABORT_RAMP_MPS2 * SIM_DT).to_bits()
    );
    // The cap never goes below zero for a stopped lead.
    assert_eq!(abort_cap_next(0.05, 0.0), 0.0);
}

#[test]
fn the_sample_ring_has_a_mean_only_after_n_samples_and_keeps_the_last_n() {
    let mut r = SampleRing::<4>::new();
    for x in [1.0, 2.0, 3.0] {
        r.push(x);
        assert_eq!(r.full_mean(), None);
    }
    r.push(4.0);
    assert_eq!(r.full_mean(), Some(2.5));
    r.push(8.0);
    assert_eq!(r.full_mean(), Some((2.0 + 3.0 + 4.0 + 8.0) / 4.0));
    r.clear();
    assert_eq!(r.full_mean(), None);
}

#[test]
fn a_pass_straight_is_a_straight_at_least_twice_the_end_transition_length() {
    let fx = Fx::new();
    let (mut some, mut short, mut none_zone) = (0, 0, 0);
    let mut s = 0.0;
    while s < fx.track.length() {
        let rem = next_straight(&fx.track, &fx.speed_profile, s).length_m;
        let ps = pass_straight(
            &fx.track,
            &fx.speed_profile,
            &fx.envelope,
            fx.model.reaction_time,
            fx.half_width,
            s,
        );
        match ps {
            Some(p) => {
                some += 1;
                assert!(rem > 0.0);
                assert!(p.total_m >= 2.0 * p.l_out_end, "s={s}");
                assert_eq!(p.remaining_m, rem);
                assert!(p.total_m >= p.remaining_m);
            }
            None if rem > 0.0 => short += 1,
            None => none_zone += 1,
        }
        s += 5.0;
    }
    // Aoyama has long straights, short ones and braking zones.
    assert!(
        some > 100 && short > 0 && none_zone > 0,
        "{some} {short} {none_zone}"
    );
    // The long straight of the tests is a pass straight; a braking zone never is.
    assert!(pass_straight(
        &fx.track,
        &fx.speed_profile,
        &fx.envelope,
        0.2,
        fx.half_width,
        400.0
    )
    .is_some());
    assert!(pass_straight(
        &fx.track,
        &fx.speed_profile,
        &fx.envelope,
        0.2,
        fx.half_width,
        3300.0
    )
    .is_none());
    // The L_out is that of the nominal offset 2 hw + 1 m at the end speed.
    let p = pass_straight(
        &fx.track,
        &fx.speed_profile,
        &fx.envelope,
        0.2,
        fx.half_width,
        400.0,
    )
    .unwrap();
    let l = offset_transition_length(2.0 * fx.half_width + 1.0, p.v_end, 0.2, &fx.envelope);
    assert_eq!(p.l_out_end.to_bits(), l.to_bits());
}

#[test]
fn a_corner_run_is_the_decreasing_run_of_the_profile_and_t_corner_its_profile_time() {
    let fx = Fx::new();
    // The hairpin braking zone and corner of Aoyama around 3300 m.
    let run = corner_run(&fx.track, &fx.speed_profile, 3300.0).expect("corner");
    assert!(run.t_corner > 1.0 && run.t_corner < 10.0, "{run:?}");
    // Every station of the run gives the same corner; the exit is where the profile stops
    // decreasing.
    let exit = run.exit_s;
    let again = corner_run(&fx.track, &fx.speed_profile, fx.track.wrap_s(exit - 5.0));
    assert_eq!(again.map(|r| r.exit_s), Some(exit));
    assert!(corner_run(&fx.track, &fx.speed_profile, exit).is_none());
    let v0 = fx.speed_profile.v_at(exit);
    let v1 = fx
        .speed_profile
        .v_at(fx.track.wrap_s(exit + STRAIGHT_STEP_M));
    assert!(v1 >= v0 - BRAKE_DROP_EPS_MPS);
    // The time is the sum of the 5 m steps over the run at the mean profile speed.
    let mut t = 0.0;
    let mut x = fx.track.wrap_s(3300.0);
    // Walk back to the start of the run.
    while corner_run(&fx.track, &fx.speed_profile, fx.track.wrap_s(x - 5.0)).is_some() {
        x = fx.track.wrap_s(x - 5.0);
    }
    while fx.track.signed_delta_s(x, exit) > 0.0 {
        let a = fx.speed_profile.v_at(x);
        let b = fx.speed_profile.v_at(fx.track.wrap_s(x + 5.0));
        t += 5.0 / (0.5 * (a + b)).max(1.0);
        x = fx.track.wrap_s(x + 5.0);
    }
    assert!((t - run.t_corner).abs() < 1e-9, "{t} vs {}", run.t_corner);
    // On a straight there is no corner run.
    assert!(corner_run(&fx.track, &fx.speed_profile, 400.0).is_none());
}

#[test]
fn the_inside_of_the_next_corner_follows_the_curvature_at_its_slowest_station() {
    let fx = Fx::new();
    let (mut left, mut right) = (0, 0);
    let mut s = 0.0;
    while s < fx.track.length() {
        let rem = next_straight(&fx.track, &fx.speed_profile, s).length_m;
        if rem > 0.0 {
            let brake = fx.track.wrap_s(s + rem);
            let side = corner_inside_side(&fx.track, &fx.speed_profile, &fx.trajectory, brake);
            // Find the slowest station of the decreasing run independently.
            let mut apex = brake;
            let mut x = brake;
            while corner_run(&fx.track, &fx.speed_profile, x).is_some() {
                x = fx.track.wrap_s(x + 5.0);
                if fx.speed_profile.v_at(x) < fx.speed_profile.v_at(apex) {
                    apex = x;
                }
            }
            let expect = if fx.trajectory.curvature_at(apex) < 0.0 {
                EngagementSide::Right
            } else {
                EngagementSide::Left
            };
            assert_eq!(side, expect, "braking point {brake}");
            match side {
                EngagementSide::Left => left += 1,
                EngagementSide::Right => right += 1,
            }
        }
        s += 25.0;
    }
    assert!(
        left > 0 && right > 0,
        "Aoyama has left and right corners: {left} {right}"
    );
}

// ---------------------------------------------------------------- exit setup

/// Pressure entered at the corner station `s` (a lead `gap` ahead at `lead_v`, ego at
/// `EGO_V`), then `ticks` more ticks.
fn corner_rig(fx: &Fx, s: f64, gap: f64, lead_v: f64, ticks: u64) -> (Rig<'_>, EngagementOutput) {
    let mut rig = Rig::new(fx);
    let k = Tk::at(s, gap, lead_v);
    let out = rig.run(&k, PRESSURE_AT + ticks);
    (rig, out)
}

/// The first station of the decreasing run that contains `s` (steps of `STRAIGHT_STEP_M`).
fn corner_start(fx: &Fx, s: f64) -> f64 {
    let mut x = s;
    while corner_run(
        &fx.track,
        &fx.speed_profile,
        fx.track.wrap_s(x - STRAIGHT_STEP_M),
    )
    .is_some()
    {
        x -= STRAIGHT_STEP_M;
    }
    fx.track.wrap_s(x)
}

/// The braking points (first stations of the decreasing runs) of the lap, in order.
fn corner_starts(fx: &Fx) -> Vec<f64> {
    let mut v = Vec::new();
    let mut x = 0.0;
    while x < fx.track.length() {
        let prev = fx.track.wrap_s(x - STRAIGHT_STEP_M);
        if corner_run(&fx.track, &fx.speed_profile, x).is_some()
            && corner_run(&fx.track, &fx.speed_profile, prev).is_none()
        {
            v.push(x);
        }
        x += STRAIGHT_STEP_M;
    }
    v
}

#[test]
fn the_extra_gap_is_c_corner_times_t_corner_for_the_corner_at_the_look_ahead_station() {
    let fx = Fx::new();
    // The corner at 2000 m leads onto the 800 m straight (a pass straight).
    let run = corner_run(&fx.track, &fx.speed_profile, 2000.0).expect("corner");
    assert!(pass_straight(
        &fx.track,
        &fx.speed_profile,
        &fx.envelope,
        fx.model.reaction_time,
        fx.half_width,
        run.exit_s
    )
    .is_some());
    // Closing 6 m/s with the hold not binding (gap 40 m > g_close + 5 m): the samples are
    // taken in the corner the car is in.
    let (mut rig, _) = corner_rig(&fx, 2000.0, 40.0, EGO_V - 6.0, 10);
    assert!(rig.phase().is_some_and(EngagementPhase::in_pressure));
    assert!((rig.machine.status().c_corner - 6.0).abs() < 1e-9);
    // Ahead of the corner by v T_OPEN: the extra gap is requested before the braking point.
    let s_pre = fx.track.wrap_s(2000.0 - EGO_V * T_OPEN_S);
    assert!(corner_run(&fx.track, &fx.speed_profile, s_pre).is_none());
    let out = rig.run(&Tk::at(s_pre, 40.0, EGO_V - 6.0), 1);
    let st = rig.machine.status();
    assert!((st.c_corner - 6.0).abs() < 1e-9, "{}", st.c_corner);
    assert!((st.g_exit_extra - 6.0 * run.t_corner).abs() < 1e-9);
    assert_eq!(out.pressure_extra_gap.to_bits(), st.g_exit_extra.to_bits());
    assert!(out.pressure_extra_gap > 3.0);
}

#[test]
fn the_extra_gap_applies_to_a_corner_that_does_not_lead_onto_a_pass_straight() {
    let fx = Fx::new();
    // The corner at 1800 m leads onto the short straight between two corners (100 m), which
    // is not a pass straight: Amendment 8 asks for the extra gap all the same.
    let run = corner_run(&fx.track, &fx.speed_profile, 1800.0).expect("corner");
    assert!(pass_straight(
        &fx.track,
        &fx.speed_profile,
        &fx.envelope,
        fx.model.reaction_time,
        fx.half_width,
        run.exit_s
    )
    .is_none());
    let (mut rig, _) = corner_rig(&fx, 1800.0, 30.0, EGO_V - 6.0, 10);
    assert!((rig.machine.status().c_corner - 6.0).abs() < 1e-9);
    let start = corner_start(&fx, 1800.0);
    let s_pre = fx.track.wrap_s(start - EGO_V * T_OPEN_S + STRAIGHT_STEP_M);
    // The look-ahead lands one step inside the corner: its own `t_corner` applies.
    let at = corner_run(
        &fx.track,
        &fx.speed_profile,
        fx.track.wrap_s(s_pre + EGO_V * T_OPEN_S),
    )
    .expect("look-ahead corner");
    let out = rig.run(&Tk::at(s_pre, 30.0, EGO_V - 6.0), 1);
    assert!(out.pressure_extra_gap > 1.0, "{}", out.pressure_extra_gap);
    assert!((out.pressure_extra_gap - 6.0 * at.t_corner).abs() < 1e-9);
    assert!((rig.machine.status().g_exit_extra - out.pressure_extra_gap).abs() < 1e-12);
}

/// A corner whose braking point has nothing but straight in the `v T_OPEN` span before it:
/// `(start, s_far, s_in)` with the span at `s_far` just missing the start and the span at `s_in`
/// just containing it.
fn isolated_corner(fx: &Fx) -> (f64, f64, f64) {
    let h = EGO_V * T_OPEN_S;
    for cs in corner_starts(fx) {
        let s_far = fx.track.wrap_s(cs - h - STRAIGHT_STEP_M);
        let s_in = fx.track.wrap_s(cs - h + STRAIGHT_STEP_M);
        if max_corner_time_ahead(&fx.track, &fx.speed_profile, s_far, h) == 0.0
            && max_corner_time_ahead(&fx.track, &fx.speed_profile, s_in, h) > 0.0
        {
            // The rig must reach Pressure there and sample the closing speed.
            let (rig, _) = corner_rig(fx, cs, 40.0, EGO_V - 6.0, 10);
            if (rig.machine.status().c_corner - 6.0).abs() < 1e-9 {
                return (cs, s_far, s_in);
            }
        }
    }
    panic!("no isolated corner");
}

#[test]
fn the_extra_gap_is_not_requested_when_the_span_misses_the_corner_and_then_rises_at_once() {
    let fx = Fx::new();
    let (start, s_far, s_in) = isolated_corner(&fx);
    let (mut rig, _) = corner_rig(&fx, start, 40.0, EGO_V - 6.0, 10);
    assert!((rig.machine.status().c_corner - 6.0).abs() < 1e-9);
    // Once the release has run out nothing is requested while the span misses the corner.
    let out = rig.run(&Tk::at(s_far, 40.0, EGO_V - 6.0), 400);
    assert_eq!(out.pressure_extra_gap, 0.0);
    assert!((rig.machine.status().c_corner - 6.0).abs() < 1e-9);
    // One step later the corner start is inside the span: the extra rises at once.
    let run = corner_run(&fx.track, &fx.speed_profile, start).expect("corner");
    let out = rig.run(&Tk::at(s_in, 40.0, EGO_V - 6.0), 1);
    assert!((out.pressure_extra_gap - 6.0 * run.t_corner).abs() < 1e-9);
}

#[test]
fn the_extra_gap_takes_the_largest_corner_time_over_the_span() {
    let fx = Fx::new();
    let h = EGO_V * T_OPEN_S;
    let mut s = 0.0;
    let mut multi = 0;
    while s < fx.track.length() {
        let got = max_corner_time_ahead(&fx.track, &fx.speed_profile, s, h);
        // Independent: the largest run time of every decreasing grid station in [s, s + h].
        let mut want: f64 = 0.0;
        let mut starts = Vec::new();
        let mut x = 0.0;
        while x <= h {
            if let Some(r) = corner_run(&fx.track, &fx.speed_profile, fx.track.wrap_s(s + x)) {
                want = want.max(r.t_corner);
                if !starts.iter().any(|e: &f64| (e - r.exit_s).abs() < 1e-9) {
                    starts.push(r.exit_s);
                }
            }
            x += STRAIGHT_STEP_M;
        }
        assert!((got - want).abs() < 1e-12, "s {s}: {got} {want}");
        if starts.len() >= 2 {
            multi += 1;
        }
        s += STRAIGHT_STEP_M;
    }
    assert!(
        multi > 0,
        "Aoyama has spans that hold more than one corner run"
    );
}

#[test]
fn the_extra_gap_does_not_flap_between_adjacent_corner_runs() {
    let fx = Fx::new();
    let h = EGO_V * T_OPEN_S;
    // Two braking points closer than the span, so that adjacent runs cross the window together.
    let starts = corner_starts(&fx);
    let n = starts.len();
    let first = (0..n)
        .find(|&k| {
            let d = fx.track.wrap_s(starts[(k + 1) % n] - starts[k]);
            d < h + 2.0 * STRAIGHT_STEP_M
        })
        .expect("adjacent corners");
    let cs = starts[first];
    let (mut rig, _) = corner_rig(&fx, cs, 40.0, EGO_V - 6.0, 10);
    assert!((rig.machine.status().c_corner - 6.0).abs() < 1e-9);
    let mut s = fx.track.wrap_s(cs - 3.0 * h);
    let mut prev: Option<f64> = None;
    let mut prev_raw: Option<f64> = None;
    let (mut worst_drop, mut worst_raw_drop) = (0.0f64, 0.0f64);
    for _ in 0..((6.0 * h / (EGO_V * SIM_DT)) as usize) {
        let out = rig.run(&Tk::at(s, 40.0, EGO_V - 6.0), 1);
        let raw = 6.0 * max_corner_time_ahead(&fx.track, &fx.speed_profile, s, h);
        assert!(out.pressure_extra_gap + 1e-9 >= raw, "s {s}");
        if let (Some(p), Some(pr)) = (prev, prev_raw) {
            worst_drop = worst_drop.max(p - out.pressure_extra_gap);
            worst_raw_drop = worst_raw_drop.max(pr - raw);
        }
        prev = Some(out.pressure_extra_gap);
        prev_raw = Some(raw);
        s = fx.track.wrap_s(s + EGO_V * SIM_DT);
    }
    assert!(
        worst_drop <= EXTRA_GAP_RELEASE_MPS * SIM_DT + 1e-9,
        "worst drop {worst_drop}"
    );
    // The raw request itself steps down between runs; the release limit is what holds it.
    assert!(worst_raw_drop > worst_drop, "{worst_raw_drop} {worst_drop}");
}

#[test]
fn the_extra_gap_releases_at_two_metres_per_second() {
    let fx = Fx::new();
    let (start, s_far, _) = isolated_corner(&fx);
    let (mut rig, out) = corner_rig(&fx, start, 40.0, EGO_V - 6.0, 10);
    let mut prev = out.pressure_extra_gap;
    assert!(prev > 2.0, "{prev}");
    // Move to a station with no corner in the span: the extra falls linearly, never faster.
    let mut ticks = 0;
    while prev > 0.0 {
        let out = rig.run(&Tk::at(s_far, 40.0, EGO_V - 6.0), 1);
        let expect = (prev - EXTRA_GAP_RELEASE_MPS * SIM_DT).max(0.0);
        assert!((out.pressure_extra_gap - expect).abs() < 1e-12);
        prev = out.pressure_extra_gap;
        ticks += 1;
        assert!(ticks < 1000);
    }
    assert!(ticks > 30, "{ticks}");
}

#[test]
fn the_exit_setup_is_zero_without_a_sample_and_the_behaviour_is_that_of_p5_1g() {
    let fx = Fx::new();
    // The hold binding (gap 20 m <= g_close + 5 m): no sample, c_corner 0, no extra.
    let (rig, out) = corner_rig(&fx, 2000.0, 20.0, EGO_V - 6.0, 10);
    assert!(rig.phase().is_some_and(EngagementPhase::in_pressure));
    assert_eq!(rig.machine.status().c_corner, 0.0);
    assert_eq!(out.pressure_extra_gap, 0.0);
    // On a straight the corner window is untouched and the extra stays 0.
    let (rig, out) = corner_rig(&fx, STRAIGHT_S, 40.0, EGO_V - 6.0, 10);
    assert_eq!(rig.machine.status().c_corner, 0.0);
    assert_eq!(out.pressure_extra_gap, 0.0);
    // A negative realised closing (the lead is faster) is not an advantage: c_corner >= 0.
    let (rig, out) = corner_rig(&fx, 2000.0, 40.0, EGO_V + 3.0, 10);
    // The lead is faster than the ego, so the ego is never held up: no Pressure at all.
    assert!(!rig.phase().is_some_and(EngagementPhase::in_pressure));
    assert_eq!(out.pressure_extra_gap, 0.0);
}

#[test]
fn the_c_corner_window_is_the_last_twenty_seconds() {
    let fx = Fx::new();
    let (mut rig, _) = corner_rig(&fx, 2000.0, 40.0, EGO_V - 6.0, 10);
    assert!((rig.machine.status().c_corner - 6.0).abs() < 1e-9);
    // A closing of 2 m/s from now on (still not binding).
    let k2 = Tk::at(2000.0, 40.0, EGO_V - 2.0);
    rig.run(&k2, CORNER_WINDOW_TICKS);
    // The window still holds the very last 6 m/s sample: 1200 ticks back is inclusive.
    assert!(rig.machine.status().c_corner > 2.0 + 1.0e-6);
    rig.step(&k2);
    assert!((rig.machine.status().c_corner - 2.0).abs() < 1e-9);
}

// ---------------------------------------------------------------------- Commit

/// A closed-loop-lite rig for a straight pass: the machine's output drives a real Planner
/// (which executes the lateral paths) and the ego advances at a scripted speed along the
/// Planner's offset. The lead keeps a scripted speed and line.
struct PassSim<'a> {
    rig: Rig<'a>,
    s: f64,
    ego_v: f64,
    lead_s: f64,
    lead_q: f64,
    lead_v: f64,
    /// Other cars `(id, s, q, v)`, advanced at their speed.
    extra: Vec<(u32, f64, f64, f64)>,
    /// The ego obeys the abort cap (its speed follows `min(speed, cap)`).
    obey_cap: bool,
    suppressed: bool,
    lapped: bool,
    last_out: EngagementOutput,
    max_heading_add: f64,
    max_step_q: f64,
    prev_q: f64,
    phases: Vec<EngagementPhase>,
}

impl<'a> PassSim<'a> {
    /// Pressure is entered with the ego fixed at `s` (a lead `gap` ahead at `lead_v`), then the
    /// ego moves at `EGO_V`.
    fn new(fx: &'a Fx, s: f64, gap: f64, lead_v: f64) -> PassSim<'a> {
        let mut rig = Rig::new(fx);
        rig.run(&Tk::at(s, gap, lead_v), PRESSURE_AT);
        PassSim {
            rig,
            s,
            ego_v: EGO_V,
            lead_s: s + gap,
            lead_q: 0.0,
            lead_v,
            extra: Vec::new(),
            obey_cap: true,
            suppressed: false,
            lapped: false,
            last_out: EngagementOutput::NONE,
            max_heading_add: 0.0,
            max_step_q: 0.0,
            prev_q: 0.0,
            phases: Vec::new(),
        }
    }

    fn q(&self) -> f64 {
        let fx = self.rig.fx;
        self.rig
            .planner
            .lateral_path()
            .map_or(0.0, |(_, p)| p.dt(&fx.track, fx.track.wrap_s(self.s)))
    }

    fn phase(&self) -> Option<EngagementPhase> {
        self.rig.phase()
    }

    fn counters(&self) -> EngagementCounters {
        self.rig.machine.status().counters
    }

    fn attempt(&self) -> PassAttempt {
        *self.rig.machine.attempts().last().expect("an attempt")
    }

    /// One decision tick.
    fn tick(&mut self) -> EngagementOutput {
        let fx = self.rig.fx;
        let track = &fx.track;
        let s = track.wrap_s(self.s);
        let q = self.q();
        let ego_t = fx.trajectory.t_at(s) + q;
        let lead_t = fx.trajectory.t_at(track.wrap_s(self.lead_s)) + self.lead_q;
        let ahead = track.signed_delta_s(s, self.lead_s) > 0.0;
        let in_lane = ahead && (ego_t - lead_t).abs() < SAME_LANE_HALF_WIDTH_M;
        let mut cars = vec![(1, self.lead_s, self.lead_q, self.lead_v)];
        cars.extend(self.extra.iter().copied());
        let k = Tk {
            mode: if in_lane {
                DriverMode::Following
            } else {
                DriverMode::FreeAir
            },
            suppressed: self.suppressed,
            ego_s: self.s,
            ego_q: q,
            ego_v: self.ego_v,
            cars,
            gap: in_lane,
            held_up: if in_lane {
                (self.ego_v - self.lead_v).max(0.0)
            } else {
                0.0
            },
            perceived_gap: None,
            lapped: self.lapped,
        };
        let out = self.rig.step(&k);
        // Hand the output to the Planner as the Driver does.
        let pl = &mut self.rig.planner;
        pl.set_pressure_hold(out.pressure_hold);
        pl.set_pressure_lead(out.pressure_lead);
        pl.set_pressure_extra_gap(out.pressure_extra_gap);
        pl.set_pass_pace(out.pass_pace);
        pl.set_speed_cap(out.speed_cap);
        pl.set_target_owner(if out.target.is_some() {
            crate::lateral::PathOwner::Engagement
        } else {
            crate::lateral::PathOwner::Scenario
        });
        let perceived = PerceivedSelf {
            s,
            t: ego_t,
            speed: self.ego_v,
            within_limits: true,
            ..PerceivedSelf::zeroed()
        };
        let gap = in_lane.then(|| PerceivedGap {
            gap_s: track.signed_delta_s(s, self.lead_s),
            relative_speed: self.lead_v - self.ego_v,
        });
        let plan = pl.update(
            &crate::decision::DriverIntent {
                mode: k.mode,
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
            track,
            &fx.envelope,
            &fx.model,
            CONFIDENCE,
            gap,
            out.target.unwrap_or(0.0),
            sim_vehicle::AeroWake::NEUTRAL,
        );
        if let Some(off) = plan.offset {
            let h = fx.trajectory.heading_offset_at(s);
            let add = ((h.tan() + off.lateral.dt1(track, s)).atan() - h).abs();
            self.max_heading_add = self.max_heading_add.max(add);
        }
        // Advance.
        if self.obey_cap {
            if let Some(cap) = out.speed_cap {
                self.ego_v = self.ego_v.min(cap);
            }
        }
        self.s = track.wrap_s(self.s + self.ego_v * SIM_DT);
        self.lead_s = track.wrap_s(self.lead_s + self.lead_v * SIM_DT);
        for e in &mut self.extra {
            e.1 = track.wrap_s(e.1 + e.3 * SIM_DT);
        }
        let q_now = self.q();
        self.max_step_q = self.max_step_q.max((q_now - self.prev_q).abs());
        self.prev_q = q_now;
        if let Some(ph) = self.phase() {
            if self.phases.last() != Some(&ph) {
                self.phases.push(ph);
            }
        }
        self.last_out = out;
        out
    }

    /// Ticks until `done` or `max` ticks.
    fn until(&mut self, max: u64, mut done: impl FnMut(&PassSim<'a>) -> bool) -> bool {
        for _ in 0..max {
            self.tick();
            if done(self) {
                return true;
            }
        }
        false
    }
}

/// A lead 25 m ahead at 45.6 m/s (the ego at 50 m/s closes by 4.4 m/s) on the long straight
/// (560 m to the braking point): every Commit condition holds on the first Pressure tick. The
/// gap is inside the tow (`g_close + 5 m` = 26 m at 50 m/s for the balanced driver); at the
/// rig's 50 m/s gate T's horizon leaves a narrow window (about 1 m of gap, 0.3 m/s of closing).
const COMMIT_GAP: f64 = 25.0;
const COMMIT_CLOSING: f64 = 4.4;
const COMMIT_LEAD_V: f64 = EGO_V - COMMIT_CLOSING;

#[test]
fn a_commit_is_issued_when_the_gain_a_side_and_gates_g_and_t_allow_it() {
    let fx = Fx::new();
    let mut sim = PassSim::new(&fx, STRAIGHT_S, COMMIT_GAP, COMMIT_LEAD_V);
    let out = sim.tick();
    assert_eq!(sim.phase(), Some(EngagementPhase::Commit));
    let c = sim.counters();
    assert_eq!((c.commits, c.commit_evaluations), (1, 1));
    let a = sim.attempt();
    let hl_sum = 2.0 * fx.half_length;
    // The numbers behind the decision are the contract's.
    assert_eq!(
        a.required_gain.to_bits(),
        required_gain(COMMIT_GAP, hl_sum).to_bits()
    );
    assert!(gain_reachable(a.required_gain, a.predicted_gain));
    assert!(
        (a.closing_1s - COMMIT_CLOSING).abs() < 1e-9,
        "{}",
        a.closing_1s
    );
    assert!(a.dv_slip >= 0.0 && a.dv_slip < 2.0, "{}", a.dv_slip);
    let margin = margin_commit(fx.model.aggression);
    let t_brake = a.d_brake / EGO_V;
    assert_eq!(
        a.predicted_gain.to_bits(),
        predicted_gain(a.closing_1s, t_brake, margin).to_bits()
    );
    // The distance rule: d_brake >= L_out + d_complete.
    assert!(a.d_brake >= a.l_out + d_complete(hl_sum), "{a:?}");
    // The side is the lead's line plus or minus (projected half widths + s_min).
    let q = out.target.expect("pull-out target");
    let d_lat = 2.0 * fx.half_width + s_min(fx.model.risk_tolerance);
    assert!((q.abs() - d_lat).abs() < 1e-9, "q {q} vs {d_lat}");
    let side = if q > 0.0 {
        EngagementSide::Left
    } else {
        EngagementSide::Right
    };
    assert_eq!(a.side, side);
    assert_eq!(sim.rig.machine.belief().unwrap().side, Some(side));
    // Both sides have room on this straight: the inside of the next corner.
    let brake = fx.track.wrap_s(STRAIGHT_S + a.d_brake);
    assert_eq!(
        side,
        corner_inside_side(&fx.track, &fx.speed_profile, &fx.trajectory, brake)
    );
    // Pressure's rule is off; the lateral target is the only request.
    assert_eq!(out.pressure_hold, None);
    let info = sim.rig.machine.status().pass.expect("latched pass");
    assert_eq!(info.q_target, q);
    assert!(!info.interrupted && !info.returning);
}

#[test]
fn no_commit_while_the_required_gain_exceeds_the_predicted_gain() {
    let fx = Fx::new();
    // In the tow, with a closing of 2 m/s: required 34.7 m against a predicted 12.4 m.
    let mut sim = PassSim::new(&fx, STRAIGHT_S, COMMIT_GAP, EGO_V - 2.0);
    for _ in 0..30 {
        sim.tick();
    }
    let c = sim.counters();
    assert_eq!(c.commits, 0);
    assert!(c.commit_gain_short > 0 && c.commit_evaluations >= c.commit_gain_short);
    assert_eq!(c.commit_not_in_tow, 0);
    assert!(sim.phase().is_some_and(EngagementPhase::in_pressure));
    // A lead as fast as the ego (no closing) never reaches it either.
    let mut sim = PassSim::new(&fx, STRAIGHT_S, COMMIT_GAP, EGO_V - 0.5);
    for _ in 0..30 {
        sim.tick();
    }
    assert_eq!(sim.counters().commits, 0);
}

/// P5-2 Amendment 1, item 2: the gain condition is the measured closing only. At a closing of
/// 3.5 m/s the old formula `(closing + dv_slip) t_brake - margin` (39.8 m against 34.7 m
/// required) would commit; the amended `closing t_brake - margin` (29.2 m) refuses. The
/// slipstream benefit stays in the telemetry of an attempt that does commit.
#[test]
fn the_gain_condition_uses_the_measured_closing_only() {
    let fx = Fx::new();
    let hl_sum = 2.0 * fx.half_length;
    let closing = 3.5;
    let v_lead = EGO_V - closing;
    let dv_slip = slipstream_speed_benefit(
        EGO_V,
        slipstream_wake_factor(COMMIT_GAP, 0.0, EGO_V, v_lead),
    );
    assert!(dv_slip > 0.5, "the benefit is real: {dv_slip}");
    let d_brake = next_straight(&fx.track, &fx.speed_profile, STRAIGHT_S).length_m;
    let t_brake = d_brake / EGO_V;
    let margin = margin_commit(fx.model.aggression);
    let required = required_gain(COMMIT_GAP, hl_sum);
    assert!(
        required <= (closing + dv_slip) * t_brake - margin,
        "old rule commits"
    );
    assert!(required > closing * t_brake - margin, "new rule refuses");
    let mut sim = PassSim::new(&fx, STRAIGHT_S, COMMIT_GAP, v_lead);
    for _ in 0..10 {
        sim.tick();
    }
    let c = sim.counters();
    assert_eq!(
        (c.commits, c.commit_not_in_tow, c.commit_gate_t_blocked),
        (0, 0, 0)
    );
    assert!(c.commit_gain_short >= 10, "{c:?}");
    // The attempt that commits carries dv_slip as telemetry, not in the prediction.
    let mut sim = PassSim::new(&fx, STRAIGHT_S, COMMIT_GAP, COMMIT_LEAD_V);
    sim.tick();
    let a = sim.attempt();
    assert!(a.dv_slip > 0.5, "{}", a.dv_slip);
    assert_eq!(
        a.predicted_gain.to_bits(),
        (a.closing_1s * (a.d_brake / EGO_V) - margin).to_bits()
    );
}

/// P5-2 Amendment 1, item 1: Commit requires the centre gap to be at most `g_close + 5 m`.
#[test]
fn no_commit_outside_the_tow_and_the_boundary_is_inclusive() {
    let fx = Fx::new();
    let limit = close_gap(EGO_V, fx.model.aggression) + TOW_MARGIN_M;
    assert!((limit - 26.0).abs() < 1e-9, "{limit}");
    assert!(in_tow(limit, EGO_V, fx.model.aggression));
    assert!(in_tow(limit - 1.0e-9, EGO_V, fx.model.aggression));
    assert!(!in_tow(limit + 1.0e-9, EGO_V, fx.model.aggression));
    assert!(!in_tow(f64::NAN, EGO_V, fx.model.aggression));
    // The limit follows the speed through g_close = MIN_GAP_M + T_close v.
    let at30 = close_gap(30.0, 0.5) + TOW_MARGIN_M;
    assert!(in_tow(at30, 30.0, 0.5) && !in_tow(at30 + 0.1, 30.0, 0.5));
    // Just outside the tow: 0.5 m too far. A closing of 30 m/s would make the gain trivial, so
    // only the tow refuses, before any other condition is counted.
    let mut out = PassSim::new(&fx, STRAIGHT_S, limit + 0.5, EGO_V - 30.0);
    out.tick();
    let c = out.counters();
    assert_eq!((c.commits, c.commit_not_in_tow), (0, 1), "{c:?}");
    assert_eq!(
        (
            c.commit_gain_short,
            c.commit_gate_t_blocked,
            c.commit_gate_g_blocked,
            c.commit_no_side
        ),
        (0, 0, 0, 0)
    );
    // Just inside: the tow does not refuse (another condition may).
    let mut inside = PassSim::new(&fx, STRAIGHT_S, limit - 0.5, EGO_V - 30.0);
    inside.tick();
    assert_eq!(inside.counters().commit_not_in_tow, 0);
    // A gap of 70 m with a healthy closing used to be a gain question; now it is the tow.
    let mut far = PassSim::new(&fx, STRAIGHT_S, 70.0, COMMIT_LEAD_V);
    for _ in 0..30 {
        far.tick();
    }
    let c = far.counters();
    assert_eq!(
        (c.commits, c.commit_not_in_tow, c.commit_gain_short),
        (0, 30, 0),
        "{c:?}"
    );
}

#[test]
fn no_commit_without_the_distance_to_the_braking_point() {
    let fx = Fx::new();
    let end = STRAIGHT_S + next_straight(&fx.track, &fx.speed_profile, STRAIGHT_S).length_m;
    let hl_sum = 2.0 * fx.half_length;
    // Closing 30 m/s with a lead 12 m ahead makes the gain trivially reachable, so only the
    // distance can refuse.
    let fast = EGO_V - 30.0;
    // (a) Closer to the braking point than d_complete (14.2 m).
    assert!(8.0 < d_complete(hl_sum));
    let mut sim = PassSim::new(&fx, end - 8.0, 12.0, fast);
    sim.tick();
    let c = sim.counters();
    assert_eq!(c.commits, 0);
    assert!(c.commit_too_late > 0, "{c:?}");
    // (b) Beyond d_complete but with less than L_out + d_complete.
    let mut sim = PassSim::new(&fx, end - 100.0, 12.0, fast);
    sim.tick();
    let c = sim.counters();
    assert_eq!(c.commits, 0);
    assert!(c.commit_short_after_side > 0, "{c:?}");
    assert_eq!(c.commit_too_late, 0);
    // (c) The boundary is L_out + d_complete: just beyond it the (gate-passing) pull-out may
    // start; just short of it the distance refuses.
    let k_end = end;
    let l_out = {
        let mut probe = PassSim::new(&fx, k_end - 100.0, 12.0, fast);
        probe.tick();
        // The pull-out would start from the ego's offset 0 toward q = lead line +- d_lat.
        let d_lat = 2.0 * fx.half_width + s_min(fx.model.risk_tolerance);
        offset_transition_length(d_lat, EGO_V, fx.model.reaction_time, &fx.envelope)
    };
    let need = l_out + d_complete(hl_sum);
    // Beyond it the distance does not refuse.
    let mut far = PassSim::new(&fx, end - (need + 8.0), 12.0, fast);
    far.tick();
    assert_eq!(far.counters().commit_short_after_side, 0);
    let mut short = PassSim::new(&fx, end - (need - 8.0), 12.0, fast);
    short.tick();
    assert_eq!(
        short.counters().commit_short_after_side,
        1,
        "{:?} need {need}",
        short.counters()
    );
    assert_eq!(short.counters().commits, 0);
}

#[test]
fn no_commit_in_a_corner_or_on_a_short_straight() {
    let fx = Fx::new();
    // The hairpin and the short straight after it are not pass straights.
    for s in [3300.0, 3450.0, 1900.0] {
        let mut sim = PassSim::new(&fx, s, COMMIT_GAP, EGO_V - 30.0);
        for _ in 0..5 {
            sim.tick();
        }
        let c = sim.counters();
        assert_eq!((c.commits, c.commit_evaluations), (0, 0), "s={s}");
    }
}

#[test]
fn gate_t_still_judges_the_lead_in_the_commit_but_with_the_lead_margins() {
    let fx = Fx::new();
    // Gain reachable and in the tow, but the lead at 22 m closing at 6 m/s reaches the
    // longitudinal box (sum of the half lengths plus the per-time reach) within the pull-out:
    // gate T refuses with the lead included.
    let mut sim = PassSim::new(&fx, STRAIGHT_S, 22.0, EGO_V - 6.0);
    for _ in 0..5 {
        sim.tick();
    }
    let c = sim.counters();
    assert_eq!(c.commits, 0);
    assert!(c.commit_gate_t_blocked > 0, "{c:?}");
    assert_eq!((c.commit_gain_short, c.commit_not_in_tow), (0, 0));
    assert_eq!(c.commit_gate_g_blocked, 0);
    // Only the speed differs from the committing scenario: the lead is what blocks.
    let mut sim = PassSim::new(&fx, STRAIGHT_S, COMMIT_GAP, COMMIT_LEAD_V);
    sim.tick();
    assert_eq!(sim.counters().commits, 1);
}

/// P5-2 Amendment 1, item 3: the lead's margin is the sum of the projected half lengths (the
/// standard gate adds 10 m), every other car keeps the standard gate. A second car placed
/// just behind the lead is refused by the standard margin where the lead alone commits.
#[test]
fn the_lead_margins_apply_to_the_lead_only() {
    let fx = Fx::new();
    let mut alone = PassSim::new(&fx, STRAIGHT_S, COMMIT_GAP, COMMIT_LEAD_V);
    alone.tick();
    assert_eq!(alone.counters().commits, 1);
    let mut with_other = PassSim::new(&fx, STRAIGHT_S, COMMIT_GAP, COMMIT_LEAD_V);
    with_other
        .extra
        .push((2, STRAIGHT_S + COMMIT_GAP - 8.0, 0.0, COMMIT_LEAD_V));
    with_other.tick();
    let c = with_other.counters();
    assert_eq!(c.commits, 0, "{c:?}");
    assert!(c.commit_gate_t_blocked > 0, "{c:?}");
}

#[test]
fn the_commit_takes_the_only_side_with_room_even_when_the_other_is_the_inside() {
    let fx = Fx::new();
    let end = STRAIGHT_S + next_straight(&fx.track, &fx.speed_profile, STRAIGHT_S).length_m;
    let inside = corner_inside_side(
        &fx.track,
        &fx.speed_profile,
        &fx.trajectory,
        fx.track.wrap_s(end),
    );
    // Put the lead near the limit on the inside, so the inside side has no room.
    let sign = if inside == EngagementSide::Left {
        1.0
    } else {
        -1.0
    };
    let lead_s = STRAIGHT_S + COMMIT_GAP;
    let (right, left) = fx.corridor.limit_bounds(lead_s);
    let edge = if sign > 0.0 { left } else { right };
    let q_wide = edge - fx.trajectory.t_at(lead_s) - sign * 0.2;
    let mut rig = Rig::new(&fx);
    let mut k = Tk::at(STRAIGHT_S, COMMIT_GAP, COMMIT_LEAD_V);
    k.cars[0].2 = q_wide;
    // The ego sits 1.5 m from the lead's line toward the middle (inside the lane filter).
    k.ego_q = q_wide - sign * 1.5;
    let out = rig.run(&k, PRESSURE_AT + 1);
    let c = rig.machine.status().counters;
    // The side away from the edge is the one that has room.
    if c.commits == 1 {
        let a = rig.machine.attempts()[0];
        let want = if sign > 0.0 {
            EngagementSide::Right
        } else {
            EngagementSide::Left
        };
        assert_eq!(a.side, want, "the inside has no room: {out:?}");
    } else {
        // The pull-out may still be refused by a gate; then it must say which.
        assert!(
            c.commit_gate_g_blocked + c.commit_gate_t_blocked + c.commit_no_side > 0,
            "{c:?}"
        );
    }
}

/// A fixture whose reference line is `t = slope * s` (zero curvature) on the same corridor,
/// profile and car: the line drifts toward the left limit along the straight.
fn drifting_fx(slope: f64) -> Fx {
    let mut fx = Fx::new();
    fx.trajectory = Trajectory::linear_for_test(&fx.track, 2.0, slope);
    fx
}

#[test]
fn a_side_must_keep_the_body_inside_the_limits_over_the_whole_span_to_the_braking_point() {
    // Race-level regression ruling: the reference line drifts left by 0.005 m per m, so the
    // inside (left) side has room for the first ~200 m but its hold leaves `limit - 1 m`
    // before the braking point; the right side keeps room all along.
    let fx = drifting_fx(0.005);
    let end = STRAIGHT_S + next_straight(&fx.track, &fx.speed_profile, STRAIGHT_S).length_m;
    let inside = corner_inside_side(
        &fx.track,
        &fx.speed_profile,
        &fx.trajectory,
        fx.track.wrap_s(end),
    );
    assert_eq!(
        inside,
        EngagementSide::Left,
        "the inside is the drifting side"
    );
    let mut sim = PassSim::new(&fx, STRAIGHT_S, COMMIT_GAP, COMMIT_LEAD_V);
    let out = sim.tick();
    assert_eq!(
        sim.phase(),
        Some(EngagementPhase::Commit),
        "{:?}",
        sim.counters()
    );
    let a = sim.attempt();
    assert_eq!(
        a.side,
        EngagementSide::Right,
        "the left hold leaves the limits ahead"
    );
    assert!(out.target.expect("target") < 0.0);
    // The left hold really leaves `limit - 1 m` after the old probe length.
    let q_left = 2.0 * fx.half_width + s_min(fx.model.risk_tolerance);
    let t_end = fx.trajectory.t_at(end) + q_left + fx.half_width + 1.0;
    assert!(t_end > fx.corridor.limit_bounds(end).1, "{t_end}");
    let probe_end = STRAIGHT_S + a.l_out + d_complete(2.0 * fx.half_length) + PROBE_M;
    let t_probe = fx.trajectory.t_at(probe_end) + q_left + fx.half_width + 1.0;
    assert!(t_probe < fx.corridor.limit_bounds(probe_end).1, "{t_probe}");

    // With no drift both sides pass the span: the inside (left) side is taken.
    let flat = Fx::new();
    let mut base = PassSim::new(&flat, STRAIGHT_S, COMMIT_GAP, COMMIT_LEAD_V);
    base.tick();
    assert_eq!(base.attempt().side, EngagementSide::Left);
}

#[test]
fn gate_g_on_the_remaining_span_is_revalidated_every_tick_and_a_failure_aborts() {
    let fx = Fx::new();
    // The line later drifts by 0.01 m per m: the held offset would leave the limits ahead.
    let bad = drifting_fx(0.01);
    let mut sim = PassSim::new(&fx, STRAIGHT_S, COMMIT_GAP, COMMIT_LEAD_V);
    sim.tick();
    assert_eq!(sim.phase(), Some(EngagementPhase::Commit));
    // Negative control: unchanged geometry keeps the pass going tick after tick.
    for _ in 0..120 {
        sim.tick();
        assert_eq!(sim.counters().commit_span_aborts, 0);
        assert!(matches!(
            sim.phase(),
            Some(EngagementPhase::Commit | EngagementPhase::Alongside)
        ));
    }
    assert_eq!(sim.counters().aborts, 0);
    // The geometry ahead changes: gate G fails on the remaining span, the pass aborts.
    sim.rig.fx = &bad;
    sim.tick();
    let c = sim.counters();
    assert_eq!((c.commit_span_aborts, c.aborts), (1, 1), "{c:?}");
    assert_eq!(sim.phase(), Some(EngagementPhase::Aborted));
    assert!(sim.attempt().abort_tick.is_some());
}

// ------------------------------------------------- Alongside, Resolve and the return

/// The Commit scenario with the lead dropping back by 10 m/s once the pull-out has finished
/// (what the tow and the clear air give a real attacker): the pass runs well before the abort
/// station, and no settling interrupts the pull-out.
fn passing_sim(fx: &Fx) -> PassSim<'_> {
    let mut sim = PassSim::new(fx, STRAIGHT_S, COMMIT_GAP, COMMIT_LEAD_V);
    sim.tick();
    assert_eq!(sim.phase(), Some(EngagementPhase::Commit));
    let track = &fx.track;
    let moved = sim.until(60 * 10, |s| {
        s.rig
            .planner
            .lateral_path()
            .is_some_and(|(_, p)| p.is_complete(track, track.wrap_s(s.s)))
    });
    assert!(moved, "the pull-out finishes");
    assert_eq!(sim.counters().settlings, 0);
    sim.lead_v = EGO_V - 10.0;
    sim
}

#[test]
fn a_full_pass_runs_commit_alongside_resolve_and_a_checked_return() {
    let fx = Fx::new();
    let mut sim = passing_sim(&fx);
    let done = sim.until(60 * 40, |s| s.counters().passes_completed == 1);
    assert!(
        done,
        "the pass completes: {:?} {:?}",
        sim.phases,
        sim.counters()
    );
    // Phases in order.
    let order: Vec<EngagementPhase> = sim.phases.iter().copied().filter(|p| p.in_pass()).collect();
    assert_eq!(
        order,
        vec![
            EngagementPhase::Commit,
            EngagementPhase::Alongside,
            EngagementPhase::Resolve
        ]
    );
    let a = sim.attempt();
    assert_eq!(a.outcome, Some(PassOutcome::Completed));
    assert!(a.alongside_tick.unwrap() > a.commit_tick);
    assert!(a.resolve_tick.unwrap() > a.alongside_tick.unwrap());
    assert!(a.return_tick.unwrap() >= a.resolve_tick.unwrap());
    assert!(a.end_tick.unwrap() > a.return_tick.unwrap());
    assert_eq!((a.abort_tick, a.abort_late), (None, false));
    let c = sim.counters();
    assert_eq!((c.commits, c.aborts, c.aborts_late), (1, 0, 0));
    // The belief ended without a drop; the ego is ahead on the racing line again.
    assert_eq!(sim.rig.machine.belief(), None);
    assert_eq!(c.beliefs_dropped, 0);
    assert!(sim.q().abs() < 1e-9, "q {}", sim.q());
    // The lateral motion was always a LateralPath within the heading limit, in small steps.
    assert!(sim.max_heading_add <= 0.15, "{}", sim.max_heading_add);
    assert!(sim.max_step_q < 0.12, "{}", sim.max_step_q);
    // The lead is behind the ego.
    assert!(fx.track.signed_delta_s(sim.s, sim.lead_s) < 0.0);
}

#[test]
fn the_phase_changes_happen_at_the_contract_distances() {
    let fx = Fx::new();
    let mut sim = passing_sim(&fx);
    let hl_sum = 2.0 * fx.half_length;
    assert_eq!(sim.phase(), Some(EngagementPhase::Commit));
    // Commit lasts until the cars overlap: gap <= sum(hl).
    sim.until(60 * 20, |s| s.phase() != Some(EngagementPhase::Commit));
    assert_eq!(sim.phase(), Some(EngagementPhase::Alongside));
    let gap = fx.track.signed_delta_s(sim.s, sim.lead_s);
    assert!(gap <= hl_sum && gap > hl_sum - 1.0, "gap {gap}");
    // Alongside lasts until ahead by sum(hl) + 5 m.
    sim.until(60 * 20, |s| s.phase() != Some(EngagementPhase::Alongside));
    assert_eq!(sim.phase(), Some(EngagementPhase::Resolve));
    let gap = fx.track.signed_delta_s(sim.s, sim.lead_s);
    assert!(
        gap <= -(hl_sum + RESOLVE_AHEAD_MARGIN_M) && gap > -(hl_sum + RESOLVE_AHEAD_MARGIN_M) - 1.0,
        "gap {gap}"
    );
}

#[test]
fn the_alongside_offset_is_held_and_the_return_waits_for_gate_t_and_the_overlap_rule() {
    let fx = Fx::new();
    let mut sim = passing_sim(&fx);
    let q_target = sim.rig.machine.status().pass.unwrap().q_target;
    sim.until(60 * 20, |s| s.phase() == Some(EngagementPhase::Resolve));
    // In Resolve the side is still held (target = q_target) until the return is approved.
    assert_eq!(sim.last_out.target, Some(q_target));
    assert_eq!(sim.counters().returns_started, 0);
    // The lead is still within sum(pl) + 10 m behind, and gate T refuses (lead not exempt):
    // the return is not approved at the Resolve tick. It is approved only later, once the
    // lead is far enough behind.
    sim.until(60 * 20, |s| s.counters().returns_started == 1);
    let gap = fx.track.signed_delta_s(sim.s, sim.lead_s);
    assert!(
        gap < -(2.0 * fx.half_length + RESOLVE_AHEAD_MARGIN_M),
        "the return waited: gap {gap}"
    );
    let a = sim.attempt();
    assert!(a.return_tick.unwrap() > a.resolve_tick.unwrap());
    // From the approval on, the target is released to the scenario offset (the racing line).
    assert_eq!(sim.last_out.target, None);
}

#[test]
fn a_car_beside_on_the_return_side_stops_the_return_from_starting() {
    let fx = Fx::new();
    let mut sim = passing_sim(&fx);
    sim.until(60 * 20, |s| s.phase() == Some(EngagementPhase::Resolve));
    // A third car alongside the ego, on the racing line (the return side), at its speed.
    let (s_ego, v) = (sim.s, sim.ego_v);
    sim.extra.push((2, s_ego - 3.0, 0.0, v));
    for _ in 0..240 {
        sim.tick();
        // Keep it alongside the ego as it moves (same speed, fixed offset behind).
        sim.extra[0].1 = fx.track.wrap_s(sim.s - 3.0);
    }
    assert_eq!(sim.phase(), Some(EngagementPhase::Resolve));
    assert_eq!(
        sim.counters().returns_started,
        0,
        "never return into a car beside"
    );
    assert_eq!(
        sim.last_out.target,
        Some(sim.rig.machine.status().pass.unwrap().q_target)
    );
    // It drops away: the return starts.
    sim.extra.clear();
    let ok = sim.until(60 * 10, |s| s.counters().returns_started == 1);
    assert!(ok);
}

#[test]
fn a_gate_t_failure_on_the_moving_path_installs_a_settling_and_holds_the_settled_offset() {
    let fx = Fx::new();
    let mut sim = PassSim::new(&fx, STRAIGHT_S, COMMIT_GAP, COMMIT_LEAD_V);
    sim.tick();
    assert_eq!(sim.phase(), Some(EngagementPhase::Commit));
    let q_target = sim.rig.machine.status().pass.unwrap().q_target;
    // Let the pull-out move a little.
    for _ in 0..20 {
        sim.tick();
    }
    assert!(sim.q().abs() > 0.01 && sim.q().abs() < q_target.abs());
    // A slow third car appears on the target line 30 m ahead of the ego.
    let s_ego = sim.s;
    sim.extra.push((2, s_ego + 30.0, q_target, 20.0));
    sim.tick();
    let c = sim.counters();
    assert_eq!(c.settlings, 1, "{c:?}");
    assert_eq!(sim.attempt().settlings, 1);
    let info = sim.rig.machine.status().pass.unwrap();
    assert!(info.interrupted);
    // The Planner holds the settled offset: the target handed on is that offset, not the
    // original side, and no unchecked new path to q_target starts when the settling ends.
    let held = sim.last_out.target.expect("hold target");
    assert!(held.abs() < q_target.abs() + 1.0e-9);
    for _ in 0..240 {
        sim.tick();
    }
    let (_, path) = sim.rig.planner.lateral_path().expect("a path");
    assert!(path.is_complete(&fx.track, fx.track.wrap_s(sim.s)));
    assert!(
        (path.target() - held).abs() < 1.0,
        "target {} held {held}",
        path.target()
    );
    assert!(
        path.target().abs() < q_target.abs() - 0.01,
        "no unchecked resume"
    );
    assert!(sim.max_heading_add <= 0.15);
}

/// P5-2 Amendment 1, item 3: while the pull-out still moves in Commit, the lead is judged
/// with the margin `sum(projected hl)` (no +10 m). With the lead held 12 m ahead at the ego's
/// speed (inside the standard `sum(hl) + 10 m` = 19.4 m, outside `sum(hl)` = 4.7 m) the
/// standard margin would interrupt the pull-out with a settling; the lead margin does not.
#[test]
fn revalidation_in_commit_judges_the_lead_with_the_lead_margins() {
    let fx = Fx::new();
    let mut sim = PassSim::new(&fx, STRAIGHT_S, COMMIT_GAP, COMMIT_LEAD_V);
    sim.tick();
    assert_eq!(sim.phase(), Some(EngagementPhase::Commit));
    // Hold the closing at zero so the lead stays at a fixed distance inside the standard
    // margin (sum(hl) + 10 m = 19.4 m) but outside the lead margin (sum(hl) = 4.7 m + reach).
    sim.lead_v = sim.ego_v;
    sim.lead_s = fx.track.wrap_s(sim.s + 12.0);
    for _ in 0..90 {
        sim.tick();
        sim.lead_s = fx.track.wrap_s(sim.s + 12.0);
    }
    let c = sim.counters();
    assert_eq!(c.settlings, 0, "{c:?}");
    assert!(!sim.rig.machine.status().pass.unwrap().interrupted);
}

// ----------------------------------------------------------------------- Abort

/// A pass whose lead keeps pace from the Commit on: the closing is gone, the cars never
/// overlap and the ego is still behind at the abort station.
fn aborting_sim_behind(fx: &Fx) -> PassSim<'_> {
    let mut sim = PassSim::new(fx, STRAIGHT_S, COMMIT_GAP, COMMIT_LEAD_V);
    sim.tick();
    assert_eq!(sim.phase(), Some(EngagementPhase::Commit));
    sim.lead_v = sim.ego_v;
    sim
}

/// A pass whose lead keeps pace once the cars are side by side: the ego never gets ahead,
/// so it is still alongside at the abort station.
fn aborting_sim(fx: &Fx) -> PassSim<'_> {
    let mut sim = PassSim::new(fx, STRAIGHT_S, COMMIT_GAP, COMMIT_LEAD_V);
    sim.tick();
    assert_eq!(sim.phase(), Some(EngagementPhase::Commit));
    sim.until(60 * 20, |s| s.phase() == Some(EngagementPhase::Alongside));
    assert_eq!(sim.phase(), Some(EngagementPhase::Alongside));
    // The lead speeds up to the ego's speed: nobody gains on anybody.
    sim.lead_v = sim.ego_v;
    sim
}

#[test]
fn the_abort_happens_at_the_abort_station_and_lifts_to_the_lead_speed_minus_five() {
    let fx = Fx::new();
    let mut sim = aborting_sim_behind(&fx);
    let info = sim.rig.machine.status().pass.unwrap();
    let ok = sim.until(60 * 40, |s| s.phase() == Some(EngagementPhase::Aborted));
    assert!(ok, "{:?}", sim.counters());
    // The abort station: s_brake - L_ret - 5 m - d_drop, d_drop = v (2 sum(hl) + 5 m) / 5 m/s
    // (P5-2 Amendment 1, item 4). The decision is taken before the tick's advance, so the
    // position after the tick is one step (50/60 m) further on.
    let hl_sum = 2.0 * fx.half_length;
    let d_drop = EGO_V * (2.0 * hl_sum + 5.0) / 5.0;
    assert!((d_drop - 144.4).abs() < 0.5, "{d_drop}");
    let station = info.l_ret + ABORT_STATION_MARGIN_M + d_drop;
    let d_brake = fx.track.signed_delta_s(sim.s, info.s_brake) + EGO_V * SIM_DT;
    assert!(
        d_brake <= station + 1e-9 && d_brake > station - 1.0,
        "d_brake {d_brake} station {station} l_ret {}",
        info.l_ret
    );
    let c = sim.counters();
    assert_eq!((c.aborts, c.aborts_late), (1, 0));
    // The cap starts at the present speed and ramps to v_lead - 5 m/s at 6 m/s^2.
    let first = sim.last_out.speed_cap.expect("cap");
    assert!(
        (EGO_V - ABORT_RAMP_MPS2 * SIM_DT - 1e-9..=EGO_V).contains(&first),
        "{first}"
    );
    let mut prev = first;
    for _ in 0..120 {
        let out = sim.tick();
        let cap = out.speed_cap.expect("cap while Aborted");
        assert!(cap <= prev + 1e-12 && prev - cap <= ABORT_RAMP_MPS2 * SIM_DT + 1e-9);
        assert!(cap >= sim.lead_v - ABORT_LIFT_MPS - 1e-9);
        prev = cap;
    }
    assert!((prev - (sim.lead_v - ABORT_LIFT_MPS)).abs() < 1e-9);
    // The Pressure rule and the pass pace are off while Aborted.
    assert_eq!(sim.last_out.pressure_hold, None);
}

/// P5-2 Amendment 1, item 4: the pure formulas of the earlier abort station.
#[test]
fn the_abort_drop_time_and_distance_follow_the_amendment() {
    // t_drop = (2 sum(hl) + 5 m) / (5 m/s).
    assert_eq!(abort_drop_time(4.72), (2.0 * 4.72 + 5.0) / 5.0);
    assert_eq!(abort_drop_time(0.0), 1.0);
    // d_drop = v t_drop, never negative.
    assert_eq!(
        abort_drop_distance(50.0, 4.72),
        50.0 * abort_drop_time(4.72)
    );
    assert_eq!(abort_drop_distance(0.0, 4.72), 0.0);
    assert_eq!(abort_drop_distance(-3.0, 4.72), 0.0);
    // The constants of the amendment.
    assert_eq!((ABORT_LIFT_MPS, ABORT_RAMP_MPS2), (5.0, 6.0));
    assert_eq!((ABORT_STATION_MARGIN_M, TOW_MARGIN_M), (5.0, 5.0));
}

/// The abort does not start before the station: a pass that is still going (the closing
/// holds) is not aborted at the old station either; a pass that is behind at the new station
/// aborts there and not one tick earlier.
#[test]
fn the_abort_does_not_start_before_the_earlier_station() {
    let fx = Fx::new();
    let mut sim = aborting_sim_behind(&fx);
    let info = sim.rig.machine.status().pass.unwrap();
    let hl_sum = 2.0 * fx.half_length;
    loop {
        sim.tick();
        // The decision is taken before the tick's advance.
        let d_brake = fx.track.signed_delta_s(sim.s, info.s_brake) + EGO_V * SIM_DT;
        let station = info.l_ret + ABORT_STATION_MARGIN_M + abort_drop_distance(EGO_V, hl_sum);
        if sim.phase() == Some(EngagementPhase::Aborted) {
            assert!(d_brake <= station);
            break;
        }
        assert!(
            d_brake > station,
            "not aborted at {d_brake} (station {station})"
        );
        assert!(d_brake > 0.0);
    }
}

/// P5-2 Amendment 1, item 4: an attacker still alongside at the new abort station lifts
/// and is no longer overlapping (the return rule: sum of the half lengths plus 10 m) before
/// the old station `s_brake - L_ret - 5 m`.
#[test]
fn an_attacker_alongside_at_the_abort_station_drops_behind_before_the_old_station() {
    let fx = Fx::new();
    let mut sim = aborting_sim(&fx);
    let info = sim.rig.machine.status().pass.unwrap();
    assert!(sim.until(60 * 40, |s| s.phase() == Some(EngagementPhase::Aborted)));
    let hl_sum = 2.0 * fx.half_length;
    let overlap_m = hl_sum + 10.0;
    // At the abort the cars overlap (the ego alongside, lead ahead by less than sum(hl)).
    let gap = fx.track.signed_delta_s(sim.s, sim.lead_s);
    assert!(gap < overlap_m, "overlapping at the abort: {gap}");
    let old_station = info.l_ret + ABORT_STATION_MARGIN_M;
    assert!(sim.until(60 * 20, |s| {
        fx.track.signed_delta_s(s.s, info.s_brake) <= old_station
    }));
    let gap = fx.track.signed_delta_s(sim.s, sim.lead_s);
    assert!(
        gap > overlap_m,
        "behind and clear at the old station: {gap}"
    );
    assert_eq!(sim.counters().aborts_late, 0);
}

#[test]
fn the_abort_returns_behind_never_while_overlapping_and_resumes_pressure_after_three_seconds() {
    let fx = Fx::new();
    let mut sim = aborting_sim_behind(&fx);
    // Never approve a return while the lead overlaps (sum(pl) + 10 m).
    let overlap_m = 2.0 * fx.half_length + 10.0;
    let mut returned_at_gap = None;
    let mut pressure_at = None;
    for _ in 0..60 * 60 {
        let before = sim.counters().returns_started;
        sim.tick();
        if sim.counters().returns_started > before {
            returned_at_gap = Some(fx.track.signed_delta_s(sim.s, sim.lead_s));
        }
        if sim.phase() == Some(EngagementPhase::Pressure) {
            pressure_at = Some(sim.rig.tick - 1);
            break;
        }
    }
    let gap = returned_at_gap.expect("a checked return behind the lead");
    assert!(
        gap > overlap_m,
        "the return started with the lead {gap} m ahead"
    );
    let a = sim.attempt();
    let at = pressure_at.expect("back to Pressure");
    assert!(
        at - a.abort_tick.unwrap() >= ABORT_DWELL_TICKS,
        "dwell {} ticks",
        at - a.abort_tick.unwrap()
    );
    assert_eq!(a.outcome, Some(PassOutcome::AbortedToPressure));
    assert!(!a.abort_late);
    // The cap is gone and the lateral state is back on the racing line.
    assert_eq!(sim.last_out.speed_cap, None);
    assert!(sim.q().abs() < 1e-9);
    assert!(sim.rig.machine.status().pass.is_none());
    assert!(sim.max_heading_add <= 0.15);
    assert_eq!(sim.counters().aborts_late, 0);
}

#[test]
fn an_abort_never_returns_while_the_opponent_overlaps_on_the_return_side() {
    let fx = Fx::new();
    let mut sim = aborting_sim(&fx);
    // Side by side at the abort station: no return may start while the overlap lasts.
    sim.obey_cap = false;
    let ok = sim.until(60 * 40, |s| s.phase() == Some(EngagementPhase::Aborted));
    assert!(ok);
    let overlap_m = 2.0 * fx.half_length + 10.0;
    for _ in 0..120 {
        sim.tick();
        let gap = fx.track.signed_delta_s(sim.s, sim.lead_s);
        if gap.abs() <= overlap_m {
            assert_eq!(
                sim.counters().returns_started,
                0,
                "returned while overlapping"
            );
        }
    }
    assert_eq!(sim.counters().returns_started, 0);
    assert!(!sim.rig.machine.status().pass.unwrap().returning);
    // The held target is still the pass side.
    let q = sim.rig.machine.status().pass.unwrap().q_target;
    assert_eq!(sim.last_out.target, Some(q));
}

#[test]
fn an_overlap_that_persists_to_the_braking_point_is_counted_as_abort_late_once() {
    let fx = Fx::new();
    let mut sim = aborting_sim(&fx);
    // The ego ignores the cap (a car that cannot lift): the overlap persists.
    sim.obey_cap = false;
    sim.until(60 * 40, |s| s.phase() == Some(EngagementPhase::Aborted));
    let info = sim.rig.machine.status().pass.unwrap();
    assert_eq!(
        sim.counters().aborts_late,
        0,
        "not late at the abort station"
    );
    // Run through the braking point of the straight and beyond.
    sim.until(60 * 30, |s| {
        fx.track.signed_delta_s(s.s, info.s_brake) < -20.0
    });
    let c = sim.counters();
    assert_eq!(c.aborts_late, 1, "{c:?}");
    assert!(sim.attempt().abort_late);
    // It is counted once per attempt, not once per tick.
    for _ in 0..60 {
        sim.tick();
    }
    assert_eq!(sim.counters().aborts_late, 1);
    assert_eq!(c.aborts, 1);
}

// ------------------------------------------- priority and lapped opponents

#[test]
fn a_higher_priority_owner_ends_a_pass_and_releases_every_request() {
    let fx = Fx::new();
    for phase_goal in [EngagementPhase::Commit, EngagementPhase::Alongside] {
        let mut sim = PassSim::new(&fx, STRAIGHT_S, COMMIT_GAP, COMMIT_LEAD_V);
        sim.until(60 * 20, |s| s.phase() == Some(phase_goal));
        assert_eq!(sim.phase(), Some(phase_goal));
        sim.suppressed = true;
        let out = sim.tick();
        assert_eq!(out, EngagementOutput::NONE, "{phase_goal:?}");
        assert_eq!(sim.phase(), Some(EngagementPhase::Assess));
        let c = sim.counters();
        assert_eq!((c.passes_dropped, c.passes_completed), (1, 0));
        assert_eq!(sim.attempt().outcome, Some(PassOutcome::Suppressed));
        assert!(sim.rig.machine.status().pass.is_none());
        assert_eq!(sim.rig.machine.belief().unwrap().side, None);
    }
    // An abort cap is released too.
    let mut sim = aborting_sim_behind(&fx);
    sim.until(60 * 40, |s| s.phase() == Some(EngagementPhase::Aborted));
    assert!(sim.last_out.speed_cap.is_some());
    sim.suppressed = true;
    let out = sim.tick();
    assert_eq!(out.speed_cap, None);
    assert_eq!(out.target, None);
}

#[test]
fn a_pass_against_a_car_that_becomes_lapped_ends_and_never_restarts() {
    let fx = Fx::new();
    let mut sim = PassSim::new(&fx, STRAIGHT_S, COMMIT_GAP, COMMIT_LEAD_V);
    sim.until(60 * 20, |s| s.phase() == Some(EngagementPhase::Alongside));
    sim.lapped = true;
    let out = sim.tick();
    assert_eq!(out, EngagementOutput::NONE);
    assert_eq!(sim.rig.machine.belief(), None);
    assert_eq!(sim.attempt().outcome, Some(PassOutcome::Lost));
    assert_eq!(sim.counters().passes_dropped, 1);
    for _ in 0..PRESSURE_AT {
        sim.tick();
    }
    assert_eq!(sim.counters().commits, 1);
}

// ---------------------------------------------- the Planner's pass pace and extra gap

/// One `Planner::update` at 40 m/s in `mode` with the lead `gap_m` ahead closing at `closing`
/// m/s, with `pass_pace`.
fn pass_target_speed(fx: &Fx, pace: Option<bool>, mode: DriverMode, gap_m: f64, rel: f64) -> f64 {
    let mut planner = Planner::new();
    planner.set_pass_pace(pace);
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

#[test]
fn the_pass_pace_drops_the_following_law_and_f1_only_when_laterally_clear() {
    let fx = Fx::new();
    // A lead 25 m ahead at 30 m/s (ego 40): the Following law holds the ego to its speed and
    // F-1 caps the closing.
    let (gap, rel) = (25.0, -10.0);
    let following = pass_target_speed(&fx, None, DriverMode::Following, gap, rel);
    let free_f1 = pass_target_speed(&fx, None, DriverMode::FreeAir, gap, rel);
    let not_clear = pass_target_speed(&fx, Some(false), DriverMode::Following, gap, rel);
    let clear = pass_target_speed(&fx, Some(true), DriverMode::Following, gap, rel);
    let no_gap_at_all = {
        // The same update without any perceived gap: the free speed.
        let mut p = Planner::new();
        p.update(
            &crate::decision::DriverIntent {
                mode: DriverMode::FreeAir,
                target_gap: 0.6,
                engagement: 1.0,
                risk_budget: 0.5,
                w_reference: 1.0,
                w_defensive: 0.0,
                w_overtake: 0.0,
                avoidance: None,
            },
            &PerceivedSelf {
                s: STRAIGHT_S,
                t: fx.trajectory.t_at(STRAIGHT_S),
                speed: 40.0,
                ..PerceivedSelf::zeroed()
            },
            &fx.trajectory,
            &fx.corridor,
            &fx.speed_profile,
            &fx.track,
            &fx.envelope,
            &fx.model,
            CONFIDENCE,
            None,
            0.0,
            sim_vehicle::AeroWake::NEUTRAL,
        )
        .v_target
    };
    // Without a pass pace the Following law binds (below F-1 alone).
    assert!(following < free_f1, "{following} vs {free_f1}");
    // Not laterally clear: no Following law, the F-1 cap stays.
    assert_eq!(not_clear.to_bits(), free_f1.to_bits());
    // Laterally clear: nothing against the lead at all.
    assert_eq!(clear.to_bits(), no_gap_at_all.to_bits());
    assert!(clear > not_clear);
}

#[test]
fn the_pressure_hold_gap_includes_the_exit_setup_extra() {
    // v_hold = v_lead + 0.6 (gap - g_close - extra); the band moves with g_close + extra.
    let fx = Fx::new();
    let v = 40.0;
    let g_close = MIN_GAP_M + T_CLOSE * v;
    let target = |extra: f64, gap: f64| {
        let mut planner = Planner::new();
        planner.set_pressure_hold(Some(T_CLOSE));
        planner.set_pressure_extra_gap(extra);
        let perceived = PerceivedSelf {
            s: STRAIGHT_S,
            t: fx.trajectory.t_at(STRAIGHT_S),
            speed: v,
            ..PerceivedSelf::zeroed()
        };
        planner
            .update(
                &crate::decision::DriverIntent {
                    mode: DriverMode::Following,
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
                    gap_s: gap,
                    relative_speed: 0.0,
                }),
                0.0,
                sim_vehicle::AeroWake::NEUTRAL,
            )
            .v_target
    };
    // Zero extra is bitwise the P5-1g rule.
    assert_eq!(
        target(0.0, g_close + 2.0).to_bits(),
        (v + 0.6 * 2.0).to_bits()
    );
    // A 6 m extra gap: the same gap is 4 m inside the new g_close and the hold is lower.
    assert_eq!(
        target(6.0, g_close + 2.0).to_bits(),
        (v + 0.6 * (2.0 - 6.0)).to_bits()
    );
    // The activation band moves with it (inclusive).
    let edge = g_close + 6.0 + HOLD_BAND_M;
    assert_eq!(
        target(6.0, edge).to_bits(),
        (v + 0.6 * HOLD_BAND_M).to_bits()
    );
    assert!(target(6.0, edge + 1.0e-9) > target(6.0, edge) + 0.5);
}
