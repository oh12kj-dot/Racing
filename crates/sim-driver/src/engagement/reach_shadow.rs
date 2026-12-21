//! Offline-only early straight pass reachability. It writes no driver state and
//! does not certify an actuator: the lead acceleration envelope is a hypothesis.
use super::*;
use sim_track::TrackCoord;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug)]
struct Reach {
    ego_v: f64,
    lead_v: f64,
    cap: f64,
    ego_accel: f64,
    lead_accel_upper: f64,
    hard_lead_brake: f64,
    ego_brake_lower: f64,
    gap: f64,
    clearance: f64,
    lateral_dist: f64,
    brake_dist: f64,
    reaction: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Result {
    Approach,
    InitialSafety,
    Gain,
    Abort,
    Viable { gain: f64, travelled: f64, time: f64, hold_dist: f64 },
}

fn step(x: &mut f64, v: &mut f64, a: f64, cap: f64, dt: f64) {
    let v1 = (*v + a * dt).clamp(0.0, cap);
    *x += 0.5 * (*v + v1) * dt;
    *v = v1;
}

fn reach(r: Reach) -> Result {
    const DT: f64 = 0.05;
    let shift_t = r.lateral_dist / r.ego_v;
    let brake_t = r.brake_dist / r.ego_v;
    if shift_t < 0.45 || shift_t > brake_t - 0.65 || !(2.5..=8.5).contains(&brake_t)
        || r.cap < r.ego_v || r.ego_brake_lower <= 0.0
    {
        return Result::Approach;
    }
    let earliest_move = shift_t.max(r.reaction);
    // Emergency branch: the lead may brake immediately while ego is still
    // in its path. The ego coasts during reaction+pedal lag, then brakes.
    // The lane change depends on travelled metres, not elapsed seconds.
    let mut hard_x = 0.0;
    let mut hard_v = r.lead_v;
    let mut evade_x = 0.0;
    let mut evade_v = r.ego_v;
    let mut t = 0.0;
    while evade_x < r.lateral_dist && evade_v > 0.05 && t < 10.0 {
        let a = if t < r.reaction { 0.0 } else { -r.ego_brake_lower };
        step(&mut hard_x, &mut hard_v, -r.hard_lead_brake, r.lead_v, DT);
        step(&mut evade_x, &mut evade_v, a, r.ego_v, DT);
        t += DT;
        if r.gap + hard_x - evade_x < 1.0 {
            return Result::InitialSafety;
        }
    }
    if t >= 10.0 { return Result::InitialSafety; }

    let mut x = 0.0;
    let mut ego = r.ego_v;
    let mut front = r.gap;
    let mut lead = r.lead_v;
    let lead_cap = (r.cap + 2.0).max(lead);
    let mut follow_x = 0.0;
    let mut follow_v = r.ego_v;
    let mut t = 0.0;
    while t < brake_t - 0.65 && x < r.brake_dist {
        let a = if t < earliest_move { 0.0 } else { r.ego_accel };
        step(&mut x, &mut ego, a, r.cap, DT);
        step(&mut front, &mut lead, r.lead_accel_upper, lead_cap, DT);
        let headway_debt = front - follow_x - r.gap.max(0.30 * follow_v);
        let follow_a = ((lead + headway_debt / 1.2 - follow_v) / 0.8).clamp(-2.8, r.ego_accel);
        let follow_cap = r.cap.max(follow_v);
        step(&mut follow_x, &mut follow_v, follow_a, follow_cap, DT);
        t += DT;
        if x - front >= r.clearance && r.brake_dist - x >= ego * 0.65 && x - follow_x >= 3.0 {
            // If the advantage evaporates, stay in the separate lane and brake.
            // Demand a full stop before the normal brake point; no forced merge.
            let worst_v = (r.ego_v + r.ego_accel * earliest_move).min(r.cap);
            let stop = r.lateral_dist + worst_v * r.reaction
                + worst_v.powi(2) / (2.0 * r.ego_brake_lower);
            if stop > r.brake_dist - 3.0 {
                return Result::Abort;
            }
            return Result::Viable { gain: x - follow_x, travelled: x, time: t, hold_dist: x.max(stop) };
        }
    }
    Result::Gain
}

pub(super) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("RACING_REACH_SHADOW").is_some())
}

impl EngagementMachine {
    pub(super) fn reach_shadow(&mut self, i: &EngagementInput<'_>, env: &AttackEnv<'_>, opp: &PerceivedCar,
        v: f64, q_hold: f64, ahead: crate::attack::BrakingAhead) {
        // Read-only with respect to driving: with_ctx only lends its cached geometry table.
        if i.tick % 12 != 0 || v < 32.0 || opp.s_dot < 28.0 || !i.perceived.within_limits
            || i.perceived.heading_error.abs() > 0.10 || opp.yaw_rel.abs() > 0.10
            || opp.t_dot.abs() > 0.35 || ahead.in_zone || q_hold.abs() > 0.20
            || self.closing_05().is_none()
        {
            return;
        }
        let gap = bumper_gap(opp, env.ego_half_length);
        let Some(d_brake) = ahead.start else { return };
        if !(6.0..=23.0).contains(&gap) || d_brake / v > 8.5 || d_brake / v < 2.5
            || (!i.opp_bound && !self.closing_05().is_some_and(|run| run >= 1.8))
        {
            return;
        }
        let track = i.track;
        let s = track.wrap_s(i.perceived.s);
        let ref_t = env.trajectory.t_at(s);
        let line_steady = (0..=8).all(|j| {
            let st = track.wrap_s(s + d_brake.min(55.0) * j as f64 / 8.0);
            env.trajectory.curvature_at(st).abs() <= 0.003
                && (env.trajectory.t_at(st) - ref_t).abs() <= 1.25
        });
        if !line_steady { return; }
        let env_grip = track.surface_at(TrackCoord { s, t: i.perceived.t }).properties().grip_multiplier;
        let frame = track.frame_at(s);
        let k = env.trajectory.curvature_at(s);
        let ego_accel = 0.80 * env.envelope.drive_accel(v + 2.0, frame.banking, env_grip, k).max(0.0);
        // Frozen empirical branch: seeds 1/4 suggest <0.75 of the nameplate
        // estimate over short observation windows. Extra reserve survives
        // into the 0.80 factor; lead braking has a separate hard bound.
        let lead_accel = 0.8 * (1.1 * env.envelope.drive_accel(opp.s_dot, frame.banking, env_grip, k) + 0.2).max(0.25);
        let (opp_hl, opp_hw) = projected_half_extents(opp.half_length, opp.half_width, opp.yaw_rel);
        let required = env.ego_half_width + opp_hw + SIDE_CLEARANCE_M + 0.30;
        let s_lead = track.wrap_s(s + opp.ds);
        let t_shift = opp.t - env.trajectory.t_at(s_lead);
        let reach_log = |reason: &str, side: f64, detail: f64| {
            eprintln!("REACH {} {} {} {:.2} {} {:.1} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3}",
                i.tick, i.view.snapshot().ego_id(), opp.id, s, reason, side, gap, v, opp.s_dot,
                ego_accel, lead_accel, detail);
        };
        for sign in [1.0, -1.0] {
            let offset = t_shift + sign * required;
            let l_trans = offset_transition_length(offset - q_hold, v, env.reaction_time, env.envelope);
            let path = OffsetPath { start_s: s, start_offset: q_hold, target: offset, l_trans };
            // Find first continuous clearance for the actual planned body move.
            let clear = (0..=40).find(|k| {
                let dist = l_trans * *k as f64 / 40.0;
                let st = track.wrap_s(s + dist);
                sign * (path.dt(track, st) - t_shift) >= required - 0.10
            }).map_or(l_trans, |k| l_trans * k as f64 / 40.0);
            let plan = Reach { ego_v: v, lead_v: opp.s_dot, cap: i.gap_speeds.0, ego_accel,
                lead_accel_upper: lead_accel, hard_lead_brake: 10.5,
                ego_brake_lower: 0.85 * env.a_brake, gap,
                clearance: 2.0 * (env.ego_half_length + opp_hl) + 2.0,
                lateral_dist: clear, brake_dist: d_brake, reaction: env.tau };
            let (gain, time, hold_dist) = match reach(plan) {
                Result::Viable { gain, time, hold_dist, .. } => (gain, time, hold_dist),
                Result::Approach => {
                    let why = if plan.cap < plan.ego_v { "speed_cap" } else { "transition_window" };
                    reach_log(why, sign, l_trans); continue;
                }
                Result::InitialSafety => { reach_log("lead_brake", sign, l_trans); continue; }
                Result::Gain => { reach_log("no_gain", sign, d_brake); continue; }
                Result::Abort => { reach_log("abort_unreachable", sign, d_brake); continue; }
            };
            let span = (hold_dist + 15.0).min(d_brake);
            let stabilized_runway = (1..=18).all(|j| {
                let st = track.wrap_s(s + span * j as f64 / 18.0);
                env.trajectory.curvature_at(st).abs() <= 0.003
                    && (env.trajectory.t_at(st) - ref_t).abs() <= 1.25
            });
            if !stabilized_runway { reach_log("sweeping_runway", sign, span); continue; }
            let qualified_side = (0..=12).all(|j| {
                let st = track.wrap_s(s + l_trans + (span - l_trans) * j as f64 / 12.0);
                let t_r = env.trajectory.t_at(st);
                let (lo, hi) = env.corridor.limit_bounds(st);
                let lat = t_r + offset;
                lat >= lo + env.ego_half_width + 0.35 && lat <= hi - env.ego_half_width - 0.35
                    && (lat - (t_r + t_shift).clamp(lo, hi)).abs() >= required - 0.05
            });
            if !qualified_side { reach_log("width", sign, span); continue; }
            let geometry = self.with_ctx_ex(i, env, false, |ctx| attack_geometry_ok(
                ctx, v, &|x| i.speed_profile.v_at(track.wrap_s(x)), &path, s, span, span));
            if !geometry { reach_log("geometry", sign, span); continue; }
            let snapshot = i.view.snapshot().without_car(opp.id);
            let traffic = self.with_ctx(i, env, |ctx| traffic_ok(
                ctx, &snapshot, &path, s, v, span, env.reaction_time));
            if !traffic { reach_log("third_party", sign, span); continue; }
            // Gate T is the existing constant-initial-speed probe. Re-check at the
            // higher approach speed too; trajectory replay is still needed before actuation.
            let later_speed = (v + ego_accel * time).min(plan.cap);
            let traffic_later = self.with_ctx(i, env, |ctx| traffic_ok(
                ctx, &snapshot, &path, s, later_speed, span, env.reaction_time));
            if !traffic_later { reach_log("third_party_fast", sign, span); continue; }
            let mut abort_x = 0.0;
            let mut abort_v = v;
            let mut t = 0.0;
            let brake_at = (clear / v).max(env.reaction_time) + env.tau;
            let age = i.view.snapshot().age_ticks().unwrap_or(0) as f64 * SIM_DT;
            let mut abort_blocked = false;
            while abort_v > 0.05 && t < 10.0 {
                t += 0.10;
                let a = if t > brake_at { -plan.ego_brake_lower }
                    else if abort_x < clear { 0.0 } else { ego_accel };
                step(&mut abort_x, &mut abort_v, a, plan.cap, 0.10);
                let es = track.wrap_s(s + v * age + abort_x);
                let et = env.trajectory.t_at(es) + path.dt(track, es);
                let u = (t + age).powi(2);
                abort_blocked |= i.view.relative_cars(track).filter(|c| c.id != opp.id).any(|c| {
                    let car_s = track.wrap_s(s + c.ds + c.s_dot * (t + age));
                    let ds = track.signed_delta_s(es, car_s);
                    let dt = c.t + c.t_dot * (t + age) - et;
                    let (hl, hw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
                    ds.abs() < env.ego_half_length + hl + 6.0 + u
                        && dt.abs() < env.ego_half_width + hw + 1.0 + u
                });
                if abort_blocked || abort_x >= span { break; }
            }
            if abort_blocked || abort_x >= span || abort_v > 0.05 {
                reach_log("abort_traffic", sign, abort_x); continue;
            }
            reach_log("reachable", sign, gain);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ordinary() -> Reach {
        Reach { ego_v: 45.0, lead_v: 40.0, cap: 54.0, ego_accel: 1.9,
            lead_accel_upper: 0.9, hard_lead_brake: 8.0, ego_brake_lower: 8.0, gap: 16.0,
            clearance: 11.0, lateral_dist: 45.0, brake_dist: 350.0, reaction: 0.35 }
    }
    #[test]
    fn an_open_accelerating_run_has_margin_and_an_abort() {
        assert!(matches!(reach(ordinary()), Result::Viable{..}));
    }
    #[test]
    fn equally_accelerating_lead_cannot_be_willed_to_be_slower() {
        assert_eq!(reach(Reach { lead_v: 45.0, lead_accel_upper: 2.1, ..ordinary() }), Result::Gain);
    }
    #[test]
    fn a_close_stalled_or_braking_lead_is_not_a_shortcut_to_overlap() {
        assert_eq!(reach(Reach { lead_v: 35.0, gap: 8.0, ..ordinary() }), Result::InitialSafety);
    }
    #[test]
    fn a_possible_pass_without_space_to_abort_is_refused() {
        assert_eq!(reach(Reach { ego_brake_lower: 2.5, ..ordinary() }), Result::Abort);
    }
}
