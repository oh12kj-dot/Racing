//! Unit tests of the predictive safety bound (ADR-0012).

use super::*;
use crate::interaction::{assess_with, safe_speed, PathCtx, WorstCase};
use sim_line::Corridor;
use sim_math::DetMath;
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
            hazards: &[],
            pit_queue: false,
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
    let alpha = 1.0 - (-SIM_DT / PACE_TAU_S).dexp();
    assert!((rig.model.pace(7) - (1.0 + alpha * (0.90 - 1.0))).abs() < 1e-9);
    // After 3 s the gap to the ratio has fallen to 1/e of the initial one.
    for _ in 1..180 {
        rig.step(&[car(7, 60.0, v)]);
    }
    let want = 0.90 + (1.0 - 0.90) * (-1.0_f64).dexp();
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
    let x = lead_trajectory(&pc, &fx.track, s, v_ref, 1.0, LeadMode::Normal);
    assert_eq!(x[0], 0.0);
    let total = x[PREDICT_STEPS];
    // The profile still rises a little along the flattest stretch: within 12%.
    assert!(
        (total - v_ref * PREDICT_HORIZON_S).abs() < 0.12 * v_ref * PREDICT_HORIZON_S,
        "{total} vs {}",
        v_ref * PREDICT_HORIZON_S
    );
    // A slower pace scales the speed down: the lead is never expected above p v_ref.
    let slow = lead_trajectory(&pc, &fx.track, s, v_ref, 0.8, LeadMode::Normal);
    assert!(slow[PREDICT_STEPS] < total);
    for k in 0..PREDICT_STEPS {
        let step = slow[k + 1] - slow[k];
        assert!(step >= 0.0);
        assert!(
            step <= 0.8 * fx.profile.v_at(fx.track.wrap_s(s + slow[k])) * PREDICT_STEP_S + 1e-9
        );
    }
    // A lead below its pace accelerates with the envelope's acceleration, not instantly.
    let from_slow = lead_trajectory(&pc, &fx.track, s, 0.5 * v_ref, 1.0, LeadMode::Normal);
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
    let x = lead_trajectory(&pc, &fx.track, s, v, 1.0, LeadMode::Normal);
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
        let bound = expected_bound(&pc, &fx.track, s, &c, gap, A_BRAKE, TAU, None);
        let xc = lead_trajectory(
            &pc,
            &fx.track,
            fx.track.wrap_s(s + c.ds),
            v_lead,
            1.0,
            LeadMode::Normal,
        );
        let g_req = D_PRED_M.min(gap);
        let at = |u: f64| min_predicted_gap(&pc, &fx.track, s, &xc, gap, A_BRAKE, TAU, u, 0);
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
        expected_bound(&pc, &fx.track, s, &c, gap, A_BRAKE, TAU, None)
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
    let b = expected_bound(
        &pc,
        &fx.track,
        s,
        &c,
        400.0 - 2.0 * EGO_HL,
        A_BRAKE,
        TAU,
        None,
    );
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
    let v_p = expected_bound(&pc, &fx.track, s, &c, gap, A_BRAKE, TAU, None);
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
    let x_flat = lead_trajectory(&pc, &fx.track, flat, v, 1.0, LeadMode::Normal)[PREDICT_STEPS];
    let x_brk = lead_trajectory(&pc, &fx.track, brk, v, 1.0, LeadMode::Normal)[PREDICT_STEPS];
    assert!(x_brk < x_flat);
    // And the bound at equal ego speed cap is not larger when the lead brakes.
    let c = car(1, gap + 2.0 * EGO_HL, v);
    let b_flat = expected_bound(&pc, &fx.track, flat, &c, gap, A_BRAKE, TAU, None);
    let b_brk = expected_bound(&pc, &fx.track, brk, &c, gap, A_BRAKE, TAU, None);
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

/// Realistic R2: a slow exit (a car well below the profile but accelerating) is released by the
/// speed criterion with the switch on; with it off, or for a car that is not accelerating, the
/// latch holds as before.
#[test]
fn an_accelerating_slow_car_is_released_only_with_the_waiver() {
    let fx = Fx::new();
    let run = |waiver: bool, accel: f64| {
        let mut rig = rig_on_flat(&fx);
        rig.model.set_slow_accel_waiver(waiver);
        let v_ref = rig.v_ref(60.0);
        let mut v = 0.6 * v_ref;
        let mut latched = Vec::new();
        for _ in 0..60 {
            rig.step(&[car(1, 60.0, v)]);
            latched.push(rig.model.is_anomalous(1));
            v += accel * SIM_DT;
        }
        // Still well below 0.85 v_ref after 1 s.
        assert!(v < 0.75 * v_ref, "v {v} v_ref {v_ref}");
        latched
    };
    // First seen slow (no acceleration measured yet): latched at once in every case.
    for (w, a) in [(true, 2.0), (false, 2.0), (true, 0.0)] {
        assert!(run(w, a)[0], "waiver {w} accel {a}");
    }
    // Waiver on, accelerating 2 m/s^2: released once the mean acceleration passes 1 m/s^2.
    let on = run(true, 2.0);
    assert!(!on[59], "released while accelerating");
    // Waiver off: the 2 s latch holds.
    assert!(
        run(false, 2.0).iter().all(|&x| x),
        "off: latched throughout"
    );
    // Waiver on, not accelerating (a crawling car): latched throughout.
    assert!(
        run(true, 0.0).iter().all(|&x| x),
        "crawling car stays latched"
    );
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
        line_t: &|_| 0.0,
        transition_len: &|_| 5.0,
        release_predicted: None,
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
        None,
        None,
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
        None,
        None,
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
        None,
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
        None,
        None,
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
    let x = lead_trajectory(&pc, &fx.track, s0, low, 1.0, LeadMode::Normal);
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
            let x = lead_trajectory(&pc, &fx.track, s, v, 1.0, LeadMode::Normal);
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

// ------------------------------------------------- the conflict bound (redesign §2.3)

use crate::interaction::{conflict_speed, ConflictReq};

/// The original `min_predicted_gap` (before the `k_from` argument), kept as the reference of
/// the bitwise check.
#[allow(clippy::too_many_arguments)]
fn min_predicted_gap_reference(
    ctx: &PredictCtx<'_>,
    track: &Track,
    ego_s: f64,
    xc: &[f64; PREDICT_STEPS + 1],
    gap: f64,
    a_brake: f64,
    tau: f64,
    u: f64,
) -> f64 {
    let mut x = 0.0_f64;
    let mut min_gap = gap;
    for k in 0..PREDICT_STEPS {
        let t = k as f64 * PREDICT_STEP_S;
        let v_e = if t < tau {
            u
        } else {
            (u - a_brake * (t - tau))
                .max(0.0)
                .min(ctx.profile.v_at(track.wrap_s(ego_s + x)))
        };
        x += v_e * PREDICT_STEP_S;
        min_gap = min_gap.min(gap + xc[k + 1] - x);
    }
    min_gap
}

/// U6: `min_predicted_gap` with `k_from = 0` is bitwise the function before the committed pass,
/// on a sweep of stations, gaps, lead speeds and ego speeds (including braking zones).
#[test]
fn min_predicted_gap_with_k_from_zero_is_bitwise_the_original() {
    let fx = Fx::new();
    let model = LeadModel::new();
    let pc = fx.pred(&model);
    let mut n = 0;
    for k in 0..40 {
        let s = fx.track.wrap_s(k as f64 * (fx.track.length() / 40.0));
        for gap in [-1.0, 0.5, 4.0, 25.0] {
            for lead_speed in [20.0, 45.0, 60.0] {
                let xc = lead_trajectory(
                    &pc,
                    &fx.track,
                    fx.track.wrap_s(s + gap + 5.0),
                    lead_speed,
                    1.0,
                    LeadMode::Normal,
                );
                for u in [0.0, 12.5, 33.3, 47.0, 66.0] {
                    let new = min_predicted_gap(&pc, &fx.track, s, &xc, gap, A_BRAKE, TAU, u, 0);
                    let old =
                        min_predicted_gap_reference(&pc, &fx.track, s, &xc, gap, A_BRAKE, TAU, u);
                    assert_eq!(new.to_bits(), old.to_bits(), "s {s} gap {gap} u {u}");
                    n += 1;
                }
            }
        }
    }
    assert_eq!(n, 40 * 4 * 3 * 5);
    // A later window never lowers the minimum, and an empty one is +inf.
    let s = fx.flat_station(500.0);
    let xc = lead_trajectory(
        &pc,
        &fx.track,
        fx.track.wrap_s(s + 20.0),
        50.0,
        1.0,
        LeadMode::Normal,
    );
    let all = min_predicted_gap(&pc, &fx.track, s, &xc, 10.0, A_BRAKE, TAU, 55.0, 0);
    let late = min_predicted_gap(&pc, &fx.track, s, &xc, 10.0, A_BRAKE, TAU, 55.0, 30);
    assert!(late >= all);
    assert!(min_predicted_gap(
        &pc,
        &fx.track,
        s,
        &xc,
        10.0,
        A_BRAKE,
        TAU,
        55.0,
        PREDICT_STEPS + 1
    )
    .is_infinite());
}

/// A scripted scene: the station `z0` where a hard braking zone starts after a fast straight;
/// the lead is 100 m before `z0`, the ego `gap` (bumper) behind it, both at the profile speed.
struct Script {
    ego_s: f64,
    lead: PerceivedCar,
    gap: f64,
    v: f64,
    z0: f64,
}

fn script(fx: &Fx, gap: f64) -> Script {
    let decreasing = |s: f64| {
        fx.profile.v_at(fx.track.wrap_s(s + 5.0)) < fx.profile.v_at(fx.track.wrap_s(s)) - 1e-6
    };
    let z0 = (0..(fx.track.length() / 5.0) as usize)
        .map(|k| k as f64 * 5.0)
        .find(|&s| {
            !decreasing(s - 5.0)
                && decreasing(s)
                && fx.profile.v_at(fx.track.wrap_s(s - 150.0)) > 55.0
                && fx.profile.v_at(fx.track.wrap_s(s + 200.0))
                    < 0.7 * fx.profile.v_at(fx.track.wrap_s(s - 150.0))
        })
        .expect("a hard braking zone after a fast straight");
    let lead_s = fx.track.wrap_s(z0 - 100.0);
    let ds = gap + 2.0 * EGO_HL;
    let ego_s = fx.track.wrap_s(lead_s - ds);
    let v = fx.profile.v_at(ego_s);
    let lead = car(1, ds, fx.profile.v_at(lead_s));
    Script {
        ego_s,
        lead,
        gap,
        v,
        z0,
    }
}

/// U5: the conflict bound is the largest `u` that keeps the predicted gap from the step at which
/// the lead reaches `s_x`. Scripted lead braking into the zone: with `v_X` the predicted gap
/// from `k_x` on stays at least `D_PRED_M`; with the ego at its profile speed (no `v_X`) the
/// same script predicts a gap below it.
#[test]
fn the_conflict_bound_keeps_the_predicted_gap_from_the_step_the_lead_reaches_the_station() {
    let fx = Fx::new();
    let model = LeadModel::new();
    let pc = fx.pred(&model);
    let sc = script(&fx, 6.0);
    let s_x = fx.track.wrap_s(sc.z0 + 120.0);
    let s_c = fx.track.wrap_s(sc.ego_s + sc.lead.ds);
    let xc = lead_trajectory(&pc, &fx.track, s_c, sc.lead.s_dot, 1.0, LeadMode::Normal);
    let k_x =
        conflict_step(&xc, fx.track.signed_delta_s(s_c, s_x)).expect("reached in the horizon");
    assert!(k_x > 0 && k_x <= PREDICT_STEPS, "k_x = {k_x}");
    let v_x = conflict_bound(
        &pc,
        &fx.track,
        sc.ego_s,
        &sc.lead,
        sc.gap,
        s_x,
        A_BRAKE,
        TAU,
        D_PRED_M,
        LeadMode::Normal,
    );
    let v_cap = fx.profile.v_at(sc.ego_s);
    assert!(
        v_x.is_finite() && v_x > 0.0 && v_x < v_cap,
        "v_X {v_x} v_cap {v_cap}"
    );
    let g_req = D_PRED_M.min(sc.gap.max(0.0));
    let from =
        |u: f64| min_predicted_gap(&pc, &fx.track, sc.ego_s, &xc, sc.gap, A_BRAKE, TAU, u, k_x);
    // Feasible at the bound, and not above it (the bound is tight).
    assert!(from(v_x) >= g_req, "{} at v_X {v_x}", from(v_x));
    assert!(from(v_x + 0.05) < g_req, "a faster ego violates it");
    // Negative: without v_X (the ego carries its profile speed) the gap falls below D_PRED.
    assert!(from(v_cap) < D_PRED_M, "no bound: {}", from(v_cap));
    // The steps before the lead reaches the station are not constrained: the bound against
    // the same lead for the whole horizon is lower or equal.
    assert!(expected_bound(&pc, &fx.track, sc.ego_s, &sc.lead, sc.gap, A_BRAKE, TAU, None) <= v_x);
}

#[test]
fn the_conflict_bound_is_monotone_infinite_beyond_the_horizon_and_the_plain_bound_behind_the_lead()
{
    let fx = Fx::new();
    let model = LeadModel::new();
    let pc = fx.pred(&model);
    let sc = script(&fx, 6.0);
    let s_c = fx.track.wrap_s(sc.ego_s + sc.lead.ds);
    let xc = lead_trajectory(&pc, &fx.track, s_c, sc.lead.s_dot, 1.0, LeadMode::Normal);
    // Monotone in u: a faster ego never has a larger predicted gap from any window start.
    for k_from in [1, 20, 40, 60] {
        let mut prev = f64::INFINITY;
        for i in 0..=70 {
            let g = min_predicted_gap(
                &pc, &fx.track, sc.ego_s, &xc, sc.gap, A_BRAKE, TAU, i as f64, k_from,
            );
            assert!(g <= prev + 1e-9, "k_from {k_from} u {i}: {g} > {prev}");
            prev = g;
        }
    }
    // The lead does not reach a station 2 km ahead within 6 s: +inf.
    let far = fx.track.wrap_s(s_c + 2000.0);
    assert!(conflict_step(&xc, 2000.0).is_none());
    assert!(conflict_bound(
        &pc,
        &fx.track,
        sc.ego_s,
        &sc.lead,
        sc.gap,
        far,
        A_BRAKE,
        TAU,
        D_PRED_M,
        LeadMode::Normal
    )
    .is_infinite());
    // A station the lead has already passed: every predicted step counts, the same bound as
    // the plain expected-behaviour bound (bitwise: the gap now never binds).
    let behind = fx.track.wrap_s(s_c - 10.0);
    assert_eq!(
        conflict_step(&xc, fx.track.signed_delta_s(s_c, behind)),
        Some(0)
    );
    let plain = expected_bound(
        &pc, &fx.track, sc.ego_s, &sc.lead, sc.gap, A_BRAKE, TAU, None,
    );
    let at_pass = conflict_bound(
        &pc,
        &fx.track,
        sc.ego_s,
        &sc.lead,
        sc.gap,
        behind,
        A_BRAKE,
        TAU,
        D_PRED_M,
        LeadMode::Normal,
    );
    assert_eq!(at_pass.to_bits(), plain.to_bits());
    // A bumper gap that is negative (half-overlapped) never makes the bound zero by itself.
    let overlapped = conflict_bound(
        &pc,
        &fx.track,
        sc.ego_s,
        &sc.lead,
        -1.0,
        behind,
        A_BRAKE,
        TAU,
        D_PRED_M,
        LeadMode::Normal,
    );
    assert!(overlapped > 0.0);
}

/// The composition of `v_X` into `v_safe` (redesign §2.3): the latched opponent is bounded
/// whether or not it is in path; the result can only lower `v_safe`; a car that is not the
/// opponent, a car behind and the absence of a request change nothing, bitwise.
#[test]
fn the_conflict_bound_is_composed_into_v_safe_with_min_and_only_for_the_latched_opponent() {
    let fx = Fx::new();
    let model = LeadModel::new();
    let pc = fx.pred(&model);
    let sc = script(&fx, 6.0);
    let ctx = path_ctx(&fx, sc.ego_s, sc.v);
    let s_x = fx.track.wrap_s(sc.z0 + 120.0);
    let req = ConflictReq {
        opp_id: 1,
        s_x,
        d_pred: D_PRED_M,
        k_b: 0.8,
    };
    // The opponent is on the attack line's side: 3.5 m off, so not in path.
    let mut side = sc.lead;
    side.t = 3.5;
    let run = |cars: &[PerceivedCar], req: Option<&ConflictReq>| {
        assess_with(
            cars.iter().copied(),
            sc.v,
            A_BRAKE,
            A_BRAKE,
            TAU,
            &ctx,
            Some(&pc),
            req,
            None,
        )
    };
    let without = run(&[side], None);
    assert_eq!(without.lead, None);
    assert_eq!(without.v_safe, f64::INFINITY);
    assert_eq!(without.v_x, f64::INFINITY);
    assert_eq!(without.v_safe_car, None);
    let with = run(&[side], Some(&req));
    let expect = conflict_speed(
        &pc, &fx.track, sc.ego_s, EGO_HL, &side, s_x, sc.v, A_BRAKE, TAU, D_PRED_M, 0.8,
    );
    assert!(
        expect.is_finite() && expect < sc.v,
        "the premise: the bound binds ({expect})"
    );
    assert_eq!(with.v_safe.to_bits(), expect.to_bits());
    assert_eq!(with.v_x.to_bits(), expect.to_bits());
    assert_eq!(with.v_safe_car, Some(1));
    assert_eq!(with.lead, None, "v_X makes no lead");
    // Another car's id: nothing.
    let other = ConflictReq {
        opp_id: 7,
        s_x,
        d_pred: D_PRED_M,
        k_b: 0.8,
    };
    assert_eq!(run(&[side], Some(&other)).v_safe, f64::INFINITY);
    // A car no longer ahead: nothing (the waiver's job).
    let mut behind = side;
    behind.ds = -10.0;
    assert_eq!(run(&[behind], Some(&req)).v_safe, f64::INFINITY);
    // Composed with min: an in-path car with a lower bound keeps its own; v_X never raises.
    let blocker = car(2, 8.0, 5.0);
    let both = run(&[side, blocker], Some(&req));
    let alone = run(&[blocker], None);
    assert!(both.v_safe <= alone.v_safe && both.v_safe <= with.v_safe);
    assert_eq!(
        both.v_safe.to_bits(),
        alone.v_safe.min(with.v_safe).to_bits()
    );
    // The in-path result without a matching request is bitwise the same.
    let in_path = run(&[sc.lead], None);
    let in_path_req = run(
        &[sc.lead],
        Some(&ConflictReq {
            opp_id: 9,
            s_x,
            d_pred: D_PRED_M,
            k_b: 0.8,
        }),
    );
    assert_eq!(in_path.v_safe.to_bits(), in_path_req.v_safe.to_bits());
}

#[test]
fn an_anomalous_opponent_gets_the_worst_case_bound_as_if_it_were_in_path() {
    let fx = Fx::new();
    let mut rig = rig_on_flat(&fx);
    let v = rig.ego_speed;
    let braking = car(1, 30.0, 0.5 * rig.v_ref(30.0));
    rig.step(&[braking]);
    assert!(rig.model.is_anomalous(1));
    let pc = fx.pred(&rig.model);
    let gap = 30.0 - 2.0 * EGO_HL;
    let s_x = fx.track.wrap_s(rig.ego_s + 200.0);
    let got = conflict_speed(
        &pc, &fx.track, rig.ego_s, EGO_HL, &braking, s_x, v, A_BRAKE, TAU, D_PRED_M, 0.8,
    );
    assert_eq!(
        got.to_bits(),
        safe_speed(braking.s_dot, gap, v, A_BRAKE, TAU).to_bits()
    );
}

// ------------------------------------------------ the mirror braking model (GT-style, G1)

use crate::interaction::PairReq;

/// The reference of `v_mb`: a brute-force scan from `s` itself.
fn v_mb_reference(fx: &Fx, s: f64, v: f64, k_b: f64) -> f64 {
    let a_ref = (crate::controller::deliverable_brake_decel(&fx.envelope, v, 0.0, 1.0, 1.0) * k_b)
        .max(crate::planner::A_BRAKE_FLOOR);
    let h = crate::planner::braking_horizon(v, a_ref);
    let mut best = fx.profile.v_at(fx.track.wrap_s(s));
    let mut d = 0.0;
    while d <= h {
        let st = fx.track.wrap_s(s + d);
        let a = crate::controller::deliverable_brake_decel(
            &fx.envelope,
            fx.profile.v_at(st),
            fx.trajectory.curvature_at(st),
            1.0,
            1.0,
        );
        best = best.min((fx.profile.v_at(st).powi(2) + 2.0 * k_b * a * d).sqrt());
        d += MIRROR_STEP_M;
    }
    best.max(V_REF_FLOOR_MPS)
}

/// U1: the first predicted step of the mirror model is `p_c v_mb` (the lead travels `v dt`), with
/// `v_mb` the reachable-speed curve scanned from the lead's station; `Normal` is untouched.
#[test]
fn the_mirror_model_is_the_reachable_speed_curve_and_normal_is_bitwise() {
    let fx = Fx::new();
    let model = LeadModel::new();
    let pc = fx.pred(&model);
    let z0 = fx.braking_station(15.0, 150.0);
    let mut n = 0;
    for back in [0.0, 40.0, 90.0, 160.0, 260.0, 380.0] {
        let s0 = fx.track.wrap_s(z0 - back);
        let v_c = fx.profile.v_at(s0) + 5.0; // the acceleration cap is not binding
        for k_b in [0.8, 0.9, 1.0] {
            let xc = lead_trajectory(&pc, &fx.track, s0, v_c, 1.0, LeadMode::Mirror { k_b });
            let v1 = xc[1] / PREDICT_STEP_S;
            let want = v_mb_reference(&fx, s0, v_c, k_b).min(v_c);
            assert!(
                (v1 - want).abs() < 1e-9,
                "back {back} k_b {k_b}: {v1} vs {want}"
            );
            n += 1;
        }
        // A larger k_b (a later-braking lead) never lowers the expected speed.
        let at = |k_b: f64| {
            lead_trajectory(&pc, &fx.track, s0, v_c, 1.0, LeadMode::Mirror { k_b })[PREDICT_STEPS]
        };
        assert!(at(1.0) >= at(0.8), "back {back}");
        // Normal is bitwise the original window model.
        let normal = lead_trajectory(&pc, &fx.track, s0, v_c, 1.0, LeadMode::Normal);
        let mut x = [0.0; PREDICT_STEPS + 1];
        let (mut v_acc, mut v_cur) = (v_c, v_c);
        for k in 0..PREDICT_STEPS {
            let s = fx.track.wrap_s(s0 + x[k]);
            let v_exp = (1.0 * window_min_v(&fx.profile, &fx.track, s, v_cur))
                .min(v_acc)
                .max(0.0);
            v_cur = v_exp;
            x[k + 1] = x[k] + v_exp * PREDICT_STEP_S;
            let a_acc = fx
                .envelope
                .drive_accel(v_acc, 0.0, 1.0, fx.trajectory.curvature_at(s))
                .max(0.0);
            v_acc += a_acc * PREDICT_STEP_S;
        }
        for k in 0..=PREDICT_STEPS {
            assert_eq!(normal[k].to_bits(), x[k].to_bits(), "normal step {k}");
        }
    }
    assert_eq!(n, 18);
}

/// The mirror model has no one-second-early window: before a braking zone it expects the lead to
/// keep its speed longer than ADR-0012 does, so the follower is bounded less (negative at the
/// zone itself: it still slows with the track).
#[test]
fn the_mirror_expectation_brakes_where_the_track_brakes_not_a_second_early() {
    let fx = Fx::new();
    let model = LeadModel::new();
    let pc = fx.pred(&model);
    let z0 = fx.braking_station(15.0, 150.0);
    let v = fx.profile.v_at(fx.track.wrap_s(z0 - 60.0));
    let s0 = fx.track.wrap_s(z0 - 60.0);
    let normal = lead_trajectory(&pc, &fx.track, s0, v, 1.0, LeadMode::Normal);
    let mirror = lead_trajectory(&pc, &fx.track, s0, v, 1.0, LeadMode::Mirror { k_b: 1.0 });
    assert!(
        mirror[20] > normal[20],
        "2 s on, the mirror lead has gone further ({} vs {})",
        mirror[20],
        normal[20]
    );
    // It does slow for the zone: far less distance than at the unchanged top speed.
    assert!(mirror[PREDICT_STEPS] < v * PREDICT_HORIZON_S);
    // The bound against the pair is no tighter than ADR-0012's for the same lead.
    let c = car(1, 12.0, v);
    let gap = 12.0 - 2.0 * EGO_HL;
    let plain = expected_bound(&pc, &fx.track, s0, &c, gap, A_BRAKE, TAU, None);
    let pair = PairExpect {
        k_b: 1.0,
        d_pair: D_PRED_M,
    };
    let mirrored = expected_bound(&pc, &fx.track, s0, &c, gap, A_BRAKE, TAU, Some(pair));
    assert!(mirrored >= plain, "{mirrored} < {plain}");
}

/// U2: Mirror and `d_pair` reach only the pair opponent; a non-pair car keeps the ADR-0012
/// expectation bitwise; an anomalous pair opponent falls back to the worst case.
#[test]
fn only_the_pair_opponent_gets_the_mirror_model_and_the_anomaly_fallback_still_binds() {
    let fx = Fx::new();
    let mut rig = rig_on_flat(&fx);
    let v = rig.ego_speed;
    let v_lead = rig.v_ref(30.0);
    let a = car(1, 7.5, 0.9 * v_lead);
    let b = car(2, 60.0, v_lead);
    for _ in 0..30 {
        rig.step(&[a, b]);
    }
    let ctx = path_ctx(&fx, rig.ego_s, v);
    let pc = fx.pred(&rig.model);
    let run = |cars: &[PerceivedCar], pair: Option<&PairReq>| {
        assess_with(
            cars.iter().copied(),
            v,
            A_BRAKE,
            A_BRAKE,
            TAU,
            &ctx,
            Some(&pc),
            None,
            pair,
        )
    };
    let expect = PairExpect {
        k_b: 1.0,
        d_pair: 0.3,
    };
    let pair_a = PairReq { opp_id: 1, expect };
    // The pair names car 2, which is not the car in front: car 1 is bounded as before.
    let off_pair = PairReq { opp_id: 2, expect };
    let none = run(&[a], None);
    let other = run(&[a], Some(&off_pair));
    assert_eq!(
        other.v_safe.to_bits(),
        none.v_safe.to_bits(),
        "a non-pair car is unchanged"
    );
    assert!(!other.mirror_pair);
    // The pair opponent is bounded with the mirror model and the pair gap.
    let paired = run(&[a], Some(&pair_a));
    assert!(paired.mirror_pair);
    assert!(none.v_safe.is_finite(), "the premise: the lead binds");
    assert_ne!(paired.v_safe.to_bits(), none.v_safe.to_bits());
    // Two cars in path: only the pair car's bound moves; the other keeps its own.
    let both_none = run(&[a, b], None);
    let both_pair = run(&[a, b], Some(&pair_a));
    let b_alone = run(&[b], Some(&pair_a));
    assert_eq!(
        b_alone.v_safe.to_bits(),
        run(&[b], None).v_safe.to_bits(),
        "car 2 under a pair naming car 1"
    );
    assert_eq!(both_none.v_safe.to_bits(), none.v_safe.to_bits());
    assert_eq!(both_pair.v_safe.to_bits(), paired.v_safe.to_bits());
    // Anomaly: the pair opponent latched anomalous gets the worst-case v_S, not the mirror model.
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
        None,
        Some(&pair_a),
    );
    let gap = 30.0 - 2.0 * EGO_HL;
    assert!(!ia.mirror_pair, "no mirror model for an anomalous opponent");
    assert!(ia.worst_case.contains(1));
    assert_eq!(
        ia.v_safe.to_bits(),
        safe_speed(braking.s_dot, gap, v, A_BRAKE, TAU).to_bits()
    );
}

// ------------------------------------------------------- Phase 6C section 18

/// Section 18: a lead seen braking is expected to go on braking for `T_KEEP_BRAKING_S`, so the
/// expected-behaviour bound behind it is lower than behind a lead holding the same speed. Before
/// section 18 the model returned the braking lead at once to its profile (from its speed), and
/// both bounds were the same up to the pace.
#[test]
fn a_lead_seen_braking_is_expected_to_keep_braking() {
    let fx = Fx::new();
    let s = fx.flat_station(400.0);
    let ds = 25.0;
    let v0 = 0.6 * fx.profile.v_at(fx.track.wrap_s(s + ds));
    let decel = 15.0;
    let ticks = 30;
    let v_end = v0 - decel * SIM_DT * ticks as f64;
    let mut braking = Rig::new(&fx, s);
    let mut steady = Rig::new(&fx, s);
    for k in 0..=ticks {
        braking.step(&[car(7, ds, v0 - decel * SIM_DT * k as f64)]);
        steady.step(&[car(7, ds, v_end)]);
    }
    let lead = car(7, ds, v_end);
    let gap = ds - 2.0 * EGO_HL;
    let bound =
        |m: &LeadModel| expected_bound(&fx.pred(m), &fx.track, s, &lead, gap, A_BRAKE, TAU, None);
    let (b_brk, b_steady) = (bound(&braking.model), bound(&steady.model));
    assert!(
        b_steady.is_finite() && b_brk.is_finite(),
        "{b_brk} {b_steady}"
    );
    assert!(
        b_brk < b_steady - 2.0,
        "braking lead {b_brk} m/s, steady lead {b_steady} m/s"
    );
    // A lead holding its speed is unchanged: no deceleration, the trajectory of before.
    let pc = fx.pred(&steady.model);
    let s_c = fx.track.wrap_s(s + ds);
    let a = lead_trajectory(
        &pc,
        &fx.track,
        s_c,
        v_end,
        steady.model.pace(7),
        LeadMode::Normal,
    );
    let b = lead_trajectory_braking(
        &pc,
        &fx.track,
        s_c,
        v_end,
        steady.model.pace(7),
        LeadMode::Normal,
        0.0,
    );
    assert_eq!(a.map(f64::to_bits), b.map(f64::to_bits));
}

// ------------------------------------------------------- Overtaking v2 S2 (Stage 0)

/// Overtaking v2 S2 (docs/overtaking-v2.md 6.13; Stage 0: a pace-0.3 lead braking at 13-16 m/s^2
/// into the zone at s 1051 was latched anomalous every lap). A lead braking hard into a braking
/// zone, to a speed the detector itself still calls normal, is not latched with the slower
/// driver's allowance; without it, it is (ADR-0012's detector as before).
#[test]
fn a_slower_driver_braking_to_its_corner_speed_is_not_anomalous() {
    let fx = Fx::new();
    // The station with the hardest profile braking 40-60 m ahead of it.
    let (mut s0, mut best) = (0.0, 0.0);
    for k in 0..(fx.track.length() / 5.0) as usize {
        let x = k as f64 * 5.0;
        let v = fx.profile.v_at(fx.track.wrap_s(x));
        let a = slow_driver_allowance(&fx.profile, &fx.track, x, v, 0.9);
        if a > best {
            best = a;
            s0 = x;
        }
    }
    assert!(best > 3.0, "a braking zone with an allowance: {best}");
    let v0 = fx.profile.v_at(fx.track.wrap_s(s0));
    let ego_s = fx.track.wrap_s(s0 - 40.0);
    // Brake at the profile's own largest deceleration plus 4 m/s^2 (beyond the 3 m/s^2 excess),
    // within the slower driver's allowance.
    let a_prof = window_stats(&fx.profile, &fx.track, s0, v0).max_decel;
    let a = (a_prof + 4.0).min(slow_driver_allowance(&fx.profile, &fx.track, s0, v0, 0.9));
    let latched = |allow: bool| {
        let mut rig = Rig::new(&fx, ego_s);
        rig.model.set_slow_allowance(allow);
        for k in 0..=20 {
            rig.step(&[car(7, 40.0, v0 - a * SIM_DT * k as f64)]);
        }
        rig.model.is_anomalous(7)
    };
    assert!(
        a > a_prof + ANOMALY_DECEL_EXCESS_MPS2,
        "the test brakes past the old threshold: {a}"
    );
    assert!(latched(false), "ADR-0012's detector latches it");
    assert!(!latched(true), "with the allowance it is normal braking");
}

/// Contract M2: a slow car that still moves is a slow normal car; a stopped, a very slow or an
/// off-track car stays a breakdown; with the switch off nothing changes.
#[test]
fn m2_slow_moving_car_is_not_a_breakdown() {
    let set = |ratio: f64, breakdown: bool, on: bool| {
        let mut m = LeadModel::new();
        m.set_mistake_not_breakdown(on);
        m.force_anomalous(3);
        let st = m.cars[3].as_mut().unwrap();
        st.ratio = ratio;
        st.breakdown = breakdown;
        st.pace = 1.0;
        (m.is_anomalous(3), m.pace(3), m.status().anomalous_now)
    };
    assert_eq!(
        set(0.8, false, false),
        (true, 1.0, 1),
        "switch off: as before"
    );
    assert_eq!(
        set(0.8, false, true),
        (false, 0.8, 0),
        "slow but moving: a slow normal car"
    );
    assert_eq!(
        set(0.3, false, true),
        (true, 1.0, 1),
        "30 % of the reference: a breakdown"
    );
    assert_eq!(
        set(0.0, false, true),
        (true, 1.0, 1),
        "stopped: a breakdown"
    );
    assert_eq!(
        set(0.8, true, true),
        (true, 1.0, 1),
        "stop, spin or off track seen: a breakdown"
    );
}

// ------------------------------------------------------- racecraft v2 (contract 3.5)

/// What racecraft v2 thinks of car 1 after `ticks` of the same view (`cars[0]` is car 1); `gain` is
/// its acceleration.
fn racing_after(rig: &mut Rig<'_>, cars: &[PerceivedCar], gain: f64, ticks: u32) -> (bool, bool) {
    rig.model.set_running_not_broken(true);
    rig.model.set_slow_accel_waiver(true);
    let mut cars = cars.to_vec();
    let v = cars[0].s_dot;
    for n in 0..ticks {
        cars[0].s_dot = v - gain * SIM_DT * f64::from(ticks - 1 - n);
        rig.step(&cars);
    }
    (rig.model.is_racing(1), rig.model.is_anomalous(1))
}

#[test]
fn a_slow_car_races_only_above_half_the_reference_speed_or_while_it_gains_speed() {
    let fx = Fx::new();
    let v_ref = rig_on_flat(&fx).v_ref(40.0);
    let after =
        |v: f64, gain: f64| racing_after(&mut rig_on_flat(&fx), &[car(1, 40.0, v)], gain, 120);
    assert_eq!(
        after(0.51 * v_ref, 0.0),
        (true, false),
        "half the reference"
    );
    assert_eq!(after(0.49 * v_ref, 0.0), (false, true), "below it");
    assert_eq!(after(0.30 * v_ref, 1.3).0, true, "gains speed");
    assert_eq!(
        after(0.30 * v_ref, 0.7),
        (false, true),
        "hardly gains speed"
    );
    // A broken car at 18 km/h keeps the worst case.
    assert_eq!(after(5.0, 0.0), (false, true));
    // Below 15 km/h even a car that gains speed is standing.
    assert!(!after(15.0 / 3.6 - 0.05, 1.3).0);
    // With the switch off nobody is excused.
    let mut rig = rig_on_flat(&fx);
    for _ in 0..60 {
        rig.step(&[car(1, 40.0, 0.51 * v_ref)]);
    }
    assert!(!rig.model.is_racing(1) && rig.model.is_anomalous(1));
}

#[test]
fn a_car_that_slides_points_away_leaves_the_road_or_brakes_hard_does_not_race() {
    let fx = Fx::new();
    let v = 0.7 * rig_on_flat(&fx).v_ref(40.0);
    let one = |c: PerceivedCar, gain: f64| racing_after(&mut rig_on_flat(&fx), &[c], gain, 120).0;
    let fair = car(1, 40.0, v);
    assert!(one(fair, 0.0));
    assert!(!one(
        PerceivedCar {
            yaw_rel: 0.8,
            ..fair
        },
        0.0
    ));
    assert!(!one(PerceivedCar { t_dot: 7.0, ..fair }, 0.0));
    assert!(!one(PerceivedCar { t: 40.0, ..fair }, 0.0));
    assert!(one(fair, -5.5));
    assert!(!one(fair, -6.5));
}

#[test]
fn a_quick_change_of_lane_is_not_a_slide() {
    let fx = Fx::new();
    let s = fx.flat_station(300.0);
    let track = &fx.track;
    let heading = fx.trajectory.heading_offset_at(track.wrap_s(s + 40.0));
    let forward = |v: f64, t_dot: f64, yaw: f64| {
        let c = PerceivedCar {
            t_dot,
            yaw_rel: heading + yaw,
            ..car(1, 40.0, v)
        };
        crate::decision::points_forward(&c, s, &fx.hazard())
    };
    let along = |v: f64, t_dot: f64| (t_dot / v).atan() - heading;
    assert!(
        forward(70.0, 9.0, along(70.0, 9.0)),
        "the body points where the car goes"
    );
    assert!(!forward(70.0, 9.0, 0.0), "it moves across its body");
    assert!(!forward(40.0, 5.5, 0.0), "slower: 5 m/s");
    assert!(forward(40.0, 4.5, 0.0));
}

#[test]
fn a_car_slow_before_a_corner_races_only_in_a_queue() {
    // It slowed early behind others: fast enough for the corner, slow for the place.
    let fx = Fx::new();
    let s = fx.braking_station(30.0, 120.0);
    let v = 0.45 * fx.profile.v_at(fx.track.wrap_s(s + 40.0));
    let mut alone = Rig::new(&fx, s);
    assert!(!racing_after(&mut alone, &[car(1, 40.0, v)], 0.0, 120).0);
    let behind = |ds: f64, u: f64| {
        let mut rig = Rig::new(&fx, s);
        racing_after(&mut rig, &[car(1, 40.0, v), car(2, ds, u)], 0.0, 120).0
    };
    assert!(behind(52.0, v), "close behind another car");
    assert!(!behind(28.0, v), "the other car is behind it");
    assert!(!behind(40.0 + 9.0 + v, v), "too far to be a queue");
    assert!(!behind(52.0, v + 6.0), "the other car drives away");
}

#[test]
fn a_slow_racing_car_is_not_expected_to_gain_more_speed_than_it_is_seen_to() {
    let fx = Fx::new();
    let v_ref = rig_on_flat(&fx).v_ref(40.0);
    let limit = |v: f64, gain: f64| {
        let mut rig = rig_on_flat(&fx);
        racing_after(&mut rig, &[car(1, 40.0, v)], gain, 120);
        rig.model.accel_limit(1)
    };
    let slow = limit(0.3 * v_ref, 2.0);
    assert!((slow - 2.0).abs() < 0.2, "{slow}");
    assert_eq!(limit(0.6 * v_ref, 0.0), 0.0);
    assert_eq!(limit(v_ref, 0.0), f64::INFINITY, "a car at its pace");
}

#[test]
fn the_brake_table_never_raises_the_limit() {
    use crate::interaction::brake_accel;
    let fx = Fx::new();
    let wake = sim_vehicle::aero::AeroWake::NEUTRAL;
    let mut lower = 0;
    for s in (0..fx.track.length() as usize).step_by(60) {
        let s = s as f64;
        let v = 0.97 * fx.profile.v_at(s);
        let k = fx.trajectory.curvature_at(s);
        let a_brake = brake_accel(&fx.envelope, v, k, 1.0, wake);
        let mut with = LeadModel::new();
        with.set_brakes(Some(std::array::from_fn(|n| {
            brake_accel(
                &fx.envelope,
                (10.0 * n as f64).min(v.max(10.0)),
                k,
                1.0,
                wake,
            )
        })));
        let without = LeadModel::new();
        for (ds, share) in [(20.0, 0.9), (30.0, 0.5), (60.0, 0.2)] {
            let c = car(1, ds, share * v);
            let gap = ds - EGO_HL - c.half_length;
            let bound = |m: &LeadModel| {
                expected_bound(&fx.pred(m), &fx.track, s, &c, gap, a_brake, TAU, None)
            };
            let (a, b) = (bound(&with), bound(&without));
            assert!(a <= b + 1e-3, "s {s} ds {ds}: {a} over {b}");
            lower += u32::from(a < b - 0.1);
        }
    }
    assert!(lower > 0, "at speed the brakes weaken, which must count");
}

#[test]
fn the_trajectory_seen_later_is_the_same_one() {
    let xc: [f64; PREDICT_STEPS + 1] = std::array::from_fn(|k| 0.02 * (k * k) as f64);
    let (later, x) = trajectory_later(&xc);
    assert_eq!(x, xc[LIFT_AHEAD_STEPS]);
    assert_eq!(later[0], 0.0);
    assert!((later[10] - (xc[10 + LIFT_AHEAD_STEPS] - x)).abs() < 1e-12);
    assert!(later.windows(2).all(|w| w[1] > w[0]));
}

#[test]
fn the_needed_braking_just_keeps_the_gap() {
    // A lead that slows from 20 at 4 m/s^2 until it stands (within the horizon).
    let still: [f64; PREDICT_STEPS + 1] = std::array::from_fn(|k| 20.0 * k as f64 * PREDICT_STEP_S);
    let need = |gap: f64, v: f64, decel: f64| {
        needed_decel(&still, 20.0, decel, gap, v, 0.2, 9.0, true, &|_| true)
    };
    assert_eq!(need(20.0, 20.0, 0.0), 0.0, "nobody slows down");
    let a = need(20.0, 22.0, 4.0);
    // Stops within the lead's way and the gap less one metre, after 0.2 s.
    let exact = 22.0 * 22.0 / (2.0 * (20.0 * 20.0 / 8.0 + 19.0 - 22.0 * 0.2));
    assert!(a >= exact - 0.05 && a < exact + 0.2, "{a} for {exact}");
    assert!(need(10.0, 22.0, 4.0) > a && need(20.0, 25.0, 4.0) > a);
    assert_eq!(need(0.5, 45.0, 4.0), 9.0, "never more than the car has");
}

#[test]
fn a_car_is_an_obstacle_only_after_it_has_stood_on_the_track_for_five_seconds() {
    let fx = Fx::new();
    let after = |on: bool, t: f64, v: f64, ticks: u32| {
        let mut rig = rig_on_flat(&fx);
        rig.model.set_running_not_broken(on);
        let c = PerceivedCar {
            t,
            s_dot: v,
            ..car(1, 30.0, 0.0)
        };
        for _ in 0..ticks {
            rig.step(&[c]);
        }
        rig.model.has_stood(1)
    };
    assert!(after(true, 0.0, 0.0, STOOD_TICKS));
    assert!(!after(true, 0.0, 0.0, STOOD_TICKS - 1), "it may still go");
    assert!(!after(true, 0.0, 1.0, STOOD_TICKS), "a queue that creeps");
    assert!(!after(true, 14.0, 0.0, STOOD_TICKS), "in the pit lane");
    assert!(!after(false, 0.0, 0.0, STOOD_TICKS), "switch off");
}
