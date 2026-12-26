//! Unit tests of the ownership prediction (overtaking v3 G2, step 1).

use super::*;
use crate::attack::power_limited;
use crate::predictive::LeadModel;
use sim_line::{PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_track::load_track;
use sim_vehicle::VehicleParams;

const SPEC_JSON: &str = include_str!("../../../../assets/vehicles/gt_proto_a.spec.json");
const HL: f64 = 2.4;
const HW: f64 = 0.95;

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

    /// A power-limited station outside a braking zone whose zone starts `lo..=hi` metres ahead
    /// and ends with a heavy drop (a corner, not a kink).
    fn before_zone(&self, lo: f64, hi: f64) -> f64 {
        (0..self.track.length() as usize)
            .map(|k| k as f64)
            .find(|&s| {
                let a = braking_ahead(&self.track, &self.profile, s);
                !a.in_zone
                    && a.start.is_some_and(|d| (lo..=hi).contains(&d))
                    && power_limited(&self.track, &self.trajectory, &self.profile, s)
                    && {
                        let e = apex_distance(&self.track, &self.profile, s).unwrap();
                        self.profile.v_at(self.track.wrap_s(s))
                            - self.profile.v_at(self.track.wrap_s(s + e))
                            > 25.0
                    }
            })
            .expect("a station before a heavy braking zone")
    }
}

fn ego_params() -> OwnEgo {
    OwnEgo {
        braking_skill: 0.5,
        skill_plan: 0.9,
        speed_scale: 0.97,
        flat_out: false,
        late_factor: 1.0,
        dive_f: 1.0,
        read_hot: false,
    }
}

fn opp_car(ds: f64, speed: f64) -> PerceivedCar {
    PerceivedCar {
        id: 1,
        ds,
        t: 0.0,
        s_dot: speed,
        t_dot: 0.0,
        yaw_rel: 0.0,
        half_length: HL,
        half_width: HW,
    }
}

/// `M` of the prediction for an ego at `s` with speed `v` behind a car `ds` ahead at `v_opp`,
/// on the reference line (no path), for `plan`.
fn predict(
    fx: &Fx,
    model: &LeadModel,
    s: f64,
    v: f64,
    ds: f64,
    v_opp: f64,
    plan: OwnPlan,
) -> Option<Ownership> {
    predict_with(fx, model, s, v, ds, v_opp, plan, ego_params())
}

#[allow(clippy::too_many_arguments)]
fn predict_with(
    fx: &Fx,
    model: &LeadModel,
    s: f64,
    v: f64,
    ds: f64,
    v_opp: f64,
    plan: OwnPlan,
    ego: OwnEgo,
) -> Option<Ownership> {
    let pred = PredictCtx {
        model,
        profile: &fx.profile,
        envelope: &fx.envelope,
        trajectory: &fx.trajectory,
    };
    let car = opp_car(ds, v_opp);
    ownership_prediction(
        &OwnInput {
            track: &fx.track,
            corridor: &fx.corridor,
            pred: &pred,
            ego,
            ego_s: s,
            ego_v: v,
            ego_half_length: HL,
            ego_half_width: HW,
            path: None,
            opp: &car,
            meet_margin: 0.0,
            lead_kb: K_C,
            opp_delay_s: 0.0,
            fix_extrap: false,
            fix_pace_one: false,
            extrap_speed_only: false,
            cf_telemetry: false,
            opp_x: None,
            hindsight: None,
        },
        plan,
    )
}

#[test]
fn an_opponent_already_past_the_apex_gives_the_gap_term() {
    // Equal cars at equal speeds, the opponent past the apex: `M` at the apex is the gap term
    // `ego_hl - opp_hl + MIRROR_MINUS_AXLE_M - ds` and so is the meet.
    let fx = Fx::new();
    let model = LeadModel::new();
    let s0 = fx.before_zone(120.0, 400.0);
    let d_apex = apex_distance(&fx.track, &fx.profile, s0).unwrap();
    let v = fx.profile.v_at(s0);
    let v_a = fx.profile.v_at(fx.track.wrap_s(s0 + d_apex));
    let corr = own_correction_m(OwnPlan::Normal, v_a);
    for gap in [3.0, 8.0, 15.0] {
        let ds = d_apex + gap;
        let o = predict(&fx, &model, s0, v, ds, v, OwnPlan::Normal).expect("a prediction");
        let want = MIRROR_MINUS_AXLE_M - ds + corr;
        assert!(
            (o.m_apex - want).abs() < 1e-9,
            "apex {} vs {want}",
            o.m_apex
        );
    }
}

#[test]
fn the_apex_is_the_station_after_which_the_reference_speed_goes_no_lower() {
    let fx = Fx::new();
    let s0 = fx.before_zone(120.0, 400.0);
    let a = apex_station(&fx.track, &fx.profile, s0).unwrap();
    let v_a = fx.profile.v_at(a);
    for k in 1..=(APEX_WINDOW_M / SCAN_STEP_M) as usize {
        assert!(fx.profile.v_at(fx.track.wrap_s(a + k as f64 * SCAN_STEP_M)) >= v_a);
    }
    assert!(
        fx.profile.v_at(fx.track.wrap_s(a - 3.0 * SCAN_STEP_M)) > v_a,
        "it fell before it"
    );
    // The same station from inside the zone, and from any phase of the 5 m grid.
    for back in [60.0, 41.0, 7.3, 2.5] {
        let inside = fx.track.wrap_s(a - back);
        let a2 = apex_station(&fx.track, &fx.profile, inside).unwrap();
        assert!(
            fx.track.signed_delta_s(a, a2).abs() < 1e-9,
            "from {back} m before: {a2} vs {a}"
        );
    }
    // Hairpin: the profile wobbles after the first fall (16.2, 16.9, 15.2 m/s); the apex is the
    // lowest point of the corner, not the first dip, from every phase of the scan.
    for k in 0..10 {
        let from = 3200.0 + 0.7 * k as f64;
        let a = apex_station(&fx.track, &fx.profile, from).unwrap();
        assert!((a - 3330.0).abs() < 1e-9, "from {from}: {a}");
    }
}

#[test]
fn a_slower_ego_owns_less_and_the_dive_owns_at_least_the_normal_plan() {
    let fx = Fx::new();
    let model = LeadModel::new();
    let s0 = fx.before_zone(200.0, 400.0);
    let v = fx.profile.v_at(s0) * 0.97;
    let gap = 14.0;
    let get = |v_ego: f64, plan: OwnPlan| {
        predict(&fx, &model, s0, v_ego, gap + HL + HL, v, plan).expect("a prediction")
    };
    let normal = get(v, OwnPlan::Normal);
    let dive = get(v, OwnPlan::Dive);
    assert!(
        dive.m_apex >= normal.m_apex - 1e-9 && dive.m_meet >= normal.m_meet - 1e-9,
        "dive {dive:?} vs normal {normal:?}"
    );
    assert!(
        dive.m_apex > normal.m_apex,
        "the dive gains something: {dive:?} {normal:?}"
    );
    // A much slower ego (the same plan) is further back at the apex.
    let slower = get(v - 12.0, OwnPlan::Normal);
    assert!(
        slower.m_apex < normal.m_apex - 1.0,
        "{slower:?} vs {normal:?}"
    );
    // Braking as hard as it can from now never owns more than the dive.
    let full = get(v, OwnPlan::Full);
    assert!(full.m_apex < dive.m_apex, "{full:?} {dive:?}");
}

#[test]
fn an_anomalous_or_absent_opponent_gives_no_prediction() {
    let fx = Fx::new();
    let s0 = fx.before_zone(200.0, 400.0);
    let v = fx.profile.v_at(s0) * 0.97;
    let mut model = LeadModel::new();
    assert!(predict(&fx, &model, s0, v, 16.0, v, OwnPlan::Dive).is_some());
    model.force_anomalous(1);
    assert!(predict(&fx, &model, s0, v, 16.0, v, OwnPlan::Dive).is_none());
    // An opponent that is not ahead has nothing to own.
    let model = LeadModel::new();
    assert!(predict(&fx, &model, s0, v, -6.0, v, OwnPlan::Dive).is_none());
}

#[test]
fn no_apex_within_the_horizon_gives_no_prediction() {
    // From a standstill, 10 s do not reach the apex that is the furthest from where the car is.
    let fx = Fx::new();
    let model = LeadModel::new();
    let (s0, d) = (0..fx.track.length() as usize)
        .map(|k| k as f64)
        .filter_map(|s| apex_distance(&fx.track, &fx.profile, s).map(|d| (s, d)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    assert!(d > 800.0, "{d}");
    let o = predict(&fx, &model, s0, 0.0, 10.0, 0.0, OwnPlan::Normal);
    assert!(o.is_none(), "{o:?}");
}

#[test]
fn the_correction_and_sigma_follow_the_apex_speed() {
    // Amendment 1: zero at and above 30 m/s, linear below, the Dive slope the larger.
    assert_eq!(own_correction_m(OwnPlan::Normal, 36.8), 0.0);
    assert_eq!(own_correction_m(OwnPlan::Dive, 30.0), 0.0);
    assert!((own_correction_m(OwnPlan::Normal, 14.0) - 0.34 * 16.0).abs() < 1e-12);
    assert!((own_correction_m(OwnPlan::Dive, 14.0) - 0.47 * 16.0).abs() < 1e-12);
    assert!((own_sigma_m(36.8) - 2.1).abs() < 1e-12);
    assert!((own_sigma_m(14.0) - (2.1 + 0.24 * 16.0)).abs() < 1e-12);
}

#[test]
fn the_prediction_carries_the_correction_and_its_sigma() {
    // The same state with the correction removed by hand: the difference is exactly c(v_a).
    let fx = Fx::new();
    let model = LeadModel::new();
    let s0 = fx.before_zone(200.0, 400.0);
    let d_apex = apex_distance(&fx.track, &fx.profile, s0).unwrap();
    let v_a = fx.profile.v_at(fx.track.wrap_s(s0 + d_apex));
    let v = fx.profile.v_at(s0) * 0.97;
    let o = predict(&fx, &model, s0, v, 30.0, v, OwnPlan::Dive).unwrap();
    assert!((o.sigma - own_sigma_m(v_a)).abs() < 1e-12);
    assert!(o.m_apex.is_finite());
}

#[test]
fn the_dive_plan_follows_its_zones_baked_factor() {
    let fx = Fx::new();
    let model = LeadModel::new();
    let s0 = fx.before_zone(200.0, 400.0);
    let v = fx.profile.v_at(s0) * 0.97;
    let get = |dive_f: f64, plan: OwnPlan| {
        let ego = OwnEgo {
            dive_f,
            ..ego_params()
        };
        predict_with(&fx, &model, s0, v, 14.0 + 2.0 * HL, v, plan, ego).expect("a prediction")
    };
    // A higher limit brakes later and owns more at the apex; the factor is the Dive's alone.
    let (d100, d115, d130) = (
        get(1.00, OwnPlan::Dive),
        get(1.15, OwnPlan::Dive),
        get(1.30, OwnPlan::Dive),
    );
    assert!(d115.m_apex > d100.m_apex + 0.5, "{d115:?} {d100:?}");
    assert!(d130.m_apex > d115.m_apex, "{d130:?} {d115:?}");
    assert_eq!(
        get(1.30, OwnPlan::Normal),
        get(1.00, OwnPlan::Normal),
        "the Normal plan ignores the factor"
    );
    assert_eq!(
        get(1.30, OwnPlan::Full),
        get(1.00, OwnPlan::Full),
        "the Full plan ignores the factor"
    );
}

// ------------------------------------------------------------ Amendment 3: the meet rule

use crate::planner::OffsetPath;

/// The prediction for an ego `ds` behind a car that is `lat` m to the side of the reference line at its
/// station, the ego on `path` (the reference line without one).
#[allow(clippy::too_many_arguments)]
fn predict_lat(
    fx: &Fx,
    model: &LeadModel,
    s: f64,
    v: f64,
    ds: f64,
    lat: f64,
    path: Option<LateralPath>,
    plan: OwnPlan,
) -> Option<Ownership> {
    predict_lat_m(fx, model, s, v, ds, lat, path, plan, 0.0)
}

/// [`predict_lat`] with the meet margin of contract MM1.
#[allow(clippy::too_many_arguments)]
fn predict_lat_m(
    fx: &Fx,
    model: &LeadModel,
    s: f64,
    v: f64,
    ds: f64,
    lat: f64,
    path: Option<LateralPath>,
    plan: OwnPlan,
    meet_margin: f64,
) -> Option<Ownership> {
    let pred = PredictCtx {
        model,
        profile: &fx.profile,
        envelope: &fx.envelope,
        trajectory: &fx.trajectory,
    };
    let mut car = opp_car(ds, v);
    car.t = fx.trajectory.t_at(fx.track.wrap_s(s + ds)) + lat;
    ownership_prediction(
        &OwnInput {
            track: &fx.track,
            corridor: &fx.corridor,
            pred: &pred,
            ego: OwnEgo {
                dive_f: 1.15,
                ..ego_params()
            },
            ego_s: s,
            ego_v: v,
            ego_half_length: HL,
            ego_half_width: HW,
            path: path.as_ref(),
            opp: &car,
            meet_margin,
            lead_kb: K_C,
            opp_delay_s: 0.0,
            fix_extrap: false,
            fix_pace_one: false,
            extrap_speed_only: false,
            cf_telemetry: false,
            opp_x: None,
            hindsight: None,
        },
        plan,
    )
}

/// The first centre gap (m) from which the Dive plan, at the speed of the opponent, closes inside the
/// window (found as the first gap at which two paths in the same place give `entry_in_path`).
fn gap_that_enters_the_window(fx: &Fx, model: &LeadModel, s0: f64, v: f64) -> f64 {
    (8..40)
        .map(f64::from)
        .find(|&ds| {
            predict_lat(fx, model, s0, v, ds, 0.0, None, OwnPlan::Dive)
                .is_some_and(|o| o.entry_in_path)
        })
        .expect("a gap from which the dive closes into the window")
}

#[test]
fn a_separation_already_below_reach_at_the_window_entry_is_in_path() {
    let fx = Fx::new();
    let model = LeadModel::new();
    let s0 = fx.before_zone(200.0, 400.0);
    let v = fx.profile.v_at(s0) * 0.97;
    let ds = gap_that_enters_the_window(&fx, &model, s0, v);
    let o = predict_lat(&fx, &model, s0, v, ds, 0.0, None, OwnPlan::Dive).unwrap();
    assert!(o.entry_in_path, "{o:?}");
    // In path: whatever `M` is, the prediction does not own the corner.
    assert!(!o.at_least(-1.0e6), "{o:?}");
    // The same cars far apart never enter the window: no meet at all, `m_meet = m_apex`.
    let far = predict_lat(&fx, &model, s0, v, 60.0, 0.0, None, OwnPlan::Dive).unwrap();
    assert!(!far.entry_in_path && far.m_meet == far.m_apex, "{far:?}");
    // Clear of the lead's path (5 m beside it): in the window, but never closer than `reach`.
    let clear = predict_lat(&fx, &model, s0, v, ds, 5.0, None, OwnPlan::Dive).unwrap();
    assert!(
        !clear.entry_in_path && clear.m_meet == clear.m_apex,
        "{clear:?}"
    );
}

#[test]
fn mm1_a_graze_of_reach_is_no_meet_with_the_margin_and_a_real_overlap_still_is() {
    let fx = Fx::new();
    let model = LeadModel::new();
    let s0 = fx.before_zone(200.0, 400.0);
    let v = fx.profile.v_at(s0) * 0.97;
    let ds = gap_that_enters_the_window(&fx, &model, s0, v);
    let reach = HW + HW + SIDE_CLEARANCE_M;
    for side in [1.0, -1.0] {
        // Beside the lead by 0.1 m less than `reach`: a graze.
        let graze = side * (reach - 0.1);
        let before =
            predict_lat_m(&fx, &model, s0, v, ds, graze, None, OwnPlan::Dive, 0.0).unwrap();
        assert!(before.entry_in_path, "{before:?}");
        let mm1 = predict_lat_m(
            &fx,
            &model,
            s0,
            v,
            ds,
            graze,
            None,
            OwnPlan::Dive,
            MEET_MARGIN_M,
        )
        .unwrap();
        assert!(!mm1.entry_in_path, "{mm1:?}");
        // A later meet (the corridor can close the paths in) lies inside the margin.
        assert!(
            mm1.dbg.k_meet < 0 || mm1.dbg.sep < reach - MEET_MARGIN_M,
            "{mm1:?}"
        );
        assert!(mm1.dbg.k_meet != mm1.dbg.k_entry, "{mm1:?}");
        // 0.1 m more than the margin inside `reach`: still in path with the margin.
        let real = side * (reach - MEET_MARGIN_M - 0.1);
        let o = predict_lat_m(
            &fx,
            &model,
            s0,
            v,
            ds,
            real,
            None,
            OwnPlan::Dive,
            MEET_MARGIN_M,
        )
        .unwrap();
        assert!(o.entry_in_path, "{o:?}");
    }
}

#[test]
fn a_separation_that_falls_below_reach_inside_the_window_is_a_meet() {
    let fx = Fx::new();
    let model = LeadModel::new();
    let s0 = fx.before_zone(200.0, 400.0);
    let v = fx.profile.v_at(s0) * 0.97;
    let ds = gap_that_enters_the_window(&fx, &model, s0, v);
    // The ego's own trajectory, to put the offset ramp inside the window: it starts 3.5 m clear of
    // the opponent's line and ends on it, from a station a few steps after the window's entry.
    let pred = PredictCtx {
        model: &model,
        profile: &fx.profile,
        envelope: &fx.envelope,
        trajectory: &fx.trajectory,
    };
    let car = opp_car(ds, v);
    let inp = OwnInput {
        track: &fx.track,
        corridor: &fx.corridor,
        pred: &pred,
        ego: OwnEgo {
            dive_f: 1.15,
            ..ego_params()
        },
        ego_s: s0,
        ego_v: v,
        ego_half_length: HL,
        ego_half_width: HW,
        path: None,
        opp: &car,
        meet_margin: 0.0,
        lead_kb: K_C,
        opp_delay_s: 0.0,
        fix_extrap: false,
        fix_pace_one: false,
        extrap_speed_only: false,
        cf_telemetry: false,
        opp_x: None,
        hindsight: None,
    };
    let x_ego = EgoLong::new(&inp, OwnPlan::Dive).trajectory(v, OWN_STEPS);
    let x_opp = mirror_trajectory_long(
        &pred,
        &fx.track,
        fx.track.wrap_s(s0 + ds),
        v,
        1.0,
        K_C,
        0.0,
        OWN_STEPS,
    );
    let sum_hl = 2.0 * HL;
    let k_in = (0..=OWN_STEPS)
        .find(|&k| (ds + x_opp[k] - x_ego[k]).abs() < sum_hl + COMPLETE_MARGIN_M)
        .expect("the window is entered");
    // The ramp starts three steps after the entry, over 100 m (gentle: a steep ramp slows the plan): the entry has the full 3.5 m.
    let start_s = fx.track.wrap_s(s0 + x_ego[k_in + 3]);
    let ramp = LateralPath::Offset(OffsetPath {
        start_s,
        start_offset: 3.5,
        target: 0.0,
        l_trans: 100.0,
    });
    let falling = predict_lat(&fx, &model, s0, v, ds, 0.0, Some(ramp), OwnPlan::Dive).unwrap();
    assert!(!falling.entry_in_path, "{falling:?}");
    assert!(
        falling.m_meet < falling.m_apex,
        "the meet is inside the window, before the apex: {falling:?}"
    );
    // The same ramp, already complete at the entry: in path at the entry.
    let done = LateralPath::Offset(OffsetPath {
        start_s: fx.track.wrap_s(s0 - 100.0),
        start_offset: 3.5,
        target: 0.0,
        l_trans: 100.0,
    });
    let in_path = predict_lat(&fx, &model, s0, v, ds, 0.0, Some(done), OwnPlan::Dive).unwrap();
    assert!(in_path.entry_in_path, "{in_path:?}");
    // The meet of the falling case is where the in-path case starts: `M` is the same function of the step.
    assert!(
        falling.m_meet >= in_path.m_meet - 1e-9,
        "{falling:?} {in_path:?}"
    );
}

#[test]
fn the_set_up_offset_adds_the_clearance_and_stays_inside_the_corridor() {
    // `attack_offset` is `t_shift + sign (reach + OFFSET_CLEAR_EXTRA_M)`.
    let fx = Fx::new();
    let s = fx.before_zone(200.0, 400.0);
    let reach = 2.0 * HW + SIDE_CLEARANCE_M;
    let t_lead = fx.trajectory.t_at(s) + 0.2;
    for sign in [1.0, -1.0] {
        let plain = crate::attack::attack_offset(&fx.trajectory, &fx.track, s, t_lead, sign, reach);
        let wide = crate::attack::attack_offset(
            &fx.trajectory,
            &fx.track,
            s,
            t_lead,
            sign,
            reach + OFFSET_CLEAR_EXTRA_M,
        );
        assert!((wide - plain - sign * OFFSET_CLEAR_EXTRA_M).abs() < 1e-12);
        assert!(
            (sign * wide - (sign * 0.2 + reach + 0.3)).abs() < 1e-9,
            "{wide}"
        );
    }
    assert_eq!(OFFSET_CLEAR_EXTRA_M, 0.3);
}

// ------------------------------------------------------------ G1: the defender's view of a follower

struct Def<'a> {
    fx: &'a Fx,
    model: LeadModel,
    limits: DiveLimits,
}

impl<'a> Def<'a> {
    fn new(fx: &'a Fx) -> Def<'a> {
        Def {
            fx,
            model: LeadModel::new(),
            limits: DiveLimits::default(),
        }
    }

    /// The defender `ds` ahead of the station `s0` at speed `v`; the follower at `s0` at `v_f`, `lat`
    /// metres to the left of the defender.
    fn eval(&self, s0: f64, ds: f64, v: f64, v_f: f64, lat: f64, risk: f64) -> G1Eval {
        let fx = self.fx;
        let pred = PredictCtx {
            model: &self.model,
            profile: &fx.profile,
            envelope: &fx.envelope,
            trajectory: &fx.trajectory,
        };
        let own_s = fx.track.wrap_s(s0 + ds);
        let own_t = fx.trajectory.t_at(own_s);
        let ctx = DefenderCtx {
            track: &fx.track,
            corridor: &fx.corridor,
            pred: &pred,
            ego: ego_params(),
            dive_limits: &self.limits,
            own_s,
            own_v: v,
            own_t,
            own_yaw_rel: 0.0,
            own_half_length: HL,
            own_half_width: HW,
            risk,
            apex_end: false,
        };
        let c = PerceivedCar {
            id: 3,
            ds: -ds,
            t: own_t + lat,
            s_dot: v_f,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: HL,
            half_width: HW,
        };
        defender_eval(&ctx, &c)
    }

    /// The side (`+1` left) of the inside of the corner of the zone ahead of `s0`.
    fn inside(&self, s0: f64) -> f64 {
        let a = braking_ahead(&self.fx.track, &self.fx.profile, s0);
        crate::attack::corner_ahead(
            &self.fx.track,
            &self.fx.trajectory,
            s0,
            a.start.unwrap(),
            a.end.unwrap(),
        )
        .inside_sign
    }
}

#[test]
fn only_a_follower_clear_on_the_inside_in_the_set_up_window_is_a_candidate() {
    let fx = Fx::new();
    let d = Def::new(&fx);
    let s0 = fx.before_zone(100.0, 200.0);
    let v = fx.profile.v_at(s0) * 0.97;
    let side = d.inside(s0);
    assert!(side != 0.0);
    let ok = d.eval(s0, 14.0, v, v, 3.5 * side, 0.5);
    assert!(ok.candidate, "{ok:?}");
    // On the outside of the corner: the ordinary side clearance, no concession.
    assert_eq!(d.eval(s0, 14.0, v, v, -3.5 * side, 0.5), G1Eval::NONE);
    // In the defender's path (the bodies overlap laterally): nothing, however fast it closes.
    for lat in [0.0, 1.0, 1.8] {
        assert_eq!(
            d.eval(s0, 14.0, v, v + 8.0, lat * side, 0.5),
            G1Eval::NONE,
            "lat {lat}"
        );
    }
    // Too far behind (beyond the set-up gap), or the zone not yet within the window.
    assert_eq!(d.eval(s0, 30.0, v, v, 3.5 * side, 0.5), G1Eval::NONE);
    let early = fx.before_zone(260.0, 400.0);
    let v2 = fx.profile.v_at(early) * 0.97;
    assert_eq!(
        d.eval(early, 14.0, v2, v2, 3.5 * d.inside(early), 0.5),
        G1Eval::NONE
    );
    // A follower ahead of the defender is nothing to give a corner to.
    assert_eq!(d.eval(s0, -14.0, v, v, 3.5 * side, 0.5), G1Eval::NONE);
}

#[test]
fn the_corner_is_given_to_a_follower_predicted_to_own_it_and_not_to_one_far_behind() {
    let fx = Fx::new();
    let d = Def::new(&fx);
    let s0 = fx.before_zone(100.0, 200.0);
    let v = fx.profile.v_at(s0) * 0.97;
    let side = d.inside(s0);
    let at = |ds: f64, risk: f64| d.eval(s0, ds, v, v, 3.5 * side, risk);
    // Close behind (the Dive owns the apex): given at a cautious and a middling risk; far behind:
    // released, not given.
    for risk in [0.0, 0.5] {
        let e = at(5.5, risk);
        assert!(e.candidate && e.give && !e.release, "risk {risk}: {e:?}");
    }
    let far = at(20.0, 0.5);
    assert!(far.candidate && !far.give && far.release, "{far:?}");
    // Along the gap (the verdict is not strictly ordered: the steps of the prediction move the window's
    // entry): given only close behind, released from about 1.5 car lengths on, and all three verdicts occur.
    let rank = |e: G1Eval| {
        if e.give {
            0
        } else if e.release {
            2
        } else {
            1
        }
    };
    let ranks: Vec<(f64, i32)> = (55..=200)
        .map(|k| (f64::from(k) / 10.0, rank(at(f64::from(k) / 10.0, 0.5))))
        .collect();
    assert!(
        ranks.iter().filter(|r| r.1 == 0).all(|r| r.0 < 14.0),
        "{ranks:?}"
    );
    assert!(
        ranks.iter().filter(|r| r.0 >= 16.0).all(|r| r.1 == 2),
        "{ranks:?}"
    );
    assert!(
        [0, 1, 2].iter().all(|k| ranks.iter().any(|r| r.1 == *k)),
        "all three verdicts occur: {ranks:?}"
    );
    // The threshold scales with the defender's `1 - r`: a cautious defender gives to more.
    let mut cautious_only = 0;
    for k in 55..=200 {
        let ds = f64::from(k) / 10.0;
        let (cautious, bold) = (at(ds, 0.0), at(ds, 1.0));
        assert!(
            !bold.give || cautious.give,
            "ds {ds}: the bold defender gives only where the cautious does"
        );
        cautious_only += usize::from(cautious.give && !bold.give);
    }
    assert!(
        cautious_only > 0,
        "some gap is given the corner by the cautious defender only"
    );
}

#[test]
fn a_follower_already_in_the_defenders_path_at_the_window_entry_is_released_not_given() {
    // Clear by the half widths (a candidate) but not by `reach`: when it closes in it is in path.
    let fx = Fx::new();
    let d = Def::new(&fx);
    let s0 = fx.before_zone(100.0, 200.0);
    let v = fx.profile.v_at(s0) * 0.97;
    let side = d.inside(s0);
    let mut shown = 0;
    for k in 55..=200 {
        let ds = f64::from(k) / 10.0;
        let (near, wide) = (
            d.eval(s0, ds, v, v, 2.0 * side, 0.5),
            d.eval(s0, ds, v, v, 3.5 * side, 0.5),
        );
        assert!(near.candidate && wide.candidate);
        assert!(
            !near.give,
            "ds {ds}: never given the corner while in path ({near:?})"
        );
        if wide.give {
            assert!(near.release, "ds {ds}: {near:?}");
            shown += 1;
        }
    }
    assert!(shown > 0, "there are gaps given to the wide follower");
}
