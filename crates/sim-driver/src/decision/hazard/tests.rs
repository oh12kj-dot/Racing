//! Unit tests of the track hazard behaviour (`docs/stopped-car-on-track.md` section 6, item 1).

use super::eye::{self, EYE_BESIDE_M, EYE_CLEAR_M, EYE_MARGIN_M};
use super::*;
use crate::decision::{AvoidanceRequest, Decision, DriverMode};
use crate::interaction::{GapLaw, Interaction};
use crate::model::DriverModel;
use crate::perception::{NeighbourTruth, PerceivedSelf};
use crate::snapshot::SnapshotBuffer;
use crate::traffic_gate::projected_half_extents;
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
            pit_queue: false,
        }
    }

    /// The ego on the reference line at `s_ego` with speed `v`, and the view of `others`.
    fn view(&self, s_ego: f64, v: f64, others: &[Other]) -> (PerceivedSelf, TrafficView) {
        self.view_yawed(s_ego, v, others, 0.0)
    }

    /// The same with the others at the yaw `yaw_rel` to the track.
    fn view_yawed(
        &self,
        s_ego: f64,
        v: f64,
        others: &[Other],
        yaw_rel: f64,
    ) -> (PerceivedSelf, TrafficView) {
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
                yaw_rel,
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
    assert_eq!(
        intent.mode,
        DriverMode::Avoiding,
        "flagged: latched at v = 0"
    );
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
        let old =
            super::super::evaluate_lateral_target(&c, ego.s, 8.0, model.reaction_time, &ctx, &view);
        let new = evaluate_lateral_target(&c, ego.s, 8.0, model.reaction_time, &ctx, &view);
        if let (None, Some(lt)) = (old, new) {
            found.push((s_c, lt));
        }
        // The new check never accepts a side whose position leaves the limits at the car.
        if let Some(lt) = new {
            let t_car = fx.trajectory.t_at(s_c) + lt;
            let (r, l) = fx.corridor.limit_bounds(s_c);
            assert!(
                r < t_car && t_car < l,
                "s {s_c}: target {t_car} outside {r}..{l}"
            );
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
    assert_eq!(
        ahead,
        Some(base),
        "cars ahead of the target are not checked"
    );
    // A car alongside the ego on the left target rejects the left side.
    let left_blocked = eval(&[stopped(1, 150.0, t_c), stopped(2, 0.0, t_c + g_w)]);
    let lt = left_blocked.expect("the right side remains");
    let t_taken = fx.trajectory.t_at(fx.track.wrap_s(S + 150.0)) + lt;
    assert!(
        t_taken < t_c,
        "the left side is blocked, so the right is taken ({t_taken})"
    );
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
    assert_eq!(
        behind(0.0, -18.7),
        Some(base),
        "a standing car behind does not count"
    );
    assert_eq!(
        behind(v + 0.9, -18.7),
        Some(base),
        "closing at 0.9 m/s is below the threshold"
    );
    assert_eq!(
        behind(v + 2.0, -18.7),
        None,
        "closing at 2 m/s blocks both sides"
    );
    assert_eq!(
        behind(v + 2.0, -25.0),
        Some(base),
        "25 m behind is not checked"
    );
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
    assert!(
        cap_at(D_WAIT - 3.0).unwrap().abs() < 1e-9,
        "inside D_WAIT the car waits"
    );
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
    let expect = 7.0
        + (V_EYE * V_EYE + 2.0 * A_STAND * (40.0 - D_EYE))
            .sqrt()
            .min((2.0 * A_STAND * (40.0 - D_WAIT)).sqrt());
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

/// A2.2: the yellow limit over the zone. The zone is `[-50 m, +200 m]` of a flagged car for the
/// Engagement suppression; the speed limit is the minimum over the zone's stations of
/// `sqrt((0.85 v_profile(s'))^2 + 2 A_Y max(0, d - v tau))`, anchored upstream, never above the old
/// station cap inside the zone, and `None` past `s_H + 50`.
#[test]
fn the_yellow_limit_is_braking_aware_over_the_zone_stations() {
    let fx = fx();
    let flags = [false, true];
    let ctx = fx.ctx(&flags);
    let planned = |s: f64| fx.trajectory.t_at(s);
    let trans = |d: f64| offset_transition_length(d, 25.0, rt(), &fx.envelope);
    let tau = crate::interaction::reaction_lag(rt());
    let vp = |d: f64| fx.speed_profile.v_at(fx.track.wrap_s(S + d));
    let zone = |s_ego: f64, v: f64, ds: f64| {
        // Off the line, so no approach cap applies: only the yellow limit.
        let t_h = fx.trajectory.t_at(fx.track.wrap_s(s_ego + ds)) + 9.0;
        let (ego, view) = fx.view(s_ego, v, &[stopped(1, ds, t_h)]);
        let pc = path_ctx(&fx, &ego, &planned, &planned, &trans);
        near_hazard(&view, s_ego, v, tau, &pc, &ctx, None)
    };
    // The suppression zone is unchanged.
    for ds in [-49.0, 0.0, 150.0, 199.0] {
        assert!(zone(S, 25.0, ds).yellow, "ds {ds}");
    }
    for ds in [-55.0, 205.0] {
        assert!(!zone(S, 25.0, ds).yellow, "ds {ds}");
    }
    // Inside the zone the limit is never above the old station cap 0.85 v_profile(s_ego), and
    // never above the term of the hazard's own station.
    for ds in [-49.0, 0.0, 1.0, 60.0, 150.0, 199.0] {
        let cap = zone(S, 25.0, ds).cap.expect("in the zone");
        assert!(cap <= YELLOW_FACTOR * vp(0.0) + 1e-9, "ds {ds}: {cap}");
        if ds >= 0.0 {
            let at_h = (YELLOW_FACTOR * YELLOW_FACTOR * vp(ds) * vp(ds)
                + 2.0 * 4.0 * (ds - 25.0 * tau).max(0.0))
            .sqrt();
            assert!(
                cap <= at_h + 1e-9,
                "ds {ds}: {cap} vs the station term {at_h}"
            );
        }
    }
    // Where the lag distance covers the way to the hazard's station, that station's term is
    // 0.85 v_profile(s_H).
    let v_fast = 40.0;
    let ds = 0.5 * v_fast * tau;
    let cap = zone(S, v_fast, ds).cap.unwrap();
    assert!(
        cap <= YELLOW_FACTOR * vp(ds) + 1e-9,
        "{cap} vs {}",
        YELLOW_FACTOR * vp(ds)
    );
    // Anchored upstream: a hazard 250 m ahead (outside the suppression zone) already limits the
    // speed, by at most the term of its own station.
    let z = zone(S, 25.0, 250.0);
    assert!(!z.yellow);
    let at_h = (YELLOW_FACTOR * YELLOW_FACTOR * vp(250.0) * vp(250.0)
        + 2.0 * 4.0 * (250.0 - 25.0 * tau))
        .sqrt();
    assert!(z.cap.expect("anchored upstream") <= at_h + 1e-9);
    // None past s_H + 50 and beyond look_ahead + 200 m (v 25: 98 + 200).
    assert_eq!(zone(S, 25.0, -55.0).cap, None);
    assert_eq!(zone(S, 25.0, 300.0).cap, None);
    // No flag: nothing.
    let (ego, view) = fx.view(S, 25.0, &[stopped(1, 100.0, fx.line(100.0))]);
    let pc = path_ctx(&fx, &ego, &planned, &planned, &trans);
    let none = near_hazard(&view, S, 25.0, tau, &pc, &fx.ctx(&[]), None);
    assert_eq!((none.cap, none.yellow), (None, false));
    // The FB geometry (the hairpin at s 3318): the cap on the way in follows the falling profile.
    let (s_ego, v) = (3150.0, 60.0);
    let s_h = 3318.0;
    let ds = s_h - s_ego;
    let t_h = fx.trajectory.t_at(s_h) + 9.0;
    let (ego, view) = fx.view(s_ego, v, &[stopped(1, ds, t_h)]);
    let pc = path_ctx(&fx, &ego, &planned, &planned, &trans);
    let cap = near_hazard(&view, s_ego, v, tau, &pc, &ctx, None)
        .cap
        .unwrap();
    let v_h = YELLOW_FACTOR * fx.speed_profile.v_at(s_h);
    let at_h = (v_h * v_h + 2.0 * 4.0 * (ds - v * tau)).sqrt();
    assert!(cap <= at_h + 1e-9, "FB: {cap} vs {at_h}");
    assert!(cap < v, "FB: the cap {cap} limits a car at {v} m/s");
}

fn clone_other(o: &Other) -> Other {
    Other {
        id: o.id,
        ds: o.ds,
        t: o.t,
        s_dot: o.s_dot,
        t_dot: o.t_dot,
    }
}

/// A2.3: no passing in a yellow zone.
#[test]
fn queue_cap_follows_every_running_car_ahead_in_the_zone() {
    let fx = fx();
    let tau = crate::interaction::reaction_lag(rt());
    let flags = [false, true, false, false];
    let ctx = fx.ctx(&flags);
    let cap = |v: f64, others: &[Other]| {
        let (_, view) = fx.view(S, v, others);
        queue_cap(&view, S, v, tau, 0.0, 0, &ctx)
    };
    let at = |ds: f64, t: f64, s_dot: f64| Other {
        id: 2,
        ds,
        t,
        s_dot,
        t_dot: 0.0,
    };
    let gap = |ds: f64| ds - fx.half_length - CAR_HL;
    let h = stopped(1, 150.0, 6.0);
    // F0 tick 8310: car 13 at 20.1 m/s, 1.9-3.3 m to the side of the ego line, 22 m ahead.
    for t_c in [-1.9, -3.3, -5.4] {
        let v = 28.0;
        let c = cap(v, &[clone_other(&h), at(22.0, t_c, 20.1)]).expect("binds");
        let expect = crate::interaction::safe_speed(20.1, gap(22.0), v, 4.0, tau);
        assert!((c - expect).abs() < 1e-9, "t {t_c}: {c} vs {expect}");
        assert!(c < v, "it limits the follower at {v} m/s: {c}");
    }
    // At equal speed it does not bind once g >= D0 + v tau.
    let v = 20.0;
    let ds = fx.half_length + CAR_HL + 2.0 + v * tau + 1.0;
    let c = cap(v, &[clone_other(&h), at(ds, -3.0, v)]).unwrap();
    assert!(c >= v - 1e-9, "following at equal speed is unchanged: {c}");
    // A flagged car is not counted (only the hazard in view), nor a car off the track, nor a car
    // overlapping whose centre is behind (A3.3 binds only the car behind).
    assert_eq!(cap(25.0, &[clone_other(&h)]), None);
    assert_eq!(
        cap(25.0, &[clone_other(&h), at(22.0, 12.0, 5.0)]),
        None,
        "off the track"
    );
    assert_eq!(
        cap(25.0, &[clone_other(&h), at(-2.0, -3.0, 5.0)]),
        None,
        "alongside, behind"
    );
    // Beyond the look-ahead it is not counted (v 25: 98 m).
    assert_eq!(cap(25.0, &[clone_other(&h), at(120.0, -3.0, 5.0)]), None);
    // The tail of a long queue: the hazard 340 m ahead (the ego is not in the zone), car c
    // 90 m ahead and so 250 m upstream of it: a slow car counts, a fast one does not.
    let far = stopped(1, 340.0, 6.0);
    assert!(cap(25.0, &[clone_other(&far), at(90.0, -3.0, 2.0)]).is_some());
    assert_eq!(cap(25.0, &[clone_other(&far), at(90.0, -3.0, 60.0)]), None);
    // It applies when only c is in the zone: the hazard 300 m ahead, c 150 m ahead (v 40: reach 220).
    let hz = stopped(1, 300.0, 6.0);
    assert!(cap(40.0, &[clone_other(&hz), at(150.0, -3.0, 20.0)]).is_some());
    // Without a flag nothing is returned.
    let (_, view) = fx.view(S, 25.0, &[at(22.0, -3.0, 5.0)]);
    assert_eq!(queue_cap(&view, S, 25.0, tau, 0.0, 0, &fx.ctx(&[])), None);
}

/// A3.2: the follower's bound is on its station rate `v / f`, `f = clamp(1 - kappa t, 0.5, 1)`.
/// FB tick 11760: ego t +3.3 on the hairpin (kappa 0.053), lead t -3.2 at `s_dot` 9.4.
#[test]
fn a3_2_following_in_the_station_frame() {
    let fx = fx();
    let tau = crate::interaction::reaction_lag(rt());
    let flags = [false, true, false, false];
    let ctx = fx.ctx(&flags);
    let s_e = 3330.0;
    let kappa = eye::centreline_curvature(&fx.track, s_e);
    assert!(
        kappa > 0.05 && kappa < 0.056,
        "the FB hairpin: kappa {kappa}"
    );
    let at = |ds: f64, t: f64, s_dot: f64| Other {
        id: 2,
        ds,
        t,
        s_dot,
        t_dot: 0.0,
    };
    let v = 10.5;
    let hz = stopped(1, 60.0, 3.9);
    let lead = at(14.0, -3.2, 9.4);
    let (_, view) = fx.view(s_e, v, &[clone_other(&hz), clone_other(&lead)]);
    let g = lead.ds - fx.half_length - CAR_HL;
    let f = (1.0 - kappa * 3.3).clamp(0.5, 1.0);
    assert!((0.8..0.86).contains(&f), "f about 0.83: {f}");
    let cap = queue_cap(&view, s_e, v, tau, 3.3, 0, &ctx).expect("binds");
    let expect = f * (9.4_f64.powi(2) + 2.0 * 4.0 * (g - 2.0 - (v / f) * tau).max(0.0)).sqrt();
    assert!((cap - expect).abs() < 1e-9, "{cap} vs {expect}");
    let a2_3 = crate::interaction::safe_speed(9.4, g, v, 4.0, tau);
    assert!(cap < a2_3, "below the A2.3 value {a2_3}: {cap}");
    // On the outside of a curve (or a straight) f = 1: the A2.3 law.
    let plain = queue_cap(&view, s_e, v, tau, 0.0, 0, &ctx).unwrap();
    assert!((plain - a2_3).abs() < 1e-9);
    let outside = queue_cap(&view, s_e, v, tau, -3.0, 0, &ctx).unwrap();
    assert!((outside - a2_3).abs() < 1e-9, "f is clamped to 1");
}

/// A3.3: a car overlapping in station whose centre is ahead binds at `f (v_c - 1)`; the car
/// behind does not; of a pair exactly one binds, at `ds == 0` the lower id is the one ahead.
#[test]
fn a3_3_no_overlap_in_a_yellow_zone() {
    let fx = fx();
    let tau = crate::interaction::reaction_lag(rt());
    let flags = [false, true, false, false, false, false];
    let ctx = fx.ctx(&flags);
    let hz = stopped(1, 150.0, 6.0);
    let at = |id: u32, ds: f64, t: f64, s_dot: f64| Other {
        id,
        ds,
        t,
        s_dot,
        t_dot: 0.0,
    };
    let cap_for = |ego_id: u32, ego_t: f64, ds: f64, id: u32, s_dot: f64| {
        let (_, view) = fx.view(S, 20.0, &[clone_other(&hz), at(id, ds, -3.0, s_dot)]);
        queue_cap(&view, S, 20.0, tau, ego_t, ego_id, &ctx)
    };
    // Alongside, centre ahead (ds 2.0, gap < 0): the ego is bound at v_c - 1 (f = 1 at t 0).
    let c = cap_for(0, 0.0, 2.0, 2, 12.0).expect("binds");
    assert!((c - 11.0).abs() < 1e-9, "{c}");
    // With f < 1: f (v_c - 1) (ego t 3.3 on the hairpin).
    let s_h = 3330.0;
    let (_, view) = fx.view(s_h, 20.0, &[clone_other(&hz), at(2, 2.0, -3.0, 12.0)]);
    let kappa = eye::centreline_curvature(&fx.track, s_h);
    let f = (1.0 - kappa * 3.3).clamp(0.5, 1.0);
    let c = queue_cap(&view, s_h, 20.0, tau, 3.3, 0, &ctx).unwrap();
    assert!((c - f * 11.0).abs() < 1e-9, "{c} vs {}", f * 11.0);
    // Never negative.
    assert_eq!(cap_for(0, 0.0, 2.0, 2, 0.4), Some(0.0));
    // Centre behind: no bound.
    assert_eq!(cap_for(0, 0.0, -2.0, 2, 12.0), None);
    // Of a pair exactly one binds (the same two cars seen from each side).
    let a_binds = cap_for(0, 0.0, 2.0, 2, 12.0).is_some();
    let b_binds = cap_for(3, 0.0, -2.0, 2, 12.0).is_some();
    assert!(a_binds, "a");
    assert!(!b_binds, "b");
    // At ds == 0 the lower id is the one ahead.
    assert!(
        cap_for(5, 0.0, 0.0, 2, 12.0).is_some(),
        "ego 5 sees 2 ahead"
    );
    assert!(
        cap_for(0, 0.0, 0.0, 2, 12.0).is_none(),
        "ego 0 sees 2 behind"
    );
    // A flagged car does not bind (only the hazard in view, overlapping).
    let (_, view) = fx.view(S, 20.0, &[stopped(1, 2.0, -3.0)]);
    assert_eq!(queue_cap(&view, S, 20.0, tau, 0.0, 0, &ctx), None);
    // Nothing without a flag.
    let (_, view) = fx.view(S, 20.0, &[at(2, 2.0, -3.0, 12.0)]);
    assert_eq!(queue_cap(&view, S, 20.0, tau, 0.0, 0, &fx.ctx(&[])), None);
}

/// A3.4: the car coming back gives way to a line-side car overlapping or just behind.
#[test]
fn a3_4_the_returning_car_gives_way() {
    let fx = fx();
    let flags = [false, false];
    let ctx = fx.ctx(&flags);
    let hl_sum = fx.half_length + CAR_HL;
    let keep = fx.half_width + CAR_HW + eye::GIVE_MARGIN_M;
    let at = |ds: f64, t: f64| Other {
        id: 1,
        ds,
        t,
        s_dot: 8.0,
        t_dot: 0.0,
    };
    // The ego at t 0 wants to come back to the line on its left (+): aim 3.0.
    let (t, aim) = (0.0_f64, 3.0_f64);
    let give = |others: &[Other]| {
        let (_, view) = fx.view(S, 10.0, others);
        eye::give_way_aim(aim, t, S, &ctx, &view)
    };
    // No such car: the A2.4 aim.
    assert_eq!(give(&[]), aim);
    // A car on the line side (t 4.5), overlapping (ds -1): the aim stops `keep` short of it.
    let c = give(&[at(-1.0, 4.5)]);
    assert!((c - (4.5 - keep)).abs() < 1e-9 && c < aim, "{c}");
    // Already nearer than `keep`: the car holds its lane (aim = t).
    assert_eq!(give(&[at(-1.0, 2.0)]), t);
    // Within D_GIVE behind: still counts. Beyond it: ignored.
    let near = -(hl_sum + eye::D_GIVE_M - 0.5);
    assert!(give(&[at(near, 4.0)]) < aim);
    let far = -(hl_sum + eye::D_GIVE_M + 0.5);
    assert_eq!(give(&[at(far, 4.0)]), aim);
    // A car ahead of the overlap is not given way to; a far-side car is ignored.
    assert_eq!(give(&[at(hl_sum + 1.0, 4.0)]), aim);
    assert_eq!(give(&[at(-1.0, -5.0)]), aim);
    // A flagged car is not traffic; a car off the track is not either.
    let (_, view) = fx.view(S, 10.0, &[stopped(1, -1.0, 3.5)]);
    assert_eq!(
        eye::give_way_aim(aim, t, S, &fx.ctx(&[false, true]), &view),
        aim
    );
    assert_eq!(give(&[at(-1.0, 14.0)]), aim);
    // To the right (-): symmetric.
    let (_, view) = fx.view(S, 10.0, &[at(-1.0, -4.5)]);
    let c = eye::give_way_aim(-3.0, 0.0, S, &ctx, &view);
    assert!((c - (-4.5 + keep)).abs() < 1e-9 && c > -3.0, "{c}");
}

/// A3.6: above its flagged cap the throttle is 0; more than 0.3 m/s above it the brake is at
/// least `min(0.5, 0.3 (over - 0.3))`; at the cap nothing changes.
#[test]
fn a3_6_flagged_caps_at_the_pedals() {
    // At or below the cap: untouched.
    assert_eq!(pedal_cut(10.0, 10.0, 0.6, 0.0), (0.6, 0.0));
    assert_eq!(pedal_cut(9.0, 10.0, 0.6, 0.1), (0.6, 0.1));
    // Slightly above (within 0.3): lift only.
    assert_eq!(pedal_cut(10.2, 10.0, 0.6, 0.0), (0.0, 0.0));
    // Run 3 car 6: 15.6 m/s against a 14.4 cap, throttle 0.6.
    let (th, br) = pedal_cut(15.6, 14.4, 0.6, 0.0);
    assert_eq!(th, 0.0);
    assert!((br - 0.3 * (1.2 - 0.3)).abs() < 1e-12, "{br}");
    // The brake law is capped at 0.5, and never lowers an existing brake.
    assert_eq!(pedal_cut(30.0, 10.0, 0.0, 0.0).1, 0.5);
    assert_eq!(pedal_cut(15.6, 14.4, 0.0, 0.9).1, 0.9);
}

/// A2.4: the way back after a pass by eye asks for at most `PSI_BACK_RAD` of heading, and the aim
/// clamp uses the yawed footprint.
#[test]
fn the_way_back_is_bounded_in_heading_and_the_aim_uses_the_yawed_footprint() {
    // Kinematic car on a straight at 10 m/s, 9 m from the line (the aim walks toward it).
    let (mut t, mut psi, v, dt) = (0.0_f64, 0.0_f64, 10.0_f64, 0.002_f64);
    let line = 9.0;
    let mut psi_max = 0.0_f64;
    for _ in 0..(10.0 / dt) as usize {
        let a = eye::look_ahead_m(v);
        let aim = eye::back_aim(t, line, a);
        assert!((aim - t).abs() <= a * eye::PSI_BACK_RAD.dtan() + 1e-12);
        let kappa = EyeSteer::curvature(aim, 0.0, t, v, psi);
        psi += v * kappa * dt;
        t += v * psi.dsin() * dt;
        psi_max = psi_max.max(psi.abs());
    }
    assert!(psi_max <= 0.2, "the way back reached {psi_max} rad");
    assert!((t - line).abs() < 0.5, "it gets there: t {t}");
    // The aim clamp shrinks with yaw by the projected half width.
    let fx = fx();
    let ctx = fx.ctx(&[]);
    let (lo0, hi0) = eye::body_bounds_yawed(&ctx, S, 0.0);
    let (lo_b, hi_b) = eye::body_bounds(&ctx, S);
    assert_eq!((lo0, hi0), (lo_b, hi_b), "no yaw: the unyawed bound");
    let psi = 0.78_f64;
    let (lo, hi) = eye::body_bounds_yawed(&ctx, S, psi);
    let grow = fx.half_length * psi.dsin() + fx.half_width * psi.dcos() - fx.half_width;
    assert!(grow > 1.0, "the projected half width grows by {grow}");
    assert!((hi0 - hi - grow).abs() < 1e-9 && (lo - lo0 - grow).abs() < 1e-9);
}

/// A flagged hazard standing `ds` ahead of [`S`]; the ego at `ego_t`.
struct EyeFx<'a> {
    fx: &'a Fx,
    flags: [bool; 2],
}

fn witness_eye_steer() -> eye::EyeSteer {
    eye::EyeSteer::new(
        &VehicleParams::from_json_str(include_str!(
            "../../../../../assets/vehicles/gt_proto_a.spec.json"
        ))
        .expect("GT probe params"),
    )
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
        pass.step(
            &view,
            &ego,
            &ego,
            &pc,
            &ctx,
            &witness_eye_steer(),
            true,
            true,
        )
    }
}

/// Racecraft v2: a standing car that is already more behind than ahead does not hold the ego, also
/// when it stands too close to count as beside (two cars that touched blocked the hairpin for good).
/// One ahead does while the bodies would touch, and without the switch nothing changes.
#[test]
fn a_standing_car_behind_the_middle_does_not_hold_the_ego() {
    let fx = fx();
    let e = EyeFx::new(&fx);
    let close = fx.half_width + CAR_HW + 0.1;
    let cap_at = |on: bool, ds: f64, t: f64| {
        let mut p = EyePass::default();
        p.set_pull_away(on);
        p.reset();
        p.latch_for_test(1, close + 0.5);
        e.step(&mut p, 0.0, t, ds, 0.0, &[]).unwrap().cap
    };
    let cap = |on, ds| cap_at(on, ds, close);
    assert_eq!(cap(false, -4.0), Some(0.0));
    assert_eq!(cap(true, -4.0), Some(V_EYE));
    // Ahead: past it at a crawl when the bodies clear, otherwise not at all.
    assert_eq!(cap(false, 4.0), Some(0.0));
    assert_eq!(cap(true, 4.0), Some(eye::CRAWL_MPS));
    assert_eq!(cap_at(true, 5.0, close - 0.5), Some(0.0));
}

/// Racecraft v2: the ego stopped at an angle beside a broadside car, its nose toward the free side
/// (G5/9317: the whole field stood behind it for good). It drives on and touches nobody; with the
/// way really blocked, or without the switch, it stays.
#[test]
fn a_car_at_an_angle_beside_a_standing_one_drives_on_when_its_way_is_free() {
    let fx = fx();
    let e = EyeFx::new(&fx);
    let steer = witness_eye_steer();
    // `blocked`: a second car stands across the way out. How far the ego gets in 10 s, and the
    // least room sideways to the end of the car while it goes by.
    let drive = |on: bool, blocked: bool| {
        let mut p = EyePass::default();
        p.set_pull_away(on);
        p.reset();
        let (mut ds, mut t, mut psi, dt) = (4.5, 2.2, -0.65_f64, 1.0 / 60.0);
        let haz_t = 6.8;
        p.latch_for_test(1, haz_t - CAR_HL - fx.half_width - EYE_MARGIN_M);
        let mut least = f64::INFINITY;
        for _ in 0..600 {
            let mut others = vec![stopped(1, ds, haz_t)];
            if blocked {
                others.push(stopped(2, ds, haz_t - 7.0));
            }
            let (mut ego, view) = fx.view_yawed(S, 0.0, &others, 1.57);
            ego.t = t;
            ego.heading_error = psi - fx.trajectory.heading_offset_at(S);
            let planned = |s: f64| fx.trajectory.t_at(s);
            let trans = |d: f64| offset_transition_length(d, 0.0, rt(), &fx.envelope);
            let pc = path_ctx(&fx, &ego, &planned, &planned, &trans);
            let ctx = fx.ctx(&e.flags);
            let cmd = (p.step(&view, &ego, &ego, &pc, &ctx, &steer, true, true)).unwrap();
            let v = cmd.cap.unwrap().min(1.35);
            psi += v * steer.path_curvature(cmd.aim_t, t, psi) * dt;
            t += v * psi.dsin() * dt;
            ds -= v * psi.dcos() * dt;
            let (hl, hw) = projected_half_extents(fx.half_length, fx.half_width, psi);
            if ds.abs() < hl + CAR_HW {
                least = least.min(haz_t - CAR_HL - t - hw);
            }
        }
        (4.5 - ds, least)
    };
    let (gone, least) = drive(true, false);
    assert!(gone > 8.0 && least > 0.0, "{gone} {least}");
    assert!(drive(true, true).0 < 1.0);
    assert!(drive(false, false).0 < 1.0);
}

/// Racecraft v2: the pass goes from car to car, always the nearest one ahead. Not across a car the ego
/// is still beside, and not to and fro between two that stand level.
#[test]
fn the_pass_by_eye_moves_on_to_the_next_standing_car() {
    let fx = fx();
    let flags = [false, true, true];
    // Held on car 1; car 2 is the other one. Which car the pass is on after the tick.
    let id = |ego_t: f64, one: (f64, f64), two: (f64, f64)| {
        let mut p = EyePass::default();
        p.set_pull_away(true);
        p.reset();
        p.latch_for_test(1, ego_t);
        let all = [stopped(1, one.0, one.1), stopped(2, two.0, two.1)];
        let (mut ego, view) = fx.view(S, 0.0, &all);
        ego.t = ego_t;
        let planned = |s: f64| fx.trajectory.t_at(s);
        let trans = |d: f64| offset_transition_length(d, 0.0, rt(), &fx.envelope);
        let mut pc = path_ctx(&fx, &ego, &planned, &planned, &trans);
        pc.ego_t = ego_t;
        let steer = witness_eye_steer();
        let cmd = p.step(&view, &ego, &ego, &pc, &fx.ctx(&flags), &steer, true, true);
        cmd.unwrap().id
    };
    // Beside car 1 with its middle just behind; car 2 ahead is passed on the free right side.
    assert_eq!(id(2.1, (-0.1, 5.0), (15.0, 0.6)), Some(2));
    // Its only free side is across car 1: stay with that one.
    assert_eq!(id(7.4, (-0.1, 5.2), (15.0, 5.5)), Some(1));
    // Two that stand level: no change for the noise in the distance; a nearer one is taken.
    assert_eq!(id(2.1, (10.1, 2.0), (10.0, 2.5)), Some(1));
    assert_eq!(id(2.1, (15.0, 2.0), (10.0, 2.5)), Some(2));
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
    assert_eq!(
        unf.step(
            &view,
            &ego,
            &ego,
            &pc,
            &fx.ctx(&[false, false]),
            &witness_eye_steer(),
            true,
            true
        ),
        None
    );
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
        .step(
            &mut EyePass::default(),
            5.0,
            haz_t,
            ds_for_gap(g),
            haz_t,
            &[],
        )
        .unwrap();
    let expect = (2.0 * A_STAND * (g - 1.0)).sqrt().min(V_EYE);
    let nb = not_beside.cap.expect("latched: capped");
    assert!((nb - expect).abs() < 1e-9, "{nb} vs {expect}");
    let near = e
        .step(
            &mut EyePass::default(),
            5.0,
            haz_t,
            ds_for_gap(4.0),
            haz_t,
            &[],
        )
        .unwrap();
    assert!((near.cap.unwrap() - (2.0 * A_STAND * 3.0_f64).sqrt()).abs() < 1e-9);
    // Beside: V_EYE.
    let beside_t = haz_t - (fx.half_width + CAR_HW + EYE_BESIDE_M);
    let mut b = EyePass::default();
    b.latch_for_test(1, haz_t - away);
    let cmd = e
        .step(&mut b, 5.0, beside_t, ds_for_gap(4.0), haz_t, &[])
        .unwrap();
    assert_eq!(cmd.cap, Some(V_EYE), "beside: the speed is V_EYE");
    // Release past the car, then the way back to the line.
    let mut q = EyePass::default();
    e.step(&mut q, 5.0, haz_t, ds, haz_t, &[]).expect("latched");
    let past = -(hl_sum + EYE_CLEAR_M + 0.1);
    let back = e
        .step(&mut q, 5.0, haz_t - away, past, haz_t, &[])
        .expect("way back");
    assert_eq!(back.id, None);
    assert_eq!(back.cap, Some(V_EYE));
    // A4.2: the way back crawls at V_EYE for BACK_CRAWL_TICKS ticks, then sets no cap of its
    // own; the aim stays the way-back aim.
    for k in 2..=eye::BACK_CRAWL_TICKS {
        let c = e
            .step(&mut q, 5.0, haz_t - away, past, haz_t, &[])
            .expect("still on the way back");
        assert_eq!(c.cap, Some(V_EYE), "back tick {k}");
    }
    let late = e
        .step(&mut q, 5.0, haz_t - away, past, haz_t, &[])
        .expect("still on the way back");
    assert_eq!(late.id, None);
    assert_eq!(late.cap, None, "after 10 s on the way back: no eye cap");
    assert!(
        (late.aim_t - back.aim_t).abs() < 1e-9,
        "the aim is unchanged"
    );
    // A new latch on the same pass starts a new count.
    let relatch = e
        .step(&mut q, 5.0, haz_t, ds, haz_t, &[])
        .expect("latched again");
    assert!(relatch.id.is_some());
    let again = e.step(&mut q, 5.0, haz_t - away, past, haz_t, &[]).unwrap();
    assert_eq!((again.id, again.cap), (None, Some(V_EYE)));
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
    assert!(
        (free - (haz_t - away)).abs() < 1e-9,
        "right side (the roomier)"
    );
    let standing = side_of(&[stopped(2, -15.0, haz_t - away)]).unwrap();
    assert!(
        (standing - free).abs() < 1e-9,
        "a standing car behind does not block"
    );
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
        assert!(
            o >= last - 1e-12,
            "the offset only moves park-ward: {last} -> {o} at {s}"
        );
        last = o;
        let to_go = fx.track.signed_delta_s(s, stop.s_stop());
        let n = (to_go / 5.0).ceil() as usize;
        for k in 0..=n {
            let s_k = fx.track.wrap_s(s + (k as f64 * 5.0).min(to_go));
            let (_, l) = fx.corridor.limit_bounds(s_k);
            let t_car = fx.trajectory.t_at(s_k) + o;
            assert!(
                t_car <= l - hw - PARK_MARGIN_M + 1e-9,
                "s {s} station {s_k}: {t_car} vs {l}"
            );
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
    assert!(
        cmd.cap <= v + 1e-9,
        "the cap never exceeds the speed: {}",
        cmd.cap
    );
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
    assert!(
        (aim - (t_park_l - 0.1 - (hw + CAR_HW + PARK_MARGIN_M))).abs() < 1e-9,
        "{aim}"
    );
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
    assert!(
        checked,
        "no configuration where the unflagged avoidance picks a target"
    );
}

#[test]
fn a_real_blocked_pit_approach_keeps_an_emergency_avoidance_target_or_braking() {
    let f = fx();
    let model = DriverModel::balanced();
    let law = GapLaw { h: 0.65 };
    let ia = Interaction::none(8.0, 0.4);
    let mut witness = false;
    for v in [8.0, 12.0, 16.0, 20.0, 25.0] {
        for ds in [15.0, 25.0, 40.0, 55.0, 75.0, 100.0, 120.0] {
            let (ego, view) = f.view(S, v, &[stopped(1, ds, f.line(ds))]);
            for flagged in [false, true] {
                let flags = [false, flagged];
                let compare = |pit_queue| {
                    let mut ctx = f.ctx(&flags);
                    ctx.pit_queue = pit_queue;
                    let mut d = Decision::new();
                    for _ in 0..3 {
                        d.update(&model, &ego, &view, &ia, &law, &ctx);
                    }
                    d.update(&model, &ego, &view, &ia, &law, &ctx)
                };
                let normal = compare(false);
                if normal.mode == DriverMode::Avoiding {
                    let pit = compare(true);
                    assert_eq!(pit.mode, DriverMode::Avoiding);
                    assert_eq!(
                        pit.avoidance, normal.avoidance,
                        "v={v} ds={ds} flag={flagged}"
                    );
                    witness |= pit.avoidance.and_then(|a| a.lateral_target).is_some();
                }
            }
        }
    }
    assert!(
        witness,
        "exercise a real, reachable escape around a stopped car"
    );
}

#[test]
fn a_watch_outside_the_separate_pit_strip_along_with_current_spin_and_existing_escape_is_preserved()
{
    use crate::decision::AvoidLatch;

    let f = fx();
    let law = GapLaw { h: 0.65 };
    let model = DriverModel::balanced();
    let ia = Interaction::none(8.0, 0.4);
    let (pos, v, ds) = (0.0, 30.0, 120.0);
    let (ego, _) = f.view(pos, v, &[]);
    let ss = f.track.wrap_s(pos + ds);
    let h = f.trajectory.heading_offset_at(ss);

    let run = |pit_queue, yaw_from_line, existing| {
        let speed = v + 10.0;
        let car = NeighbourTruth {
            withdrawn: false,
            s: ss,
            t: f.trajectory.t_at(ss),
            speed,
            id: 1,
            s_dot: speed,
            t_dot: speed * h.dtan(),
            yaw_rel: h + yaw_from_line,
            half_length: CAR_HL,
            half_width: CAR_HW,
        };
        let mut buf = SnapshotBuffer::new(0);
        buf.push(1, 0, 2, &[car]);
        let view = TrafficNoise::new([0.0; 5]).perceive(
            &buf.snapshot(1),
            pos,
            &f.track,
            &mut Rng::from_seed(1),
        );
        let mut ctx = f.ctx(&[]);
        ctx.pit_queue = pit_queue;
        let mut d = Decision::new();
        d.mode = DriverMode::Avoiding;
        d.ticks_in_mode = 4; // still inside the minimum dwell after the earlier warning
        d.latch = Some(AvoidLatch {
            id: 1,
            lateral_target: existing,
        });
        d.update(&model, &ego, &view, &ia, &law, &ctx)
    };
    let target = |i: crate::decision::DriverIntent| i.avoidance.and_then(|a| a.lateral_target);
    let old = target(run(false, 0.0, None)).expect("old decision would commit a new detour");
    let fresh = run(true, 0.0, None);
    assert_eq!(
        fresh.mode,
        DriverMode::Avoiding,
        "keep the independent braking watch"
    );
    assert_eq!(
        target(fresh),
        Some(old),
        "ordinary movements away from the separated entry are preserved"
    );
    assert!(
        target(run(true, 0.58, None)).is_some(),
        "a current spin still warrants escape"
    );
    assert_eq!(
        target(run(true, 0.0, Some(old))),
        Some(old),
        "do not cancel an active escape"
    );
}

#[test]
fn a_new_target_must_abandon_the_whole_separated_pit_entry_not_just_adjust_the_line() {
    use crate::decision::detour_misses_pit_entry;
    let mut f = fx();
    let pit = sim_track::pit::PitLaneDef::from_json_str(include_str!(
        "../../../../../assets/tracks/aoyama_ring.pit.json"
    ))
    .unwrap();
    let len = f.track.length();
    let formula = VehicleParams::from_json_str(include_str!(
        "../../../../../assets/vehicles/formula_x.spec.json"
    ))
    .unwrap();
    f.track.attach_pit_lane(pit);
    f.envelope = PerformanceEnvelope::from_params(&formula);
    f.half_length = 0.5 * formula.dimensions.length;
    f.half_width = 0.5 * formula.dimensions.width;
    f.trajectory = Trajectory::derived(
        &f.trajectory,
        &f.track,
        sim_line::TrajectoryKind::PitIn,
        |s, t| t + pit.lane_weight(s, len) * (pit.lane_t - t),
    );
    let ctx = f.ctx(&[]);
    let footprint = |s, v, rt, offset| detour_misses_pit_entry(&ctx, s, v, rt, offset);
    let witness = footprint(3648.164, 34.648, 0.28, -8.065);
    assert!(witness, "early offset ends off the separate entry road");
    assert!(
        !footprint(3648.164, 34.648, 0.28, -0.97),
        "a small inner adjustment stays legal"
    );
    assert!(
        !footprint(3541.215, 32.404, 0.28, 0.56),
        "upstream GT3 intercept is not a missed pit strip"
    );
    assert!(
        !footprint(3148.164, 34.648, 0.28, -8.065),
        "same large offset far from ingress"
    );
    assert!(
        !footprint(3820.0, 34.648, 0.28, -8.065),
        "no extrapolation after the entrance"
    );
}
