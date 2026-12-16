//! First release from a paired grid. If a car already occupies the solo line,
//! use the visible shoulder to challenge it instead of aiming for its tail.
//! This selects geometry only: all ordinary following, yield, braking and
//! side-clearance laws still apply. There is no lane or time to hold.
use crate::driver::DriverObservation;
use crate::interaction::{IN_PATH_MARGIN_M, SIDE_CLEARANCE_M};
use crate::lateral::{LaneMerge, LanePath, LateralPath};
use crate::perception::{PerceivedCar, PerceivedSelf};
use crate::planner::{offset_transition_length, OffsetPath};
use crate::traffic_view::TrafficView;
use sim_line::PerformanceEnvelope;
use sim_math::DetMath;

/// Only challenge a car actually covering the destination. Undoing a closing
/// move must not rely on catching it instantly or on predicting a pass.
fn challenge(
    lead: &PerceivedCar,
    gap: f64,
    speed: f64,
    widths: f64,
    signed_lead_offset: f64,
) -> Option<f64> {
    if gap < 3.0 + 1.5 * (speed - lead.s_dot).max(0.0)
        || lead.s_dot > 1.18 * speed
        || lead.yaw_rel.abs() > 0.08
    {
        return None;
    }
    // One body-width plus normal clearance and a tracking reserve.
    Some(widths + (SIDE_CLEARANCE_M + 0.25) + signed_lead_offset.max(0.0))
}

/// A faster car behind or a slowing rival just ahead may consume the
/// shoulder while we are leaving the grid. Use the observed lateral drift
/// as well as the current position; never rely on their planned route.
fn occupied(
    car: &PerceivedCar,
    speed: f64,
    length: f64,
    widths: f64,
    horizon: f64,
    sweep: f64,
    signed_offset: impl Fn(f64, f64) -> f64,
) -> bool {
    let end_gap = car.ds + (car.s_dot - speed) * horizon;
    let reach = length + 0.20 * speed;
    if car.ds.min(end_gap) > reach || car.ds.max(end_gap) < -reach {
        return false;
    }
    let y0 = signed_offset(car.ds, car.t);
    let y1 = signed_offset(
        car.ds + car.s_dot * horizon,
        car.t + (car.t_dot * horizon).clamp(-1.0, 1.0),
    );
    let pad = widths + IN_PATH_MARGIN_M;
    y0.max(y1) >= -pad && y0.min(y1) <= sweep + pad
}

/// Called only for a fresh, normally authorised paired merge, before it
/// is committed. A failed check means the regular solo-line release.
pub(crate) fn choose(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    own: &PerceivedSelf,
    lane: &LanePath,
    envelope: &PerformanceEnvelope,
    reaction: f64,
) -> Option<f64> {
    let track = obs.track;
    let s = track.wrap_s(own.s);
    let x = lane.x(track, s);
    let ref_t = |at: f64| obs.trajectory.t_at(track.wrap_s(at));
    let speed = own.speed.max(0.0);
    let current = own.t - ref_t(s);
    let g = lane.g(x).0;
    if !own.within_limits || g.abs() < 1.0 || (current - g).abs() > 0.55 {
        return None;
    }
    let side = g.signum();
    let lead = view
        .relative_cars(track)
        .filter(|c| {
            let gap = c.ds - obs.ego_half_length - c.half_length;
            gap > 0.0 && gap < 1.05 * speed && (c.t - ref_t(s + c.ds)).abs() < c.half_width
        })
        .min_by(|a, b| a.ds.total_cmp(&b.ds))?;
    let widths = obs.ego_half_width + lead.half_width;
    let gap = lead.ds - obs.ego_half_length - lead.half_length;
    let q = challenge(
        &lead,
        gap,
        speed,
        widths,
        (lead.t - ref_t(s + lead.ds)) * side,
    )?;
    // No cross-grid move. A challenge is a continuation on our present
    // shoulder, never a fresh lane change out of a tightly packed bunch.
    if lane.t_lane * side < 0.0 || g.abs().min(current * side) + 1.15 < q {
        return None;
    }
    let target = side * q;
    let length = offset_transition_length(g.abs(), speed, reaction, envelope);
    let horizon = (length / speed).min(2.5);
    if view.relative_cars(track).any(|c| {
        occupied(
            &c,
            speed,
            obs.ego_half_length + c.half_length,
            obs.ego_half_width + c.half_width,
            horizon,
            q.max(g.abs()),
            |ds, y| (y - ref_t(s + ds)) * side,
        )
    }) {
        return None;
    }

    // Check the same easing the planner uses, including the underlying
    // moving column. Its endpoints alone cannot prove that its middle
    // never crosses another lane. Also screen the ordinary way back.
    let mut chosen = *lane;
    chosen.merge = Some(LaneMerge {
        x_m: x,
        l_m: length,
        target,
    });
    let plan = LateralPath::Lane(chosen);
    let upper_speed = |ds: f64| (speed * speed + 2.0 * 9.81 * ds).sqrt();
    let return_length = offset_transition_length(q, upper_speed(length), reaction, envelope);
    let end = length + return_length;
    if x + end >= 0.5 * track.length() {
        return None;
    }
    let returning = LateralPath::Offset(OffsetPath {
        start_s: track.wrap_s(s + length),
        start_offset: target,
        target: 0.0,
        l_trans: return_length,
    });
    let samples = (end / 3.0).ceil() as usize;
    for k in 0..=samples {
        let ds = end * k as f64 / samples as f64;
        let at = track.wrap_s(s + ds);
        let path = if ds < length { &plan } else { &returning };
        let y = ref_t(at) + path.dt(track, at);
        if ds < length && (y - ref_t(at)) * side < widths + 0.05 {
            return None;
        }
        let yaw = obs.trajectory.heading_offset_at(at) + path.dt1(track, at).datan();
        let extra = obs.ego_half_length * yaw.dsin().abs();
        // White bounds already include half the vehicle width.
        let (right, left) = obs.corridor.white_bounds(at);
        let v = upper_speed(ds).min(obs.speed_profile.v_at(at));
        if y < right + extra
            || y > left - extra
            || v * v * path.kappa_path(track, obs.trajectory, at).abs()
                > 0.95 * envelope.max_lat_accel(v, 0.0, 1.0, 1.0)
        {
            return None;
        }
    }
    Some(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(ds: f64, t: f64, speed: f64) -> PerceivedCar {
        PerceivedCar {
            id: 2,
            ds,
            t,
            s_dot: speed,
            t_dot: 0.,
            yaw_rel: 0.,
            half_length: 2.3,
            half_width: 1.,
        }
    }

    #[test]
    fn target_leaves_room_but_does_not_chase_a_faster_or_yawed_rival() {
        let mut lead = peer(25., 0., 42.);
        let target = challenge(&lead, 20., 40., 2., 0.25).unwrap();
        assert!((target - 3.10).abs() < 1e-10);
        assert_eq!(challenge(&lead, 20., 40., 2., -0.25), Some(2.85));
        lead.s_dot = 50.;
        assert!(challenge(&lead, 20., 40., 2., 0.).is_none());
        lead.s_dot = 30.;
        assert!(challenge(&lead, 10., 40., 2., 0.).is_none());
        lead.s_dot = 40.;
        lead.yaw_rel = 0.25;
        assert!(challenge(&lead, 20., 40., 2., 0.).is_none());
    }

    #[test]
    fn block_a_faster_arrival_from_behind_and_a_lateral_cut_in() {
        let blocks = |c: PerceivedCar| occupied(&c, 40., 4.6, 2., 2., 3., |_, y| y);
        assert!(!blocks(peer(-22., 2., 40.)));
        assert!(blocks(peer(-22., 2., 50.)));
        assert!(blocks(peer(22., 1., 30.)));
        let mut rival = peer(-2., 6., 40.);
        assert!(!blocks(rival));
        rival.t_dot = -0.8;
        assert!(blocks(rival));
    }
}
