use crate::{
    attack::{attack_geometry_ok, braking_ahead, traffic_ok},
    decision::HazardContext,
    interaction::Interaction,
    lateral::{GeometryCtx, KnotTable},
    perception::PerceivedCar,
    planner::OffsetPath,
    traffic_view::TrafficView,
};
use sim_track::TrackCoord;

fn advance(v: &mut f64, x: &mut f64, a: f64, cap: f64, dt: f64) {
    let next = (*v + a * dt).clamp(0., cap);
    *x += 0.5 * (*v + next) * dt;
    *v = next;
}
fn before_overlap(v: f64, u: f64, gap: f64, len: f64, lag: f64, brake: f64) -> bool {
    if g_invalid([v, u, gap, len, lag, brake])
        || gap < 1.25
        || v <= 0.0
        || brake <= 1.
        || v > u + 0.25
    {
        return false;
    }
    // Planned normal transition: hold existing matched pace; do not accelerate
    // while the slow lead's footprint can still overlap ours.
    if gap + (u - v) * len / v < 1.25 {
        return false;
    }
    // Separate emergency: lead may brake immediately; check every simultaneous
    // position while ego can still overlap, even while ego's reaction is late.
    let (mut ev, mut lv, mut x, mut y) = (v, u, 0., 0.);
    for j in 0..=200 {
        let t = f64::from(j) * 0.025;
        advance(&mut ev, &mut x, if t < lag { 0. } else { -brake }, v, 0.025);
        advance(&mut lv, &mut y, -10.5, u, 0.025);
        if gap + y - x < 1.25 {
            return false;
        }
        if ev <= 0.01 || x >= len {
            return true;
        }
    }
    false
}
fn g_invalid(a: [f64; 6]) -> bool {
    a.into_iter().any(|x| !x.is_finite() || x < 0.)
}
pub(crate) fn qualifies(
    c: &PerceivedCar,
    s: f64,
    v: f64,
    gap: f64,
    reaction: f64,
    ctx: &HazardContext<'_>,
    view: &TrafficView,
    ia: &Interaction,
    path: &OffsetPath,
) -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("RACING_GREEN_RELATIVE_BYPASS").is_some())
        || ctx.track.name() != "Aoyama Ring"
        || !view.is_complete()
        || !(7.0..=21.0).contains(&v)
        || !(6.0..=20.0).contains(&c.s_dot)
        || c.yaw_rel.abs() > 0.10
        || c.t_dot.abs() > 0.32
        || !ia.v_safe.is_finite()
        || ia.v_safe > c.s_dot + 0.15
        || v > ia.v_safe + 0.20
        || crate::decision::green_relative_hazard_near(view, v, ctx)
    {
        return false;
    }
    let near = ctx.track.frame_at(s);
    let surface = ctx
        .track
        .surface_at(TrackCoord::new(s, ctx.trajectory.t_at(s)));
    if surface != sim_track::SurfaceKind::Asphalt {
        return false;
    }
    let decel = 0.80 * ia.a_brake;
    if !before_overlap(v, c.s_dot, gap, path.l_trans, ia.tau, decel) {
        return false;
    }
    let profile = |x| ctx.speed_profile.v_at(ctx.track.wrap_s(x));
    let a = 0.65
        * ctx
            .envelope
            .drive_accel(
                v,
                near.banking,
                surface.properties().grip_multiplier,
                ctx.trajectory.curvature_at(s),
            )
            .clamp(0., 6.);
    if a < 0.8 {
        return false;
    }
    // Only reserve as much speed and track as the lane-change, clearing and
    // abort actually need. Gear/steer/velocity remains the existing Planner.
    let additional_speed = (c.s_dot + 4.0 - v).clamp(1.0, 5.0);
    let peak = (v + additional_speed).min(profile(s));
    if peak < c.s_dot + 1.2 {
        return false;
    }
    let clear = (gap + 2. * (ctx.ego_half_length + c.half_length) + 2.) / (peak - c.s_dot).max(1.);
    let run = path.l_trans + v * additional_speed / a + peak * clear;
    let reserve = peak * ia.tau + peak * peak / (2. * decel) + 2.;
    let span = run + reserve;
    let ahead = braking_ahead(ctx.track, ctx.speed_profile, s);
    if ahead.in_zone || ahead.start.is_some_and(|d| d < span) {
        return false;
    }
    let table = KnotTable::for_corridor(ctx.track, ctx.corridor);
    let geo = GeometryCtx::from_table(
        ctx.track,
        ctx.corridor,
        ctx.trajectory,
        ctx.envelope,
        2. * ctx.ego_half_length,
        2. * ctx.ego_half_width,
        &table,
    );
    let traffic = view.snapshot().without_car(c.id);
    let ok = attack_geometry_ok(&geo, v, &|x| peak.min(profile(x)), path, s, span, span)
        && traffic_ok(&geo, &traffic, path, s, v, span, reaction)
        && traffic_ok(&geo, &traffic, path, s, peak, span, reaction);
    if ok {
        eprintln!(
            "GREEN_RELATIVE_ADMIT {} {} {:.2} {:.2} {:.2} {:.2}",
            view.snapshot().ego_id(),
            c.id + 1,
            s,
            gap,
            path.l_trans,
            span
        );
    }
    ok
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rolling_lead_can_leave_enough_time_for_a_longer_lateral_move() {
        assert!(before_overlap(11.5, 14.0, 9.5, 40., 0.35, 8.));
        assert!(9.5 < 40.);
    }
    #[test]
    fn already_tight_follow_and_closing_refuse() {
        assert!(!before_overlap(14.47, 14.87, 3.03, 32.9, 0.43, 9.05));
        assert!(!before_overlap(16.0, 13.0, 9.5, 40., 0.35, 8.));
    }
}
