//! First release from a paired grid. If a car already occupies the solo line,
//! use the visible shoulder to challenge it instead of aiming for its tail.
//! Follow, yield and braking bounds still apply; the only additional
//! speed bound protects a closing shoulder. No lane or time is forced.
use crate::driver::{DriverObservation, START_T_LAG_S};
use crate::interaction::{IN_PATH_MARGIN_M, Q_OVERLAP_M, SIDE_CLEARANCE_M};
use crate::lateral::{LaneMerge, LanePath, LateralPath};
use crate::perception::{PerceivedCar, PerceivedSelf};
use crate::planner::{offset_transition_length, OffsetPath, A_LONG_BOUND_MPS2};
use crate::traffic_gate::projected_half_extents;
use crate::traffic_view::TrafficView;
use sim_line::PerformanceEnvelope;
use sim_math::DetMath;

/// Look beyond the immediate beside window for a second slower rival.
/// Once the first overlap is imminent this applies to the occupied
/// shoulder, not a car further along the solo trajectory.
const SLOT_S: f64 = 0.5;
const YAW_LIMIT_RAD: f64 = 0.08;
const TRACKING_RESERVE_M: f64 = 0.25;

/// Only challenge a car actually covering the destination. Undoing a closing
/// move must not rely on catching it instantly or on predicting a pass.
fn open_slot_target(
    lead: &PerceivedCar,
    gap: f64,
    speed: f64,
    widths: f64,
    signed_lead_offset: f64,
) -> Option<f64> {
    if gap < 3.0 + 1.5 * (speed - lead.s_dot).max(0.0)
        || lead.s_dot > speed
        || lead.yaw_rel.abs() > YAW_LIMIT_RAD
    {
        return None;
    }
    // One body-width plus normal clearance and a tracking reserve.
    Some(widths + (SIDE_CLEARANCE_M + TRACKING_RESERVE_M) + signed_lead_offset.max(0.0))
}

/// Check what is happening, not just whether an ideal flat-out pass
/// might be possible. A car already opening the gap is not a target.
/// Given the available acceleration after the reaction delay, can the nose reach the
/// existing qualifying-overlap threshold? The rival need not slow down.
/// This is only an opportunity test, never a speed or right-of-way grant.
fn can_challenge(
    gap: f64,
    speed: f64,
    rival_speed: f64,
    horizon: f64,
    reaction: f64,
    drive: f64,
    profile: f64,
) -> bool {
    if speed - rival_speed <= crate::interaction::SIDE_LOOK_CLOSING_MPS {
        return false;
    }
    let powered = (horizon - reaction).max(0.0);
    let end_speed = (speed + drive * powered).min(profile);
    let close = (speed - rival_speed) * horizon + (end_speed - speed) * powered * 0.5;
    close >= gap + Q_OVERLAP_M
}

/// A faster car behind or a slowing rival just ahead may consume the
/// shoulder while we are leaving the grid. Use the observed lateral drift
/// as well as the current position; never rely on their planned route.
fn occupied(
    car: &PerceivedCar,
    speed: f64,
    half_extents: (f64, f64),
    horizon: f64,
    sweep: (f64, f64),
    imminent: bool,
    signed_offset: impl Fn(f64, f64) -> f64,
) -> bool {
    let (length, widths) = half_extents;
    let end_gap = car.ds + (car.s_dot - speed) * horizon;
    let reach = length + START_T_LAG_S * speed;
    let slot = length + SLOT_S * speed;
    if car.ds.min(end_gap) > slot || car.ds.max(end_gap) < -reach {
        return false;
    }
    let y0 = signed_offset(car.ds, car.t);
    let y1 = signed_offset(
        car.ds + car.s_dot * horizon,
        car.t + (car.t_dot * horizon).clamp(-1.0, 1.0),
    );
    let pad = widths + IN_PATH_MARGIN_M;
    let (target, start) = sweep;
    // A further rival occupying or entering the shoulder matters even when
    // the first two are abreast. If we have yet to draw alongside,
    // also leave a usable slot behind a slower car on the solo line.
    let front = if (!imminent || y0.max(y1) + pad >= target)
        && car.s_dot <= speed + crate::interaction::SIDE_LOOK_CLOSING_MPS
    {
        slot
    } else {
        reach
    };
    if car.ds.min(end_gap) > front {
        return false;
    }
    y0.max(y1) >= -pad && y0.min(y1) <= start + pad
}

/// Ordinary merge strip to screen. Formula requires a blocked, contested lane.
#[derive(Clone, Copy)]
pub(crate) enum Slot {
    Road(Option<(f64, f64)>),
    Column((f64, f64)),
}

/// A sampled overlap does not necessarily still contain a leading car.
/// Require a real overlap in the sample and reject a rival predicted
/// to be behind us by actuation. This only vetoes a move; the ordinary
/// minimum beside window and body-clearance checks still apply.
fn column_overlap(ds: f64, length: f64, closing: f64, age_ticks: u64) -> bool {
    let elapsed = age_ticks as f64 * crate::SIM_DT;
    ds <= length && ds > closing * elapsed
}

/// A third car somewhere ahead is not sufficient. Even without adding power,
/// can our rear clear the first car, and will the next one occupy the same
/// merge window during the remaining lookahead? This is a reason to choose
/// a shoulder, not evidence that this shoulder is safe.
fn covers_return(
    lead: &PerceivedCar,
    next: &PerceivedCar,
    own_l: f64,
    speed: f64,
    horizon: f64,
) -> bool {
    let closing = speed - lead.s_dot;
    if closing <= 0.0
        || lead.s_dot <= 0.0
        || next.s_dot <= 0.0
        || next.ds <= lead.ds
        || speed - next.s_dot <= crate::interaction::SIDE_LOOK_CLOSING_MPS
    {
        return false;
    }
    let (lead_l, _) = projected_half_extents(lead.half_length, lead.half_width, lead.yaw_rel);
    let (next_l, _) = projected_half_extents(next.half_length, next.half_width, next.yaw_rel);
    let clear_at = (lead.ds + own_l + lead_l + crate::interaction::D0_M) / closing;
    let window = own_l + next_l + speed * START_T_LAG_S;
    clear_at <= horizon
        && next.ds + (next.s_dot - speed) * horizon <= window
        && next.ds + (next.s_dot - speed) * clear_at >= -window
}

/// Evaluate an alternative to an immediate return to the solo line.
/// If it fails, ordinary safe-merge permission remains mandatory.
pub(crate) fn choose(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    own: &PerceivedSelf,
    lane: &LanePath,
    envelope: &PerformanceEnvelope,
    reaction: f64,
    slot: Slot,
) -> Option<f64> {
    let column = matches!(slot, Slot::Column(_));
    let blocked_span = match slot {
        Slot::Road(span) => span,
        Slot::Column(span) => Some(span),
    };
    let track = obs.track;
    let s = track.wrap_s(own.s);
    let x = lane.x(track, s);
    let ref_t = |at: f64| obs.trajectory.t_at(track.wrap_s(at));
    let speed = own.speed.max(0.0);
    let current = own.t - ref_t(s);
    let g = lane.g(x).0;
    if speed <= 0.0 || !own.within_limits || g.abs() < 1.0 || (current - g).abs() > 0.55 {
        return None;
    }
    let side = g.signum();
    let lead = view
        .relative_cars(track)
        .filter(|c| {
            let gap = c.ds - obs.ego_half_length - c.half_length;
            (if blocked_span.is_some() {
                c.ds > 0.0
            } else {
                gap > 0.0
            }) && gap < 1.05 * speed
                && (c.t - ref_t(s + c.ds)).abs()
                    < obs.ego_half_width + c.half_width + IN_PATH_MARGIN_M
        })
        .min_by(|a, b| a.ds.total_cmp(&b.ds))?;
    let (own_l, own_w) = if column {
        projected_half_extents(
            obs.ego_half_length,
            obs.ego_half_width,
            own.heading_error + obs.trajectory.heading_offset_at(s),
        )
    } else {
        (obs.ego_half_length, obs.ego_half_width)
    };
    let body = |c: &PerceivedCar| {
        if column {
            projected_half_extents(c.half_length, c.half_width, c.yaw_rel)
        } else {
            (c.half_length, c.half_width)
        }
    };
    let (lead_l, lead_w) = body(&lead);
    // A column extension is for a real overlapping battle, not a dive
    // towards a presently clear rear bumper.
    if column
        && !column_overlap(
            lead.ds,
            own_l + lead_l,
            speed - lead.s_dot,
            view.snapshot().age_ticks()?,
        )
    {
        return None;
    }
    let widths = own_w + lead_w;
    let gap = lead.ds - obs.ego_half_length - lead.half_length;
    // Once our nose is already past the rival's centre, this is
    // an existing side-by-side fight, not a new challenge. Leave
    // the ordinary alongside release in charge rather than edging
    // towards their door. Also reject a car about to fall behind.
    let peer = (lead.t - ref_t(s + lead.ds)) * side;
    if lead.ds
        <= obs
            .ego_half_length
            .max((speed - lead.s_dot) * START_T_LAG_S)
        || peer.abs() > lead.half_width
    {
        return None;
    }
    let q = if let Some(span) = blocked_span {
        // The road policy is a one-opponent challenge. The column case
        // tests each obstruction against the actual alternative path below.
        if (own.t - lead.t) * side < widths + SIDE_CLEARANCE_M
            || lead.yaw_rel.abs() > YAW_LIMIT_RAD
            || speed <= lead.s_dot
            || (!column
                && !crate::driver::start_merge_clear(
                    speed,
                    obs.ego_half_length,
                    obs.ego_half_width,
                    span,
                    view.relative_cars(track).filter(|car| car.id != lead.id),
                ))
        {
            return None;
        }
        widths + SIDE_CLEARANCE_M + TRACKING_RESERVE_M + peer.max(0.0)
    } else {
        open_slot_target(&lead, gap, speed, widths, peer)?
    };
    // No cross-grid move. A challenge is a continuation on our present
    // shoulder, never a fresh lane change out of a tightly packed bunch.
    if lane.staggered.unwrap_or(lane.t_lane) * side < 0.0 || g.abs().min(current * side) < q {
        return None;
    }
    let target = side * q;
    // Preserve the original full lane-release duration. The planner
    // uses this same length, not a shorter lane-to-shoulder transition.
    let length = offset_transition_length(g.abs(), speed, reaction, envelope);
    let horizon = (length / speed).min(2.5);
    // Check the same easing the planner uses, including the underlying
    // moving column. Its endpoints alone cannot prove that its middle
    // never crosses another lane. Also screen the ordinary way back.
    let mut chosen = *lane;
    chosen.merge = Some(LaneMerge {
        x_m: x,
        l_m: length,
        target,
    });
    if chosen.staggered.is_some() {
        let (ok, c) = chosen.closes_monotone();
        eprintln!("probe_s52 x={:.3} lead={} ok={} {:?}",x,lead.id,ok,c);
        if !ok { return None; }
    }
    let plan = LateralPath::Lane(chosen);
    let tracking_error = ((g - current) * side).max(0.0);
    // The existing overlap can be continued only within its own clear
    // shoulder. A forward car on this same shoulder cannot be treated as
    // an unavailable merge door on the other side. Check the exact path
    // through modest ordinary lead braking before spending the gap.
    static FORWARD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if lane.staggered.is_some()
        && *FORWARD.get_or_init(|| std::env::var_os("RACING_TRY_CONTINUATION_RUNWAY").is_some())
    {
        let age=view.snapshot().age_ticks()? as f64*crate::SIM_DT;
        let react=age+reaction;
        let delta=current-g;
        for c in view.relative_cars(track).filter(|c|c.id!=lead.id && c.ds>0.0) {
            let (cl,cw)=body(&c);
            let guard=own_l+cl+speed*react;
            let ds0=c.ds;
            for k in 0..=16 {
                let dt=horizon*f64::from(k)/16.;
                let travel=speed*dt;
                let x=track.wrap_s(s+travel);
                let t=ref_t(s+travel)+plan.dt(track,x)+delta;
                let dtc=dt.min(c.s_dot.max(0.)/crate::interaction::LOOK_REF_DECEL_MPS2);
                let ds=ds0+c.s_dot*dtc-0.5*crate::interaction::LOOK_REF_DECEL_MPS2*dtc*dtc-travel;
                let ct=c.t+(c.t_dot*dt).clamp(-1.,1.);
                if ds>=-own_l-cl && ds<guard && (ct-t).abs()<own_w+cw+SIDE_CLEARANCE_M {
                    if std::env::var_os("RACING_TRACE_OPENING_RUNWAY").is_some() {
                        eprintln!("runway_veto {} {} {:.2} {:.2} {:.2} {:.2}",obs.ego_id+1,c.id+1,s,dt,ds,guard);
                    }
                    return None;
                }
            }
        }
    }
    let mut pressure = false;
    for c in view.relative_cars(track).filter(|c| c.id != lead.id) {
        let (other_l, other_w) = body(&c);
        let space = own_w + other_w;
        let relative = |ds: f64, y: f64| (y - ref_t(s + ds)) * side;
        let now = relative(c.ds, c.t);
        let in_column = column
            && now.abs() < space + IN_PATH_MARGIN_M
            && covers_return(&lead, &c, own_l, speed, horizon);
        pressure |= in_column;
        let in_merge = column
            && blocked_span.is_some_and(|span| {
                !crate::driver::start_merge_clear(
                    speed,
                    obs.ego_half_length,
                    obs.ego_half_width,
                    span,
                    std::iter::once(c),
                )
            });
        if !in_merge
            && !occupied(
                &c,
                speed,
                (own_l + other_l, space),
                horizon,
                (q, g.abs()),
                gap <= SLOT_S * (speed - lead.s_dot),
                relative,
            )
        {
            continue;
        }
        // No other traffic gets this exception. A slower member of the
        // column must be on the far side for the entire easing, including
        // the observed lateral drift and current tracking error.
        let guard = space + SIDE_CLEARANCE_M;
        if !in_column
            || c.yaw_rel.abs() > YAW_LIMIT_RAD
            || now > c.half_width
            || (own.t - c.t) * side < guard
        {
            return None;
        }
        let samples = (length / 3.0).ceil() as usize;
        for k in 0..=samples {
            let ds = length * k as f64 / samples as f64;
            let dt = (ds / speed).min(horizon);
            let drift = relative(c.ds + c.s_dot * dt, c.t + (c.t_dot * dt).clamp(-1.0, 1.0));
            let held = plan.dt(track, track.wrap_s(s + ds)) * side - tracking_error;
            if held < now.max(drift) + guard {
                return None;
            }
        }
    }
    if column && !pressure {
        return None;
    }
    if !can_challenge(
        gap,
        speed,
        lead.s_dot,
        horizon,
        reaction,
        envelope.drive_accel(speed, 0.0, 1.0, plan.kappa_path(track, obs.trajectory, s)),
        obs.speed_profile.v_at(track.wrap_s(s + length)),
    ) {
        return None;
    }
    let closing = speed - lead.s_dot;
    let lead_y0 = peer;
    let lead_y1 = side
        * (lead.t + (lead.t_dot * horizon).clamp(-1.0, 1.0)
            - ref_t(s + lead.ds + lead.s_dot * horizon));
    let upper_speed = |ds: f64| (speed * speed + 2.0 * A_LONG_BOUND_MPS2 * ds).sqrt();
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
        let line = ref_t(at);
        let y = line + path.dt(track, at);
        if ds <= length {
            let dt = (ds / speed).min(horizon);
            let lateral = (y - line) * side;
            let held = lateral - tracking_error;
            if blocked_span.is_some() {
                let drift = side
                    * (lead.t + (lead.t_dot * dt).clamp(-1.0, 1.0)
                        - ref_t(s + lead.ds + lead.s_dot * dt));
                if held < lead_y0.max(drift) + widths + SIDE_CLEARANCE_M {
                    return None;
                }
            }
            if ds < length
                && (lateral < widths + 0.05
                    || (gap - closing * dt < speed * START_T_LAG_S
                        && held < lead_y0.max(lead_y1) + widths + IN_PATH_MARGIN_M))
            {
                return None;
            }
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
    if chosen.staggered.is_some() {
        let neighbor:Vec<_>=view.relative_cars(track).filter(|c| c.ds.abs()<100.0).map(|c|(c.id+1,c.ds,c.t,c.s_dot,c.t_dot,c.yaw_rel)).collect();
        eprintln!("grant_detail,{},{:.4},{:.4},{:.4},{},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:?}",obs.ego_id+1,s,own.t,speed,lead.id+1,lead.ds,lead.s_dot,g,current,target,length,horizon,return_length,neighbor);
    }
    Some(target)
}

/// A second car beyond the first may be reachable, but not passable.
/// Continue to close at a recoverable speed if the shoulder disappears
/// before the bodies could be clear of each other. This is not a yield
/// order once alongside and cannot set a target below the rival's pace.
pub(crate) fn closing_cap(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    own: &PerceivedSelf,
    q: f64,
    brake: f64,
    tau: f64,
) -> Option<f64> {
    use crate::interaction::{safe_speed, SIDE_LOOK_CLOSING_MPS, T_SIDE_LOOK_S};
    let side = q.signum();
    let ref_t = |ds: f64| obs.trajectory.t_at(obs.track.wrap_s(own.s + ds));
    let self_q = (own.t - ref_t(0.0)) * side;
    let mut cap = f64::INFINITY;
    for car in view.relative_cars(obs.track) {
        let closing = own.speed - car.s_dot;
        let length = obs.ego_half_length + car.half_length;
        let gap = car.ds - length;
        if gap <= 0.0 || closing <= SIDE_LOOK_CLOSING_MPS || gap > closing * T_SIDE_LOOK_S {
            continue;
        }
        let widths = obs.ego_half_width + car.half_width;
        let peer_q = (car.t - ref_t(car.ds)) * side;
        if self_q - peer_q < widths
            || peer_q.abs() > car.half_width
            || (own.t - car.t) * side <= 0.0
        {
            continue;
        }
        let begin = gap / closing;
        let end = ((gap + 2.0 * length) / closing).min(begin + T_SIDE_LOOK_S);
        let pinches = (0..=10).any(|n| {
            let at = obs
                .track
                .wrap_s(own.s + own.speed * (begin + (end - begin) * n as f64 / 10.0));
            let (right, left) = obs.corridor.white_bounds(at);
            let edge = if side > 0.0 { left } else { right };
            let space = (edge - obs.trajectory.t_at(at)) * side;
            let yaw = obs.trajectory.heading_offset_at(at);
            space
                < widths
                    + SIDE_CLEARANCE_M
                    + peer_q.max(0.0)
                    + obs.ego_half_length * yaw.dsin().abs()
        });
        if pinches {
            cap = cap.min(safe_speed(car.s_dot, gap, own.speed, brake, tau));
        }
    }
    cap.is_finite().then_some(cap)
}

/// A clear slot now need not stay clear. Before joining the solo line
/// check whether a car already on it will reach us from behind while
/// our two bodies still occupy intersecting strips of the route.
pub(crate) fn rear_arrival(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    own: &PerceivedSelf,
    lane: &LanePath,
    envelope: &PerformanceEnvelope,
    reaction: f64,
) -> bool {
    use crate::interaction::{SIDE_LOOK_CLOSING_MPS, T_SIDE_LOOK_S};
    let track = obs.track;
    let s = track.wrap_s(own.s);
    let x = lane.x(track, s);
    let g = lane.g(x).0;
    if own.speed <= 0.0 || g.abs() < obs.ego_half_width {
        return false;
    }
    // A delayed merge can be compressed from both ends: if we're still
    // catching a car in our strip, the closing car on the solo line
    // cannot rely on us matching its pace on return.
    if !view.relative_cars(track).any(|front| {
        front.ds > 0.0
            && front.ds < own.speed * SLOT_S + obs.ego_half_length + front.half_length
            && front.s_dot < own.speed + SIDE_LOOK_CLOSING_MPS
            && (front.t - own.t).abs() < obs.ego_half_width + front.half_width
    }) {
        return false;
    }
    let length = offset_transition_length(g.abs(), own.speed, reaction, envelope);
    let horizon = (length / own.speed).min(T_SIDE_LOOK_S);
    let mut path = *lane;
    path.merge = Some(LaneMerge {
        x_m: x,
        l_m: length,
        target: 0.0,
    });
    let path = LateralPath::Lane(path);
    view.relative_cars(track).any(|car| {
        let closing = car.s_dot - own.speed;
        let gap = -car.ds - obs.ego_half_length - car.half_length;
        if gap <= 0.0 || closing <= SIDE_LOOK_CLOSING_MPS || gap >= horizon * closing {
            return false;
        }
        let peer_q = car.t - obs.trajectory.t_at(track.wrap_s(s + car.ds));
        let widths = obs.ego_half_width + car.half_width;
        if peer_q.abs() > car.half_width || (own.t - car.t).abs() < widths {
            return false;
        }
        let reach = track.wrap_s(s + own.speed * gap / closing);
        (path.dt(track, reach) - peer_q).abs() < widths + IN_PATH_MARGIN_M
    })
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
    fn pressure_must_still_be_ahead_after_the_actual_observation_delay() {
        // Same measured overlap: still ahead at 12 ticks, already behind
        // at 16. A slower closing rate leaves an ordinary challenge.
        assert!(column_overlap(4.056, 5.4, 15.448, 12));
        assert!(!column_overlap(4.056, 5.4, 15.448, 16));
        assert!(column_overlap(4.056, 5.4, 5.0, 16));
        // Never use the forecast to create an overlap from a gap.
        assert!(!column_overlap(5.5, 5.4, 15.448, 16));
    }

    #[test]
    fn only_extend_a_column_that_will_block_the_return_after_real_clearance() {
        let lead = peer(4.2, 0., 32.);
        let next = peer(26., 0., 33.);
        let covers = |a, b, horizon| covers_return(&a, &b, 2.3, 40., horizon);
        assert!(covers(lead, next, 2.5));
        // No space to complete the first pass on observed speeds.
        assert!(!covers(lead, next, 1.));
        assert!(!covers(peer(4.2, 0., 39.), next, 2.5));
        // Trailing, distant, escaping, or already behind by the time
        // we finish passing the first rival: none close the return slot.
        assert!(!covers(lead, peer(-2., 0., 32.), 2.5));
        assert!(!covers(lead, peer(60., 0., 33.), 2.5));
        assert!(!covers(lead, peer(10., 0., 42.), 2.5));
        assert!(!covers(lead, peer(18., 0., 14.), 2.5));
        // Stopped and wrong-way cars belong to hazard handling.
        assert!(!covers(lead, peer(52., 0., 0.), 2.5));
        assert!(!covers(peer(4.2, 0., -5.), next, 2.5));
    }

    #[test]
    fn target_leaves_room_but_does_not_chase_a_faster_or_yawed_rival() {
        let mut lead = peer(25., 0., 39.);
        let target = open_slot_target(&lead, 20., 40., 2., 0.25).unwrap();
        assert!((target - 3.10).abs() < 1e-10);
        assert_eq!(open_slot_target(&lead, 20., 40., 2., -0.25), Some(2.85));
        lead.s_dot = 50.;
        assert!(open_slot_target(&lead, 20., 40., 2., 0.).is_none());
        lead.s_dot = 30.;
        assert!(open_slot_target(&lead, 10., 40., 2., 0.).is_none());
        lead.s_dot = 40.;
        lead.yaw_rel = 0.25;
        assert!(open_slot_target(&lead, 20., 40., 2., 0.).is_none());
    }

    #[test]
    fn do_not_challenge_a_departing_car_on_a_line_we_cannot_reach() {
        // Approaching the tail is not establishing overlap. On a grippy exit
        // a faster car can claim it; a short straight or poor drive cannot.
        assert!(can_challenge(12., 34., 33., 2.5, 0.2, 7., 60.));
        assert!(!can_challenge(12., 34., 33., 2.5, 0.2, 3., 60.));
        assert!(!can_challenge(12., 34., 33., 2.5, 0.2, 7., 40.));
        assert!(!can_challenge(12., 34., 38., 2.5, 0.2, 7., 60.));
        assert!(!can_challenge(12., 34., 34.1, 2.5, 0.2, 9., 60.));
        assert!(!can_challenge(12., 34., 33.9, 2.5, 0.2, 9., 60.));
        assert!(!can_challenge(12., 34., 33., 2.5, 1.0, 7., 60.));
    }

    #[test]
    fn block_a_faster_arrival_from_behind_and_a_lateral_cut_in() {
        let blocks = |c: PerceivedCar| occupied(&c, 40., (4.6, 2.), 2., (2.85, 3.), true, |_, y| y);
        assert!(!blocks(peer(-22., 2., 40.)));
        assert!(blocks(peer(-22., 2., 50.)));
        assert!(blocks(peer(22., 1., 30.)));
        assert!(blocks(peer(21., 2., 40.)));
        assert!(!blocks(peer(21., 2., 42.)));
        assert!(!blocks(peer(21., 0., 40.)));
        let mut crossing = peer(21., 0., 40.);
        crossing.t_dot = 0.4;
        assert!(blocks(crossing));
        crossing.t_dot = -0.4;
        assert!(!blocks(crossing));
        assert!(occupied(
            &peer(21., 0., 40.),
            40.,
            (4.6, 2.),
            2.,
            (2.85, 3.),
            false,
            |_, y| y
        ));
        let mut rival = peer(-2., 6., 40.);
        assert!(!blocks(rival));
        rival.t_dot = -0.8;
        assert!(blocks(rival));
    }
}
