//! Unit tests of the predictive safety bound (ADR-0012).

use super::*;
use crate::interaction::{assess_with, safe_speed, PathCtx, WorstCase};
use sim_line::Corridor;
use sim_track::load_track;
use sim_vehicle::VehicleParams;

const SPEC_JSON: &str = include_str!("../../../../assets/vehicles/gt_proto_a.spec.json");
const EGO_HL: f64 = 2.4;
const EGO_HW: f64 = 0.95;
const A_BRAKE: f64 = 8.0;
const TAU: f64 = 0.4;

struct Fx {
    track: Track,
    corridor: Corridor,
    trajectory: Trajectory,
    profile: SpeedProfile,
    envelope: PerformanceEnvelope,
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
            envelope,
        }
    }

    fn hazard(&self) -> HazardContext<'_> {
        HazardContext {
            track: &self.track,
            trajectory: &self.trajectory,
            corridor: &self.corridor,
            speed_profile: &self.profile,
            envelope: &self.envelope,
            committed_offset: None,
            scenario_offset: 0.0,
            ego_half_length: EGO_HL,
            ego_half_width: EGO_HW,
            preview_delay_s: 0.0,
            avoidance_enabled: true,
        }
    }

    fn pred<'a>(&'a self, model: &'a LeadModel) -> PredictCtx<'a> {
        PredictCtx {
            model,
            profile: &self.profile,
            envelope: &self.envelope,
            trajectory: &self.trajectory,
        }
    }

    /// The station (5 m grid) where the reference speed varies least over the next `span`
    /// metres: the flattest stretch of the circuit (a straight near top speed).
    fn flat_station(&self, span: f64) -> f64 {
        let range = |s: f64| {
            let mut lo = f64::INFINITY;
            let mut hi = f64::NEG_INFINITY;
            for k in 0..=(span / 10.0) as usize {
                let v = self.profile.v_at(self.track.wrap_s(s + 10.0 * k as f64));
                lo = lo.min(v);
                hi = hi.max(v);
            }
            hi - lo
        };
        (0..(self.track.length() / 5.0) as usize)
            .map(|k| k as f64 * 5.0)
            .min_by(|a, b| range(*a).total_cmp(&range(*b)))
            .expect("the circuit has stations")
    }

    /// A station where the reference speed falls by more than `drop` within `within` metres.
    fn braking_station(&self, drop: f64, within: f64) -> f64 {
        (0..(self.track.length() / 5.0) as usize)
            .map(|k| k as f64 * 5.0)
            .find(|&s| {
                self.profile.v_at(s) - self.profile.v_at(self.track.wrap_s(s + within)) > drop
                    && self.profile.v_at(s) > 40.0
            })
            .expect("the circuit has a braking zone")
    }
}

fn car(id: u32, ds: f64, s_dot: f64) -> PerceivedCar {
    PerceivedCar {
        id,
        ds,
        t: 0.0,
        s_dot,
        t_dot: 0.0,
        yaw_rel: 0.0,
        half_length: 2.4,
        half_width: 0.95,
    }
}

/// A test rig: one lead model observed from a fixed ego station.
struct Rig<'a> {
    fx: &'a Fx,
    model: LeadModel,
    ego_s: f64,
    ego_speed: f64,
    tick: u64,
}

impl<'a> Rig<'a> {
    fn new(fx: &'a Fx, ego_s: f64) -> Rig<'a> {
        Rig {
            fx,
            model: LeadModel::new(),
            ego_s,
            ego_speed: 40.0,
            tick: 0,
        }
    }

    fn step(&mut self, cars: &[PerceivedCar]) {
        let hazard = self.fx.hazard();
        self.model.update(
            cars.iter().copied(),
            &UpdateCtx {
                tick: self.tick,
                track: &self.fx.track,
                profile: &self.fx.profile,
                ego_s: self.ego_s,
                ego_speed: self.ego_speed,
                hazard: &hazard,
            },
        );
        self.tick += 1;
    }

    /// The reference speed at the station `ds` ahead of the ego.
    fn v_ref(&self, ds: f64) -> f64 {
        self.fx.profile.v_at(self.fx.track.wrap_s(self.ego_s + ds))
    }
}

// ----------------------------------------------------------------- pace estimate

#[test]
fn the_pace_starts_at_one_and_follows_the_ratio_with_a_three_second_mean() {
    let fx = Fx::new();
    let s = fx.flat_station(300.0);
    let mut rig = Rig::new(&fx, s);
    assert_eq!(rig.model.pace(7), 1.0, "an unseen car");
    let v = 0.90 * rig.v_ref(60.0);
    // One tick moves the pace by the discrete 3.0 s mean.
    rig.step(&[car(7, 60.0, v)]);
    let alpha = 1.0 - (-SIM_DT / PACE_TAU_S).exp();
    assert!((rig.model.pace(7) - (1.0 + alpha * (0.90 - 1.0))).abs() < 1e-9);
    // After 3 s the gap to the ratio has fallen to 1/e of the initial one.
    for _ in 1..180 {
        rig.step(&[car(7, 60.0, v)]);
    }
    let want = 0.90 + (1.0 - 0.90) * (-1.0_f64).exp();
    assert!(
        (rig.model.pace(7) - want).abs() < 2e-3,
        "{} vs {want}",
        rig.model.pace(7)
    );
    // And it converges to the ratio.
    for _ in 0..3000 {
        rig.step(&[car(7, 60.0, v)]);
    }
    assert!((rig.model.pace(7) - 0.90).abs() < 1e-3);
}

#[test]
fn the_pace_is_clamped_and_keyed_by_the_car_id() {
    let fx = Fx::new();
    let s = fx.flat_station(300.0);
    let mut rig = Rig::new(&fx, s);
    let v_ref = rig.v_ref(60.0);
    for _ in 0..3000 {
        // Car 3 is much faster than the profile, car 4 much slower (and car 5 normal).
        rig.step(&[
            car(3, 60.0, 1.5 * v_ref),
            car(4, 60.0, 0.5 * v_ref),
            car(5, 60.0, v_ref),
        ]);
    }
    assert_eq!(rig.model.pace(3), PACE_MAX);
    assert_eq!(rig.model.pace(4), PACE_MIN);
    assert!((rig.model.pace(5) - 1.0).abs() < 1e-9);
    // The state is per id: car 5 is unaffected by cars 3 and 4.
    let mut alone = Rig::new(&fx, s);
    for _ in 0..3000 {
        alone.step(&[car(5, 60.0, v_ref)]);
    }
    assert_eq!(alone.model.pace(5).to_bits(), rig.model.pace(5).to_bits());
}

#[test]
fn a_car_that_leaves_the_view_is_forgotten_and_starts_again_at_one() {
    let fx = Fx::new();
    let s = fx.flat_station(300.0);
    let mut rig = Rig::new(&fx, s);
    let v = 0.85 * rig.v_ref(60.0);
    for _ in 0..600 {
        rig.step(&[car(2, 60.0, v)]);
    }
    assert!(rig.model.pace(2) < 0.9);
    rig.step(&[]);
    assert_eq!(rig.model.pace(2), 1.0);
    assert!(!rig.model.is_anomalous(2));
}

#[test]
fn an_empty_view_touches_no_state() {
    let fx = Fx::new();
    let mut rig = Rig::new(&fx, 100.0);
    for _ in 0..100 {
        rig.step(&[]);
    }
    assert!(rig.model.cars.is_empty());
    assert_eq!(rig.model.status(), PredictiveStatus::default());
}

// ------------------------------------------------------------ predicted trajectory

#[test]
fn the_lead_trajectory_follows_its_pace_scaled_profile() {
    let fx = Fx::new();
    let s = fx.flat_station(500.0);
    let model = LeadModel::new();
    let pc = fx.pred(&model);
    let v_ref = fx.profile.v_at(s);
    // A lead on its profile on a flat stretch keeps its speed.
    let x = lead_trajectory(&pc, &fx.track, s, v_ref, 1.0);
    assert_eq!(x[0], 0.0);
    let total = x[PREDICT_STEPS];
    // The profile still rises a little along the flattest stretch: within 12%.
    assert!(
        (total - v_ref * PREDICT_HORIZON_S).abs() < 0.12 * v_ref * PREDICT_HORIZON_S,
        "{total} vs {}",
        v_ref * PREDICT_HORIZON_S
    );
    // A slower pace scales the speed down: the lead is never expected above p v_ref.
    let slow = lead_trajectory(&pc, &fx.track, s, v_ref, 0.8);
    assert!(slow[PREDICT_STEPS] < total);
    for k in 0..PREDICT_STEPS {
        let step = slow[k + 1] - slow[k];
        assert!(step >= 0.0);
        assert!(
            step <= 0.8 * fx.profile.v_at(fx.track.wrap_s(s + slow[k])) * PREDICT_STEP_S + 1e-9
        );
    }
    // A lead below its pace accelerates with the envelope's acceleration, not instantly.
    let from_slow = lead_trajectory(&pc, &fx.track, s, 0.5 * v_ref, 1.0);
    assert!(from_slow[PREDICT_STEPS] > 0.5 * v_ref * PREDICT_HORIZON_S);
    assert!(from_slow[PREDICT_STEPS] < total);
    let a0 = fx.envelope.drive_accel(0.5 * v_ref, 0.0, 1.0, 0.0).max(0.0);
    // After the first step the speed is at most v_c + a_acc dt.
    assert!(
        from_slow[2] - from_slow[1] <= (0.5 * v_ref + a0 * PREDICT_STEP_S) * PREDICT_STEP_S + 1e-9
    );
}

#[test]
fn a_lead_before_a_braking_zone_is_predicted_to_slow_down() {
    let fx = Fx::new();
    let s = fx.braking_station(15.0, 150.0);
    let model = LeadModel::new();
    let pc = fx.pred(&model);
    let v = fx.profile.v_at(s);
    let x = lead_trajectory(&pc, &fx.track, s, v, 1.0);
    // Constant speed would cover v * 6 s; the profile drops, so the lead covers less.
    assert!(x[PREDICT_STEPS] < 0.95 * v * PREDICT_HORIZON_S);
    // The predicted speed at the end is the profile there, not the current speed.
    let last = (x[PREDICT_STEPS] - x[PREDICT_STEPS - 1]) / PREDICT_STEP_S;
    assert!(last < 0.95 * v, "{last} vs {v}");
}

// ------------------------------------------------------------------- v_P bisection

#[test]
fn the_bound_is_tight_and_never_asks_for_more_room_than_exists() {
    let fx = Fx::new();
    let s = fx.flat_station(500.0);
    let model = LeadModel::new();
    let pc = fx.pred(&model);
    let v_lead = fx.profile.v_at(s) * 0.9;
    let mut finite = 0;
    for gap in [-1.0, 0.5, 3.0, 10.0, 30.0] {
        // (-1 m: bodies overlapping longitudinally; 0.5 m: inside the 1 m floor.)
        let c = car(1, gap + 2.0 * EGO_HL + 0.0, v_lead);
        let bound = expected_bound(&pc, &fx.track, s, &c, gap, A_BRAKE, TAU);
        let xc = lead_trajectory(&pc, &fx.track, fx.track.wrap_s(s + c.ds), v_lead, 1.0);
        let g_req = D_PRED_M.min(gap);
        let at = |u: f64| min_predicted_gap(&pc, &fx.track, s, &xc, gap, A_BRAKE, TAU, u);
        if bound.is_infinite() {
            // No restriction: the ego's own profile speed is already fine.
            assert!(at(fx.profile.v_at(s)) >= g_req, "gap {gap}");
            continue;
        }
        assert!(bound >= 0.0, "gap {gap}: {bound}");
        finite += 1;
        assert!(at(bound) >= g_req, "gap {gap}: feasible at the bound");
        if bound > 0.0 {
            assert!(
                at(bound + 0.01) < g_req,
                "gap {gap}: a faster ego violates it ({} at {})",
                at(bound + 0.01),
                bound + 0.01
            );
        }
        // Stopping is always feasible (the lead never goes backwards).
        assert!(at(0.0) >= g_req);
    }
    assert!(finite >= 3, "the tightness check ran for {finite} gaps");
}

#[test]
fn the_bound_grows_with_the_gap_and_with_the_lead_speed() {
    let fx = Fx::new();
    let s = fx.flat_station(500.0);
    let model = LeadModel::new();
    let pc = fx.pred(&model);
    let bound = |gap: f64, v_lead: f64| {
        let c = car(1, gap + 2.0 * EGO_HL, v_lead);
        expected_bound(&pc, &fx.track, s, &c, gap, A_BRAKE, TAU)
    };
    let v_ref = fx.profile.v_at(s);
    let mut prev = -1.0;
    for gap in [2.0, 5.0, 10.0, 20.0, 40.0] {
        let b = bound(gap, 0.9 * v_ref);
        assert!(b >= prev, "monotone in the gap: {b} after {prev}");
        prev = b;
    }
    assert!(bound(10.0, 0.9 * v_ref) > bound(10.0, 0.5 * v_ref));
}

#[test]
fn a_distant_lead_does_not_restrict_the_ego() {
    let fx = Fx::new();
    let s = fx.flat_station(500.0);
    let model = LeadModel::new();
    let pc = fx.pred(&model);
    let v_ref = fx.profile.v_at(s);
    let c = car(1, 400.0, 0.9 * v_ref);
    let b = expected_bound(&pc, &fx.track, s, &c, 400.0 - 2.0 * EGO_HL, A_BRAKE, TAU);
    assert_eq!(b, f64::INFINITY);
}

/// The point of ADR-0012: behind a lead that keeps its pace the expected-behaviour bound
/// lets the ego sit far closer than the worst-case bound does.
#[test]
fn behind_a_steady_lead_the_bound_is_looser_than_the_worst_case() {
    let fx = Fx::new();
    let s = fx.flat_station(500.0);
    let model = LeadModel::new();
    let pc = fx.pred(&model);
    let v_lead = fx.profile.v_at(s);
    // Ego at the lead's speed with 10 m: the worst case needs d0 + v tau = ~18 m.
    let gap = 10.0;
    let c = car(1, gap + 2.0 * EGO_HL, v_lead);
    let v_p = expected_bound(&pc, &fx.track, s, &c, gap, A_BRAKE, TAU);
    let v_s = safe_speed(v_lead, gap, v_lead, A_BRAKE, TAU);
    assert!(v_s <= v_lead + 1e-9, "no room in the worst case: {v_s}");
    assert!(v_p > v_lead, "v_P {v_p} allows the lead's speed and more");
}

/// A lead that will brake for a corner shrinks the bound: the same gap and speed give a
/// lower bound before a braking zone than on a flat stretch.
#[test]
fn a_lead_about_to_brake_for_a_corner_lowers_the_bound() {
    let fx = Fx::new();
    let flat = fx.flat_station(500.0);
    let brk = fx.braking_station(15.0, 150.0);
    let model = LeadModel::new();
    let pc = fx.pred(&model);
    let gap = 12.0;
    // Compare the *room* the lead's predicted motion leaves: distance covered in 6 s.
    let v = fx.profile.v_at(flat).min(fx.profile.v_at(brk));
    let x_flat = lead_trajectory(&pc, &fx.track, flat, v, 1.0)[PREDICT_STEPS];
    let x_brk = lead_trajectory(&pc, &fx.track, brk, v, 1.0)[PREDICT_STEPS];
    assert!(x_brk < x_flat);
    // And the bound at equal ego speed cap is not larger when the lead brakes.
    let c = car(1, gap + 2.0 * EGO_HL, v);
    let b_flat = expected_bound(&pc, &fx.track, flat, &c, gap, A_BRAKE, TAU);
    let b_brk = expected_bound(&pc, &fx.track, brk, &c, gap, A_BRAKE, TAU);
    assert!(b_brk <= b_flat, "{b_brk} vs {b_flat}");
}

// ------------------------------------------------------------------ anomaly latch

/// A normal lead on the flat stretch, 60 m ahead, on its profile.
fn normal(rig: &Rig<'_>) -> PerceivedCar {
    car(1, 60.0, rig.v_ref(60.0))
}

fn rig_on_flat(fx: &Fx) -> Rig<'_> {
    let s = fx.flat_station(300.0);
    let mut rig = Rig::new(fx, s);
    rig.ego_speed = fx.profile.v_at(s);
    // Past the first 30 s of the race: the speed criterion is active.
    rig
}

#[test]
fn a_car_on_its_pace_is_never_anomalous() {
    let fx = Fx::new();
    let mut rig = rig_on_flat(&fx);
    let c = normal(&rig);
    for _ in 0..600 {
        rig.step(&[c]);
    }
    assert!(!rig.model.is_anomalous(1));
    assert_eq!(rig.model.status(), PredictiveStatus::default());
}

#[test]
fn hard_braking_is_an_anomaly_after_one_tenth_of_a_second() {
    let fx = Fx::new();
    let mut rig = rig_on_flat(&fx);
    let mut c = normal(&rig);
    for _ in 0..30 {
        rig.step(&[c]);
    }
    // 10 m/s^2 on a flat profile: 3 m/s^2 above what the profile implies.
    let per_tick = 10.0 * SIM_DT;
    for k in 1..=ANOMALY_DECEL_TICKS {
        c.s_dot -= per_tick;
        rig.step(&[c]);
        assert_eq!(
            rig.model.is_anomalous(1),
            k >= ANOMALY_DECEL_TICKS,
            "after {k} braking ticks"
        );
    }
    let st = rig.model.status();
    assert_eq!(st.anomaly_onsets, 1);
    assert_eq!(st.last_onset.map(|(id, _)| id), Some(1));
    assert_eq!(st.anomalous_now, 1);
}

#[test]
fn a_deceleration_within_three_metres_per_second_squared_of_the_profile_is_normal() {
    let fx = Fx::new();
    let mut rig = rig_on_flat(&fx);
    let mut c = normal(&rig);
    for _ in 0..30 {
        rig.step(&[c]);
    }
    // 2.9 m/s^2 for 1 s on a flat profile: below the excess threshold.
    for _ in 0..60 {
        c.s_dot -= 2.9 * SIM_DT;
        rig.step(&[c]);
        assert!(!rig.model.is_anomalous(1));
    }
}

#[test]
fn braking_the_profile_asks_for_is_not_an_anomaly() {
    let fx = Fx::new();
    let brk = fx.braking_station(15.0, 150.0);
    let mut rig = Rig::new(&fx, brk);
    rig.ego_speed = fx.profile.v_at(brk);
    // The lead follows its profile down the braking zone at its own station.
    let mut ds = 60.0;
    let mut v = fx.profile.v_at(fx.track.wrap_s(brk + ds));
    for _ in 0..200 {
        let v_ref = fx.profile.v_at(fx.track.wrap_s(brk + ds));
        v = v.min(v_ref);
        rig.step(&[car(1, ds, v)]);
        assert!(!rig.model.is_anomalous(1), "ds {ds} v {v}");
        ds += v * SIM_DT;
    }
}

#[test]
fn a_slow_car_is_anomalous_and_the_latch_holds_for_two_seconds() {
    let fx = Fx::new();
    let mut rig = rig_on_flat(&fx);
    let v_ref = rig.v_ref(60.0);
    // 0.6 of the profile: below 0.85 p v_ref (p >= 0.8 -> threshold >= 0.68 v_ref only
    // after the pace has fallen; at the start p = 1 -> 0.85).
    rig.step(&[car(1, 60.0, 0.6 * v_ref)]);
    assert!(rig.model.is_anomalous(1), "slow at once");
    // Back to its pace: clear, but latched for 2.0 s.
    let c = normal(&rig);
    for k in 1..ANOMALY_CLEAR_TICKS {
        rig.step(&[c]);
        // The pace has fallen toward 0.6 in the meantime; the car at the profile is normal.
        assert!(rig.model.is_anomalous(1), "still latched at clear tick {k}");
    }
    rig.step(&[c]);
    assert!(!rig.model.is_anomalous(1), "released after 2.0 s clear");
    assert_eq!(rig.model.status().anomaly_onsets, 1);
}

#[test]
fn a_new_anomaly_restarts_the_clear_time() {
    let fx = Fx::new();
    let mut rig = rig_on_flat(&fx);
    let v_ref = rig.v_ref(60.0);
    rig.step(&[car(1, 60.0, 0.5 * v_ref)]);
    let c = normal(&rig);
    for _ in 0..(ANOMALY_CLEAR_TICKS - 5) {
        rig.step(&[c]);
    }
    assert!(rig.model.is_anomalous(1));
    // Anomalous again just before the release: the count restarts.
    rig.step(&[car(1, 60.0, 0.3 * v_ref)]);
    for k in 1..ANOMALY_CLEAR_TICKS {
        rig.step(&[c]);
        assert!(rig.model.is_anomalous(1), "tick {k}");
    }
    rig.step(&[c]);
    assert!(!rig.model.is_anomalous(1));
    // The restart is not a new onset.
    assert_eq!(rig.model.status().anomaly_onsets, 1);
}

#[test]
fn the_stop_and_spin_predicates_and_the_track_limits_are_anomalies() {
    let fx = Fx::new();
    // A stopped car ahead (4-1).
    let mut rig = rig_on_flat(&fx);
    rig.step(&[car(1, 60.0, 0.0)]);
    assert!(rig.model.is_anomalous(1));
    // A spinning car (4-2): a large yaw to the line.
    let mut rig = rig_on_flat(&fx);
    let mut spin = normal(&rig);
    spin.yaw_rel = 1.2;
    rig.step(&[spin]);
    assert!(rig.model.is_anomalous(1));
    // A car outside the track limits, otherwise on its pace.
    let mut rig = rig_on_flat(&fx);
    let mut off = normal(&rig);
    off.t = 60.0;
    rig.step(&[off]);
    assert!(rig.model.is_anomalous(1));
    // The same car on the track is fine.
    let mut rig = rig_on_flat(&fx);
    let on = normal(&rig);
    rig.step(&[on]);
    assert!(!rig.model.is_anomalous(1));
}

#[test]
fn anomalies_are_per_car() {
    let fx = Fx::new();
    let mut rig = rig_on_flat(&fx);
    let ok = car(1, 60.0, rig.v_ref(60.0));
    let stopped = car(2, 100.0, 0.0);
    rig.step(&[ok, stopped]);
    assert!(!rig.model.is_anomalous(1));
    assert!(rig.model.is_anomalous(2));
    assert_eq!(rig.model.status().anomalous_now, 1);
}

// --------------------------------------------------------------- the composition

fn path_ctx<'a>(fx: &'a Fx, ego_s: f64, v: f64) -> PathCtx<'a> {
    PathCtx {
        track: &fx.track,
        ego_s,
        ego_t: 0.0,
        ego_speed: v,
        ego_half_length: EGO_HL,
        ego_half_width: EGO_HW,
        planned_t: &|_| 0.0,
        offset_active: false,
        transition_len: &|_| 5.0,
    }
}

#[test]
fn a_normal_car_is_bounded_by_vp_and_an_anomalous_one_by_the_worst_case_vs() {
    let fx = Fx::new();
    let mut rig = rig_on_flat(&fx);
    let v = rig.ego_speed;
    let v_lead = rig.v_ref(30.0);
    let normal_car = car(1, 30.0, v_lead);
    for _ in 0..30 {
        rig.step(&[normal_car]);
    }
    let ctx = path_ctx(&fx, rig.ego_s, v);
    let gap = 30.0 - 2.0 * EGO_HL;
    let v_s = safe_speed(v_lead, gap, v, A_BRAKE, TAU);

    let pc = fx.pred(&rig.model);
    let ia = assess_with(
        [normal_car].into_iter(),
        v,
        A_BRAKE,
        A_BRAKE,
        TAU,
        &ctx,
        Some(&pc),
    );
    assert_eq!(ia.lead.map(|l| l.id), Some(1));
    assert!(!ia.worst_case.contains(1), "a normal car is not worst case");
    assert!(ia.v_safe > v_s, "v_P {} > v_S {v_s}", ia.v_safe);

    // The same car flagged anomalous gets exactly the worst-case bound.
    let mut rig = rig_on_flat(&fx);
    let braking = car(1, 30.0, 0.5 * v_lead);
    rig.step(&[braking]);
    assert!(rig.model.is_anomalous(1));
    let pc = fx.pred(&rig.model);
    let ia = assess_with(
        [braking].into_iter(),
        v,
        A_BRAKE,
        A_BRAKE,
        TAU,
        &ctx,
        Some(&pc),
    );
    assert!(ia.worst_case.contains(1));
    assert_eq!(
        ia.v_safe.to_bits(),
        safe_speed(braking.s_dot, gap, v, A_BRAKE, TAU).to_bits()
    );

    // Without a prediction context every car is worst case (the old design).
    let ia = assess_with(
        [normal_car].into_iter(),
        v,
        A_BRAKE,
        A_BRAKE,
        TAU,
        &ctx,
        None,
    );
    assert!(ia.worst_case.contains(1) && ia.worst_case.contains(99));
    assert_eq!(ia.v_safe.to_bits(), v_s.to_bits());
}

#[test]
fn the_worst_case_set_holds_four_ids_and_overflows_to_all() {
    let mut w = WorstCase::NONE;
    assert!(!w.contains(0) && !w.contains(7));
    for id in [3, 5, 3, 9, 11] {
        w.insert(id);
    }
    for id in [3, 5, 9, 11] {
        assert!(w.contains(id));
    }
    assert!(!w.contains(4), "four ids fit exactly");
    w.insert(4);
    assert!(
        w.contains(4) && w.contains(1000),
        "overflow covers every car"
    );
    assert!(WorstCase::ALL.contains(0));
}

#[test]
fn no_car_in_path_gives_no_bound_and_no_worst_case() {
    let fx = Fx::new();
    let rig = rig_on_flat(&fx);
    let ctx = path_ctx(&fx, rig.ego_s, rig.ego_speed);
    let pc = fx.pred(&rig.model);
    let ia = assess_with(
        std::iter::empty(),
        rig.ego_speed,
        A_BRAKE,
        A_BRAKE,
        TAU,
        &ctx,
        Some(&pc),
    );
    assert_eq!(ia.lead, None);
    assert_eq!(ia.v_safe, f64::INFINITY);
    assert_eq!(ia.worst_case, WorstCase::NONE);
}

// ------------------------------------------------- anticipation window (Amendment 1)

/// The lowest sample of the profile on a fine grid over `[from, to]` (wrapped).
fn fine_min(fx: &Fx, from: f64, to: f64) -> f64 {
    let n = ((to - from) / 0.25).ceil() as usize;
    (0..=n)
        .map(|i| {
            fx.profile
                .v_at(fx.track.wrap_s(from + (to - from) * i as f64 / n as f64))
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn the_window_reaches_thirty_metres_back_and_one_second_ahead_through_the_seam() {
    let fx = Fx::new();
    let len = fx.track.length();
    // Includes the start/finish seam: s = 10 m reaches back to len - 20 m.
    for (s, v) in [
        (10.0, 50.0),
        (len - 5.0, 60.0),
        (len - 40.0, 70.0),
        (500.0, 30.0),
    ] {
        let got = window_min_v(&fx.profile, &fx.track, s, v);
        let want = fine_min(&fx, s - WINDOW_BEHIND_M, s + v * T_EARLY_S);
        assert!(got >= want - 1e-9, "s {s}: {got} below the minimum {want}");
        assert!(got <= want + 0.3, "s {s}: {got} vs {want}");
        let st = window_stats(&fx.profile, &fx.track, s, v);
        assert_eq!(st.min_v.to_bits(), got.to_bits());
    }
    // 30 m back and v * 1 s ahead: probe with the global low point.
    let s_low = (0..(len / 2.0) as usize)
        .map(|k| k as f64 * 2.0)
        .min_by(|a, b| fx.profile.v_at(*a).total_cmp(&fx.profile.v_at(*b)))
        .unwrap();
    let low = fx.profile.v_at(s_low);
    let at = |s: f64, v: f64| window_min_v(&fx.profile, &fx.track, s, v);
    assert!(
        (at(s_low + 28.0, 0.0) - low).abs() < 1e-6,
        "28 m behind is inside"
    );
    assert!(at(s_low + 36.0, 0.0) > low + 1e-6, "36 m behind is outside");
    assert!(
        (at(s_low - 38.0, 40.0) - low).abs() < 1e-6,
        "1 s ahead at 40 m/s reaches 40 m"
    );
    assert!(at(s_low - 46.0, 40.0) > low + 1e-6, "46 m ahead is outside");
}

#[test]
fn a_lead_after_a_braking_zone_is_expected_at_the_windowed_minimum() {
    let fx = Fx::new();
    let brk = fx.braking_station(15.0, 150.0);
    // The lowest profile speed within 200 m after the braking point.
    let s_low = (0..100)
        .map(|k| fx.track.wrap_s(brk + 2.0 * k as f64))
        .min_by(|a, b| fx.profile.v_at(*a).total_cmp(&fx.profile.v_at(*b)))
        .unwrap();
    let low = fx.profile.v_at(s_low);
    let model = LeadModel::new();
    let pc = fx.pred(&model);
    // 10 m past the minimum: the 30 m behind still count, so the lead is not expected to
    // speed up beyond the minimum although the exact-station profile is higher.
    let s0 = fx.track.wrap_s(s_low + 10.0);
    let x = lead_trajectory(&pc, &fx.track, s0, low, 1.0);
    let v1 = (x[1] - x[0]) / PREDICT_STEP_S;
    assert!(v1 <= low + 1e-9, "{v1} vs {low}");
}

#[test]
fn a_lead_before_a_braking_zone_is_expected_to_slow_one_second_early() {
    let fx = Fx::new();
    let brk = fx.braking_station(15.0, 150.0);
    let model = LeadModel::new();
    let pc = fx.pred(&model);
    let mut found = false;
    for k in 0..40 {
        let s = fx.track.wrap_s(brk - 60.0 + 3.0 * k as f64);
        let v = fx.profile.v_at(s);
        let wmin = window_min_v(&fx.profile, &fx.track, s, v);
        if wmin < v - 1.0 {
            let x = lead_trajectory(&pc, &fx.track, s, v, 1.0);
            let v1 = (x[1] - x[0]) / PREDICT_STEP_S;
            assert!(v1 <= wmin + 1e-9, "{v1} vs window minimum {wmin}");
            assert!(v1 < v - 0.9);
            found = true;
        }
    }
    assert!(
        found,
        "the window must reach lower values before a braking zone"
    );
}

#[test]
fn the_pace_is_not_updated_where_the_profile_falls_over_the_window() {
    let fx = Fx::new();
    let brk = fx.braking_station(15.0, 150.0);
    let mut rig = Rig::new(&fx, brk);
    let ds = 60.0;
    let s_car = fx.track.wrap_s(brk + ds);
    let st = window_stats(&fx.profile, &fx.track, s_car, 40.0);
    assert!(
        !st.non_decreasing,
        "the test station must have a falling profile in its window"
    );
    // A car much slower than the profile: the pace stays at 1.0 here.
    let v = 0.9 * fx.profile.v_at(s_car);
    for _ in 0..300 {
        rig.step(&[car(1, ds, v)]);
    }
    assert_eq!(rig.model.pace(1), 1.0);
    // Where the profile does not fall over the window the pace updates.
    let s_up = (0..(fx.track.length() / 5.0) as usize)
        .map(|k| k as f64 * 5.0)
        .find(|&s| {
            let st = window_stats(&fx.profile, &fx.track, s, 30.0);
            st.non_decreasing && fx.profile.v_at(s) > 10.0
        })
        .expect("a rising or flat stretch exists");
    let mut up = Rig::new(&fx, fx.track.wrap_s(s_up - 60.0));
    let v = 0.9 * fx.profile.v_at(s_up);
    for _ in 0..300 {
        up.step(&[car(1, 60.0, v)]);
    }
    assert!(up.model.pace(1) < 1.0);
}

/// Whether the 4-1 / 4-2 predicates are quiet for a car `ds` ahead of an ego at `ego_s` with
/// the speed `v` (a car with no lateral motion where the line itself moves sideways can
/// trip 4-2; these tests are about the deceleration and speed criteria only).
fn quiet(fx: &Fx, ego_s: f64, ds: f64, v: f64) -> bool {
    let hz = fx.hazard();
    !stop_or_spin(&car(1, ds, v), ego_s, 40.0, &hz)
}

#[test]
fn braking_the_window_requires_is_normal_but_a_sudden_stop_far_from_one_is_not() {
    let fx = Fx::new();
    let brk = fx.braking_station(15.0, 150.0);
    // A station shortly before the braking point: the window reaches the braking zone, and
    // the 4-1 / 4-2 predicates stay quiet while the car slows down.
    let (s_car, v0, w) = (0..12)
        .map(|k| fx.track.wrap_s(brk - 55.0 + 5.0 * k as f64))
        .filter_map(|s| {
            let v0 = fx.profile.v_at(s);
            let w = window_stats(&fx.profile, &fx.track, s, v0);
            let ego = fx.track.wrap_s(s - 60.0);
            (w.max_decel > 4.0 && quiet(&fx, ego, 60.0, v0) && quiet(&fx, ego, 60.0, 0.8 * v0))
                .then_some((s, v0, w))
        })
        .next()
        .expect("a calm station before a braking zone");
    let run = |extra: f64, ticks: u32| {
        let mut rig = Rig::new(&fx, fx.track.wrap_s(s_car - 60.0));
        let mut c = car(1, 60.0, v0);
        for _ in 0..30 {
            rig.step(&[c]);
        }
        let mut ever = false;
        for _ in 0..ticks {
            c.s_dot -= (w.max_decel + extra) * SIM_DT;
            rig.step(&[c]);
            ever |= rig.model.is_anomalous(1);
        }
        ever
    };
    // a_exp,max + 2.5 m/s^2 is normal (an early start); + 4.0 m/s^2 is an anomaly.
    assert!(!run(2.5, 20));
    assert!(run(4.0, ANOMALY_DECEL_TICKS + 2));
    // On a flat stretch the window requires almost nothing, so a full brake (10 m/s^2,
    // `hard_braking_is_an_anomaly_after_one_tenth_of_a_second`) is far above a_exp,max + 3.
    let flat = fx.flat_station(300.0);
    let w = window_stats(&fx.profile, &fx.track, fx.track.wrap_s(flat + 60.0), 60.0);
    assert!(w.max_decel < 1.0, "flat stretch: {}", w.max_decel);
}

#[test]
fn the_speed_criterion_is_active_from_tick_zero() {
    // Amendment 1 ruling: no start-phase suspension; a standing start is the
    // worst-case regime.
    let fx = Fx::new();
    let mut rig = rig_on_flat(&fx);
    assert_eq!(rig.tick, 0);
    let v_ref = rig.v_ref(60.0);
    rig.step(&[car(1, 60.0, 0.6 * v_ref)]);
    assert!(rig.model.is_anomalous(1), "speed anomaly at tick 0");
    // Negative control: a car at the profile speed is not anomalous at tick 0.
    let mut rig = rig_on_flat(&fx);
    let v_ref = rig.v_ref(60.0);
    rig.step(&[car(1, 60.0, v_ref)]);
    assert!(!rig.model.is_anomalous(1), "normal car at tick 0");
}

#[test]
fn the_speed_criterion_is_relative_to_the_windowed_minimum() {
    let fx = Fx::new();
    let brk = fx.braking_station(15.0, 150.0);
    // A station inside the braking zone where the window minimum is well below the
    // exact-station profile, and the predicates are quiet for the test speeds.
    let (ds, v_ref_here, wmin) = (0..400)
        .map(|k| {
            let ds = 40.0 + 2.0 * k as f64;
            let s = fx.track.wrap_s(brk + ds);
            (
                ds,
                fx.profile.v_at(s),
                window_min_v(&fx.profile, &fx.track, s, 40.0),
            )
        })
        .find(|(ds, v, m)| {
            0.85 * *v > 0.95 * *m + 0.5
                && quiet(&fx, brk, *ds, 0.95 * *m)
                && quiet(&fx, brk, *ds, 0.6 * *m)
        })
        .expect("a braking-zone sample");
    // A car at 0.95 of the windowed minimum is below 0.85 of the exact profile, but it is
    // following the braking profile: not anomalous.
    let mut rig = Rig::new(&fx, brk);
    let v = 0.95 * wmin;
    assert!(v < 0.85 * v_ref_here);
    rig.step(&[car(1, ds, v)]);
    assert!(!rig.model.is_anomalous(1));
    // 0.6 of the windowed minimum is anomalous.
    let mut rig = Rig::new(&fx, brk);
    rig.step(&[car(1, ds, 0.6 * wmin)]);
    assert!(rig.model.is_anomalous(1));
}
