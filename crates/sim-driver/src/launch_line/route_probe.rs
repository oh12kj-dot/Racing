//! Read-only start-route comparison, enabled by SIM_ROUTE_CHOICE_TRACE.
//! No sampled route can modify release, following, steering, or pedals.
use super::{
    projected_half_extents, DriverObservation, LateralPath, PerceivedSelf, PerformanceEnvelope,
    TrafficView,
};
use crate::planner::Planner;
use crate::traffic_gate::{LAT_ACCEL_ALLOWANCE, LON_ACCEL_ALLOWANCE};
use crate::SIM_DT;
use sim_math::DetMath;
use std::sync::OnceLock;

const STEP_S: f64 = 0.05; // Shadow sample, not a driving authority.
const HORIZON_S: f64 = 1.75;
const PROGRESS_STEP_S: f64 = 0.2;
const SIDE_PAD_M: f64 = 0.35;
const REAR_PAD_M: f64 = 1.0;

#[derive(Debug)]
struct Screen {
    boundary: f64,
    tyre: f64,
    clearance: f64,
    peer: u32,
    time: f64,
    cap: f64,
    end: f64,
}

fn box_gap(ds: f64, dt: f64, l: f64, w: f64) -> f64 {
    (ds.abs() - l).max(dt.abs() - w)
}

fn inspect(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    own: &PerceivedSelf,
    env: &PerformanceEnvelope,
    path: LateralPath,
    reaction: f64,
) -> Screen {
    let track = obs.track;
    let age = view.snapshot().age_ticks().unwrap_or(0) as f64 * SIM_DT;
    // Both cars start in the same delayed observation. Charge age as
    // uncertainty throughout but do not advance only the other vehicle.
    let s0 = track.wrap_s(own.s);
    let v = own.speed.max(1.0);
    let t = |s: f64| obs.trajectory.t_at(s) + path.dt(track, s);
    let e0 = own.t - t(s0);
    let mut out = Screen {
        boundary: f64::INFINITY,
        tyre: f64::INFINITY,
        clearance: f64::INFINITY,
        peer: u32::MAX,
        time: f64::NAN,
        cap: f64::INFINITY,
        end: f64::NAN,
    };
    for k in 0..=((HORIZON_S + reaction) / STEP_S).ceil() as u32 {
        let dt = f64::from(k) * STEP_S;
        let station = track.wrap_s(s0 + v * dt);
        let error = e0 * (1.0 - dt / reaction.max(STEP_S)).max(0.);
        let y = t(station) + error;
        let heading =
            (obs.trajectory.heading_offset_at(station).dtan() + path.dt1(track, station)).datan();
        let (el, ew) = projected_half_extents(obs.ego_half_length, obs.ego_half_width, heading);
        let excess = (ew - obs.ego_half_width).max(0.);
        for end in [-el, 0.0, el] {
            let eval = track.wrap_s(station + end);
            let (right, left) = obs.corridor.white_bounds(eval);
            let pos = t(eval) + error;
            out.boundary = out
                .boundary
                .min((pos - right).min(left - pos) - excess - 0.15);
        }
        let tyre_v = v.min(obs.speed_profile.v_at(station));
        out.tyre = out.tyre.min(
            env.max_lat_accel(tyre_v, 0., 1., 1.)
                - tyre_v * tyre_v * path.kappa_path(track, obs.trajectory, station).abs(),
        );
        out.end = y;
        let margin_dt = dt + age;
        let unc_s = 0.5 * LON_ACCEL_ALLOWANCE * margin_dt * margin_dt;
        let unc_t = 0.5 * LAT_ACCEL_ALLOWANCE * margin_dt * margin_dt;
        for peer in view.relative_cars(track).filter(|p| p.ds.abs() <= 140.) {
            let (pl, pw) = projected_half_extents(peer.half_length, peer.half_width, peer.yaw_rel);
            let ds = peer.ds + (peer.s_dot - v) * dt;
            let dy = peer.t + peer.t_dot * dt - y;
            let g = box_gap(
                ds,
                dy,
                el + pl + REAR_PAD_M + unc_s,
                ew + pw + SIDE_PAD_M + unc_t,
            );
            if g < out.clearance {
                out.clearance = g;
                out.peer = peer.id;
                out.time = dt;
            }
            // Progress is assessed only by vehicles ahead *on this route*.
            // Rear and side obstacles still participate in the sweep above.
            if ds > 0. && dy.abs() < ew + pw + SIDE_PAD_M + unc_t && v > peer.s_dot {
                let brake = crate::controller::deliverable_brake_decel(
                    env,
                    v,
                    path.kappa_path(track, obs.trajectory, station),
                    1.,
                    1.,
                )
                .max(0.1);
                let cap = crate::interaction::safe_speed(
                    peer.s_dot,
                    (ds - el - pl - unc_s).max(0.),
                    v,
                    brake,
                    reaction.max(PROGRESS_STEP_S),
                );
                out.cap = out.cap.min(cap);
            }
        }
    }
    out
}

pub(crate) fn sample(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    own: &PerceivedSelf,
    planner: &Planner,
    env: &PerformanceEnvelope,
    reaction: f64,
    legacy_clear: bool,
    legacy_shoulder: Option<f64>,
) {
    static TRACE: OnceLock<bool> = OnceLock::new();
    if !*TRACE.get_or_init(|| std::env::var_os("SIM_ROUTE_CHOICE_TRACE").is_some()) {
        return;
    }
    if obs.sim_tick % 6 != 0
        || !view.is_complete()
        || view.snapshot().age_ticks().is_none_or(|n| n > 30)
    {
        return;
    }
    let Some((owner, LateralPath::Lane(lane))) = planner.lateral_path() else {
        return;
    };
    if lane.merge.is_some()
        || obs.track.name() != "Aoyama Ring"
        || own.speed < 20.
        || !(240. ..=640.).contains(&own.s)
    {
        return;
    }
    let x = lane.x(obs.track, own.s);
    let q = lane.g(x).0;
    let options = [
        ("held", lane),
        (
            "solo",
            planner
                .preview_start_merge(obs.track, own.s, own.speed, reaction, env, 0.)
                .unwrap(),
        ),
        (
            "same",
            planner
                .preview_start_merge(obs.track, own.s, own.speed, reaction, env, q)
                .unwrap(),
        ),
        (
            "other",
            planner
                .preview_start_merge(obs.track, own.s, own.speed, reaction, env, -q)
                .unwrap(),
        ),
    ];
    for (kind, trial) in options {
        let o = inspect(obs, view, own, env, LateralPath::Lane(trial), reaction);
        eprintln!(
            "ROUTE,{},{},{:.4},{:.4},{:.4},{:?},{},{:.4},{},{:.4},{:.4},{:.4},{:.4},{},{:.4},{:.4}",
            obs.sim_tick,
            obs.ego_id + 1,
            own.s,
            own.t,
            own.speed,
            owner,
            legacy_clear,
            legacy_shoulder.unwrap_or(f64::NAN),
            kind,
            q,
            o.boundary,
            o.tyre,
            o.clearance,
            o.peer.wrapping_add(1),
            o.time,
            o.cap
        );
    }
}

/// Local A/B only. Admit a nonzero continuation only while the original
/// paired lane is still owned and the exact same-state solo route would
/// materially reduce speed. Full geometric/braking distance and an
/// unblocked swept transition are both mandatory.
pub(crate) fn trial(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    own: &PerceivedSelf,
    planner: &Planner,
    env: &PerformanceEnvelope,
    reaction: f64,
) -> Option<super::LanePath> {
    static FIXED: OnceLock<bool> = OnceLock::new();
    if *FIXED.get_or_init(|| std::env::var_os("SIM_ROUTE_CHOICE_FIXED").is_some()) {
        return fixed_screen(obs, view, own, planner, env, reaction);
    }
    static TRIAL: OnceLock<bool> = OnceLock::new();
    if !*TRIAL.get_or_init(|| std::env::var_os("SIM_ROUTE_CHOICE_TRIAL").is_some()) {
        return None;
    }
    let track = obs.track;
    if !view.is_complete()
        || view.snapshot().age_ticks()? > 30
        || !own.within_limits
        || own.speed < 40.
        || !planner.lane_merge_wanted(track, own.s, own.speed)
    {
        return None;
    }
    let Some((crate::lateral::PathOwner::Scenario, LateralPath::Lane(lane))) =
        planner.lateral_path()
    else {
        return None;
    };
    let x = lane.x(track, own.s);
    let offset = lane.g(x).0;
    // Do not weave to the far side to improve a score.
    if lane.extended || offset.abs() < 0.65 || (lane.lane_t(x) - own.t).abs() > 0.40 {
        return None;
    }
    let solo = planner.preview_start_merge(track, own.s, own.speed, reaction, env, 0.)?;
    let trial = planner.preview_start_merge(track, own.s, own.speed, reaction, env, offset)?;
    let route = LateralPath::Lane(trial);
    let ordinary = inspect(obs, view, own, env, LateralPath::Lane(solo), reaction);
    let alternate = inspect(obs, view, own, env, route, reaction);
    if ordinary.cap >= own.speed - 1.
        || alternate.cap < own.speed
        || alternate.boundary < 0.25
        || alternate.tyre <= 0.
        || alternate.clearance <= 0.25
    {
        return None;
    }
    let merge = trial.merge?;
    let speed = own.speed.max(1.0);
    // Require the certified sweep to cover the complete lateral transition.
    // The geometric terminal horizon additionally allows a stop on the
    // new lane without depending on an immediate second lane change.
    if merge.l_m > HORIZON_S * speed {
        return None;
    }
    let brake = crate::controller::deliverable_brake_decel(
        env,
        speed,
        route.kappa_path(track, obs.trajectory, own.s),
        1.,
        1.,
    )
    .max(0.1);
    let reach = merge.l_m + reaction * speed + 0.5 * speed * speed / brake;
    if reach > 300. {
        return None;
    }
    let steps = (reach / 2.0).ceil() as u32;
    for k in 0..=steps {
        let s = track.wrap_s(own.s + reach * f64::from(k) / f64::from(steps.max(1)));
        let y = obs.trajectory.t_at(s) + route.dt(track, s);
        let h = (obs.trajectory.heading_offset_at(s).dtan() + route.dt1(track, s)).datan();
        let (hl, hw) = projected_half_extents(obs.ego_half_length, obs.ego_half_width, h);
        for ds in [-hl, 0., hl] {
            let (r, l) = obs.corridor.white_bounds(track.wrap_s(s + ds));
            if y <= r + (hw - obs.ego_half_width).max(0.) + 0.25
                || y >= l - (hw - obs.ego_half_width).max(0.) - 0.25
            {
                return None;
            }
        }
    }
    eprintln!(
        "ROUTE_TRIAL,{},{},{:.3},{:.3},{:.3},{:.3},{:.3}",
        obs.sim_tick,
        obs.ego_id + 1,
        own.s,
        own.speed,
        ordinary.cap,
        alternate.cap,
        alternate.clearance
    );
    Some(trial)
}

/// Experimental absolute-coordinate continuation. Unlike retaining q, this
/// does not learn its position from the path of an unrelated solo runner.
fn fixed_screen(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    own: &PerceivedSelf,
    planner: &Planner,
    env: &PerformanceEnvelope,
    reaction: f64,
) -> Option<super::LanePath> {
    let track = obs.track;
    let age = view.snapshot().age_ticks()? as f64 * SIM_DT;
    let Some((crate::lateral::PathOwner::Scenario, LateralPath::Lane(lane))) =
        planner.lateral_path()
    else {
        return None;
    };
    if lane.merge.is_some()
        || lane.extended
        || age > 0.5
        || !view.is_complete()
        || !own.within_limits
        || own.speed < 40.
        || own.heading_error.abs() > 0.20
    {
        return None;
    }
    let x = lane.x(track, own.s);
    let current = lane.lane_t(x);
    if (current - own.t).abs() > 0.45 {
        return None;
    }
    // Preserve the observation-to-actuation prefix and the existing body
    // position; length derives from reaction and the stocked spline spacing.
    let v = own.speed;
    let first = x + v * age;
    let blend = (v * (age + reaction)).max(6. * crate::lateral::LANE_DS_M);
    let end = x + v * (HORIZON_S + reaction) + blend;
    if end + 3. * blend >= crate::lateral::LANE_WINDOW_M {
        return None;
    }
    let mut candidate = lane;
    candidate.extend_column(first, blend, current, end, track, obs.corridor);
    let active = inspect(obs, view, own, env, LateralPath::Lane(lane), reaction);
    let route = LateralPath::Lane(candidate);
    let geometry = inspect(obs, view, own, env, route, reaction);
    if active.cap >= v - 1.0
        || geometry.cap < v
        || geometry.clearance <= 0.30
        || geometry.boundary <= 0.30
        || geometry.tyre <= 0.
    {
        return None;
    }
    let stop = crate::controller::deliverable_brake_decel(
        env,
        v,
        route.kappa_path(track, obs.trajectory, own.s),
        1.,
        1.,
    )
    .max(0.1);
    let reach = (end - x + 3. * blend).max(v * (age + reaction) + 0.5 * v * v / stop);
    let steps = (reach / 2.).ceil() as u32;
    for k in 0..=steps {
        let at = track.wrap_s(own.s + reach * f64::from(k) / f64::from(steps.max(1)));
        let y = obs.trajectory.t_at(at) + route.dt(track, at);
        let h = (obs.trajectory.heading_offset_at(at).dtan() + route.dt1(track, at)).datan();
        let (hl, hw) = projected_half_extents(obs.ego_half_length, obs.ego_half_width, h);
        for ds in [-hl, 0., hl] {
            let (r, l) = obs.corridor.white_bounds(track.wrap_s(at + ds));
            if y <= r + (hw - obs.ego_half_width).max(0.) + 0.25
                || y >= l - (hw - obs.ego_half_width).max(0.) - 0.25
            {
                return None;
            }
        }
    }
    eprintln!(
        "ROUTE_FIXED,{},{},{:.3},{:.3},{:.3},{:.3},{:.3}",
        obs.sim_tick,
        obs.ego_id + 1,
        own.s,
        v,
        active.cap,
        geometry.cap,
        geometry.clearance
    );
    Some(candidate)
}

#[cfg(test)]
mod tests {
    use super::box_gap;
    #[test]
    fn front_or_lateral_separation_discriminates_swept_body() {
        assert!(box_gap(8., 0.1, 6., 2.5) > 0.);
        assert!(box_gap(1., 3.0, 6., 2.5) > 0.);
        assert!(box_gap(-1., 2.0, 6., 2.5) < 0.);
        assert_eq!(box_gap(-6., 2.5, 6., 2.5), 0.);
    }
}
