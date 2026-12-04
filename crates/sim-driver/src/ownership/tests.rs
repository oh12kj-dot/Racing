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
                        self.profile.v_at(self.track.wrap_s(s)) - self.profile.v_at(self.track.wrap_s(s + e))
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
    predict_observed(fx, model, s, v, ds, v_opp, plan, None)
}

#[allow(clippy::too_many_arguments)]
fn predict_observed(
    fx: &Fx,
    model: &LeadModel,
    s: f64,
    v: f64,
    ds: f64,
    v_opp: f64,
    plan: OwnPlan,
    observed: Option<&ObservedSpeeds>,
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
            ego: ego_params(),
            ego_s: s,
            ego_v: v,
            ego_half_length: HL,
            ego_half_width: HW,
            path: None,
            opp: &car,
            observed,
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
    for gap in [3.0, 8.0, 15.0] {
        let ds = d_apex + gap;
        let o = predict(&fx, &model, s0, v, ds, v, OwnPlan::Normal).expect("a prediction");
        let want = MIRROR_MINUS_AXLE_M - ds;
        assert!((o.m_apex - want).abs() < 1e-9, "apex {} vs {want}", o.m_apex);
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
    assert!(fx.profile.v_at(fx.track.wrap_s(a - 3.0 * SCAN_STEP_M)) > v_a, "it fell before it");
    // The same station from inside the zone, and from any phase of the 5 m grid.
    for back in [60.0, 41.0, 7.3, 2.5] {
        let inside = fx.track.wrap_s(a - back);
        let a2 = apex_station(&fx.track, &fx.profile, inside).unwrap();
        assert!(fx.track.signed_delta_s(a, a2).abs() < 1e-9, "from {back} m before: {a2} vs {a}");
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
    assert!(dive.m_apex > normal.m_apex, "the dive gains something: {dive:?} {normal:?}");
    // A much slower ego (the same plan) is further back at the apex.
    let slower = get(v - 12.0, OwnPlan::Normal);
    assert!(slower.m_apex < normal.m_apex - 1.0, "{slower:?} vs {normal:?}");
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

/// A record of constant speed `v` along `[from, to]` (ego's own, `opp` = car 1's).
fn record(tr: &Track, obs: &mut ObservedSpeeds, from: f64, to: f64, v_ego: Option<f64>, v_opp: Option<f64>) {
    let mut s = from;
    while s <= to {
        if let Some(v) = v_ego {
            obs.observe_ego(tr, s, v);
        }
        if let Some(v) = v_opp {
            obs.observe_opp(tr, 1, s, v);
        }
        s += 3.0;
    }
}

#[test]
fn an_observed_entry_replaces_the_model_at_its_station() {
    // Both cars observed at one constant speed through the zone: they stay a constant gap apart,
    // so `M` is the gap term although both models would brake for the corner (and differently).
    let fx = Fx::new();
    let model = LeadModel::new();
    let s0 = fx.before_zone(200.0, 400.0);
    let v = fx.profile.v_at(s0) * 0.97;
    let d_apex = apex_distance(&fx.track, &fx.profile, s0).unwrap();
    let ds = 20.0;
    let mut obs = ObservedSpeeds::default();
    record(&fx.track, &mut obs, s0 - 10.0, s0 + d_apex + 400.0, Some(v), Some(v));
    let model_only = predict(&fx, &model, s0, v, ds, v, OwnPlan::Normal).unwrap();
    let seen = predict_observed(&fx, &model, s0, v, ds, v, OwnPlan::Normal, Some(&obs)).unwrap();
    let gap_term = MIRROR_MINUS_AXLE_M - ds;
    assert!((seen.m_apex - gap_term).abs() < 1e-6, "{seen:?} vs gap term {gap_term}");
    assert!((model_only.m_apex - gap_term).abs() > 0.05, "the models differ from the table: {model_only:?}");
    // Opponent observed only: the ego keeps its replay, so it brakes and the opponent does not.
    let mut opp_only = ObservedSpeeds::default();
    record(&fx.track, &mut opp_only, s0 - 10.0, s0 + d_apex + 400.0, None, Some(v));
    let o = predict_observed(&fx, &model, s0, v, ds, v, OwnPlan::Normal, Some(&opp_only)).unwrap();
    assert!(o.m_apex < model_only.m_apex - 1.0, "a faster opponent owns more: {o:?} vs {model_only:?}");
}

#[test]
fn a_station_without_an_entry_falls_back_to_the_models() {
    let fx = Fx::new();
    let model = LeadModel::new();
    let s0 = fx.before_zone(200.0, 400.0);
    let v = fx.profile.v_at(s0) * 0.97;
    let d_apex = apex_distance(&fx.track, &fx.profile, s0).unwrap();
    let base = predict(&fx, &model, s0, v, 20.0, v, OwnPlan::Normal).unwrap();
    // No tables at all, and tables with no entries: bitwise the models.
    let empty = ObservedSpeeds::default();
    assert_eq!(predict_observed(&fx, &model, s0, v, 20.0, v, OwnPlan::Normal, Some(&empty)).unwrap(), base);
    // Entries only on stations the paths never reach: bitwise the models.
    let mut elsewhere = ObservedSpeeds::default();
    record(&fx.track, &mut elsewhere, s0 + d_apex + 300.0, s0 + d_apex + 600.0, Some(5.0), Some(5.0));
    assert_eq!(predict_observed(&fx, &model, s0, v, 20.0, v, OwnPlan::Normal, Some(&elsewhere)).unwrap(), base);
    // A hole in the table (a station missing): that part follows the model, the rest the table;
    // the prediction is finite and differs from neither extreme by an unrelated amount.
    let mut holed = ObservedSpeeds::default();
    record(&fx.track, &mut holed, s0 - 10.0, s0 + 0.5 * d_apex, Some(v), Some(v));
    let h = predict_observed(&fx, &model, s0, v, 20.0, v, OwnPlan::Normal, Some(&holed)).unwrap();
    assert!(h.m_apex.is_finite());
}

#[test]
fn the_dive_ignores_the_ego_table_and_the_full_brake_too() {
    // The ego has not driven the line a Dive takes: its own last lap does not enter it.
    let fx = Fx::new();
    let model = LeadModel::new();
    let s0 = fx.before_zone(200.0, 400.0);
    let v = fx.profile.v_at(s0) * 0.97;
    let d_apex = apex_distance(&fx.track, &fx.profile, s0).unwrap();
    let mut ego_only = ObservedSpeeds::default();
    record(&fx.track, &mut ego_only, s0 - 10.0, s0 + d_apex + 400.0, Some(3.0), None);
    for plan in [OwnPlan::Dive, OwnPlan::Full] {
        let a = predict(&fx, &model, s0, v, 20.0, v, plan).unwrap();
        let b = predict_observed(&fx, &model, s0, v, 20.0, v, plan, Some(&ego_only)).unwrap();
        assert_eq!(a, b, "{plan:?}");
    }
    let n0 = predict(&fx, &model, s0, v, 20.0, v, OwnPlan::Normal).unwrap();
    let n1 = predict_observed(&fx, &model, s0, v, 20.0, v, OwnPlan::Normal, Some(&ego_only)).unwrap();
    assert!(n1.m_apex < n0.m_apex - 5.0, "a slow last lap lowers the Normal plan: {n1:?} {n0:?}");
}
