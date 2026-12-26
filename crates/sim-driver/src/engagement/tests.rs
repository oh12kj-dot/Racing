//! Unit tests of the reduced engagement machine (ADR-0011 §5).

use super::*;
use crate::perception::NeighbourTruth;
use crate::snapshot::SnapshotBuffer;
use crate::traffic_view::TrafficNoise;
use sim_line::{Corridor, PerformanceEnvelope, Trajectory};
use sim_math::Rng;
use sim_track::load_track;
use sim_vehicle::VehicleParams;

const SPEC_JSON: &str = include_str!("../../../../assets/vehicles/gt_proto_a.spec.json");

struct Fx {
    track: Track,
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
        Fx { track, profile }
    }

    /// The view of an ego at `ego_s` seeing one car (id 1) `ds` ahead going `speed`.
    fn view(&self, ego_s: f64, ds: f64, speed: f64) -> TrafficView {
        let mut buf = SnapshotBuffer::new(0);
        let car = NeighbourTruth {
            withdrawn: false,
            s: self.track.wrap_s(ego_s + ds),
            t: 0.0,
            speed,
            id: 1,
            s_dot: speed,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.4,
            half_width: 0.95,
        };
        buf.push(0, 0, 2, &[car]);
        let mut noise = TrafficNoise::new([0.0; 5]);
        noise.perceive(&buf.snapshot(0), ego_s, &self.track, &mut Rng::from_seed(1))
    }

    fn a_corner_station(&self) -> f64 {
        (0..(self.track.length() / 5.0) as usize)
            .map(|k| k as f64 * 5.0)
            .find(|&s| corner_time(&self.track, &self.profile, s).is_some())
            .expect("the circuit has a corner")
    }

    /// A station that is not in a braking run (no corner at the station).
    fn a_straight_station(&self) -> f64 {
        (0..(self.track.length() / 5.0) as usize)
            .map(|k| k as f64 * 5.0)
            .find(|&s| corner_time(&self.track, &self.profile, s).is_none())
            .expect("the circuit has a straight")
    }
}

/// One tick of the machine with the ego at `ego_s`, speed `v`, and the car `ds` ahead
/// going `opp_speed`.
#[derive(Clone, Copy)]
struct Tick {
    ego_s: f64,
    v: f64,
    ds: f64,
    opp_speed: f64,
    lead: Option<u32>,
    bound: bool,
    suppressed: bool,
    laps_down: bool,
}

struct Run<'a> {
    fx: &'a Fx,
    m: EngagementMachine,
    tick: u64,
    /// The normal-law held-up evidence (5.1); `None`: the same as the tick's `bound`.
    normal_bound: Option<bool>,
}

impl<'a> Run<'a> {
    fn new(fx: &'a Fx) -> Run<'a> {
        Run {
            fx,
            m: EngagementMachine::new(),
            tick: 0,
            normal_bound: None,
        }
    }

    fn step(&mut self, t: Tick) -> Option<Pressure> {
        let view = self.fx.view(t.ego_s, t.ds, t.opp_speed);
        let perceived = PerceivedSelf {
            s: t.ego_s,
            speed: t.v,
            ..PerceivedSelf::zeroed()
        };
        let mode = if t.lead.is_some() {
            DriverMode::Following
        } else {
            DriverMode::FreeAir
        };
        let out = self.m.step(&EngagementInput {
            tick: self.tick,
            early_field: false,
            mode,
            lead: t.lead,
            suppressed: t.suppressed,
            scenario_move: false,
            view: &view,
            perceived: &perceived,
            track: &self.fx.track,
            speed_profile: &self.fx.profile,
            gap_speeds: if t.bound {
                (50.0, 30.0)
            } else {
                (50.0, f64::INFINITY)
            },
            held_up_speeds: if self.normal_bound.unwrap_or(t.bound) {
                (50.0, 30.0)
            } else {
                (50.0, f64::INFINITY)
            },
            opp_bound: t.bound,
            law_h: 0.0,
            cd_mult: 1.0,
            opponent_laps_down: &|_| t.laps_down,
            attack: None,
        });
        self.tick += 1;
        out
    }

    /// Following car 1 on a straight, `n` ticks.
    fn follow(&mut self, n: u64, bound: bool) -> Option<Pressure> {
        let t = Tick {
            ego_s: self.fx.a_straight_station(),
            v: 40.0,
            ds: 30.0,
            opp_speed: 30.0,
            lead: Some(1),
            bound,
            suppressed: false,
            laps_down: false,
        };
        let mut out = None;
        for _ in 0..n {
            out = self.step(t);
        }
        out
    }

    fn phase(&self) -> Option<EngagementPhase> {
        self.m.belief().map(|b| b.phase)
    }

    fn reach_pressure(&mut self) {
        self.follow(FOLLOW_MIN_TICKS, true);
        for _ in 0..(CLOSING_WINDOW_TICKS as u64 + ASSESS_MIN_DWELL_TICKS) {
            if self.follow(1, true).is_some() {
                return;
            }
        }
        panic!("never entered Pressure");
    }
}

fn straight(fx: &Fx) -> Tick {
    Tick {
        ego_s: fx.a_straight_station(),
        v: 40.0,
        ds: 30.0,
        opp_speed: 30.0,
        lead: None,
        bound: true,
        suppressed: false,
        laps_down: false,
    }
}

#[test]
fn a_belief_needs_a_one_second_following_run_of_the_same_lead() {
    let fx = Fx::new();
    let mut st = Run::new(&fx);
    st.follow(FOLLOW_MIN_TICKS, false);
    assert_eq!(
        st.phase(),
        None,
        "60 ticks counted from the first is not 1.0 s yet"
    );
    st.follow(1, false);
    let b = st.m.belief().expect("belief after 1.0 s");
    assert_eq!(
        (b.role, b.opponent, b.phase),
        (EngagementRole::Attacker, 1, EngagementPhase::Assess)
    );
    // Without a Following lead and without a belief nothing is held.
    let mut idle = Run::new(&fx);
    for _ in 0..200 {
        assert_eq!(idle.step(straight(&fx)), None);
    }
    assert_eq!(idle.phase(), None);
}

#[test]
fn held_up_evidence_enters_pressure_and_calm_leaves_it() {
    let fx = Fx::new();
    let mut st = Run::new(&fx);
    // Not held up: Assess for good, no request.
    assert_eq!(
        st.follow(FOLLOW_MIN_TICKS + CLOSING_WINDOW_TICKS as u64, false),
        None
    );
    assert_eq!(st.phase(), Some(EngagementPhase::Assess));
    // Held up on every tick: half the window is enough (50%).
    let mut entered_after = None;
    for k in 1..=CLOSING_WINDOW_TICKS as u64 {
        if st.follow(1, true).is_some() {
            entered_after = Some(k);
            break;
        }
    }
    let k = entered_after.expect("Pressure is entered");
    assert!(
        k as f64 >= PRESSURE_ENTER_FRACTION * CLOSING_WINDOW_TICKS as f64 - 1.0
            && k <= CLOSING_WINDOW_TICKS as u64 / 2 + 1,
        "entered after {k} held-up ticks"
    );
    assert_eq!(st.phase(), Some(EngagementPhase::Pressure));
    let req = st.follow(1, true).expect("a request in Pressure");
    assert_eq!(req.opponent, 1);
    // Calm (not bound): once the window has fallen below 20% the 10 s count runs; then
    // back to Assess.
    let mut left_after = None;
    for k in 1..=(CLOSING_WINDOW_TICKS as u64 + PRESSURE_CALM_TICKS + 20) {
        if st.follow(1, false).is_none() {
            left_after = Some(k);
            break;
        }
    }
    let k = left_after.expect("Pressure is left");
    assert!(
        k > PRESSURE_CALM_TICKS,
        "needs the whole calm time, got {k}"
    );
    assert_eq!(st.phase(), Some(EngagementPhase::Assess));
    assert_eq!(st.m.status().counters.pressure_exits_released, 1);
}

/// Overtaking v3 step 1 (`docs/overtaking-v3-step1.md` 5.1): in Pressure the held-up window
/// reads the normal law. A follower the short Pressure gap no longer binds, but the normal gap
/// would, stays in Pressure; outside Pressure the actual law decides.
#[test]
fn pressure_holds_while_the_normal_law_would_bind() {
    let fx = Fx::new();
    let mut st = Run::new(&fx);
    st.m.set_pressure_hold(true);
    st.reach_pressure();
    // The Pressure law does not bind, the normal law would: Pressure is kept.
    st.normal_bound = Some(true);
    for _ in 0..(CLOSING_WINDOW_TICKS as u64 + PRESSURE_CALM_TICKS + 60) {
        assert!(
            st.follow(1, false).is_some(),
            "Pressure ended while held up at the normal gap"
        );
    }
    assert_eq!(st.phase(), Some(EngagementPhase::Pressure));
    // Neither binds: the calm time ends Pressure as before.
    st.normal_bound = Some(false);
    let mut left = false;
    for _ in 0..(CLOSING_WINDOW_TICKS as u64 + PRESSURE_CALM_TICKS + 20) {
        if st.follow(1, false).is_none() {
            left = true;
            break;
        }
    }
    assert!(
        left,
        "Pressure is left once not held up at the normal gap either"
    );
    assert_eq!(st.phase(), Some(EngagementPhase::Assess));
    // In Assess the normal-law evidence is not read: it does not enter Pressure alone.
    st.normal_bound = Some(true);
    assert_eq!(st.follow(CLOSING_WINDOW_TICKS as u64 * 2, false), None);
    assert_eq!(st.phase(), Some(EngagementPhase::Assess));
}

#[test]
fn suppression_returns_pressure_to_assess_without_a_request() {
    let fx = Fx::new();
    let mut st = Run::new(&fx);
    st.reach_pressure();
    let t = Tick {
        lead: Some(1),
        suppressed: true,
        ..straight(&fx)
    };
    assert_eq!(st.step(t), None);
    assert_eq!(st.phase(), Some(EngagementPhase::Assess));
    assert!(st.m.status().counters.suppressed_ticks >= 1);
}

/// Overtaking v3 step 1 (`docs/overtaking-v3-step1.md` 5.4, behind the Pressure hold):
/// suppression pauses Pressure with no request, and Pressure resumes.
#[test]
fn suppression_pauses_pressure_without_a_request() {
    let fx = Fx::new();
    let mut st = Run::new(&fx);
    st.m.set_pressure_hold(true);
    st.reach_pressure();
    let t = Tick {
        lead: Some(1),
        suppressed: true,
        ..straight(&fx)
    };
    for _ in 0..30 {
        assert_eq!(st.step(t), None, "no Pressure law while suppressed");
    }
    assert_eq!(st.phase(), Some(EngagementPhase::Pressure));
    assert!(st.m.status().counters.suppressed_ticks >= 30);
    // Suppression over: the Pressure request is back at once.
    assert!(st.follow(1, true).is_some());
    assert_eq!(st.phase(), Some(EngagementPhase::Pressure));
}

#[test]
fn a_lapped_or_distant_or_passed_opponent_ends_the_belief() {
    let fx = Fx::new();
    // Lapped.
    let mut st = Run::new(&fx);
    st.reach_pressure();
    let lapped = Tick {
        lead: Some(1),
        laps_down: true,
        ..straight(&fx)
    };
    assert_eq!(st.step(lapped), None);
    assert_eq!(st.phase(), None);
    // More than 120 m away.
    let mut st = Run::new(&fx);
    st.reach_pressure();
    let far = Tick {
        ds: OPPONENT_RANGE_M + 1.0,
        ..straight(&fx)
    };
    assert_eq!(st.step(far), None);
    assert_eq!(st.phase(), None);
    // Behind.
    let mut st = Run::new(&fx);
    st.reach_pressure();
    let behind = Tick {
        ds: -5.0,
        ..straight(&fx)
    };
    assert_eq!(st.step(behind), None);
    assert_eq!(st.phase(), None);
    assert!(st.m.status().counters.beliefs_dropped >= 1);
    // Pressure keeps the opponent through a lost Following mode while it stays ahead.
    let mut st = Run::new(&fx);
    st.reach_pressure();
    let near = Tick {
        ds: 60.0,
        ..straight(&fx)
    };
    assert!(st.step(near).is_some());
}

#[test]
fn assess_keeps_its_opponent_for_ten_seconds_after_the_lead_is_lost() {
    let fx = Fx::new();
    let mut st = Run::new(&fx);
    st.follow(FOLLOW_MIN_TICKS + 1, false);
    assert_eq!(st.phase(), Some(EngagementPhase::Assess));
    let lost = Tick {
        ds: 60.0,
        bound: false,
        ..straight(&fx)
    };
    for _ in 0..ASSESS_PERSIST_TICKS {
        st.step(lost);
    }
    assert_eq!(st.phase(), Some(EngagementPhase::Assess));
    st.step(lost);
    st.step(lost);
    assert_eq!(st.phase(), None, "persistence ran out");
}

/// ADR-0012 §5: the corner extra gap is deleted, `c_corner` stays a measurement. In a
/// corner with the regulation not binding it is the mean closing speed; on a straight (or
/// while binding) it takes no sample, and the request carries no gap.
#[test]
fn c_corner_is_measured_in_pressure_corners_and_requests_no_extra_gap() {
    let fx = Fx::new();
    let mut st = Run::new(&fx);
    st.reach_pressure();
    assert_eq!(st.m.status().c_corner, 0.0);
    let corner = fx.a_corner_station();
    let in_corner = Tick {
        ego_s: corner,
        ds: 60.0,
        opp_speed: 32.0,
        bound: false,
        ..straight(&fx)
    };
    for _ in 0..30 {
        let req = st.step(in_corner).expect("still Pressure");
        assert_eq!(req, Pressure { opponent: 1 });
    }
    assert!((st.m.status().c_corner - 8.0).abs() < 1e-9);
    // A binding corner tick adds no sample: the mean is unchanged.
    let binding = Tick {
        bound: true,
        opp_speed: 20.0,
        ..in_corner
    };
    st.step(binding);
    assert!((st.m.status().c_corner - 8.0).abs() < 1e-9);
    // Straight ticks take no sample either.
    let on_straight = Tick {
        ds: 60.0,
        opp_speed: 20.0,
        bound: false,
        ..straight(&fx)
    };
    for _ in 0..30 {
        st.step(on_straight);
    }
    assert!((st.m.status().c_corner - 8.0).abs() < 1e-9);
}

/// U1 (redesign §6): `A_str` is the mean over the last second of the held surplus
/// `max(v_free - v, 0)`, counted only on ticks on which the opponent's bound was binding.
#[test]
fn a_str_counts_only_the_ticks_bound_by_the_opponent() {
    let fx = Fx::new();
    // Held at the lead's speed with `v_free = v + 2`: 2.0.
    let held = Tick {
        v: 48.0,
        bound: true,
        ..straight(&fx)
    };
    let mut st = Run::new(&fx);
    st.reach_pressure();
    for _ in 0..CLOSING_1S_TICKS {
        st.step(Tick {
            lead: Some(1),
            ..held
        });
    }
    assert!((st.m.status().a_str.unwrap() - 2.0).abs() < 1e-12);
    // The same surplus with the profile binding (not the opponent): 0.
    let mut st = Run::new(&fx);
    st.reach_pressure();
    let profile_bound = Tick {
        bound: false,
        ..held
    };
    for _ in 0..CLOSING_1S_TICKS {
        st.step(Tick {
            lead: Some(1),
            ..profile_bound
        });
    }
    assert_eq!(st.m.status().a_str, Some(0.0));
    // Half the second bound by the opponent, half not: the mean is 1.0. A speed above
    // `v_free` contributes 0 (never negative).
    let mut st = Run::new(&fx);
    st.reach_pressure();
    for k in 0..CLOSING_1S_TICKS {
        let t = if k % 2 == 0 { held } else { profile_bound };
        st.step(Tick { lead: Some(1), ..t });
    }
    assert!((st.m.status().a_str.unwrap() - 1.0).abs() < 1e-12);
    for _ in 0..CLOSING_1S_TICKS {
        st.step(Tick {
            lead: Some(1),
            v: 60.0,
            ..held
        });
    }
    assert_eq!(st.m.status().a_str, Some(0.0));
}

#[test]
fn held_up_window_counts_the_last_five_seconds() {
    let mut w = HeldUpWindow::new();
    for _ in 0..CLOSING_WINDOW_TICKS - 1 {
        w.push(true);
    }
    assert_eq!(w.bound_fraction(), None, "not full yet");
    w.push(false);
    assert_eq!(
        w.bound_fraction(),
        Some((CLOSING_WINDOW_TICKS - 1) as f64 / CLOSING_WINDOW_TICKS as f64)
    );
    for _ in 0..CLOSING_WINDOW_TICKS {
        w.push(false);
    }
    assert_eq!(w.bound_fraction(), Some(0.0));
    w.clear();
    assert_eq!(w.bound_fraction(), None);
}
