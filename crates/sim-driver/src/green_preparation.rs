//! Experimental early green preparation. Not enabled in a stock driver.
use crate::{
    attack::{attack_geometry_ok, braking_ahead, traffic_ok},
    decision::HazardContext,
    interaction::Interaction,
    lateral::{GeometryCtx, KnotTable, LateralPath, PathOwner},
    perception::PerceivedSelf,
    planner::{offset_transition_length, OffsetPath},
    traffic_gate::{projected_half_extents, LON_ACCEL_ALLOWANCE},
    traffic_view::TrafficView,
    SIM_DT,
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
    rolling: bool,
}
#[derive(Clone, Copy)]
pub(crate) struct Request {
    pub offset: Option<f64>,
    pub speed: Option<f64>,
}
/// Evidence of matching one slower car, not one isolated observation.
#[derive(Clone, Copy)]
struct Matching {
    id: u32,
    since: u64,
    last: u64,
    entry: f64,
}
#[derive(Default)]
pub(crate) struct GreenPreparation {
    pub enabled: bool,
    pub wet_return_room: bool,
    active: Option<Attempt>,
    matching: Option<Matching>,
    pub status: (bool, bool, bool),
    cooldown: u64,
    next_scan: u64,
    knots: Option<(usize, KnotTable)>,
}
#[cfg(feature = "snapshot-tools")]
impl Clone for GreenPreparation {
    fn clone(&self) -> Self {
        let Self {
            enabled,
            wet_return_room,
            active,
            matching,
            status,
            cooldown,
            next_scan,
            knots: _,
        } = *self;
        Self {
            enabled,
            wet_return_room,
            active,
            matching,
            status,
            cooldown,
            next_scan,
            // The cache key is the address of the corridor in the source World.
            // The copied World rebuilds its table against its own corridor.
            knots: None,
        }
    }
}
impl GreenPreparation {
    pub fn new() -> Self {
        // The simulation core/session owns this switch (Pb2Config /
        // World::set_green_pass_preparation); drivers no longer read the
        // environment (audit A3-3ab-02, freeze release 2026-12-23). Default
        // off matches the previous unset-variable behaviour.
        Self::default()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        allowed: bool,
        free_to_pass: bool,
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
            let no_go = c.ds > 0.
                && !separated
                && (c.s_dot < a.leader_v - 3.0
                    || if a.rolling {
                        c.ds - eh - h < 5. + (v - c.s_dot).max(0.) * (ia.tau + 1.)
                    } else {
                        reserve < 0.18
                    });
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
            if a.rolling && !free_to_pass {
                a.aborting = true;
            }
            if a.rolling && a.aborting && c.ds.abs() > eh + h + 1. {
                self.active = None;
                self.status = (false, false, true);
                self.cooldown = tick + 2 * 60;
                return None;
            }
            if tick - a.start > if a.rolling { 8 * 60 } else { 5 * 60 }
                || (!a.aborting && c.ds < -(eh + h + 2.))
            {
                self.active = None;
                self.status = (false, false, a.aborting);
                self.cooldown = tick + 2 * 60;
                return None;
            }
            if a.rolling && a.aborting {
                self.status = (false, false, true);
                self.active = Some(a);
                return Some(Request {
                    offset: Some(a.offset),
                    speed: Some(a.pace.min(ia.v_safe)),
                });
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
        if !(16.0..=48.).contains(&v)
            || p.heading_error.abs() > 0.12
            || !p.within_limits
            || ctx.speed_profile.v_at(s) < v + 8.
            || ia.a_brake < 7.5
            || prior.is_some_and(|(_, path)| !path.is_complete(ctx.track, s))
        {
            return None;
        }
        let lead = view.car(ia.lead?.id, ctx.track)?;
        let (lh, lw) = projected_half_extents(lead.half_length, lead.half_width, lead.yaw_rel);
        let gap = lead.ds - eh - lh;
        let minimum = gap + lead.s_dot.powi(2) / 21. - v * ia.tau - v * v / (2. * 0.8 * ia.a_brake);
        let ordinary = (20.0..=39.).contains(&v)
            && (8. ..=29.).contains(&ia.v_safe)
            && (13. ..=65.).contains(&gap)
            && lead.s_dot <= v - 0.65
            && lead.s_dot >= 10.
            && (lead.t - p.t).abs() <= ew + lw + 0.2
            && lead.yaw_rel.abs() <= 0.10
            && lead.t_dot.abs() <= 0.28
            && ctx.speed_profile.v_at(s) - lead.s_dot >= 10.
            && minimum >= 4.;
        let rolling = !ordinary;
        if rolling {
            if !free_to_pass
                || !(9. ..=31.).contains(&gap)
                || (p.speed - lead.s_dot).abs() > 2.
                || ia.v_safe < v - 2.
                || lead.s_dot < 14.
                || (lead.t - p.t).abs() > 1.5
                || lead.yaw_rel.abs() > 0.10
                || lead.t_dot.abs() > 0.65
                || ctx.speed_profile.v_at(s) - lead.s_dot < 14.
            {
                return None;
            }
            let mut m = self
                .matching
                .filter(|m| {
                    m.id == lead.id
                        && m.last + 1 == tick
                        && (m.entry - 3. ..=m.entry + 0.7).contains(&lead.s_dot)
                })
                .unwrap_or(Matching {
                    id: lead.id,
                    since: tick,
                    last: tick,
                    entry: lead.s_dot,
                });
            m.last = tick;
            self.matching = Some(m);
            if ((tick - m.since) as f64) * SIM_DT < 1.25 {
                return None;
            }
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
        let peak = (v + if rolling { 13. } else { 7. }).min(ctx.speed_profile.v_at(s));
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
            // Gate T with the entire approach/pass/return applies to all potential rivals.
            // A tail car tracking our current file is not a rival for the destination
            // if it cannot reach us even during the lane change plus reaction time.
            // Re-evaluate all cars, including this one, in the live sweep each tick.
            let screened;
            let rivals = if rolling {
                let horizon =
                    view.snapshot().age_ticks()? as f64 * SIM_DT + reaction + path.l_trans / v;
                screened = peers.without_cars_where(|c| {
                    let r = view.relative(c, ctx.track);
                    let (rh, _) = projected_half_extents(r.half_length, r.half_width, r.yaw_rel);
                    let closing = r.s_dot - v;
                    let remaining = -r.ds
                        - eh
                        - rh
                        - closing.max(0.) * horizon
                        - 0.5 * LON_ACCEL_ALLOWANCE * horizon * horizon;
                    (r.t - p.t).abs() < 1.
                        && r.t_dot.abs() < 0.5
                        && r.yaw_rel.abs() < 0.1
                        && closing < 0.5
                        && remaining > 3.
                });
                &screened
            } else {
                &peers
            };
            let span = if rolling {
                let time = ((lead.ds + eh + lh + 2.) / (peak - lead.s_dot).max(1.)) + 1.6;
                let ahead = path.l_trans
                    + time * peak
                    + offset_transition_length(offset, peak, reaction, ctx.envelope);
                if !(0..=(ahead / 5.).ceil() as usize).all(|k| {
                    let at = ctx.track.wrap_s(s + (k as f64 * 5.).min(ahead));
                    let (lo, hi) = ctx.corridor.limit_bounds(at);
                    let t = ctx.trajectory.t_at(at);
                    t + offset.min(start).min(0.) >= lo + ew + 0.45
                        && t + offset.max(start).max(0.) <= hi - ew - 0.45
                }) {
                    continue;
                }
                ahead
            } else {
                path.l_trans + v * ia.tau + v * v / (2. * 0.8 * ia.a_brake)
            };
            if braking.start.is_some_and(|d| d < span)
                || !attack_geometry_ok(&geo, v, &|_| peak, &path, s, span, span)
                || [v, (v + peak) * 0.5, peak]
                    .into_iter()
                    .any(|speed| !traffic_ok(&geo, rivals, &path, s, speed, span, reaction))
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
                rolling,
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

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
