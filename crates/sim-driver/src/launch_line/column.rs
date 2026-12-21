//! Extend a *held* Aoyama start lane before its own blend would remove
//! the space needed to challenge. No waiver of the normal merge, following,
//! braking or yield rules; no transfer to a permanent overtaking offset.
use super::{
    covers_return, offset_transition_length, projected_half_extents, DriverObservation, LaneMerge,
    LanePath, LateralPath, PerceivedCar, PerceivedSelf, PerformanceEnvelope, TrafficView,
    A_LONG_BOUND_MPS2, IN_PATH_MARGIN_M, Q_OVERLAP_M, SIDE_CLEARANCE_M, SLOT_S, START_T_LAG_S,
    TRACKING_RESERVE_M, YAW_LIMIT_RAD,
};
use crate::interaction::SIDE_LOOK_CLOSING_MPS;
use crate::lateral::{LANE_DS_M, LANE_WINDOW_M};
use sim_math::DetMath;

// Constant-velocity traffic is not a licence to extrapolate a lateral
// manoeuvre indefinitely. Reconsider the actual return on every fresh view.
const MAX_LOOK_S: f64 = 2.5;
const MAX_DRIFT_M: f64 = 1.0;
const SAMPLE_M: f64 = 3.0;

fn body(c: &PerceivedCar) -> (f64, f64) {
    projected_half_extents(c.half_length, c.half_width, c.yaw_rel)
}

fn lateral_at(c: &PerceivedCar, t: f64) -> f64 {
    c.t + (c.t_dot * t).clamp(-MAX_DRIFT_M, MAX_DRIFT_M)
}

fn ego_body(obs: &DriverObservation<'_>, own: &PerceivedSelf) -> (f64, f64, f64) {
    let yaw = own.heading_error + obs.trajectory.heading_offset_at(obs.track.wrap_s(own.s));
    let (length, width) = projected_half_extents(obs.ego_half_length, obs.ego_half_width, yaw);
    (length, width, yaw)
}

#[derive(Clone, Copy)]
enum Sweep {
    // The extension starts ahead of the estimated present. Keep the
    // tracking error as a margin on either side.
    Extend(f64),
    // The existing grid merge converges to the solo reference. Account
    // for the current tracking error as it is closed.
    Return(f64),
}

/// Compare bodies at the same instants, including closing traffic behind.
/// A lateral opening at t=0 does not guarantee a free re-entry.
fn sweep_clear(
    car: &PerceivedCar,
    ego: (f64, f64),
    speed: f64,
    horizon: f64,
    phase: Sweep,
    path_t: impl Fn(f64) -> f64,
) -> bool {
    let (length, width) = body(car);
    let dv = car.s_dot - speed;
    let pad = ego.0 + length + speed * START_T_LAG_S;
    let end = car.ds + dv * horizon;
    if car.ds.min(end) > pad || car.ds.max(end) < -pad {
        return true;
    }
    let (steps, extra) = match phase {
        Sweep::Extend(error) => (15, error),
        Sweep::Return(_) => (20, 0.0),
    };
    (0..=steps).all(|i| {
        let dt = horizon * (i as f64 / steps as f64);
        if (car.ds + dv * dt).abs() > pad {
            return true;
        }
        let correction = match phase {
            Sweep::Extend(_) => 0.0,
            Sweep::Return(err) => err * (1.0 - dt / horizon),
        };
        let y = path_t(speed * dt) + correction;
        (y - lateral_at(car, dt)).abs() >= ego.1 + width + SIDE_CLEARANCE_M + extra
    })
}

/// Reject a guide that adds no usable space, would cut across the rival,
/// runs beyond the white lines, or needs more lateral grip than available.
/// A blocked return must also leave a legal guide through the first bend.
fn feasible(
    obs: &DriverObservation<'_>,
    envelope: &PerformanceEnvelope,
    own: &PerceivedSelf,
    lane: &LanePath,
    alt: &LateralPath,
    length: f64,
    end: f64,
) -> bool {
    let track = obs.track;
    let s = track.wrap_s(own.s);
    let x = lane.x(track, s);
    let signed = lane.lane_t(x) - obs.trajectory.t_at(s);
    let error = (lane.lane_t(x) - own.t).abs();
    let mut benefit = 0.0_f64;
    let last = end + 3.0 * length;
    for i in 0..=(last / SAMPLE_M).ceil() as usize {
        let ds = (i as f64 * SAMPLE_M).min(last);
        let at = track.wrap_s(s + ds);
        let y = obs.trajectory.t_at(at) + alt.dt(track, at);
        let heading = obs.trajectory.heading_offset_at(at) + alt.dt1(track, at).datan();
        let extra = obs.ego_half_length * heading.dsin().abs() + error;
        let (right, left) = obs.corridor.white_bounds(at);
        if y < right + extra || y > left - extra {
            return false;
        }
        if ds <= end {
            let v = (own.speed * own.speed + 2.0 * A_LONG_BOUND_MPS2 * ds)
                .sqrt()
                .min(obs.speed_profile.v_at(at));
            let lat = v * v * alt.kappa_path(track, obs.trajectory, at).abs();
            if lat > 0.95 * envelope.max_lat_accel(v, 0.0, 1.0, 1.0) {
                return false;
            }
        }
        if ds < length {
            let gain = (y - lane.lane_t(x + ds)) * signed.signum();
            if gain < -0.05 {
                return false;
            }
            benefit = benefit.max(gain);
        }
    }
    benefit >= SIDE_CLEARANCE_M
}

/// Only modify a route while its existing side space can still be held.
/// Use delayed observations for both vehicles. Neither position in the
/// field nor a rival's private route or future speed is available here.
pub(crate) fn extend(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    own: &PerceivedSelf,
    lane: LanePath,
    envelope: &PerformanceEnvelope,
    reaction: f64,
    note: impl Fn(&str, u32, f64, f64, f64),
) -> Option<LanePath> {
    if lane.merge.is_some() || lane.extended || !own.within_limits {
        note("lane_not_held", 0, f64::from(u8::from(lane.merge.is_some())),
             f64::from(u8::from(lane.extended)), f64::from(u8::from(own.within_limits)));
        return None;
    }
    let track = obs.track;
    let s = track.wrap_s(own.s);
    let x = lane.x(track, s);
    let line = |ds: f64| obs.trajectory.t_at(track.wrap_s(s + ds));
    let anchor = lane.lane_t(x);
    let error = (anchor - own.t).abs();
    let q = anchor - line(0.0);
    let side = q.signum();
    let (el, ew, yaw) = ego_body(obs, own);
    if error > 0.45 || yaw.abs() > YAW_LIMIT_RAD || q.abs() < 2.0 * ew + SIDE_CLEARANCE_M {
        note("anchor_geometry", 0, error, yaw, q.abs() - 2.0 * ew - SIDE_CLEARANCE_M);
        return None;
    }
    let v = own.speed;
    let length = offset_transition_length(q.abs(), v, reaction, envelope);
    let age = view.snapshot().age_ticks()? as f64 * crate::SIM_DT;
    let horizon = (length / v).min(MAX_LOOK_S);
    let lead = view
        .relative_cars(track)
        .filter(|c| {
            let (cl, cw) = body(c);
            let closing = v - c.s_dot;
            if c.ds > 0.0 && c.ds < 60.0 {
                note("observed_forward", c.id + 1, c.ds, c.t - own.t, closing);
            }
            c.ds > el + cl + closing * age
                && closing > SIDE_LOOK_CLOSING_MPS
                && c.s_dot > 0.0
                && c.yaw_rel.abs() < YAW_LIMIT_RAD
                && c.ds - el - cl + Q_OVERLAP_M <= horizon * closing
                && (c.t - line(c.ds)).abs() < ew + cw + IN_PATH_MARGIN_M
                && (own.t - c.t) * side > ew + cw + SIDE_CLEARANCE_M + error
        })
        .min_by(|a, b| a.ds.total_cmp(&b.ds))
        .or_else(|| { note("no_feasible_lead", 0, horizon, q, own.t); None })?;
    note("eligible_lead", lead.id + 1, lead.ds, lead.t - own.t, v - lead.s_dot);

    // A single rival with a free return is normally passable on the
    // original guide. Another car must actually occupy the predicted
    // re-entry window, not merely be somewhere ahead.
    let covered = view.relative_cars(track).any(|next| {
        covers_return(&lead, &next, el, v, horizon)
            && (next.t - line(next.ds)).abs() < ew + body(&next).1 + IN_PATH_MARGIN_M
    });
    let drift = (lead.t_dot * side * horizon).clamp(0.0, MAX_DRIFT_M);
    let reserve = ew + body(&lead).1 + SIDE_CLEARANCE_M + TRACKING_RESERVE_M + error + drift;
    let needed = (side * (lead.t - line(lead.ds))).max(0.0) + reserve;
    if !covered || q.abs() > needed {
        note(if !covered { "reentry_clear" } else { "space_already_held" }, lead.id + 1, q.abs(), needed, horizon);
        return None;
    }

    // Don't steer into another car even if it is not our primary lead.
    if view.relative_cars(track).any(|car| {
        let (cl, cw) = body(&car);
        car.ds > 0.0
            && car.ds - el - cl < v * SLOT_S + (v - car.s_dot).max(0.0) * horizon
            && (car.t - anchor)
                .abs()
                .min((lateral_at(&car, 1.0) - anchor).abs())
                < ew + cw + SIDE_CLEARANCE_M + error
    }) {
        note("occupied_held_lane", lead.id + 1, anchor, needed, horizon);
        return None;
    }

    // Predict where the car already is. Holding the observed coordinate
    // would turn it back towards a slot it has already left.
    let first = x + v * age;
    let now = own.t + v * age * yaw.dsin();
    let hold = side * (now * side).min(anchor * side);
    let mut straight = 0.0;
    while straight < LANE_WINDOW_M - x
        && track.frame_at(track.wrap_s(s + straight)).curvature.abs()
            < crate::engagement::TURN_IN_KAPPA_ENG
    {
        straight += LANE_DS_M;
    }
    let end = straight - length;
    if end < 2.0 * length + v * age + 2.0 * LANE_DS_M || x + end + 3.0 * length >= LANE_WINDOW_M {
        note("corner_return_too_short", lead.id + 1, end, length, x);
        return None;
    }
    let mut alt = lane;
    alt.extend_column(first, length, hold, x + end, track, obs.corridor);
    let path = LateralPath::Lane(alt);
    if !feasible(obs, envelope, own, &lane, &path, length, end) {
        note("guide_infeasible", lead.id + 1, length, end, x);
        return None;
    }
    let safe = view.relative_cars(track)
        .all(|car| {
            sweep_clear(&car, (el, ew), v, horizon, Sweep::Extend(error), |ds| {
                line(ds) + path.dt(track, track.wrap_s(s + ds))
            })
        })
        ;
    note(if safe { "committed" } else { "sweep_blocked" }, lead.id + 1, length, end, x);
    safe.then_some(alt)
}

/// Experiment-only path comparison on the actual delayed/noisy driver view.
/// No result enters planning. A geometric completion beyond the traffic
/// prediction horizon is not a valid guarantee of a later merge slot.
pub(crate) fn shadow_return(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    own: &PerceivedSelf,
    lane: LanePath,
    envelope: &PerformanceEnvelope,
    reaction: f64,
    (a_brake, tau): (f64, f64),
    wanted: bool,
    clear_now: bool,
) {
    let Some(age_ticks) = view.snapshot().age_ticks() else { return };
    let track = obs.track;
    let s = track.wrap_s(own.s);
    let x = lane.x(track, s);
    let speed = own.speed;
    let age = age_ticks as f64 * crate::SIM_DT;
    let hold_time = reaction.max(age) + 0.4;
    let (el, ew, _) = ego_body(obs, own);
    let error = own.t - lane.lane_t(x);
    let half_width_extra = (ew - obs.ego_half_width).max(0.0);
    let make = |delay: f64| {
        let mut next = lane;
        let at = x + speed * delay;
        let length = offset_transition_length(lane.g(at).0.abs(), speed, reaction, envelope).max(1.0);
        next.merge = Some(LaneMerge { x_m: at, l_m: length, target: 0.0 });
        (LateralPath::Lane(next), speed * delay + length)
    };
    let (merge, merge_distance) = make(0.0);
    let (defer, defer_distance) = make(hold_time);
    let held = LateralPath::Lane(lane);
    for (name, path, distance) in [
        ("now", merge, merge_distance),
        ("held", held, speed * MAX_LOOK_S),
        ("defer", defer, defer_distance),
    ] {
        let mut paint = f64::INFINITY;
        let mut lat_ratio = 0.0_f64;
        let mut gap_speed = f64::INFINITY;
        let mut gap_short = f64::INFINITY;
        let mut first_slow = None;
        let mut body_touch = None;
        let mut protected_touch = None;
        let width_at = |ds: f64| {
            let at = track.wrap_s(s + ds);
            obs.trajectory.t_at(at) + path.dt(track, at) + error
        };
        // Screen the whole geometric return, but don't claim the same
        // prediction horizon for other cars. Keep the shadow at current speed.
        let samples = (distance / SAMPLE_M).ceil() as usize;
        for k in 0..=samples {
            let ds = distance * (k as f64 / samples as f64);
            let at = track.wrap_s(s + ds);
            let y = width_at(ds);
            for bumper in [-el, 0.0, el] {
                let (lo, hi) = obs.corridor.white_bounds(track.wrap_s(at + bumper));
                paint = paint.min((y - lo).min(hi - y) - half_width_extra);
            }
            let curvature = path.kappa_path(track, obs.trajectory, at).abs();
            let lat = speed * speed * curvature;
            let grip = envelope.max_lat_accel(speed, 0.0, 1.0, 1.0).max(0.1);
            lat_ratio = lat_ratio.max(lat / grip);
        }
        let paint_short_s = (hold_time * speed).min(distance);
        let short_offset = path.dt(track, track.wrap_s(s + paint_short_s)).abs();
        let long_offset = path.dt(track, track.wrap_s(s + MAX_LOOK_S * speed)).abs();
        let times = (0..=25).map(|k| MAX_LOOK_S * (k as f64 / 25.0))
            .chain(std::iter::once(hold_time));
        for time in times {
            let ds = time * speed;
            let y = width_at(ds);
            for car in view.relative_cars(track) {
                let (cl, cw) = body(&car);
                let t = lateral_at(&car, time);
                let side = (y - t).abs();
                let rel = car.ds + (car.s_dot - speed) * time;
                let bumper = rel - el - cl;
                let long_uncertainty = 2.0 * time * time;
                if rel.abs() <= el + cl && side <= ew + cw && body_touch.is_none() {
                    body_touch = Some((car.id + 1, time));
                }
                if rel.abs() - long_uncertainty <= el + cl && side <= ew + cw + SIDE_CLEARANCE_M
                    && protected_touch.is_none()
                {
                    protected_touch = Some((car.id + 1, time));
                }
                if rel > 0.0 && side <= ew + cw + IN_PATH_MARGIN_M {
                    let safe = crate::interaction::safe_speed(car.s_dot, bumper, speed, a_brake, tau);
                    gap_speed = gap_speed.min(safe);
                    if time <= hold_time { gap_short = gap_short.min(safe); }
                    if safe < speed && first_slow.map_or(true, |(_, first)| time < first) {
                        first_slow = Some((car.id + 1, time));
                    }
                }
            }
        }
        eprintln!("merge raw={} ego={} s={s:.4} v={speed:.4} stage=shadow route={name} wanted={wanted} clear_now={clear_now} geom_metres={distance:.3} short={hold_time:.4} long={MAX_LOOK_S:.3} geom_paint={paint:.4} lat_usage={lat_ratio:.4} short_width={short_offset:.4} long_width={long_offset:.4} short_pace={gap_short:.4} long_pace={gap_speed:.4} slow={first_slow:?} body={body_touch:?} reserve={protected_touch:?}",
            obs.sim_tick, obs.ego_id + 1);
    }
}

/// Produce connected alternatives from the sensed geometry only. This is
/// a read-only experiment: not a steering command or a return authorization.
pub(crate) fn shadow_connected(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    own: &PerceivedSelf,
    lane: LanePath,
    envelope: &PerformanceEnvelope,
    reaction: f64,
    braking_skill: f64,
) {
    let Some(age) = view.snapshot().age_ticks().map(|n| n as f64 * crate::SIM_DT) else {
        return;
    };
    let v = own.speed;
    if v < 10.0 || !own.within_limits { return; }
    let track = obs.track;
    let s = track.wrap_s(own.s);
    let x = lane.x(track, s);
    let (el, ew, _) = ego_body(obs, own);
    let error = own.t - lane.lane_t(x);
    let obs_at = |time: f64| track.wrap_s(s + v * time);
    let parent = LateralPath::Lane(lane);
    static WIDTH: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *WIDTH.get_or_init(|| std::env::var("GT3_WIDTH_EYE").as_deref() == Ok("1"))
        && (obs.ego_id == 22 && (252.0..262.0).contains(&s)
            || obs.ego_id == 20 && (246.0..249.0).contains(&s))
    {
        shadow_outward_width(obs, view, own, parent, envelope, (age, reaction), braking_skill);
    }
    let target_time = 0.75 * MAX_LOOK_S;
    let nominal = obs.trajectory.t_at(obs_at(target_time)) + parent.dt(track, obs_at(target_time));
    let rival = view.relative_cars(track).filter(|c| {
        let (l, _) = body(c);
        let ds = c.ds + (c.s_dot - v) * target_time;
        c.ds > 0.0 && ds >= -el - l && ds < el + l + 1.05 * v
            && (lateral_at(c, target_time) - nominal).abs() < 2.0 * ew + c.half_width
    }).min_by(|a, b| {
        (a.ds + (a.s_dot - v) * target_time).abs().total_cmp(
            &(b.ds + (b.s_dot - v) * target_time).abs(),
        )
    });
    let age_or_reaction = age.max(reaction);
    let a_brake = crate::interaction::brake_accel(
        envelope, v, obs.trajectory.curvature_at(s), braking_skill, obs.own_aero_wake,
    );
    let tau = crate::interaction::reaction_lag(reaction);
    let compare = |route: &str, path: LateralPath, target: f64, need: f64,
                   dimensioning_rival: Option<PerceivedCar>, return_ds: f64, full_distance: f64| {
        let mut min_paint = f64::INFINITY;
        let mut max_lat = 0.0_f64;
        let mut positive_width = None;
        let mut safe_pace = f64::INFINITY;
        let mut progress = 0.0;
        let mut speed = v;
        let mut nominal_risk = None;
        let mut reserved_risk = None;
        let pts = (full_distance / SAMPLE_M).ceil() as usize;
        for k in 0..=pts {
            let ds = full_distance * (k as f64 / pts.max(1) as f64);
            let at = track.wrap_s(s + ds);
            let t = obs.trajectory.t_at(at) + path.dt(track, at);
            let dir = obs.trajectory.heading_offset_at(at) + path.dt1(track, at).datan();
            let (_, w) = projected_half_extents(obs.ego_half_length, obs.ego_half_width, dir);
            let inflate = (w - obs.ego_half_width).max(0.0) + error.abs();
            for bumper in [-el, 0.0, el] {
                let (lo, hi) = obs.corridor.white_bounds(track.wrap_s(at + bumper));
                min_paint = min_paint.min((t - lo).min(hi - t) - inflate);
            }
            let curvature = path.kappa_path(track, obs.trajectory, at).abs();
            let a = envelope.max_lat_accel(v, 0.0, 1.0, 1.0).max(0.1);
            max_lat = max_lat.max(v * v * curvature / a);
        }
        let step = MAX_LOOK_S / 25.0;
        for k in 0..=25 {
            let time = step * k as f64;
            let at = obs_at(time);
            let t = obs.trajectory.t_at(at) + path.dt(track, at) + error;
            if let Some(r) = dimensioning_rival {
                if (t - lateral_at(&r, time)).abs() >= need && positive_width.is_none() {
                    positive_width = Some(time);
                }
            }
            let curve = path.kappa_path(track, obs.trajectory, at);
            let mut cap = obs.speed_profile.v_at(at).min(
                (envelope.max_lat_accel(speed, 0.0, 1.0, 1.0).max(0.1)
                    / curve.abs().max(1e-8)).sqrt(),
            );
            for other in view.relative_cars(track) {
                let (l, w) = body(&other);
                let ds = other.ds + (other.s_dot - v) * time;
                let side = (t - lateral_at(&other, time)).abs();
                if ds.abs() <= el + l && side <= ew + w && nominal_risk.is_none() {
                    nominal_risk = Some((other.id + 1, time));
                }
                if ds.abs() - 2.0 * time * time <= el + l
                    && side <= ew + w + SIDE_CLEARANCE_M && reserved_risk.is_none()
                {
                    reserved_risk = Some((other.id + 1, time));
                }
                if ds > 0.0 && side <= ew + w + IN_PATH_MARGIN_M {
                    cap = cap.min(crate::interaction::safe_speed(other.s_dot, ds - el - l, v, a_brake, tau));
                }
            }
            safe_pace = safe_pace.min(cap);
            if k < 25 {
                let acc = envelope.drive_accel(speed, 0.0, 1.0, curve).max(0.0);
                let next = (speed + acc * step).min(cap).max((speed - a_brake * step).max(0.0));
                progress += 0.5 * (speed + next) * step;
                speed = next;
            }
        }
        let later = dimensioning_rival.map_or(f64::NAN, |r| {
            let at = obs_at(MAX_LOOK_S);
            (obs.trajectory.t_at(at) + path.dt(track, at) + error - lateral_at(&r, MAX_LOOK_S)).abs()
        });
        // A projectable path into the next view is not a completed traffic
        // clearance past that horizon. Check still-occupied return slots separately.
        eprintln!("connect raw={} ego={} s={s:.3} v={v:.3} route={route} peer={:?} target={target:.3} need={need:.3} width_after={later:.3} first_full={positive_width:?} paint={min_paint:.3} lateral={max_lat:.3} pace={safe_pace:.3} progress={progress:.3} nominal={nominal_risk:?} reserve={reserved_risk:?} return_in={:.3} return_start_in_look={} geom_distance={full_distance:.3}",
            obs.sim_tick, obs.ego_id + 1, dimensioning_rival.map(|r| r.id+1),
            return_ds / v, return_ds <= v * MAX_LOOK_S);
    };
    let Some(peer) = rival else {
        eprintln!("connect raw={} ego={} s={s:.3} v={v:.3} no_contested_slot", obs.sim_tick, obs.ego_id+1);
        return;
    };
    let (_, peer_w) = body(&peer);
    let need = ew + peer_w + SIDE_CLEARANCE_M;
    compare("owned", parent, nominal, need, Some(peer), f64::INFINITY, v * MAX_LOOK_S);
    for (name, side) in [("left", 1.0), ("right", -1.0)] {
        let target = lateral_at(&peer, target_time) + side * need;
        let delta = (target - nominal).abs();
        let length = offset_transition_length(delta, v, reaction, envelope);
        let first = x + v * age_or_reaction;
        let ret_start = first + length.max(v * target_time);
        let end = ret_start + 2.0 * length;
        let mut next = lane;
        next.extend_column(first, length, target, end, track, obs.corridor);
        static FALLBACK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *FALLBACK.get_or_init(|| std::env::var("GT3_FALLBACK_EYE").as_deref() == Ok("1"))
            && delta > 0.05
        {
            // Evaluate the same connected route, but deliberately omit its
            // later merge until a new view would authorize one.
            shadow_fallback(
                obs, view, own, envelope, name, parent, LateralPath::Lane(next),
                (age, reaction), a_brake, peer.id, ret_start - x,
            );
        }
        static EARLY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *EARLY.get_or_init(|| std::env::var("GT3_UPSTREAM_EYE").as_deref() == Ok("1"))
            && delta > 0.05
        {
            // No route or pedal output is connected to the simulation.
            shadow_upstream_retreat(
                obs, view, own, envelope, name, parent, LateralPath::Lane(next),
                (age, reaction), a_brake, peer.id,
            );
        }
        let ret_len = offset_transition_length(next.g(ret_start).0.abs(), v, reaction, envelope);
        next.merge = Some(LaneMerge { x_m: ret_start, l_m: ret_len, target: 0.0 });
        let full = ret_start + ret_len - x;
        if ret_start + ret_len + el >= LANE_WINDOW_M {
            eprintln!("connect raw={} ego={} s={s:.3} route={name} return_outside_guided_window", obs.sim_tick, obs.ego_id+1);
            continue;
        }
        compare(name, LateralPath::Lane(next), target, need, Some(peer), ret_start - x, full);
    }
}

/// Compare the already connected prefix and reversible actions on a new
/// view, without ever setting a merge permission. The bounds are a stated
/// finite model (motion noise, longitudinal -6/+4 and lateral 2/6 m/s^2),
/// not a promise about an opponent taking any arbitrary future action.
fn shadow_fallback(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    own: &PerceivedSelf,
    envelope: &PerformanceEnvelope,
    side: &str,
    owned: LateralPath,
    connected: LateralPath,
    (age, reaction): (f64, f64),
    a_brake: f64,
    peer_id: u32,
    unapproved_return: f64,
) {
    let track = obs.track;
    let s = track.wrap_s(own.s);
    let v = own.speed;
    let at = |ds: f64| track.wrap_s(s + ds);
    let t_owned = |ds: f64| owned.dt(track, at(ds));
    let t_connected = |ds: f64| connected.dt(track, at(ds));
    let error = own.t - obs.trajectory.t_at(s) - t_owned(0.0);
    let actionable = age + reaction + crate::SIM_DT;
    let finish = actionable + reaction + 0.4;
    let retreat_start = v * actionable;
    let retreat_delta = (t_connected(retreat_start) - t_owned(retreat_start)).abs();
    let retreat_length = offset_transition_length(retreat_delta, v, reaction, envelope);
    let rearward_pace_brake = (0.45 * a_brake).min(4.0);
    let half_samp = 0.025;
    let quintic = |u: f64| {
        let u = u.clamp(0.0, 1.0);
        u * u * u * (10.0 - 15.0 * u + 6.0 * u * u)
    };
    for (action, decel, retreat) in [
        ("stay", 0.0, false),
        ("lift", rearward_pace_brake.min(1.8), false),
        ("brake", rearward_pace_brake, false),
        ("retreat", rearward_pace_brake.min(1.8), true),
    ] {
        let mut paint = [f64::INFINITY; 3];
        let mut tyre = [0.0_f64; 3];
        let mut body_gap = [f64::INFINITY; 3];
        let mut close2 = [f64::INFINITY; 3];
        let mut close6 = [f64::INFINITY; 3];
        let mut offender = [None; 3];
        let mut last_offset = 0.0;
        let path = |ds: f64| {
            let u = if retreat { quintic((ds - retreat_start) / retreat_length) } else { 0.0 };
            (1.0 - u) * t_connected(ds) + u * t_owned(ds)
        };
        let sample_stage = |time: f64| if time < age { 0 } else if time <= actionable { 1 } else { 2 };
        let sample = |limit: f64| (limit / (2.0 * half_samp)).ceil() as usize;
        let count = sample(finish);
        for k in 0..=count {
            let time = finish * k as f64 / count as f64;
            let stage = sample_stage(time);
            let before = time.min(actionable);
            let after = (time - actionable).max(0.0);
            let speed = (v - decel * after).max(0.0);
            let ds = v * before + (v + speed) * 0.5 * after;
            let at_now = at(ds);
            let delta = path(ds);
            let t = obs.trajectory.t_at(at_now) + delta + error;
            let d1 = (path(ds + 0.5) - path(ds - 0.5)).datan();
            let d2 = (path(ds + 0.5) - 2.0 * delta + path(ds - 0.5)) / 0.25;
            let yaw = obs.trajectory.heading_offset_at(at_now) + d1;
            let (el, ew) = projected_half_extents(obs.ego_half_length, obs.ego_half_width, yaw);
            let road = obs.trajectory.curvature_at(at_now);
            let curve = if retreat { road / (1.0 - road * delta).max(0.5) + d2 }
                else { connected.kappa_path(track, obs.trajectory, at_now) };
            let lateral_a = speed * speed * curve.abs();
            let lateral_limit = envelope.max_lat_accel(speed, 0.0, 1.0, 1.0).max(0.1);
            let combined = ((lateral_a / lateral_limit).powi(2)
                + (if after > 0.0 { decel / a_brake.max(0.1) } else { 0.0 }).powi(2)).sqrt();
            tyre[stage] = tyre[stage].max(combined);
            for b in [-el, 0.0, el] {
                let (lo, hi) = obs.corridor.white_bounds(at(ds + b));
                paint[stage] = paint[stage].min((t - lo).min(hi - t) - (ew - obs.ego_half_width).max(0.0));
            }
            for other in view.relative_cars(track) {
                // No private opponent controls. An accelerating follower can
                // cause the braking fallback to fail even when the exit ahead is open.
                let peer_t = other.t + other.t_dot * time;
                let rel = other.ds + other.s_dot * time - ds;
                let time_pad_s = half_samp * ((other.s_dot - speed).abs() + 6.0 * time);
                let time_pad_t = half_samp * (other.t_dot.abs() + speed * yaw.sin().abs() + 6.0 * time);
                let ext = |lat_a: f64| {
                    // Overestimate projected width and length separately as
                    // a body may already have yawed during the delayed view.
                    let turn = (lat_a * time / other.s_dot.abs().max(4.0)).min(0.6);
                    let (l0, w0) = projected_half_extents(other.half_length, other.half_width, other.yaw_rel);
                    let (l1, w1) = projected_half_extents(other.half_length, other.half_width, other.yaw_rel + turn);
                    let (l2, w2) = projected_half_extents(other.half_length, other.half_width, other.yaw_rel - turn);
                    let l = l0.max(l1).max(l2);
                    let w = w0.max(w1).max(w2);
                    let distance_s = (rel - 3.0 * time * time).max(-(rel + 2.0 * time * time))
                        - el - l - time_pad_s;
                    let distance_t = (peer_t - t).abs() - ew - w - SIDE_CLEARANCE_M
                        - 0.20 - 0.5 * lat_a * time * time - time_pad_t;
                    distance_s.max(distance_t)
                };
                let (cl, cw) = body(&other);
                let nominal = (rel.abs() - el - cl).max((peer_t - t).abs() - ew - cw);
                body_gap[stage] = body_gap[stage].min(nominal);
                close2[stage] = close2[stage].min(ext(2.0));
                let robust = ext(6.0);
                if robust < close6[stage] {
                    close6[stage] = robust;
                    offender[stage] = Some((other.id + 1, time));
                }
            }
            last_offset = delta.abs();
        }
        eprintln!("fallback raw={} ego={} s={s:.3} side={side} target={} action={action} now={age:.4} actionable={actionable:.4} finish={finish:.4} decel={decel:.4} off_end={last_offset:.4} retreat_left={:.4} prior_return={:.4} paint={paint:?} tyre={tyre:?} body={body_gap:?} reserve2={close2:?} reserve6={close6:?} opponent={offender:?}",
            obs.sim_tick, obs.ego_id + 1, peer_id + 1,
            if retreat {(retreat_start + retreat_length - v * finish).max(0.0)} else {0.0},
            unapproved_return / v);
    }
}

/// Choose two *distinct* exit bands around the first projected obstructing
/// body, while that body is still well away in the actual delayed view.
/// Compare with remaining in the held wide guide and waiting on the same
/// clock; none of these counterfactual paths is published to the driver.
fn shadow_upstream_retreat(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    own: &PerceivedSelf,
    envelope: &PerformanceEnvelope,
    from: &str,
    parent: LateralPath,
    wide: LateralPath,
    (age, reaction): (f64, f64),
    a_brake: f64,
    original_peer: u32,
) {
    let track = obs.track;
    let s = track.wrap_s(own.s);
    let v = own.speed;
    let actionable = age + reaction + crate::SIM_DT;
    let short_end = actionable + reaction + 0.4;
    let at = |ds: f64| track.wrap_s(s + ds);
    let error = own.t - obs.trajectory.t_at(s) - parent.dt(track, s);
    let normal_y = |ds: f64| obs.trajectory.t_at(at(ds)) + wide.dt(track, at(ds)) + error;
    let (own_l, own_w, _) = ego_body(obs, own);
    let dt = 0.05;
    let margin = |peer: &PerceivedCar, time: f64, ds: f64, y: f64, lat_a: f64, (el, ew): (f64, f64)| {
        let (l, w) = body(peer);
        let base_s = peer.ds + peer.s_dot * time - ds;
        let r_s = (base_s - 3.0 * time * time).max(-base_s - 2.0 * time * time)
            - el - l - 0.025 * ((v - peer.s_dot).abs() + 6.0 * time);
        let peer_y = lateral_at(peer, time);
        let r_t = (y - peer_y).abs() - ew - w - SIDE_CLEARANCE_M - 0.20
            - 0.5 * lat_a * time * time - 0.025 * (peer.t_dot.abs() + 6.0 * time);
        r_s.max(r_t)
    };
    const N: u32 = 50;
    let first_conflict = (0..=N).find_map(|k| {
        let t = dt * k as f64;
        let ds = v * t;
        let y = normal_y(ds);
        view.relative_cars(track).map(|peer| {
            (peer, margin(&peer, t, ds, y, 2.0, (own_l, own_w)))
        }).filter(|(_, m)| *m <= 0.0).min_by(|a,b| a.1.total_cmp(&b.1))
            .map(|(peer, m)| (peer, t, m))
    });
    let Some((threat, when, bound)) = first_conflict else {
        eprintln!("early raw={} ego={} s={s:.3} from={from} ref_peer={} no_projected_pressure",
            obs.sim_tick, obs.ego_id+1, original_peer+1);
        return;
    };
    let (_, tw) = body(&threat);
    let need = own_w + tw + SIDE_CLEARANCE_M;
    let near_sep = (normal_y(0.0) - threat.t).abs();
    eprintln!("early raw={} ego={} s={s:.3} from={from} ref_peer={} threat={} time={when:.3} margin={bound:.3} ds={:.3} dt={:.3} rel={:.3} side_speed={:.3} separation={near_sep:.3} acted={actionable:.3} short={short_end:.3}",
        obs.sim_tick, obs.ego_id+1, original_peer+1, threat.id+1,
        threat.ds, threat.t-own.t, threat.s_dot-v, threat.t_dot);
    let arm_ds = v * actionable;
    let finish_request = when.max(actionable + 0.1).min(MAX_LOOK_S);
    let aim_ds = v * finish_request;
    let aim_s = at(aim_ds);
    let aim_y = lateral_at(&threat, finish_request);
    let quintic = |u: f64| {
        let u = u.clamp(0.0, 1.0);
        u * u * u * (10.0 - 15.0 * u + 6.0 * u * u)
    };
    let trial = |kind: &str, band: f64, length: f64, steer_out: bool, wait_a: f64| {
        // Constant absolute road position is a *target*, not instantaneous
        // steering; the driver starts from the same C2-connected prefix.
        let path_y = |ds: f64| {
            if !steer_out { return normal_y(ds); }
            let u = quintic((ds-arm_ds)/length.max(1.0));
            normal_y(ds)*(1.0-u) + band*u
        };
        let mut station = 0.0_f64;
        let mut speed = v;
        let mut phy = f64::INFINITY;
        let mut safety = f64::INFINITY;
        let mut short_stress = f64::INFINITY;
        let mut response_stress = f64::INFINITY;
        let mut max_combined = 0.0_f64;
        let mut min_paint = f64::INFINITY;
        let mut first_nominal = None;
        let mut first_near = None;
        let mut first_stress = None;
        let mut end_side = 0.0_f64;
        let mut end_dist_from_wide = 0.0_f64;
        let mut slow_time = 0.0_f64;
        for k in 0..=N {
            let time=dt*k as f64;
            let at_s=at(station);
            let y=path_y(station);
            let p0=path_y(station-0.5)-obs.trajectory.t_at(at(station-0.5));
            let p1=y-obs.trajectory.t_at(at_s);
            let p2=path_y(station+0.5)-obs.trajectory.t_at(at(station+0.5));
            let yaw=obs.trajectory.heading_offset_at(at_s)+(p2-p0).datan();
            let (el, ew)=projected_half_extents(obs.ego_half_length,obs.ego_half_width,yaw);
            let road=obs.trajectory.curvature_at(at_s);
            let curv=if steer_out {road/(1.0-road*p1).max(0.5)+(p2-2.0*p1+p0)/0.25}
                else {wide.kappa_path(track,obs.trajectory,at_s)};
            let extra=(ew-obs.ego_half_width).max(0.0)+0.20;
            for e in [-el,0.0,el] {
                let (lo,hi)=obs.corridor.white_bounds(at(station+e));
                min_paint=min_paint.min((y-lo).min(hi-y)-extra);
            }
            let lat_cap=envelope.max_lat_accel(speed,0.0,1.0,1.0).max(0.1);
            let forecast_steering=(lat_cap/curv.abs().max(1e-8)).sqrt();
            let mut cap=obs.speed_profile.v_at(at_s).min(forecast_steering);
            for c in view.relative_cars(track) {
                let (cl,cw)=body(&c);
                let ds=c.ds+c.s_dot*time-station;
                let foot=(lateral_at(&c,time)-y).abs();
                let physical=(ds.abs()-el-cl).max(foot-ew-cw);
                let model=margin(&c,time,station,y,2.0,(el,ew));
                let strong=margin(&c,time,station,y,6.0,(el,ew));
                phy=phy.min(physical);
                safety=safety.min(model);
                if physical<=0.0 && first_nominal.is_none() {first_nominal=Some((c.id+1,time));}
                if model<=0.0 && first_near.is_none() {first_near=Some((c.id+1,time));}
                if time<=short_end {
                    short_stress=short_stress.min(strong);
                    if strong<=0.0 && first_stress.is_none(){first_stress=Some((c.id+1,time));}
                }
                if time<=actionable {response_stress=response_stress.min(strong);}
                if ds>0.0 && foot<=ew+cw+IN_PATH_MARGIN_M {
                    cap=cap.min(crate::interaction::safe_speed(c.s_dot,ds-el-cl,speed,a_brake,
                        crate::interaction::reaction_lag(reaction)));
                }
            }
            end_side=(y-lateral_at(&threat,time)).abs();
            end_dist_from_wide=(y-normal_y(station)).abs();
            if k<N {
                let controlled_wait=if time>=actionable {wait_a} else {0.0};
                let next=(speed-controlled_wait*dt).min(cap)
                    .max((speed-a_brake*dt).max(0.0));
                let demanded_brake=(speed-next).max(0.0)/dt;
                max_combined=max_combined.max(((speed*speed*curv.abs()/lat_cap).powi(2)
                    +(demanded_brake/a_brake.max(0.1)).powi(2)).sqrt());
                if next+0.1<v {slow_time+=dt;}
                station+=0.5*(speed+next)*dt;
                speed=next;
            }
        }
        eprintln!("early raw={} ego={} s={s:.3} from={from} trial={kind} threat={} band={band:.3} length={length:.3} horizon={MAX_LOOK_S:.3} paint={min_paint:.3} tyre={max_combined:.3} nominal={phy:.3} safety={safety:.3} short_stress={short_stress:.3} response={response_stress:.3} first_nominal={first_nominal:?} first_near={first_near:?} first_stress={first_stress:?} width={end_side:.3} need={need:.3} diff={end_dist_from_wide:.3} ds={station:.3} speed={speed:.3} wait={slow_time:.3}",
            obs.sim_tick, obs.ego_id+1,threat.id+1);
    };
    trial("wide_hold",0.0,0.0,false,0.0);
    trial("wide_wait",0.0,0.0,false,(0.45*a_brake).min(4.0));
    // Geometry and grip are checked below. The faster path is a lower
    // transition-duration bound for the experiment, not automatic steering.
    for (direction, label) in [(1.0,"left"),(-1.0,"right")] {
        let band=aim_y+direction*(need+0.20);
        let (lo,hi)=obs.corridor.white_bounds(aim_s);
        if band<lo+0.20 || band>hi-0.20 {
            eprintln!("early raw={} ego={} s={s:.3} from={from} trial={label} threat={} reject=aim_paint band={band:.3} lo={lo:.3} hi={hi:.3}",
                obs.sim_tick,obs.ego_id+1,threat.id+1);
            continue;
        }
        trial(label,band,offset_transition_length((band-normal_y(aim_ds)).abs(),v,reaction,envelope),true,0.0);
        trial(if direction>0.0 {"left_fast"} else {"right_fast"},
            band,(aim_ds-arm_ds).max(4.0),true,0.0);
    }
}

/// One independent geometric alternative: increase, rather than trade away,
/// the current owned route's outside space. No new lane or merge is committed.
/// Qualify the finite next-view prefix, not an eventual pass.
fn shadow_outward_width(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    own: &PerceivedSelf,
    path: LateralPath,
    envelope: &PerformanceEnvelope,
    (age, reaction): (f64, f64),
    braking_skill: f64,
) {
    let track = obs.track;
    let s = track.wrap_s(own.s);
    let v = own.speed;
    let response = age + reaction + crate::SIM_DT;
    let horizon = response + reaction + 0.4;
    let s_at = |time: f64| track.wrap_s(s + v * time);
    let reference = |time| obs.trajectory.t_at(s_at(time));
    let source = |time| path.dt(track, s_at(time));
    let error = own.t - reference(0.0) - source(0.0);
    let outside = (own.t - reference(0.0)).signum();
    if (own.t-reference(0.0)).abs() <= obs.ego_half_width { return; }
    let width = 2.0 * obs.ego_half_width;
    let length = v * (horizon-response);
    let y_end = reference(horizon)+source(horizon)+error;
    let (lo,hi) = obs.corridor.white_bounds(s_at(horizon));
    let paint_room = (if outside>0.0 { hi-y_end } else { y_end-lo }).max(0.0);
    let time_step = 0.025_f64;
    let samples = (horizon/time_step).ceil() as usize;
    let accel = crate::interaction::brake_accel(
        envelope, v, obs.trajectory.curvature_at(s), braking_skill, obs.own_aero_wake,
    );
    let tau = crate::interaction::reaction_lag(reaction);
    let evaluate = |amplitude: f64, traffic: bool| {
        let mut painted_room = f64::INFINITY;
        let mut lateral = 0.0_f64;
        let mut reserve = [f64::INFINITY; 3];
        let mut body_margin = f64::INFINITY;
        let mut pace = f64::INFINITY;
        let mut limiting = [None; 3];
        for k in 0..=samples {
            let time = horizon*k as f64/samples.max(1) as f64;
            let at=s_at(time);
            let u=((time-response)/(horizon-response)).clamp(0.0,1.0);
            let q=outside*amplitude*u*u*u*(10.0-15.0*u+6.0*u*u);
            let q1=outside*amplitude*30.0*u*u*(1.0-u)*(1.0-u)/length.max(1e-6);
            let q2=outside*amplitude*60.0*u*(1.0-u)*(1.0-2.0*u)/length.max(1e-6).powi(2);
            let y=reference(time)+source(time)+error+q;
            let road=obs.trajectory.curvature_at(at);
            let curve=path.kappa_path(track,obs.trajectory,at)+q2
                +road/(1.0-road*(source(time)+q)).max(0.5)
                -road/(1.0-road*source(time)).max(0.5);
            let yaw=obs.trajectory.heading_offset_at(at)+(path.dt1(track,at)+q1).datan();
            let (el,ew)=projected_half_extents(obs.ego_half_length,obs.ego_half_width,yaw);
            let extra=(ew-obs.ego_half_width).max(0.0)+0.25;
            for bumper in [-el,0.0,el] {
                let (left,right)=obs.corridor.white_bounds(track.wrap_s(at+bumper));
                painted_room=painted_room.min((y-left).min(right-y)-extra);
            }
            let cap_lat=envelope.max_lat_accel(v,0.0,1.0,1.0).max(0.1);
            lateral=lateral.max(v*v*curve.abs()/cap_lat);
            if !traffic {continue;}
            let stage=if time<age {0} else if time<=response {1} else {2};
            for car in view.relative_cars(track) {
                let (cl,cw)=body(&car);
                let ahead=car.ds+(car.s_dot-v)*time;
                let yt=car.t+car.t_dot*time;
                let foot=(y-yt).abs();
                let nominal=(ahead.abs()-el-cl).max(foot-ew-cw);
                body_margin=body_margin.min(nominal);
                // Bounded short-horizon disturbances; a smaller safety
                // number is not a declaration that contact actually occurs.
                let time_pad=0.0125;
                let yaw_error=(6.0*time/car.s_dot.abs().max(4.0)).min(0.6);
                let (l1,w1)=projected_half_extents(car.half_length,car.half_width,car.yaw_rel+yaw_error);
                let (l2,w2)=projected_half_extents(car.half_length,car.half_width,car.yaw_rel-yaw_error);
                let long=(ahead-3.0*time*time).max(-ahead-2.0*time*time)-el-cl.max(l1).max(l2)
                    -time_pad*((car.s_dot-v).abs()+6.0*time);
                let side=foot-ew-cw.max(w1).max(w2)-SIDE_CLEARANCE_M-0.20-3.0*time*time
                    -time_pad*(car.t_dot.abs()+v*yaw.sin().abs()+6.0*time);
                let m=long.max(side);
                if m<reserve[stage] {reserve[stage]=m;limiting[stage]=Some((car.id+1,time));}
                if ahead>0.0 && foot<=ew+cw+IN_PATH_MARGIN_M {
                    pace=pace.min(crate::interaction::safe_speed(car.s_dot,ahead-el-cl,v,accel,tau));
                }
            }
        }
        (painted_room,lateral,reserve,body_margin,pace,limiting)
    };
    // The sampled width is not a global maximum. Use the last acceptable
    // member of a nested outward-only family, leaving lateral reserve.
    let mut amp = 0.0;
    let (base_paint,base_lat,_,_,_,_)=evaluate(0.0,false);
    for k in 1..=32 {
        let a=paint_room*k as f64/32.0;
        let (p,lat,_,_,_,_)=evaluate(a,false);
        if p>=0.0 && lat<=0.8 {amp=a;}
    }
    if amp<=0.001 {
        eprintln!("width raw={} ego={} s={s:.3} v={v:.3} no_reachable_width geometric_room={paint_room:.4} own_width={width:.3} length={length:.3} base_paint={base_paint:.3} base_lateral={base_lat:.3}",
            obs.sim_tick,obs.ego_id+1);
        return;
    }
    for (name,a) in [("owned",0.0),("outward",amp)] {
        let (p,lat,r,m,pace,lim)=evaluate(a,true);
        eprintln!("width raw={} ego={} s={s:.3} v={v:.3} route={name} outward={outside:.0} geometric_room={paint_room:.4} own_width={width:.3} extra={a:.4} paint={p:.4} lateral={lat:.4} response={response:.4} horizon={horizon:.4} reserve={r:?} body={m:.4} pace={pace:.4} opponent={lim:?}",
            obs.sim_tick,obs.ego_id+1);
    }
}

pub(crate) fn return_clear(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    own: &PerceivedSelf,
    mut lane: LanePath,
    envelope: &PerformanceEnvelope,
    reaction: f64,
) -> bool {
    let track = obs.track;
    let s = track.wrap_s(own.s);
    let x = lane.x(track, s);
    let v = own.speed;
    if v <= 0.0 {
        return false;
    }
    let length = offset_transition_length(lane.g(x).0.abs(), v, reaction, envelope);
    let error = own.t - lane.lane_t(x);
    lane.merge = Some(LaneMerge {
        x_m: x,
        l_m: length,
        target: 0.0,
    });
    let path = LateralPath::Lane(lane);
    let (el, ew, _) = ego_body(obs, own);
    view.relative_cars(track).all(|car| {
        sweep_clear(&car, (el, ew), v, length / v, Sweep::Return(error), |ds| {
            let at = track.wrap_s(s + ds);
            obs.trajectory.t_at(at) + path.dt(track, at)
        })
    })
}

/// On a supported lane, a car physically in front and on that path
/// still gets normal stopping room even if the expected pace is higher.
pub(crate) fn closing_cap(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    own: &PerceivedSelf,
    path: LateralPath,
    a_brake: f64,
    tau: f64,
) -> Option<f64> {
    let v = own.speed;
    let s = obs.track.wrap_s(own.s);
    let (el, ew, _) = ego_body(obs, own);
    view.relative_cars(obs.track)
        .filter_map(|car| {
            let (cl, cw) = body(&car);
            let gap = car.ds - el - cl;
            if car.ds <= 0.0
                || gap > v * crate::predictive::T_KEEP_BRAKING_S
                || car.s_dot < 0.0
                || v <= car.s_dot
            {
                return None;
            }
            let at = obs.track.wrap_s(s + car.ds);
            let along = obs.trajectory.t_at(at) + path.dt(obs.track, at);
            if (car.t - own.t).abs() > ew + cw || (car.t - along).abs() > ew + cw {
                return None;
            }
            Some(crate::interaction::safe_speed(
                car.s_dot, gap, v, a_brake, tau,
            ))
        })
        .reduce(f64::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car(ds: f64, t: f64, v: f64) -> PerceivedCar {
        PerceivedCar {
            id: 1,
            ds,
            t,
            s_dot: v,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.3,
            half_width: 1.0,
        }
    }
    #[test]
    fn sweep_rejects_a_rear_arrival_but_not_a_receding_car() {
        let clear = |c| {
            sweep_clear(&c, (2.3, 1.0), 40.0, 3.0, Sweep::Return(0.0), |s| {
                3.5 * (1.0 - s / 120.0)
            })
        };
        assert!(!clear(car(-20.0, 0.0, 48.0)));
        assert!(clear(car(-20.0, 0.0, 36.0)));
        assert!(clear(car(-20.0, -3.1, 48.0)));
    }
    #[test]
    fn lateral_tracking_reserve_and_yaw_protect_a_nominal_gap() {
        let clear = |c| sweep_clear(&c, (2.3, 1.0), 42.0, 2.5, Sweep::Extend(0.25), |_| 3.0);
        assert!(clear(car(11.0, 0.0, 38.0)));
        assert!(!clear(car(11.0, 0.25, 38.0)));
        assert!(!clear(PerceivedCar {
            yaw_rel: 0.1,
            ..car(11.0, 0.0, 38.0)
        }));
        assert!(!clear(PerceivedCar {
            t_dot: 0.4,
            ..car(11.0, 0.0, 38.0)
        }));
    }
}
