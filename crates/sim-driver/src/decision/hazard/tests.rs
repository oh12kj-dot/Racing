//! Unit tests of the track hazard behaviour (`docs/stopped-car-on-track.md` section 6, item 1).

use super::*;
use crate::decision::{Decision, DriverMode};
use crate::interaction::{GapLaw, Interaction};
use crate::model::DriverModel;
use crate::perception::NeighbourTruth;
use crate::snapshot::SnapshotBuffer;
use crate::traffic_view::TrafficNoise;
use sim_line::{PerformanceEnvelope, SpeedProfile};
use sim_math::Rng;
use sim_track::load_track;
use sim_vehicle::VehicleParams;

const S: f64 = 500.0;
const CAR_HW: f64 = 0.95;
const CAR_HL: f64 = 2.4;

struct Fx {
    track: Track,
    corridor: Corridor,
    trajectory: Trajectory,
    speed_profile: SpeedProfile,
    envelope: PerformanceEnvelope,
    half_length: f64,
    half_width: f64,
}

fn fx() -> Fx {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/tracks/aoyama_ring.track.json");
    let track = load_track(path).expect("bundled circuit loads");
    let params = VehicleParams::from_json_str(include_str!(
        "../../../../../assets/vehicles/gt_proto_a.spec.json"
    ))
    .expect("gt_proto_a loads");
    let corridor = Corridor::from_track(&track, 2.0, 0.5 * params.dimensions.width, 0.20);
    let trajectory = Trajectory::reference(&corridor, &track, 2.0);
    let envelope = PerformanceEnvelope::from_params(&params);
    let speed_profile = SpeedProfile::generate(&trajectory, &track, &envelope, 2.0);
    Fx {
        track,
        corridor,
        trajectory,
        speed_profile,
        envelope,
        half_length: 0.5 * params.dimensions.length,
        half_width: 0.5 * params.dimensions.width,
    }
}

/// One other car: id, centre station ahead of the ego `ds`, track-local `t`, speeds.
struct Other {
    id: u32,
    ds: f64,
    t: f64,
    s_dot: f64,
    t_dot: f64,
}

impl Fx {
    fn ctx<'a>(&'a self, hazards: &'a [bool]) -> HazardContext<'a> {
        HazardContext {
            track: &self.track,
            trajectory: &self.trajectory,
            corridor: &self.corridor,
            speed_profile: &self.speed_profile,
            envelope: &self.envelope,
            committed_offset: None,
            scenario_offset: 0.0,
            ego_half_length: self.half_length,
            ego_half_width: self.half_width,
            preview_delay_s: 0.0,
            avoidance_enabled: true,
            hazards,
        }
    }

    /// The ego on the reference line at `s_ego` with speed `v`, and the view of `others`.
    fn view(&self, s_ego: f64, v: f64, others: &[Other]) -> (PerceivedSelf, TrafficView) {
        let ego = PerceivedSelf {
            s: s_ego,
            t: self.trajectory.t_at(s_ego),
            speed: v,
            within_limits: true,
            ..PerceivedSelf::zeroed()
        };
        let cars: Vec<NeighbourTruth> = others
            .iter()
            .map(|o| NeighbourTruth {
                withdrawn: false,
                s: self.track.wrap_s(s_ego + o.ds),
                t: o.t,
                speed: o.s_dot,
                id: o.id,
                s_dot: o.s_dot,
                t_dot: o.t_dot,
                yaw_rel: 0.0,
                half_length: CAR_HL,
                half_width: CAR_HW,
            })
            .collect();
        let mut buf = SnapshotBuffer::new(0);
        buf.push(1, 0, 1 + cars.len() as u32, &cars);
        let view = TrafficNoise::new([0.0; 5]).perceive(
            &buf.snapshot(1),
            s_ego,
            &self.track,
            &mut Rng::from_seed(1),
        );
        (ego, view)
    }

    /// The reference line `ds` ahead of [`S`].
    fn line(&self, ds: f64) -> f64 {
        self.trajectory.t_at(self.track.wrap_s(S + ds))
    }
}

fn stopped(id: u32, ds: f64, t: f64) -> Other {
    Other {
        id,
        ds,
        t,
        s_dot: 0.0,
        t_dot: 0.0,
    }
}

fn rt() -> f64 {
    DriverModel::balanced().reaction_time
}

/// (a) A flagged stopped car is entered at standstill; the same stopped car unflagged is not
/// (the stop predicate needs `s_dot < 0.5 v_self`, false at `v_self = 0`).
#[test]
fn a_flagged_entry_latches_at_standstill() {
    let fx = fx();
    let (ego, view) = fx.view(S, 0.0, &[stopped(1, 120.0, fx.line(120.0))]);
    let ia = Interaction::none(8.0, 0.4);
    let law = GapLaw { h: 0.6 };
    let model = DriverModel::balanced();
    let flags = [false, true];
    let mut d = Decision::new();
    let intent = d.update(&model, &ego, &view, &ia, &law, &fx.ctx(&flags));
    assert_eq!(intent.mode, DriverMode::Avoiding, "flagged: latched at v = 0");
    let mut d = Decision::new();
    let intent = d.update(&model, &ego, &view, &ia, &law, &fx.ctx(&[]));
    assert_eq!(
        intent.mode,
        DriverMode::FreeAir,
        "unflagged: no stop predicate at v = 0"
    );
}

/// (b) The path-shaped check accepts a geometry where the old span check rejects: a car stopped
/// on the line ahead of a left-hander, where the line moves toward the car's left side and the
/// old check carries `lt` unchanged to the end of the return span.
#[test]
fn b_the_path_shaped_check_accepts_what_the_old_check_rejects() {
    let fx = fx();
    let model = DriverModel::balanced();
    let flags = [false, true];
    let ctx = fx.ctx(&flags);
    let mut found = Vec::new();
    let mut s_c = 600.0;
    while s_c < 1400.0 {
        let s_ego = fx.track.wrap_s(s_c - 100.0);
        let t_c = fx.trajectory.t_at(s_c);
        let (ego, view) = fx.view(s_ego, 8.0, &[stopped(1, 100.0, t_c)]);
        let c = view.car(1, &fx.track).unwrap();
        let old = super::super::evaluate_lateral_target(
            &c,
            ego.s,
            8.0,
            model.reaction_time,
            &ctx,
            &view,
        );
        let new = evaluate_lateral_target(&c, ego.s, 8.0, model.reaction_time, &ctx, &view);
        if old.is_none() && new.is_some() {
            found.push((s_c, new.unwrap()));
        }
        // The new check never accepts a side whose position leaves the limits at the car.
        if let Some(lt) = new {
            let t_car = fx.trajectory.t_at(s_c) + lt;
            let (r, l) = fx.corridor.limit_bounds(s_c);
            assert!(r < t_car && t_car < l, "s {s_c}: target {t_car} outside {r}..{l}");
        }
        s_c += 10.0;
    }
    assert!(
        !found.is_empty(),
        "no geometry where only the path-shaped check passes"
    );
    println!("accepted only by the path-shaped check: {found:?}");
}

/// (c) A car ahead on the target is ignored (it is the speed law's business); a car alongside
/// the ego on the target rejects that side.
#[test]
fn c_other_cars_ahead_are_ignored_and_alongside_cars_reject_a_side() {
    let fx = fx();
    let v = 20.0;
    let model = DriverModel::balanced();
    let flags = [false, true, false, false];
    let ctx = fx.ctx(&flags);
    // The line is at the right edge here: put the stopped car mid-track so both sides are open.
    let t_c = 0.0;
    let g_w = fx.half_width + CAR_HW + W_CLEAR_MARGIN_M;
    let eval = |others: &[Other]| {
        let (ego, view) = fx.view(S, v, others);
        let c = view.car(1, &fx.track).unwrap();
        evaluate_lateral_target(&c, ego.s, v, model.reaction_time, &ctx, &view)
    };
    let base = eval(&[stopped(1, 150.0, t_c)]).expect("an open straight has a side");
    // A car ahead of the stopped one on both candidate positions changes nothing.
    let ahead = eval(&[
        stopped(1, 150.0, t_c),
        stopped(2, 190.0, t_c + g_w),
        stopped(3, 190.0, t_c - g_w),
    ]);
    assert_eq!(ahead, Some(base), "cars ahead of the target are not checked");
    // A car alongside the ego on the left target rejects the left side.
    let left_blocked = eval(&[stopped(1, 150.0, t_c), stopped(2, 0.0, t_c + g_w)]);
    let lt = left_blocked.expect("the right side remains");
    let t_taken = fx.trajectory.t_at(fx.track.wrap_s(S + 150.0)) + lt;
    assert!(t_taken < t_c, "the left side is blocked, so the right is taken ({t_taken})");
    // Both sides blocked: no target.
    let both = eval(&[
        stopped(1, 150.0, t_c),
        stopped(2, 0.0, t_c + g_w),
        stopped(3, 3.0, t_c - g_w),
    ]);
    assert_eq!(both, None);
    // A car 15 m behind the ego is still checked; one 25 m behind is not.
    let behind = eval(&[
        stopped(1, 150.0, t_c),
        stopped(2, -15.0, t_c + g_w),
        stopped(3, -15.0, t_c - g_w),
    ]);
    assert_eq!(behind, None);
    let far_behind = eval(&[
        stopped(1, 150.0, t_c),
        stopped(2, -25.0, t_c + g_w),
        stopped(3, -25.0, t_c - g_w),
    ]);
    assert!(far_behind.is_some());
    // No target while the car still moves sideways.
    let moving = Other {
        t_dot: 0.5,
        ..stopped(1, 150.0, t_c)
    };
    assert_eq!(eval(&[moving]), None);
}

fn path_ctx<'a>(
    fx: &'a Fx,
    ego: &PerceivedSelf,
    planned: &'a dyn Fn(f64) -> f64,
    line: &'a dyn Fn(f64) -> f64,
    trans: &'a dyn Fn(f64) -> f64,
) -> PathCtx<'a> {
    PathCtx {
        track: &fx.track,
        ego_s: ego.s,
        ego_t: ego.t,
        ego_speed: ego.speed,
        ego_half_length: fx.half_length,
        ego_half_width: fx.half_width,
        planned_t: planned,
        line_t: line,
        offset_active: false,
        transition_len: trans,
        release_predicted: None,
    }
}

/// (d) The stand-off distance and the cap: `S_STAND` is the transition length of the smaller
/// passable move from standstill plus 5 m, 8 m when neither side passes; the cap is
/// `sqrt(2 A_STAND (gap - S_STAND))` behind a stopped car and ends once the committed path
/// clears it.
#[test]
fn d_the_stand_off_distance_and_cap() {
    let fx = fx();
    let flags = [false, true];
    let ctx = fx.ctx(&flags);
    let t_c = fx.line(150.0);
    let (ego, view) = fx.view(S, 25.0, &[stopped(1, 150.0, t_c)]);
    let c = view.car(1, &fx.track).unwrap();
    let w = fx.half_width + CAR_HW + W_CLEAR_MARGIN_M;
    // The line is at the right edge: only the left side passes, the move is w.
    let s_stand = stand_off_distance(&c, ego.s, 25.0, rt(), &ctx);
    let expect = offset_transition_length(w, 0.0, rt(), &fx.envelope) + 5.0;
    assert!((s_stand - expect).abs() < 1e-9, "{s_stand} vs {expect}");
    assert!(s_stand > 40.0 && s_stand < 200.0, "a plausible stand-off: {s_stand}");
    // Neither side passes: 8 m.
    let wide = HazardContext {
        ego_half_width: 4.0,
        ..fx.ctx(&flags)
    };
    let (_, mid_view) = fx.view(S, 25.0, &[stopped(1, 150.0, 0.0)]);
    let mid = mid_view.car(1, &fx.track).unwrap();
    assert_eq!(
        stand_off_distance(&mid, ego.s, 25.0, rt(), &wide),
        S_STAND_NO_SIDE_M
    );
    assert!(stand_off_distance(&mid, ego.s, 25.0, rt(), &ctx) > S_STAND_NO_SIDE_M);
    // The cap behind the stopped car on the line.
    let planned = |s: f64| fx.trajectory.t_at(s);
    let trans = |d: f64| offset_transition_length(d, 25.0, rt(), &fx.envelope);
    let pc = path_ctx(&fx, &ego, &planned, &planned, &trans);
    let cap = stand_off_cap(&view, &ego, 25.0, rt(), &pc, &ctx).expect("in path");
    let gap = bumper_gap(&c, fx.half_length);
    let expect = (2.0 * A_STAND * (gap - s_stand).max(0.0)).sqrt();
    assert!((cap - expect).abs() < 1e-9, "{cap} vs {expect}");
    // Inside the stand-off the cap is zero.
    let (ego2, view2) = fx.view(S, 5.0, &[stopped(1, s_stand * 0.5, fx.line(s_stand * 0.5))]);
    let pc2 = path_ctx(&fx, &ego2, &planned, &planned, &trans);
    let inside = stand_off_cap(&view2, &ego2, 5.0, rt(), &pc2, &ctx).expect("in path");
    assert!(inside.abs() < 1e-6, "inside the stand-off the cap is zero: {inside}");
    // A committed path that clears the car ends the cap.
    let off = |s: f64| fx.trajectory.t_at(s) + 4.5;
    let ego3 = PerceivedSelf {
        t: ego.t + 4.5,
        ..ego
    };
    let pc3 = path_ctx(&fx, &ego3, &off, &planned, &trans);
    assert_eq!(stand_off_cap(&view, &ego3, 25.0, rt(), &pc3, &ctx), None);
    // An unflagged car is no stand-off.
    assert_eq!(
        stand_off_cap(&view, &ego, 25.0, rt(), &pc, &fx.ctx(&[])),
        None
    );
}

/// The yellow zone is `[-50 m, +200 m]` of a flagged car and caps at 0.85 of the profile.
#[test]
fn the_yellow_zone_caps_the_speed_and_suppresses_engagement() {
    let fx = fx();
    let flags = [false, true];
    let ctx = fx.ctx(&flags);
    let planned = |s: f64| fx.trajectory.t_at(s);
    let trans = |d: f64| offset_transition_length(d, 25.0, rt(), &fx.envelope);
    let zone = |ds: f64| {
        // Off the line, so no stand-off applies: only the yellow zone.
        let (ego, view) = fx.view(S, 25.0, &[stopped(1, ds, fx.line(ds) + 9.0)]);
        let pc = path_ctx(&fx, &ego, &planned, &planned, &trans);
        near_hazard(&view, &ego, 25.0, rt(), 60.0, &pc, &ctx)
    };
    for ds in [-49.0, 0.0, 150.0, 199.0] {
        let z = zone(ds);
        assert!(z.yellow, "ds {ds}");
        assert_eq!(z.cap, Some(YELLOW_FACTOR * 60.0), "ds {ds}");
    }
    for ds in [-55.0, 205.0] {
        let z = zone(ds);
        assert!(!z.yellow, "ds {ds}");
        assert_eq!(z.cap, None, "ds {ds}");
    }
}

/// The retiring car's plan: a stop point at `4 m/s^2`, the nearer limit, and the offset that
/// parks the body 0.3 m inside it.
#[test]
fn the_retire_stop_plan() {
    let fx = fx();
    let (s, v) = (500.0, 60.0);
    let (right, left) = fx.corridor.limit_bounds(s);
    let stop = RetireStop::begin(&fx.track, &fx.corridor, s, left - 1.0, v);
    assert!(stop.park_left());
    assert!(
        (fx.track.signed_delta_s(s, stop.s_stop()) - v * v / (2.0 * A_RETIRE)).abs() < 1e-9
    );
    let stop_r = RetireStop::begin(&fx.track, &fx.corridor, s, right + 1.0, v);
    assert!(!stop_r.park_left());
    // The cap is zero at and beyond the stop point and equals the speed at the start.
    assert_eq!(stop.speed_cap(&fx.track, stop.s_stop()), 0.0);
    assert_eq!(stop.speed_cap(&fx.track, stop.s_stop() + 10.0), 0.0);
    let cap = stop.speed_cap(&fx.track, s);
    assert!((cap - v).abs() < 1e-9, "the cap at the start is the speed: {cap}");
    // The park offset puts the body hw + 0.3 inside the limit at the stop point.
    let hw = fx.half_width;
    let off = stop.offset(&fx.corridor, &fx.trajectory, hw);
    let (_, l_stop) = fx.corridor.limit_bounds(stop.s_stop());
    let t_park = fx.trajectory.t_at(stop.s_stop()) + off;
    assert!((t_park - (l_stop - hw - PARK_MARGIN_M)).abs() < 1e-9);
    let off_r = stop_r.offset(&fx.corridor, &fx.trajectory, hw);
    let (r_stop, _) = fx.corridor.limit_bounds(stop_r.s_stop());
    let t_park_r = fx.trajectory.t_at(stop_r.s_stop()) + off_r;
    assert!((t_park_r - (r_stop + hw + PARK_MARGIN_M)).abs() < 1e-9);
}
