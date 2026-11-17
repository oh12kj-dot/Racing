//! Unit tests of the track hazard behaviour (`docs/stopped-car-on-track.md` section 6, item 1).

use super::eye::{self, EYE_BESIDE_M, EYE_CLEAR_M, EYE_MARGIN_M};
use super::*;
use crate::decision::{AvoidanceRequest, Decision, DriverMode};
use crate::interaction::{GapLaw, Interaction};
use crate::model::DriverModel;
use crate::perception::{NeighbourTruth, PerceivedSelf};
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
        if let (None, Some(lt)) = (old, new) {
            found.push((s_c, lt));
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

/// (c) A1.1 (check (ii), rear part): a car ahead on the target is ignored (it is the speed law's
/// business); a car alongside the ego on the target rejects that side; a car behind rejects it
/// only if it closes on the ego by at least 1 m/s.
#[test]
fn c_the_rear_check_counts_only_cars_alongside_or_closing() {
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
    // A1.1: cars 18.7 m behind on both candidate positions. Standing (they do not close) they
    // do not count; closing at 2 m/s they do; 25 m behind is out of the range either way.
    let behind = |s_dot: f64, ds: f64| {
        eval(&[
            stopped(1, 150.0, t_c),
            Other {
                s_dot,
                ..stopped(2, ds, t_c + g_w)
            },
            Other {
                s_dot,
                ..stopped(3, ds, t_c - g_w)
            },
        ])
    };
    assert_eq!(behind(0.0, -18.7), Some(base), "a standing car behind does not count");
    assert_eq!(
        behind(v + 0.9, -18.7),
        Some(base),
        "closing at 0.9 m/s is below the threshold"
    );
    assert_eq!(behind(v + 2.0, -18.7), None, "closing at 2 m/s blocks both sides");
    assert_eq!(behind(v + 2.0, -25.0), Some(base), "25 m behind is not checked");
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

/// (b) A1.2: the approach cap behind a flagged car is `v_c + min(sqrt(V_EYE^2 + 2 A (g - D_EYE)),
/// sqrt(2 A (g - D_WAIT)))`: continuous at `D_EYE` (10 m/s), zero at `D_WAIT`, absent once the
/// committed path clears the car, for the car passed by eye, and for an unflagged car.
#[test]
fn d_the_approach_cap() {
    let fx = fx();
    let flags = [false, true];
    let ctx = fx.ctx(&flags);
    let planned = |s: f64| fx.trajectory.t_at(s);
    let trans = |d: f64| offset_transition_length(d, 25.0, rt(), &fx.envelope);
    let gap_to_ds = |g: f64| g + fx.half_length + CAR_HL;
    let cap_at = |g: f64| {
        let ds = gap_to_ds(g);
        let (ego, view) = fx.view(S, 25.0, &[stopped(1, ds, fx.line(ds))]);
        let pc = path_ctx(&fx, &ego, &planned, &planned, &trans);
        approach_cap(&view, 25.0, &pc, &ctx, None)
    };
    for g in [150.0, 60.0, 25.0, 20.0, 12.0, 5.0] {
        let creep = (V_EYE * V_EYE + 2.0 * A_STAND * (g - D_EYE).max(0.0)).sqrt();
        let wait = (2.0 * A_STAND * (g - D_WAIT).max(0.0)).sqrt();
        let expect = creep.min(wait);
        let cap = cap_at(g).expect("in path");
        assert!((cap - expect).abs() < 1e-9, "g {g}: {cap} vs {expect}");
    }
    // Continuity at D_EYE (the arrival speed) and zero at D_WAIT.
    assert!((cap_at(D_EYE).unwrap() - V_EYE).abs() < 1e-9);
    assert!(cap_at(D_WAIT).unwrap().abs() < 1e-9);
    assert!(cap_at(D_WAIT - 3.0).unwrap().abs() < 1e-9, "inside D_WAIT the car waits");
    // A hazard that is itself moving adds its speed.
    let ds = gap_to_ds(40.0);
    let (ego, view) = fx.view(
        S,
        25.0,
        &[Other {
            s_dot: 7.0,
            ..stopped(1, ds, fx.line(ds))
        }],
    );
    let pc = path_ctx(&fx, &ego, &planned, &planned, &trans);
    let moving = approach_cap(&view, 25.0, &pc, &ctx, None).unwrap();
    let expect = 7.0 + (V_EYE * V_EYE + 2.0 * A_STAND * (40.0 - D_EYE)).sqrt().min((2.0 * A_STAND * (40.0 - D_WAIT)).sqrt());
    assert!((moving - expect).abs() < 1e-9);
    // A committed path that clears the car ends the cap.
    let (ego, view) = fx.view(S, 25.0, &[stopped(1, ds, fx.line(ds))]);
    let off = |s: f64| fx.trajectory.t_at(s) + 4.5;
    let ego3 = PerceivedSelf {
        t: ego.t + 4.5,
        ..ego
    };
    let pc3 = path_ctx(&fx, &ego3, &off, &planned, &trans);
    assert_eq!(approach_cap(&view, 25.0, &pc3, &ctx, None), None);
    // The car passed by eye and an unflagged car are no cap.
    let pc = path_ctx(&fx, &ego, &planned, &planned, &trans);
    assert_eq!(approach_cap(&view, 25.0, &pc, &ctx, Some(1)), None);
    assert_eq!(approach_cap(&view, 25.0, &pc, &fx.ctx(&[]), None), None);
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
        near_hazard(&view, 25.0, 60.0, &pc, &ctx, None)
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

/// A flagged hazard standing `ds` ahead of [`S`]; the ego at `ego_t`.
struct EyeFx<'a> {
    fx: &'a Fx,
    flags: [bool; 2],
}

impl<'a> EyeFx<'a> {
    fn new(fx: &'a Fx) -> Self {
        EyeFx {
            fx,
            flags: [false, true],
        }
    }

    /// Runs one `EyePass::step` with the ego at `ego_t`, speed `v`, and the hazard `ds` ahead.
    fn step(
        &self,
        pass: &mut EyePass,
        v: f64,
        ego_t: f64,
        ds: f64,
        haz_t: f64,
        others: &[Other],
    ) -> Option<eye::EyeCmd> {
        let fx = self.fx;
        let mut all = vec![stopped(1, ds, haz_t)];
        all.extend(others.iter().map(|o| Other {
            id: o.id,
            ds: o.ds,
            t: o.t,
            s_dot: o.s_dot,
            t_dot: o.t_dot,
        }));
        let (mut ego, view) = fx.view(S, v, &all);
        ego.t = ego_t;
        let planned = |s: f64| fx.trajectory.t_at(s);
        let trans = |d: f64| offset_transition_length(d, v, rt(), &fx.envelope);
        let pc = path_ctx(fx, &ego, &planned, &planned, &trans);
        let ctx = fx.ctx(&self.flags);
        pass.step(&view, &ego, &ego, &pc, &ctx)
    }
}

/// (c) A1.3: the trigger needs a standing flagged car in path within `D_EYE` and a speed up to
/// `V_EYE + 1`; the side is fixed by the hazard alone, so two followers take the same side; a
/// car already clear keeps its `t`; the speed is capped to stop `1 m` before the car until the
/// ego is beside it.
#[test]
fn c_the_pass_by_eye_trigger_the_fixed_side_and_the_beside_guard() {
    let fx = fx();
    let e = EyeFx::new(&fx);
    let hl_sum = fx.half_length + CAR_HL;
    let ds_for_gap = |g: f64| g + hl_sum;
    let ds = ds_for_gap(20.0);
    let s_h = fx.track.wrap_s(S + ds);
    let (_, l) = fx.corridor.limit_bounds(s_h);
    // The hazard stands 5 m inside the left limit: the right side has the room.
    let haz_t = l - 5.0;
    let away = fx.half_width + CAR_HW + EYE_MARGIN_M;
    // Trigger: in path (the ego beside the hazard laterally), a speed inside V_EYE + 1.
    let mut p = EyePass::default();
    let cmd = e.step(&mut p, 5.0, haz_t, ds, haz_t, &[]).expect("latched");
    assert_eq!(cmd.id, Some(1));
    assert!(p.active());
    // Too fast: no trigger.
    let mut fast = EyePass::default();
    assert_eq!(e.step(&mut fast, V_EYE + 2.0, haz_t, ds, haz_t, &[]), None);
    // Too far: no trigger.
    let mut far = EyePass::default();
    let ds_far = ds_for_gap(D_EYE + 5.0);
    assert_eq!(e.step(&mut far, 5.0, haz_t, ds_far, haz_t, &[]), None);
    // An unflagged car: no trigger.
    let mut unf = EyePass::default();
    let (mut ego, view) = fx.view(S, 5.0, &[stopped(1, ds, haz_t)]);
    ego.t = haz_t;
    let planned = |s: f64| fx.trajectory.t_at(s);
    let trans = |d: f64| offset_transition_length(d, 5.0, rt(), &fx.envelope);
    let pc = path_ctx(&fx, &ego, &planned, &planned, &trans);
    assert_eq!(unf.step(&view, &ego, &ego, &pc, &fx.ctx(&[false, false])), None);
    // The side is the hazard's: both followers (one a little left, one a little right of the
    // hazard) take the right side, `c.t - away`.
    for ego_t in [haz_t - 0.4, haz_t + 0.4] {
        let mut q = EyePass::default();
        let cmd = e.step(&mut q, 5.0, ego_t, ds, haz_t, &[]).expect("latched");
        let expect = haz_t - away;
        assert!(
            (cmd.aim_t - expect.min(ego_t)).abs() < 1e-9,
            "ego_t {ego_t}: aim {} vs {}",
            cmd.aim_t,
            expect.min(ego_t)
        );
    }
    // A car already clear but still in the committed path keeps its t, never stepping toward the
    // hazard: put the ego far right of the hazard's right-side position.
    let clear_t = haz_t - away - 0.5;
    let mut q = EyePass::default();
    if let Some(cmd) = e.step(&mut q, 5.0, clear_t, ds, haz_t, &[]) {
        assert!((cmd.aim_t - clear_t).abs() < 1e-9, "keeps t: {}", cmd.aim_t);
    }
    // The beside guard: not beside -> stop 1 m short of the car.
    let g = 20.0;
    let not_beside = e
        .step(&mut EyePass::default(), 5.0, haz_t, ds_for_gap(g), haz_t, &[])
        .unwrap();
    let expect = (2.0 * A_STAND * (g - 1.0)).sqrt().min(V_EYE);
    assert!((not_beside.cap - expect).abs() < 1e-9, "{} vs {expect}", not_beside.cap);
    let near = e
        .step(&mut EyePass::default(), 5.0, haz_t, ds_for_gap(4.0), haz_t, &[])
        .unwrap();
    assert!((near.cap - (2.0 * A_STAND * 3.0_f64).sqrt()).abs() < 1e-9);
    // Beside: V_EYE.
    let beside_t = haz_t - (fx.half_width + CAR_HW + EYE_BESIDE_M);
    let mut b = EyePass::default();
    b.latch_for_test(1, haz_t - away);
    let cmd = e.step(&mut b, 5.0, beside_t, ds_for_gap(4.0), haz_t, &[]).unwrap();
    assert_eq!(cmd.cap, V_EYE, "beside: the speed is V_EYE");
    // Release past the car, then the way back to the line.
    let mut q = EyePass::default();
    e.step(&mut q, 5.0, haz_t, ds, haz_t, &[]).expect("latched");
    let past = -(hl_sum + EYE_CLEAR_M + 0.1);
    let back = e
        .step(&mut q, 5.0, haz_t - away, past, haz_t, &[])
        .expect("way back");
    assert_eq!(back.id, None);
    assert_eq!(back.cap, V_EYE);
}

/// A1.1 inside the side choice: a car closing from behind on the roomier side's position
/// removes that side; a standing car there does not.
#[test]
fn c_the_pass_by_eye_side_uses_the_rear_check() {
    let fx = fx();
    let e = EyeFx::new(&fx);
    let hl_sum = fx.half_length + CAR_HL;
    let ds = 20.0 + hl_sum;
    let s_h = fx.track.wrap_s(S + ds);
    let (_, l) = fx.corridor.limit_bounds(s_h);
    let haz_t = l - 5.0;
    let away = fx.half_width + CAR_HW + EYE_MARGIN_M;
    let v = 5.0;
    let side_of = |others: &[Other]| {
        let mut q = EyePass::default();
        e.step(&mut q, v, haz_t, ds, haz_t, others).map(|c| c.aim_t)
    };
    let free = side_of(&[]).expect("latched");
    assert!((free - (haz_t - away)).abs() < 1e-9, "right side (the roomier)");
    let standing = side_of(&[stopped(2, -15.0, haz_t - away)]).unwrap();
    assert!((standing - free).abs() < 1e-9, "a standing car behind does not block");
    let closing = Other {
        s_dot: v + 3.0,
        ..stopped(2, -15.0, haz_t - away)
    };
    // The right side is blocked: the left side is taken.
    let left = side_of(&[closing]).expect("the left side remains");
    assert!((left - (haz_t + away)).abs() < 1e-9, "{left}");
}

/// (d) The tracker: curvature clamp and feed-forward, and the steady state on a 0.053 1/m arc
/// within 0.2 m of the aim at 10 m/s (a kinematic car in the track frame).
#[test]
fn d_the_tracker_clamps_feeds_forward_and_holds_a_position_on_an_arc() {
    // Feed-forward: aligned on the aim, the command is the path curvature kappa / (1 - kappa t).
    let k = 0.053;
    let c0 = EyeSteer::curvature(2.0, k, 2.0, 10.0, 0.0);
    assert!((c0 - k / (1.0 - k * 2.0)).abs() < 1e-12);
    // Clamp: a 5 m error at 20 m/s asks for more than the budget; the correction is clamped.
    let big = EyeSteer::curvature(5.0, 0.0, 0.0, 20.0, 0.0);
    assert!((big - 6.0 / 400.0).abs() < 1e-12, "{big}");
    let neg = EyeSteer::curvature(-5.0, 0.0, 0.0, 20.0, 0.0);
    assert!((neg + 6.0 / 400.0).abs() < 1e-12);
    // Below 1 m/s the budget is that of 1 m/s.
    let slow = EyeSteer::curvature(5.0, 0.0, 0.0, 0.2, 0.0);
    assert!(slow <= 6.0 + 1e-12);
    // Kinematic car in the track frame, left arc, from 1.5 m off the aim at 10 m/s.
    let (mut t, mut psi, v, dt) = (1.0_f64, 0.0_f64, 10.0_f64, 0.002_f64);
    let aim = 2.5;
    for _ in 0..(20.0 / dt) as usize {
        let kappa_car = EyeSteer::curvature(aim, k, t, v, psi);
        let ds_dt = v * psi.dcos() / (1.0 - k * t);
        psi += (v * kappa_car - k * ds_dt) * dt;
        t += v * psi.dsin() * dt;
    }
    assert!((t - aim).abs() < 0.2, "settled at {t} for the aim {aim}");
    assert!(psi.abs() < 0.02, "settled yaw {psi}");
}

/// (e) A1.4: the retiring car's window offset keeps `t_ref + o` inside the park-side limit at
/// every 5 m station of every window (the FC geometry: s 1010 to 1428, park left), and only
/// moves park-ward as the window shrinks.
#[test]
fn e_the_retire_window_offset_keeps_the_body_inside_the_park_limit() {
    let fx = fx();
    let hw = fx.half_width;
    let (s0, s_stop_target) = (1010.0, 1428.0);
    let v0 = (2.0 * A_RETIRE * (s_stop_target - s0)).sqrt();
    let (_, l0) = fx.corridor.limit_bounds(s0);
    let stop = RetireStop::begin(&fx.track, &fx.corridor, s0, l0 - 1.0, v0);
    assert!(stop.park_left());
    let mut last = f64::NEG_INFINITY;
    let mut s = s0;
    while s < stop.s_stop() - 40.0 {
        let o = stop.window_offset(&fx.track, &fx.corridor, &fx.trajectory, s, hw);
        assert!(o >= last - 1e-12, "the offset only moves park-ward: {last} -> {o} at {s}");
        last = o;
        let to_go = fx.track.signed_delta_s(s, stop.s_stop());
        let n = (to_go / 5.0).ceil() as usize;
        for k in 0..=n {
            let s_k = fx.track.wrap_s(s + (k as f64 * 5.0).min(to_go));
            let (_, l) = fx.corridor.limit_bounds(s_k);
            let t_car = fx.trajectory.t_at(s_k) + o;
            assert!(t_car <= l - hw - PARK_MARGIN_M + 1e-9, "s {s} station {s_k}: {t_car} vs {l}");
        }
        s += 25.0;
    }
    // Park right mirrors it.
    let (r0, _) = fx.corridor.limit_bounds(s0);
    let stop_r = RetireStop::begin(&fx.track, &fx.corridor, s0, r0 + 1.0, v0);
    assert!(!stop_r.park_left());
    let o = stop_r.window_offset(&fx.track, &fx.corridor, &fx.trajectory, s0, hw);
    assert!(o <= 0.0);
    let to_go = fx.track.signed_delta_s(s0, stop_r.s_stop());
    for k in 0..=(to_go / 5.0).ceil() as usize {
        let s_k = fx.track.wrap_s(s0 + (k as f64 * 5.0).min(to_go));
        let (r, _) = fx.corridor.limit_bounds(s_k);
        assert!(fx.trajectory.t_at(s_k) + o >= r + hw + PARK_MARGIN_M - 1e-9);
    }
}

/// (e) A1.4: below 16 m/s the retiring car steers by eye to the park side; the stop point is
/// extended once when the move cannot be made in the distance left (a 6 m move at 12 m/s), the
/// cap never exceeds the speed, and no extension is needed for a short move (the FB hairpin).
#[test]
fn e_the_retire_reachability_extension() {
    let fx = fx();
    let hw = fx.half_width;
    let s = 500.0;
    let (r, l) = fx.corridor.limit_bounds(s);
    let t_park_l = l - hw - PARK_MARGIN_M;
    let step = |stop: &mut RetireStop, t: f64, v: f64, others: &[PerceivedCar]| {
        stop.step(
            &fx.track,
            &fx.corridor,
            &fx.trajectory,
            s,
            t,
            v,
            hw,
            others.iter().copied(),
            fx.half_length,
        )
    };
    // A 6 m move at 12 m/s: park left, ego 6 m off the park position.
    let v = 12.0;
    let mut stop = RetireStop::begin(&fx.track, &fx.corridor, s, t_park_l - 6.0 + 4.0, v);
    assert!(stop.park_left());
    let before = stop.s_stop();
    let cmd = step(&mut stop, t_park_l - 6.0, v, &[]);
    assert!(stop.s_stop() > before, "the stop point moves on");
    let moved = fx.track.signed_delta_s(s, stop.s_stop());
    let expect = (v * v / (2.0 * A_RETIRE_MIN)).min(REACH_EXTRA_M + 6.0 / REACH_HEADING_RAD.dtan());
    assert!((moved - expect).abs() < 1e-6, "{moved} vs {expect}");
    assert!(cmd.cap <= v + 1e-9, "the cap never exceeds the speed: {}", cmd.cap);
    assert!((cmd.cap - v).abs() < 1e-6, "and starts at it: {}", cmd.cap);
    let aim = cmd.aim_t.expect("steers by eye");
    assert!((aim - t_park_l).abs() < 1e-9);
    // The mean deceleration of the extension is at least A_RETIRE_MIN.
    assert!(v * v / (2.0 * moved) >= A_RETIRE_MIN - 1e-9);
    // A short move (0.6 m at 15 m/s): no extension.
    let v = 15.0;
    let t_park_r = r + hw + PARK_MARGIN_M;
    let mut stop = RetireStop::begin(&fx.track, &fx.corridor, s, t_park_r + 0.6, v);
    assert!(!stop.park_left());
    let before = stop.s_stop();
    let cmd = step(&mut stop, t_park_r + 0.6, v, &[]);
    assert_eq!(stop.s_stop(), before);
    assert!((cmd.cap - v).abs() < 1e-6);
    // Above 16 m/s the Planner phase: no aim.
    let mut fast = RetireStop::begin(&fx.track, &fx.corridor, s, 0.0, 40.0);
    let cmd = step(&mut fast, 0.0, 40.0, &[]);
    assert_eq!(cmd.aim_t, None);
    assert!((cmd.cap - 40.0).abs() < 1e-9);
    // The aim never closes on a car alongside on the park side.
    let mut stop = RetireStop::begin(&fx.track, &fx.corridor, s, t_park_l - 3.0 + 4.0, 10.0);
    let alongside = [PerceivedCar {
        id: 3,
        ds: 0.5,
        t: t_park_l - 0.1,
        s_dot: 10.0,
        t_dot: 0.0,
        yaw_rel: 0.0,
        half_length: CAR_HL,
        half_width: CAR_HW,
    }];
    let cmd = step(&mut stop, t_park_l - 3.0, 10.0, &alongside);
    let aim = cmd.aim_t.unwrap();
    assert!((aim - (t_park_l - 0.1 - (hw + CAR_HW + PARK_MARGIN_M))).abs() < 1e-9, "{aim}");
}

/// (f) A1.5: in a yellow zone the unflagged emergency Avoidance chooses no lateral target for a
/// car that has not spun; without a flag the target is chosen as before.
#[test]
fn f_no_passing_round_a_running_car_in_a_yellow_zone() {
    let fx = fx();
    let model = DriverModel::balanced();
    let mut checked = false;
    for v in [20.0, 25.0, 30.0, 35.0, 40.0] {
        for ds_stopped in [60.0, 80.0, 100.0, 120.0, 140.0, 160.0] {
            let others = [
                stopped(1, ds_stopped, fx.line(ds_stopped)),
                // A flagged car further ahead, off the line: only the zone matters.
                stopped(2, 190.0, fx.line(190.0) + 9.0),
            ];
            let intent_with = |flags: &[bool]| {
                let (ego, view) = fx.view(S, v, &others);
                let ia = Interaction::none(8.0, 0.4);
                let law = GapLaw { h: 0.6 };
                let mut d = Decision::new();
                let mut last = None;
                for _ in 0..4 {
                    last = Some(d.update(&model, &ego, &view, &ia, &law, &fx.ctx(flags)));
                }
                last.unwrap()
            };
            let free = intent_with(&[false, false, false]);
            let Some(AvoidanceRequest {
                lateral_target: Some(_),
            }) = free.avoidance
            else {
                continue;
            };
            let zone = intent_with(&[false, false, true]);
            assert_eq!(zone.mode, DriverMode::Avoiding, "the latch may stand");
            assert_eq!(
                zone.avoidance.unwrap().lateral_target,
                None,
                "v {v} ds {ds_stopped}: no target in the zone"
            );
            checked = true;
        }
    }
    assert!(checked, "no configuration where the unflagged avoidance picks a target");
}
