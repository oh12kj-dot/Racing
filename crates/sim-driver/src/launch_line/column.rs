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
) -> Option<LanePath> {
    if lane.merge.is_some() || lane.extended || !own.within_limits {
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
            c.ds > el + cl + closing * age
                && closing > SIDE_LOOK_CLOSING_MPS
                && c.s_dot > 0.0
                && c.yaw_rel.abs() < YAW_LIMIT_RAD
                && c.ds - el - cl + Q_OVERLAP_M <= horizon * closing
                && (c.t - line(c.ds)).abs() < ew + cw + IN_PATH_MARGIN_M
                && (own.t - c.t) * side > ew + cw + SIDE_CLEARANCE_M + error
        })
        .min_by(|a, b| a.ds.total_cmp(&b.ds))?;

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
        return None;
    }
    let mut alt = lane;
    alt.extend_column(first, length, hold, x + end, track, obs.corridor);
    let path = LateralPath::Lane(alt);
    if !feasible(obs, envelope, own, &lane, &path, length, end) {
        return None;
    }
    view.relative_cars(track)
        .all(|car| {
            sweep_clear(&car, (el, ew), v, horizon, Sweep::Extend(error), |ds| {
                line(ds) + path.dt(track, track.wrap_s(s + ds))
            })
        })
        .then_some(alt)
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
