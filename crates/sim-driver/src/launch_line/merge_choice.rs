//! Deciding to stay on the grid ribbon is separate from releasing an existing brake.
//! Compare the actual observed traffic on the two routes. The usual following, braking,
//! right-of-way and further release checks remain in force on the selected route.
use crate::driver::DriverObservation;
use crate::interaction::{
    assess_with_fix, brake_accel, GapFix, PathCtx, IN_PATH_MARGIN_M, SIDE_CLEARANCE_M,
};
use crate::lateral::{LaneMerge, LanePath, LateralPath};
use crate::perception::PerceivedSelf;
use crate::planner::offset_transition_length;
use crate::predictive::PredictCtx;
use crate::traffic_gate::projected_half_extents;
use crate::traffic_view::TrafficView;
use crate::SIM_DT;
use sim_line::PerformanceEnvelope;
use sim_math::DetMath;
use sim_vehicle::VehicleParams;

/// Bound the peer from the common Formula class specification, not the ego's
/// current fuel, tyre grip, loss of power or pedal position. This is deliberately
/// the product of maxima (not an interpolated point on the torque curve), with
/// no drag/driveline loss or traction cap. Not appropriate for a mixed grid.
pub(crate) fn peer_power_per_kg(p: &VehicleParams) -> f64 {
    let peak = p
        .engine
        .torque_curve
        .iter()
        .map(|pt| pt[1])
        .fold(0.0_f64, f64::max);
    (p.engine.max_rpm * peak) * (std::f64::consts::TAU / 60.) / p.mass.total_kg
}
fn peer_bounds(ds: f64, v: f64, t: f64, d: f64, power_mass: f64) -> (f64, f64) {
    let u = v.max(0.);
    // Lower bound assumes an immediately stopped car. Upper bound integrates
    // power while ignoring friction and adding maximum possible downhill gravity.
    let bound = (u * u + 2. * power_mass * t).sqrt().max(u);
    (
        ds + v.min(0.) * t - d,
        ds + bound * t + 0.5 * 9.81 * t * t - d,
    )
}
fn crosses(lo: f64, hi: f64, el: f64, from: f64, to: f64, y: f64, hw: f64) -> bool {
    lo < el && hi > -el && y + hw > from && y - hw < to
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn prefer_ribbon(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    own: &PerceivedSelf,
    lane: LanePath,
    env: &PerformanceEnvelope,
    reaction: f64,
    braking_skill: f64,
    a_brake: f64,
    a_straight: f64,
    tau: f64,
    pred: &PredictCtx<'_>,
    fix: GapFix<'_>,
    peer_power: f64,
) -> bool {
    if lane.merge.is_some() || !own.within_limits {
        return false;
    }
    let track = obs.track;
    let at = track.wrap_s(own.s);
    let v = own.speed.max(0.);
    let x = lane.x(track, at);
    let span = offset_transition_length(lane.g(x).0.abs(), v, reaction, env);
    let mut joined = lane;
    joined.merge = Some(LaneMerge {
        x_m: x,
        l_m: span,
        target: 0.,
    });
    let ribbon = LateralPath::Lane(lane);
    let assess = |p: &LateralPath| {
        let line = |s: f64| obs.trajectory.t_at(s);
        let target = |s: f64| line(s) + p.dt(track, s);
        let transition = |d: f64| offset_transition_length(d, v, reaction, env);
        assess_with_fix(
            view.relative_cars(track),
            v,
            a_brake,
            a_straight,
            tau,
            &PathCtx {
                track,
                ego_s: own.s,
                ego_t: own.t,
                ego_speed: v,
                ego_half_length: obs.ego_half_length,
                ego_half_width: obs.ego_half_width,
                planned_t: &target,
                line_t: &line,
                transition_len: &transition,
                release_predicted: None,
            },
            Some(pred),
            None,
            None,
            fix,
        )
    };
    let after = assess(&LateralPath::Lane(joined));
    let Some(peer) = after.v_safe_car.and_then(|i| view.car(i, track)) else {
        return false;
    };
    let Some(age) = view.snapshot().age_ticks() else {
        return false;
    };
    let h = reaction + age as f64 * SIM_DT + SIM_DT;
    let kp = ribbon.kappa_path(track, obs.trajectory, at);
    let a = env
        .drive_accel(v, track.frame_at(at).banking, 1., kp)
        .max(0.);
    let maxv = (v + a * h).min(obs.speed_profile.v_at(at));
    if peer.ds <= 0.
        || peer.s_dot <= 1.
        || peer.s_dot > v + a * h
        || (own.t - peer.t).abs() <= obs.ego_half_width + peer.half_width
        || after.v_safe >= maxv
    {
        return false;
    }
    let held = assess(&ribbon);
    if held.v_safe.min(maxv) - after.v_safe.min(maxv) <= a * SIM_DT {
        return false;
    }
    let reserve =
        (own.t - (obs.trajectory.t_at(at) + ribbon.dt(track, at))).abs() + IN_PATH_MARGIN_M;
    let dt = h / 8.;
    // A local, sampled check over the next observation and response, not a
    // guarantee about every opponent's future. Never disables the collision system.
    for input in [-1_i32, 0, 1] {
        let (mut s, mut u) = (0., v);
        for j in 0..=8 {
            let t = j as f64 * dt;
            let st = track.wrap_s(at + s);
            let frame = track.frame_at(st);
            let y = obs.trajectory.t_at(st) + ribbon.dt(track, st);
            let k = ribbon.kappa_path(track, obs.trajectory, st);
            let yaw = obs.trajectory.heading_offset_at(st) + ribbon.dt1(track, st).datan();
            let (l, w) = projected_half_extents(obs.ego_half_length, obs.ego_half_width, yaw);
            let (right, left) = obs.corridor.white_bounds(st);
            let pad = (w - obs.ego_half_width).max(0.) + reserve;
            if y - pad < right
                || y + pad > left
                || u * u * k.abs() > env.max_lat_accel(u, frame.banking, 1., k.signum())
            {
                return false;
            }
            for c in view.relative_cars(track) {
                let (cl, cw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
                let (lo, hi) = peer_bounds(c.ds, c.s_dot, t, s, peer_power);
                let p = c.t + c.t_dot * t;
                let q = c.t + c.s_dot * c.yaw_rel.dsin() * t;
                if crosses(
                    lo,
                    hi,
                    l + cl + reserve,
                    c.t.min(p).min(q),
                    c.t.max(p).max(q),
                    y,
                    w + cw + SIDE_CLEARANCE_M + reserve,
                ) {
                    return false;
                }
            }
            if j < 8 {
                let a = match input {
                    1 => env.drive_accel(u, frame.banking, 1., k).max(0.),
                    -1 => -brake_accel(env, u, k, braking_skill, obs.own_aero_wake),
                    _ => 0.,
                };
                let next = (u + a * dt).max(0.);
                s += 0.5 * (u + next) * dt;
                u = next;
            }
        }
    }
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_reaching_rear_is_not_an_open_slot() {
        let (lo, hi) = peer_bounds(-11., 26., 0.55, 14., 1000.);
        assert!(crosses(lo, hi, 5.6, -0.4, 0.5, 0., 2.5));
        assert!(!crosses(lo, hi, 5.6, -6., -4., 0., 2.5));
    }
    #[test]
    fn sideways_and_stopping_cars_are_not_excluded() {
        let (lo, hi) = peer_bounds(18., 24., 0.55, 14., 1000.);
        assert!(crosses(lo, hi, 5.5, -2., 1., 2., 2.3));
        assert!(!crosses(lo, hi, 5.5, -6., -4., 2., 2.3));
    }
    #[test]
    fn fuel_and_grip_do_not_shrink_nominal_power_bound() {
        assert!(
            peer_bounds(-9., 22., 0.45, 13., 1200.).1 > peer_bounds(-9., 22., 0.45, 13., 800.).1
        );
    }
}
