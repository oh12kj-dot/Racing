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
fn the_apex_is_where_the_reference_speed_stops_falling() {
    let fx = Fx::new();
    let s0 = fx.before_zone(120.0, 400.0);
    let d = apex_distance(&fx.track, &fx.profile, s0).unwrap();
    let apex = fx.track.wrap_s(s0 + d);
    assert!(
        fx.profile.v_at(fx.track.wrap_s(apex + 2.0 * SCAN_STEP_M)) >= fx.profile.v_at(apex) - 1e-9,
        "the profile does not fall after the apex"
    );
    assert!(
        fx.profile.v_at(fx.track.wrap_s(apex - 3.0 * SCAN_STEP_M)) > fx.profile.v_at(apex),
        "it fell before it"
    );
    // Inside the zone the same apex.
    let inside = fx.track.wrap_s(s0 + d - 40.0);
    let d2 = apex_distance(&fx.track, &fx.profile, inside).unwrap();
    assert!((d2 - 40.0).abs() <= SCAN_STEP_M, "{d2}");
}

#[test]
fn a_faster_ego_owns_more_and_the_dive_owns_at_least_the_normal_plan() {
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
    // A faster ego (the same plan) is further forward at the apex.
    let faster = get(v + 3.0, OwnPlan::Normal);
    assert!(faster.m_apex > normal.m_apex, "{faster:?} vs {normal:?}");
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
    // From a standstill, 10 s do not reach an apex 875 m away (the longest run on the circuit).
    let fx = Fx::new();
    let model = LeadModel::new();
    let s0 = 128.0;
    assert!(apex_distance(&fx.track, &fx.profile, s0).unwrap() > 800.0);
    let o = predict(&fx, &model, s0, 0.0, 10.0, 0.0, OwnPlan::Normal);
    assert!(o.is_none(), "{o:?}");
}
