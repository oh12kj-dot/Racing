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


/// QA: only check an independent slot at the proposed solo-line join.
/// No pack coordination, throttle/brake override, or guesses about private intent.
pub(crate) fn recoverable_slot(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    own: &PerceivedSelf,
    lane: &LanePath,
    envelope: &PerformanceEnvelope,
    reaction: f64,
) -> bool {
    let track = obs.track;
    let s = track.wrap_s(own.s);
    let v = own.speed;
    let x = lane.x(track, s);
    let (el, ew, _) = ego_body(obs, own);
    let length = offset_transition_length(lane.g(x).0.abs(), v, reaction, envelope);
    let horizon = length / v.max(1.0);
    if v < 20.0 || horizon > 3.0 || track.signed_delta_s(0.0, s) > 650.0 {
        return true;
    }
    let keep_legal = [0., 0.25, 0.5, 0.75, 1.].into_iter().all(|u| {
        let ds = length * u;
        let at = track.wrap_s(s + ds);
        let (lo, hi) = obs.corridor.white_bounds(at);
        let y = lane.lane_t(x + ds);
        let heading = obs.trajectory.heading_offset_at(at) + lane.g(x + ds).1.datan();
        let pad = el * heading.dsin().abs() + (own.t - lane.lane_t(x)).abs();
        y >= lo + pad && y <= hi - pad
    });
    // No "hold forever": if this locally known continuation cannot recover,
    // leave existing merge/traffic law in command.
    if !keep_legal {
        return true;
    }
    // Analysis only: emit both full candidate routes and the observed traffic
    // for the requested exact closure witness; no new driving behavior.
    if std::env::var_os("SIM_QA_GATE_CAPTURE").is_some()
        && ((obs.ego_id==22 && (1280..=1300).contains(&obs.sim_tick))
            || (obs.ego_id==16 && (1230..=1245).contains(&obs.sim_tick))) {
        let peers: Vec<_> = view.relative_cars(track)
            .map(|p|(p.id+1,p.ds,p.t,p.s_dot,p.t_dot,p.yaw_rel,p.half_length,p.half_width)).collect();
        eprintln!("gateobs {} own={} {s:.6} {:.6} {:.6} {length:.6} {peers:?}",obs.sim_tick,obs.ego_id+1,own.t,own.speed);
        let mut entered = *lane;
        entered.merge=Some(LaneMerge {x_m:x,l_m:length,target:0.0});
        let hold=LateralPath::Lane(*lane);
        let merge=LateralPath::Lane(entered);
        for ds in 0..=320 {
            let station=track.wrap_s(s+ds as f64);
            let (lo,hi)=obs.corridor.white_bounds(station);
            let tr=obs.trajectory;
            let bank=track.frame_at(station).banking;
            let lat=[35.,45.,55.,65.,75.].map(|z| envelope.max_lat_accel(z,bank,1.0,1.0).min(envelope.max_lat_accel(z,bank,1.0,-1.0)));
            eprintln!("gateline {} own={} {ds} {station:.6} {lo:.6} {hi:.6} {:.8} {:.8} {:.8} {:.8} {:.8} {:.8} {:.8} {lat:?}",
                obs.sim_tick,obs.ego_id+1,tr.t_at(station),tr.heading_offset_at(station),tr.curvature_at(station),
                hold.dt(track,station),hold.dt2(track,station),merge.dt(track,station),merge.dt2(track,station));
        }
    }
    // Require forward and rear reaction space at the transition end,
    // not a global fixed distance or the assumption a parallel peer will merge.
    view.relative_cars(track).all(|car| {
        let (cl, cw) = body(&car);
        let peer_v = car.s_dot.max(0.0);
        let peer_ds = car.ds + peer_v * horizon;
        let relative = peer_ds - length;
        let along = obs.trajectory.t_at(track.wrap_s(s + peer_ds));
        let room = el + cl + v.max(peer_v) * reaction;
        let side = (along - lateral_at(&car, horizon)).abs();
        let pass = relative.abs() > room || side > ew + cw + SIDE_CLEARANCE_M;
        if !pass && std::env::var_os("SIM_QA_UPSTREAM_TRACE").is_some() {
            eprintln!("veto {} own={} peer={} s={s:.4} ego_y={:.4} ego_v={v:.4} ds={:.4} peer_y={:.4} peer_v={peer_v:.4} peer_dy={:.4} h={horizon:.4} len={length:.4} relative={relative:.4} room={room:.4} side={side:.4} side_min={:.4}",
                obs.sim_tick,obs.ego_id+1,car.id+1,own.t,car.ds,car.t,car.t_dot,ew+cw+SIDE_CLEARANCE_M);
        }
        pass
    })
}


/// QA transaction: replace a crossing already in progress only with a full,
/// C2-capable legal continuation on the approach side of the conflicting peer.
/// Track occupants come solely from the delayed view, never another driver plan.
pub(crate) fn guarded_scenario_return(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    own: &PerceivedSelf,
    active: LateralPath,
    envelope: &PerformanceEnvelope,
    reaction: f64,
) -> Option<LateralPath> {
    use crate::lateral::{check_geometry, GeometryCtx, KnotTable, SettlingPath};
    let LateralPath::Offset(offset) = active else { return None; };
    let track = obs.track;
    let s = track.wrap_s(own.s);
    if offset.target != 0.0 || offset.start_offset == 0.0 || offset.is_complete(track, s) || own.speed < 12.0 {
        return None;
    }
    let (el, ew, _) = ego_body(obs, own);
    let v = own.speed;
    let phase = Sweep::Return(own.t - (obs.trajectory.t_at(s) + active.dt(track, s)));
    let actual_y = |path: &LateralPath, ds: f64| {
        let at = track.wrap_s(s + ds);
        obs.trajectory.t_at(at) + path.dt(track, at)
    };
    // Longitudinal padding in sweep_clear includes a reaction horizon; use
    // planned time-to-complete to avoid summing distances from different ticks.
    let horizon = (offset.l_trans / v).min(MAX_LOOK_S);
    let side_peer = view.relative_cars(track).find(|peer| {
        peer.ds <= el + peer.half_length
            && (peer.t-own.t).abs() > ew + peer.half_width
            && !sweep_clear(peer, (el,ew), v, horizon, phase, |ds| actual_y(&active, ds))
    })?;
    let table = KnotTable::for_corridor(track, obs.corridor);
    let geo = GeometryCtx::from_table(track, obs.corridor, obs.trajectory, envelope,
        2.0*obs.ego_half_length, 2.0*obs.ego_half_width, &table);
    let approach = (side_peer.t - own.t).signum();
    let (_, cw)=body(&side_peer);
    let y = active.dt(track, s);
    let d = active.dt1(track, s);
    let e = active.dt2(track, s);
    let mut count=[0,0,0,0];
    for duration in [horizon, (horizon+reaction)*0.75, (horizon+reaction)*0.50] {
        let h = duration * v;
        let at = track.wrap_s(s+h);
        // Endpoint in absolute track coordinates; the reference moves toward
        // the peer here, so retaining the old numeric offset is not a hold.
        let target_abs = lateral_at(&side_peer, duration) - approach*(ew+cw+2.0*SIDE_CLEARANCE_M);
        let target = target_abs - obs.trajectory.t_at(at);
        let Some(r5b) = crate::r5b::R5b::build_handoff(y,d,e,target,h,horizon*v+reaction*v,SIDE_CLEARANCE_M) else { count[0]+=1; continue; };
        let Some(settle) = SettlingPath::new_handoff(s,r5b) else { continue; };
        let new = LateralPath::Settling(settle);
        if !check_geometry(&geo, v, &new, s, horizon*v).pass { count[1]+=1; continue; }
        if !view.relative_cars(track).all(|peer|
            sweep_clear(&peer, (el,ew), v, horizon, phase, |ds| actual_y(&new, ds))) {
            count[2]+=1;
            continue;
        }
        if std::env::var_os("SIM_QA_TRACE_MERGE").is_some() {
            eprintln!("return-hold {} {} s={s} peer={} span={h} target={target}",obs.sim_tick,obs.ego_id+1,side_peer.id+1);
        }
        return Some(new);
    }
    if std::env::var_os("SIM_QA_TRACE_MERGE").is_some() {
        eprintln!("return-veto {} {} s={s} peer={} fail={count:?}",obs.sim_tick,obs.ego_id+1,side_peer.id+1);
    }
    None
}


/// Narrow QA branch: certify a coasting max speed jointly with a C2 path.
/// Initial chooser sees only delayed driver perception and admissible bounds.
pub(crate) fn early_capacity_coast(
    obs: &DriverObservation<'_>, view: &TrafficView, own: &PerceivedSelf,
    lane: LanePath, env: &PerformanceEnvelope, reaction: f64,
) -> Option<(LateralPath, f64)> {
    use crate::lateral::{point_gates, GeometryCtx, KnotTable, SettlingPath};
    let speed = own.speed;
    if speed <= 25.0 || lane.merge.is_some() { return None; }
    let track=obs.track;
    let s=track.wrap_s(own.s);
    let old=LateralPath::Lane(lane);
    let peers: Vec<_>=view.relative_cars(track).filter(|p|
        p.ds >= -2.0*speed && p.ds <= 5.0*speed).collect();
    if peers.is_empty() { return None; }
    let (el,ew,_)=ego_body(obs,own);
    let needs_brake: std::collections::HashSet<_> = peers.iter().filter(|c|
        peers.iter().any(|p| 0.0<p.ds-c.ds && p.ds-c.ds < (0.8*c.s_dot).max(18.0)
            && (p.t-c.t).abs()<2.5 && p.s_dot<c.s_dot-2.0)
    ).map(|c|c.id).collect();
    let peer_paths = |c: &PerceivedCar, t: f64| {
        let slow=needs_brake.contains(&c.id);
        let z=(t-0.2).max(0.0);
        let rz=z.min(3.0/11.0);
        let after=(z-rz).max(0.0);
        let loss=(11.0/6.0)*rz*rz*rz + (5.5*rz*rz)*after + 1.5*after*after;
        [
            (c.ds+c.s_dot*t, c.t+(c.t_dot*0.55*(1.0-(-t/0.55).exp())).clamp(-2.5,2.5)),
            (c.ds+c.s_dot*t-if slow {loss} else {0.0}, c.t+(c.t_dot*0.85*(1.0-(-t/0.85).exp())).clamp(-2.5,2.5)),
        ]
    };
    let eval = |p:&LateralPath, decel: f64, geo: Option<&GeometryCtx<'_>>| {
        for n in 0..=72 {
            let t=4.8*n as f64/72.0;
            let z=(t-reaction).max(0.0);
            let r=z.min(decel/9.0);
            let a=(z-r).max(0.0);
            let dv=4.5*r*r+decel*a;
            let ds=(speed*t - (1.5*r.powi(3)+4.5*r*r*a+0.5*decel*a*a)).max(0.0);
            let v=(speed-dv).max(0.0);
            let at=track.wrap_s(s+ds);
            let y=obs.trajectory.t_at(at)+p.dt(track,at);
            let angle=obs.trajectory.heading_offset_at(at)+p.dt1(track,at).datan();
            let (body_l,body_w)=projected_half_extents(obs.ego_half_length,obs.ego_half_width,angle);
            // Same longitudinal and lateral pads as the offline gate; no hard pedal overrides.
            if peers.iter().any(|c| {
                let (cl,cw)=body(c);
                peer_paths(c,t).into_iter().any(|(x,yc)| {
                    (x-ds).abs() < body_l+cl+0.20*v && (yc-y).abs()<body_w+cw+SIDE_CLEARANCE_M
                })
            }) { return false; }
            if geo.is_some_and(|g| !point_gates(g,v,at,p.dt(track,at),p.dt1(track,at),p.dt2(track,at)).passes()) {
                return false;
            }
        }
        true
    };
    // A compatible hold already exists; don't change lane or pace just
    // because a second plausible path can be manufactured.
    if [0.0,3.0,6.0].iter().any(|&a| eval(&old,a,None)) { return None; }
    let table=KnotTable::for_corridor(track,obs.corridor);
    let geo=GeometryCtx::from_table(track,obs.corridor,obs.trajectory,env,2.0*obs.ego_half_length,
        2.0*obs.ego_half_width,&table);
    let (q,d,e)=(old.dt(track,s),old.dt1(track,s),old.dt2(track,s));
    for t in [1.4,1.8,2.2,2.6,3.0,3.4] {
        let h=t*speed;
        let at=track.wrap_s(s+h);
        let (lo,hi)=obs.corridor.white_bounds(at);
        let mut left=lo+0.35;
        let mut right=hi-0.35;
        // Keep on the physically approached side of a peer strip by using
        // the measured route before the proposed transfer as tie-breaker.
        let mut cuts=Vec::new();
        for c in &peers {
            let (cl,cw)=body(c);
            for (x,y) in peer_paths(c,t) {
                if (x-h).abs() < el+cl+0.2*speed {
                    let z=ew+cw+SIDE_CLEARANCE_M;
                    cuts.push((y-z,y+z));
                }
            }
        }
        cuts.sort_by(|a,b|a.0.total_cmp(&b.0));
        let mut strips=Vec::new();
        for (a,b) in cuts {
            if a>left { strips.push((left,a.min(right))); }
            left=left.max(b);
            if left>=right { break; }
        }
        if left<right { strips.push((left,right)); }
        for (a,b) in strips {
            if b-a<0.26 { continue; }
            let physical_hold=obs.trajectory.t_at(at)+old.dt(track,at);
            for y in [own.t.clamp(a+0.13,b-0.13), physical_hold.clamp(a+0.13,b-0.13),0.5*(a+b)] {
                let target=y-obs.trajectory.t_at(at);
                if (target-old.dt(track,at)).abs()<SIDE_CLEARANCE_M { continue; }
                let Some(coeff)=crate::r5b::R5b::build_handoff(q,d,e,target,h,h,SIDE_CLEARANCE_M) else { continue; };
                let Some(settle)=SettlingPath::new_handoff(s,coeff) else { continue; };
                let candidate=LateralPath::Settling(settle);
                // More braking remains available; candidate must remain viable
                // in separately checked coast and conservative decel profiles.
                if [0.0,3.0,6.0].iter().all(|&a| eval(&candidate,a,Some(&geo))) {
                    return Some((candidate,speed));
                }
            }
        }
    }
    None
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
