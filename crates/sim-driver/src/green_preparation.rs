//! Experimental early green preparation. Not enabled in a stock driver.
use crate::{
    attack::{attack_geometry_ok, braking_ahead, traffic_ok},
    decision::HazardContext,
    interaction::Interaction,
    lateral::{GeometryCtx, KnotTable, LateralPath, PathOwner},
    perception::PerceivedSelf,
    planner::{offset_transition_length, OffsetPath},
    traffic_gate::projected_half_extents,
    traffic_view::TrafficView,
};

#[derive(Clone, Copy)]
struct Attempt {
    id: u32,
    offset: f64,
    pace: f64,
    peak: f64,
    leader_v: f64,
    start: u64,
    clear: u8,
    aborting: bool,
    slow: bool,
    passed_at: Option<u64>,
}
#[derive(Clone, Copy)]
pub(crate) struct Request {
    pub offset: Option<f64>,
    pub speed: Option<f64>,
    pub install: Option<OffsetPath>,
}
#[derive(Default)]
pub(crate) struct GreenPreparation {
    pub enabled: bool,
    active: Option<Attempt>,
    pub status: (bool, bool, bool),
    cooldown: u64,
    next_scan: u64,
    knots: Option<(usize, KnotTable)>,
}
impl GreenPreparation {
    pub fn new() -> Self {
        static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let enabled = *ENABLED.get_or_init(|| {
            std::env::var("RACING_EXPERIMENTAL_GREEN_PREP")
                .ok()
                .as_deref()
                == Some("1")
        });
        Self {
            enabled,
            ..Self::default()
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        allowed: bool,
        tick: u64,
        p: &PerceivedSelf,
        view: &TrafficView,
        ctx: &HazardContext<'_>,
        ia: &Interaction,
        reaction: f64,
        prior: Option<(PathOwner, LateralPath)>,
    ) -> Option<Request> {
        if !self.enabled {
            return None;
        }
        if !allowed
            || !view.is_complete()
            || crate::decision::green_preparation_hazard_near(view, p.speed, ctx)
        {
            self.active = None;
            self.status = (false, false, false);
            return None;
        }
        let s = ctx.track.wrap_s(p.s);
        let v = p.speed.max(0.);
        let (eh, ew) =
            projected_half_extents(ctx.ego_half_length, ctx.ego_half_width, p.heading_error);
        if let Some(mut a) = self.active {
            let Some(c) = view.car(a.id, ctx.track) else {
                self.active = None;
                self.status = (false, false, false);
                return None;
            };
            let (h, w) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
            let reserve = c.ds - eh - h + c.s_dot.max(0.).powi(2) / 21.
                - v * ia.tau
                - v * v / (2. * (0.8 * ia.a_brake).max(1.));
                        let separated = (p.t - c.t).abs() >= ew + w + 0.35
                && (!a.slow || ((p.t - c.t - c.t_dot * 0.65).abs() >= ew + w + 0.42 && ((p.t - c.t) * (p.t - c.t - c.t_dot * 0.65)) > 0.));
            // Do not try to finish a maneuver after a new obstacle or a sharp lead
            // slowdown. Returning the request to stock leaves its current smooth
            // Planner transition continuous; stock interaction still owns braking.
            let no_go = c.ds > 0. && !separated && (c.s_dot < a.leader_v - if a.slow { 1.7 } else { 3.0 }
                || reserve < if a.slow { 0.75 } else { 0.18 });
            let pace_safe = if a.slow && !separated && c.ds > 0. {
                let a_brake = (0.8 * ia.a_brake).max(1.);
                let runway = (c.ds - eh - h + c.s_dot.max(0.).powi(2)/21. - 1.2).max(0.);
                let lag_term=a_brake*ia.tau;
                (lag_term.powi(2)+2.*a_brake*runway).sqrt()-lag_term
            } else {f64::INFINITY};
            // Small every-tick sweep catches a new nearby peer moving toward the
            // currently realizable path. The more costly wide Gate T is admission-only.
            let nearby_conflict = view
                .relative_cars(ctx.track)
                .filter(|o| o.id != a.id && o.ds.abs() < 45.)
                .any(|o| {
                    let (oh, ow) = projected_half_extents(o.half_length, o.half_width, o.yaw_rel);
                    let t0 = ctx.trajectory.t_at(s)
                        + prior.map_or(0., |(_, path)| path.dt(ctx.track, s));
                    [0., 0.25, 0.50, 0.75].into_iter().any(|u| {
                        let k = ctx.track.wrap_s(s + v * u);
                        let t = p.t
                            + ctx.trajectory.t_at(k)
                            + prior.map_or(0., |(_, path)| path.dt(ctx.track, k))
                            - t0;
                        let ds = o.ds + (o.s_dot - v) * u;
                        let dt = o.t + o.t_dot * u - t;
                        ds.abs() < eh + oh + 1.25 + u * u && dt.abs() < ew + ow + 0.40 + u * u
                    })
                });
            if no_go || nearby_conflict {
                a.aborting = true;
            }
            a.clear = if separated {
                a.clear.saturating_add(1)
            } else {
                0
            };
            let passed = !a.aborting && c.ds < -(eh+h+2.);
            if a.slow && passed && a.passed_at.is_none() { a.passed_at=Some(tick); }
            if a.slow {
                if let Some(done) = a.passed_at {
                    let elapsed = tick.saturating_sub(done);
                    let on_reference = (p.t-ctx.trajectory.t_at(s)).abs() < 0.22
                        && p.heading_error.abs() < 0.06;
                    let stable = prior.is_none_or(|(_, path)| path.is_complete(ctx.track,s));
                    if elapsed > 9*60 || (elapsed > 120 && stable && on_reference) {
                        self.active=None;
                        self.status=(false,false,false);
                        self.cooldown=tick+120;
                        return None;
                    }
                    self.status=(true,true,false);
                    self.active=Some(a);
                    return Some(Request {
                        offset: (elapsed < 45 || nearby_conflict).then_some(a.offset),
                        speed: Some(a.peak.min(22.)),
                        install: None,
                    });
                }
            }
            if tick.saturating_sub(a.start) > if a.slow { 10 * 60 } else { 5 * 60 } || passed {
                self.active = None;
                self.status = (false, false, a.aborting);
                self.cooldown = tick + 2 * 60;
                return None;
            }
            if a.aborting {
                // Release the requested side to ordinary arbitration without snapping
                // the already installed path. Do not boost pace during the fallback.
                self.status = (false, false, true);
                self.active = Some(a);
                return Some(Request {
                    offset: None,
                    install: None,
                    speed: Some(
                        a.pace
                            .min(ia.v_safe)
                            .min(if separated { 8.0 } else { a.pace }),
                    ),
                });
            }
            self.status = (true, a.clear >= 3, false);
            self.active = Some(a);
            return Some(Request {
                offset: Some(a.offset),
                install: None,
                speed: Some(if a.clear >= 3 { a.peak } else { a.pace.min(pace_safe) }),
            });
        }
        if tick < self.cooldown {
            self.status = (false, false, false);
            return None;
        }
        let slow = (5.5..20.0).contains(&v)
            && std::env::var_os("RACING_SLOW_QUEUE_TRIAL").is_some();
        let trace = slow && tick % 30 == 0 && std::env::var_os("SLOW_FIX_TRACE").is_some();
        if trace {eprintln!("slow context tick={tick} v={v:.2} t={:.2} s={s:.2} h={:.2} safe={:.2} free={:.2} br={:.1} lead={:?} bound={} prior={:?}",p.t,p.heading_error,ia.v_safe,ctx.speed_profile.v_at(s),ia.a_brake,ia.lead,p.within_limits,prior);}
        if (!slow && !(20.0..=39.).contains(&v))
            || p.heading_error.abs() > 0.12
            || !p.within_limits
            || !ia.v_safe.is_finite()
            || !(if slow { 4.0..=24. } else { 8. ..=29. }).contains(&ia.v_safe)
            || ctx.speed_profile.v_at(s) < v + 8.
            || ia.a_brake < 7.5
            || prior.is_some_and(|(_, path)| !path.is_complete(ctx.track, s))
        {
            return None;
        }
        let lead = view.car(ia.lead?.id, ctx.track)?;
        let (lh, lw) = projected_half_extents(lead.half_length, lead.half_width, lead.yaw_rel);
        let gap = lead.ds - eh - lh;
        if trace {eprintln!("slow lead tick={tick} {lead:?} gap={gap:.2}");}
        if !(if slow { 4.5..=24. } else { 13. ..=65. }).contains(&gap)
            || lead.s_dot > v + if slow { 1.0 } else { -0.65 }
            || lead.s_dot < if slow { 4.5 } else { 10. }
            || (lead.t - p.t).abs() > ew + lw + 0.2
            || lead.yaw_rel.abs() > if slow { 0.22 } else { 0.10 }
            || lead.t_dot.abs() > if slow { 0.65 } else { 0.28 }
            || ctx.speed_profile.v_at(s) - lead.s_dot < 10.
        {
            return None;
        }
        if slow && view.relative_cars(ctx.track).any(|front| {
            let ahead = front.ds - lead.ds;
            let (_, fw) = projected_half_extents(front.half_length, front.half_width, front.yaw_rel);
            (1.0..=24.).contains(&ahead)
                && (front.t-lead.t).abs() < lw+fw+0.25
                && (2.0..=19.).contains(&front.s_dot)
                && front.s_dot <= lead.s_dot+1.8
        }) {
            // Let the car directly behind the bottleneck use the escape lane
            // first instead of having the whole same-speed queue peel out at once.
            return None;
        }
        let minimum = gap + lead.s_dot.powi(2) / 21. - v * ia.tau - v * v / (2. * 0.8 * ia.a_brake);
        if minimum < if slow { 1.8 } else { 4.0 } {
            return None;
        }
        let start_ref = ctx.trajectory.t_at(s);
        let start = p.t - start_ref;
        let exact = slow && std::env::var_os("RACING_SLOW_QUEUE_EXACT").is_some();
        let from = if exact {
            prior.map_or(0., |(_, prior)| prior.dt(ctx.track, s))
        } else {
            start
        };
        if exact && (from - start).abs() > 0.55 { return None; }
        if ctx.track.surface_at(sim_track::TrackCoord::new(s, p.t))
            != sim_track::SurfaceKind::Asphalt
        {
            return None;
        }
        if tick < self.next_scan {
            return None;
        }
        self.next_scan = tick + 9;
        let key = ctx.corridor as *const _ as usize;
        if self.knots.as_ref().is_none_or(|(k, _)| *k != key) {
            self.knots = Some((key, KnotTable::for_corridor(ctx.track, ctx.corridor)));
        }
        let tables = &self.knots.as_ref().unwrap().1;
        let geo = GeometryCtx::from_table(
            ctx.track,
            ctx.corridor,
            ctx.trajectory,
            ctx.envelope,
            2. * ctx.ego_half_length,
            2. * ctx.ego_half_width,
            tables,
        );
        let peers = view.snapshot().without_car(lead.id);
        let peak = (v + if slow { 9. } else { 7. }).min(ctx.speed_profile.v_at(s));
        let braking = braking_ahead(ctx.track, ctx.speed_profile, s);
        if braking.in_zone && !slow {
            return None;
        }
        for side in [-1., 1.] {
            let offset = lead.t + side * (ew + lw + 1.05)
                - ctx.trajectory.t_at(ctx.track.wrap_s(s + lead.ds));
            let path = OffsetPath {
                start_s: s,
                start_offset: from,
                target: offset,
                l_trans: if exact { crate::planner::low_speed_offset_length(offset - from, v, reaction, ctx.envelope) } else { offset_transition_length(offset - start, v, reaction, ctx.envelope) },
            };
            let span = path.l_trans + v * ia.tau + v * v / (2. * 0.8 * ia.a_brake);
            let slow_clear = || {
                let geo_s = |d: f64| ctx.track.wrap_s(s + d);
                // Strictly straight road and a road-width margin throughout the pullout.
                if (0..=16).any(|i| {
                    let k = geo_s(i as f64 * (path.l_trans + 16.) / 16.);
                    let t = ctx.trajectory.t_at(k) + LateralPath::Offset(path).dt(ctx.track, k);
                    let f = ctx.track.frame_at(k);
                    let margin = 0.30 + 0.35 * (i as f64 / 5.).min(1.);
                    f.curvature.abs() > 0.002
                        || f.width_left - t < ew + margin
                        || f.width_right + t < ew + margin
                        || ctx.track.surface_at(sim_track::TrackCoord::new(k, t)) != sim_track::SurfaceKind::Asphalt
                }) { if trace {eprintln!("slow straight rejects {tick} {side} l={:.1} offset={offset:.2}",path.l_trans);} return false; }
                // Same-lane queue participants don't occupy the adjacent lane forever.
                // Sweep each nearby car, with generous growing uncertainty, over the
                // matched-pace transition and the initial rollout. Check both braking reserves
                // until separated. Never predict a stopped rear car moving backwards.
                let hold = v.min(lead.s_dot + 0.4).max(3.);
                let horiz = (path.l_trans / hold + 0.8).min(6.);
                let peers_clear = view.relative_cars(ctx.track).filter(|c| c.ds.abs() < 95.).all(|c| {
                    let (ch, cw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
                    (0..=28).all(|i| {
                        let u = i as f64 / 28. * horiz;
                        let d = u * hold;
                        let k = geo_s(d);
                        let t = ctx.trajectory.t_at(k) + LateralPath::Offset(path).dt(ctx.track, k);
                        let ct = c.t + (c.t_dot * u).clamp(-1.5, 1.5);
                        let width = ew + cw + 0.45 + (u * 0.45).min(1.15);
                        if (ct - t).abs() >= width { return true; }
                        let cv = c.s_dot.max(0.);
                        let ds = c.ds + cv * u - d;
                        let pad = eh + ch + 0.75 + 0.10 * u * u;
                        if ds >= 0. {
                            let reserve = cv * cv / 21. - hold * ia.tau - hold * hold / (1.6 * ia.a_brake);
                            ds - pad + reserve.min(0.) > 0.
                        } else {
                            let reserve = hold * hold / 21. - cv * 0.55 - cv * cv / 15.0;
                            -ds - pad + reserve.min(0.) > 0.
                        }
                    })
                });
                if trace { eprintln!("slow side {tick} {side} clear={peers_clear}"); }
                peers_clear
            };
            if (slow && (!slow_clear() || !attack_geometry_ok(&geo, v, &|_| peak, &path, s, span, span)))
                || (!slow && (braking.start.is_some_and(|d| d < span)
                || !attack_geometry_ok(&geo, v, &|_| peak, &path, s, span, span)
                || [v, (v + peak) * 0.5, peak]
                    .into_iter()
                    .any(|speed| !traffic_ok(&geo, &peers, &path, s, speed, span, reaction))))
            {
                continue;
            }
            let a = Attempt {
                id: lead.id,
                offset,
                pace: v.min(lead.s_dot + 0.65),
                peak,
                leader_v: lead.s_dot,
                start: tick,
                clear: 0,
                aborting: false,
                slow,
                passed_at: None,
            };
            self.active = Some(a);
            self.status = (true, false, false);
            if std::env::var_os("RACING_PREP_TRACE").is_some() {
                eprintln!(
                    "GREEN_PREP_ADMIT {tick} {} {} {s:.2} {gap:.2} {v:.2} {:.2}",
                    view.snapshot().ego_id(),
                    lead.id,
                    lead.s_dot
                );
            }
            return Some(Request {
                offset: Some(offset),
                speed: Some(a.pace),
                install: exact.then_some(path),
            });
        }
        None
    }
}
