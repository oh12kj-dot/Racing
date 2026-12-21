use crate::{
    attack::{attack_geometry_ok, braking_ahead, traffic_ok},
    driver::DriverObservation,
    lateral::{GeometryCtx, KnotTable, LateralPath, PathOwner},
    perception::PerceivedSelf,
    planner::{OffsetPath, offset_transition_length},
    traffic_gate::projected_half_extents,
    traffic_view::TrafficView,
};
use sim_line::PerformanceEnvelope;
use sim_track::TrackCoord;

fn step(v: &mut f64, x: &mut f64, a: f64, max_v: f64, dt: f64) {
    let next = (*v + a * dt).clamp(0.0, max_v);
    *x += 0.5 * (*v + next) * dt;
    *v = next;
}

pub(crate) fn witness(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    p: &PerceivedSelf,
    env: &PerformanceEnvelope,
    prior: Option<(PathOwner, LateralPath)>,
    lead_id: Option<u32>,
    reaction: f64,
    tau: f64,
    safe_v: f64,
    a_brake: f64,
    avoidance: bool,
    blue: bool,
    local_yellow: bool,
    recovering: bool,
) {
    static CASE4: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let four = *CASE4.get_or_init(|| std::env::var_os("RACING_GREEN_BYPASS_SCORE_FOUR").is_some());
    let (ego_id, rival_id, ticks) = if four { (20, 16, 22500..=23000) } else { (16, 14, 6180..=6600) };
    if obs.ego_id != ego_id || !ticks.contains(&obs.sim_tick) || obs.sim_tick % 12 != 0 {
        return;
    }
    let flags = std::env::var_os("RACING_GREEN_BYPASS_TRACE").is_some();
    if !flags {
        return;
    }
    let s = obs.track.wrap_s(p.s);
    let tr = obs.trajectory;
    let v = p.speed.max(1.);
    let r0 = p.t - tr.t_at(s);
    let owner = prior.as_ref().map(|x| x.0);
    let path_motion = prior
        .as_ref()
        .is_some_and(|x| !x.1.is_complete(obs.track, s));
    let Some(lead) = view
        .relative_cars(obs.track)
        .find(|c| Some(c.id) == lead_id)
    else {
        return;
    };
    if lead.id != rival_id || local_yellow || recovering {
        return;
    }
    let (hl, hw) = projected_half_extents(lead.half_length, lead.half_width, lead.yaw_rel);
    let g = lead.ds - hl - obs.ego_half_length;
    let width = hw + obs.ego_half_width + 0.35;
    let lead_bias = lead.t - tr.t_at(obs.track.wrap_s(s + lead.ds));
    let knots = KnotTable::for_corridor(obs.track, obs.corridor);
    let ctx = GeometryCtx::from_table(
        obs.track,
        obs.corridor,
        tr,
        env,
        2. * obs.ego_half_length,
        2. * obs.ego_half_width,
        &knots,
    );
    let peers = view.snapshot().without_car(lead.id);
    let brake = braking_ahead(obs.track, obs.speed_profile, s)
        .start
        .unwrap_or(f64::INFINITY);
    let vlead = lead.s_dot.max(0.);
    for side in [-1., 1.] {
        let target = lead_bias + side * width;
        let delta = (target - r0).abs();
        let shift_cap = v.min(safe_v).max(v - 1.5);
        let grip = obs
            .track
            .surface_at(TrackCoord::new(s, p.t))
            .properties()
            .grip_multiplier;
        let a_lat = env.max_lat_accel(shift_cap, 0., grip, side);
        let length = 10_f64
            .max(1.875 * delta / 0.15_f64.tan())
            .max((5.773502691897 * delta * shift_cap.powi(2) / (0.6 * a_lat)).sqrt())
            .max(2.5 * (3. + (0.45_f64 + reaction) * shift_cap));
        let stock = offset_transition_length(target - r0, v, reaction, env);
        let path = OffsetPath {
            start_s: s,
            start_offset: r0,
            target,
            l_trans: length,
        };
        let kinematic_clear = (0..=80)
            .find(|k| {
                let d = length * f64::from(*k) / 80.;
                side * (path.dt(obs.track, obs.track.wrap_s(s + d)) - lead_bias) >= width - 0.10
            })
            .map_or(length, |k| length * f64::from(k) / 80.);
        let decel = 0.82 * a_brake;
        let mut em_v = v;
        let mut em_x = 0.;
        let mut em_lead_v = vlead;
        let mut em_lead_x = 0.;
        let mut em_min = g;
        let mut move_t = 0.;
        for j in 0..100 {
            let t = j as f64 * 0.05;
            let a = if t < tau { 0. } else { -decel };
            step(&mut em_v, &mut em_x, a, v, 0.05);
            step(&mut em_lead_v, &mut em_lead_x, -10.5, vlead, 0.05);
            em_min = em_min.min(g + em_lead_x - em_x);
            if em_v <= 0.01 || em_x >= kinematic_clear {
                break;
            }
        }
        // Independent comparison: same speed bound at every location, profiles
        // shaped by actual tire/braking envelopes. Project a stable slow leader
        // and, separately, a normally accelerating leader.
        let mut x = 0.;
        let mut vv = v;
        let mut follow_x = 0.;
        let mut follow_v = v;
        let mut l_norm_x = 0.;
        let mut l_norm_v = vlead;
        let mut peak = v;
        let mut curvature_budget = 0_f64;
        let mut full_pass_time = f64::NAN;
        let mut upper_pass_time = f64::NAN;
        let mut side_delta = 0.;
        for i in 0..100 {
            let t = i as f64 * 0.05;
            let st = obs.track.wrap_s(s + x);
            let k = LateralPath::Offset(path).kappa_path(obs.track, tr, st);
            let f = obs.track.frame_at(st);
            let a_acc = 0.78 * env.drive_accel(vv, f.banking, grip, k).clamp(0., 6.);
            let cap = obs.speed_profile.v_at(st).min(
                (0.67 * env.max_lat_accel(vv, f.banking, grip, k.signum()) / k.abs().max(1e-6))
                    .sqrt(),
            );
            let cleared = x >= kinematic_clear;
            if !cleared {
                move_t = t;
            }
            step(
                &mut vv,
                &mut x,
                if cleared { a_acc } else { 0. },
                cap.min(if cleared { 60. } else { shift_cap }),
                0.05,
            );
            let follow_a = ((vlead - follow_v) / 0.45).clamp(-decel, 2.);
            step(&mut follow_v, &mut follow_x, follow_a, cap, 0.05);
            // Ahead vehicle acceleration sensitivity, not assumed to be capped forever.
            step(&mut l_norm_v, &mut l_norm_x, 3.0, cap.max(vlead), 0.05);
            peak = peak.max(vv);
            curvature_budget = curvature_budget.max(
                vv * vv * k.abs() / env.max_lat_accel(vv, f.banking, grip, k.signum()).max(0.3),
            );
            let passage = lead.ds + hl + obs.ego_half_length + 1.5;
            if full_pass_time.is_nan() && x - vlead * (t + 0.05) >= passage {
                full_pass_time = t + 0.05;
            }
            if upper_pass_time.is_nan() && x - l_norm_x >= passage {
                upper_pass_time = t + 0.05;
            }
            side_delta = x - follow_x;
        }
        let stop_reserve = peak * tau + peak * peak / (2. * decel) + 2.;
        let span = x + stop_reserve;
        let geo = attack_geometry_ok(&ctx, v, &|_| peak, &path, s, span, span);
        let slow = traffic_ok(&ctx, &peers, &path, s, shift_cap, span, reaction);
        let fast = traffic_ok(&ctx, &peers, &path, s, peak, span, reaction);
        let prep_span = kinematic_clear + shift_cap * tau + shift_cap * shift_cap / (2. * decel) + 2.;
        let prep_geometry = attack_geometry_ok(&ctx, shift_cap, &|_| shift_cap, &path, s, prep_span, prep_span);
        let prep_traffic = traffic_ok(&ctx, &peers, &path, s, shift_cap, prep_span, reaction);
        eprintln!(
            "GREEN_SCORE {} side={side:+.0} av={avoidance} blue={blue} owner={owner:?} moving={path_motion} gap={g:.2} a={a_brake:.2} lag={tau:.2} stock={stock:.2} capped={length:.2} clear={kinematic_clear:.2}/{move_t:.2} em={em_min:.2} before_brake={brake:.2} peak={peak:.2} lat_use={curvature_budget:.2} stop={stop_reserve:.2} span={span:.2} gain={side_delta:.2} pass={full_pass_time:.2}/{upper_pass_time:.2} geo={geo} slow={slow} fast={fast} prep={prep_span:.2}/{prep_geometry}/{prep_traffic}",
            obs.sim_tick
        );
    }
}
