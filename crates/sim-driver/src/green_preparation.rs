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
}
#[derive(Clone, Copy)]
pub(crate) struct Request {
    pub offset: Option<f64>,
    pub speed: Option<f64>,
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
            let separated = (p.t - c.t).abs() >= ew + w + 0.35;
            // Do not try to finish a maneuver after a new obstacle or a sharp lead
            // slowdown. Returning the request to stock leaves its current smooth
            // Planner transition continuous; stock interaction still owns braking.
            let no_go = c.ds > 0. && !separated && (c.s_dot < a.leader_v - 3.0 || reserve < 0.18);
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
            if tick - a.start > 5 * 60 || (!a.aborting && c.ds < -(eh + h + 2.)) {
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
                speed: Some(if a.clear >= 3 { a.peak } else { a.pace }),
            });
        }
        if tick < self.cooldown {
            self.status = (false, false, false);
            return None;
        }
        if !(20.0..=39.).contains(&v)
            || p.heading_error.abs() > 0.12
            || !p.within_limits
            || !ia.v_safe.is_finite()
            || !(8. ..=29.).contains(&ia.v_safe)
            || ctx.speed_profile.v_at(s) < v + 8.
            || ia.a_brake < 7.5
            || prior.is_some_and(|(_, path)| !path.is_complete(ctx.track, s))
        {
            return None;
        }
        let lead = view.car(ia.lead?.id, ctx.track)?;
        let (lh, lw) = projected_half_extents(lead.half_length, lead.half_width, lead.yaw_rel);
        let gap = lead.ds - eh - lh;
        if !(13. ..=65.).contains(&gap)
            || lead.s_dot > v - 0.65
            || lead.s_dot < 10.
            || (lead.t - p.t).abs() > ew + lw + 0.2
            || lead.yaw_rel.abs() > 0.10
            || lead.t_dot.abs() > 0.28
            || ctx.speed_profile.v_at(s) - lead.s_dot < 10.
        {
            return None;
        }
        let minimum = gap + lead.s_dot.powi(2) / 21. - v * ia.tau - v * v / (2. * 0.8 * ia.a_brake);
        if minimum < 4.0 {
            return None;
        }
        let start_ref = ctx.trajectory.t_at(s);
        let start = p.t - start_ref;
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
        let peak = (v + 7.).min(ctx.speed_profile.v_at(s));
        let braking = braking_ahead(ctx.track, ctx.speed_profile, s);
        if braking.in_zone {
            return None;
        }
        for side in [-1., 1.] {
            let offset = lead.t + side * (ew + lw + 1.05)
                - ctx.trajectory.t_at(ctx.track.wrap_s(s + lead.ds));
            let path = OffsetPath {
                start_s: s,
                start_offset: start,
                target: offset,
                l_trans: offset_transition_length(offset - start, v, reaction, ctx.envelope),
            };
            let span = path.l_trans + v * ia.tau + v * v / (2. * 0.8 * ia.a_brake);
            if braking.start.is_some_and(|d| d < span)
                || !attack_geometry_ok(&geo, v, &|_| peak, &path, s, span, span)
                || [v, (v + peak) * 0.5, peak]
                    .into_iter()
                    .any(|speed| !traffic_ok(&geo, &peers, &path, s, speed, span, reaction))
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
            });
        }
        None
    }
}
