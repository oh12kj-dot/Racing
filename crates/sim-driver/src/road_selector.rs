//! Common ROAD opening path admission. Tactical stages propose; this last
//! stage gives geometry and pace the same observed occupied route.
use crate::interaction::{Lead, D0_M};
use crate::perception::{PerceivedCar, PerceivedSelf};
use crate::predictive::LeadModel;
use crate::traffic_gate::projected_half_extents;
use crate::traffic_view::TrafficView;
use sim_line::{Corridor, PerformanceEnvelope, Trajectory};
use sim_math::DetMath;
use sim_track::Track;

/// Scope of first-corner handoff validation, not a speed limit. Existing
/// regular race policy resumes beyond the end of the opening complex.
pub(crate) const MAX_GRID_TRAVEL_M: f64 = 1250.0;
const SWEEP_S: f64 = 2.0;
const SWEEP_STEPS: usize = 20;
const ROOM_M: f64 = 0.20;
// Approximate rack/tyre response, not the traffic observation delay.
const RESPONSE_S: f64 = 0.65;

/// Continuation of the observed tangent which settles to a constant
/// track-relative lateral coordinate. Initial/final curvature increment
/// is zero; peak |d²t/ds²| = 1.5 |slope| / span.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Strip {
    s0: f64,
    t0: f64,
    slope: f64,
    span: f64,
}

impl Strip {
    fn distance(self, track: &Track, s: f64) -> f64 {
        track.signed_delta_s(self.s0, s)
    }
    fn sample(self, track: &Track, s: f64) -> (f64, f64, f64) {
        let x = self.distance(track, s);
        if x < 0.0 {
            return (self.t0 + x * self.slope, self.slope, 0.0);
        }
        let u = (x / self.span).min(1.0);
        let u2 = u * u;
        let d = (1.0-u) * (1.0-u) * (1.0+2.0*u);
        (
            self.t0 + self.span * self.slope * (u - u2*u + 0.5*u2*u2),
            self.slope * d,
            self.slope * (-6.0*u*(1.0-u)) / self.span,
        )
    }
    pub(crate) fn t(self, track: &Track, s: f64) -> f64 {
        self.sample(track, s).0
    }
    pub(crate) fn yaw(self, track: &Track, s: f64) -> f64 {
        let (t, slope, _) = self.sample(track, s);
        slope.datan2((1.0 - track.frame_at(s).curvature * t).max(0.5))
    }
    pub(crate) fn curvature(self, track: &Track, s: f64) -> f64 {
        let (t, slope, bend) = self.sample(track, s);
        let k = track.frame_at(s).curvature;
        let r = (1.0 - k*t).max(0.5);
        (k * (r*r + 2.0*slope*slope) + r * bend) / (r*r + slope*slope).powf(1.5)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct RoadContext<'a> {
    pub view: &'a TrafficView,
    pub lead_model: &'a LeadModel,
    pub stabilise: &'a PerceivedSelf,
    pub half_length: f64,
    pub half_width: f64,
    pub delay: f64,
    pub observed_decel: f64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Choice {
    pub strip: Option<Strip>,
    pub speed: f64,
    pub donor: Option<Lead>,
    observed: u32,
    relevant: u32,
}

impl Choice {
    /// A legacy geometric prediction may be dropped only for a positively
    /// checked actor that was separated along the selected ribbon throughout.
    pub(crate) fn proven_separate(self, id: u32) -> bool {
        let flag = 1_u32.checked_shl(id).unwrap_or(0);
        self.observed & flag != 0 && self.relevant & flag == 0
    }
}

fn footprints_overlap(
    s: f64, t: f64, ya: f64, lengths: (f64, f64), yb: f64, widths: (f64,f64),
) -> bool {
    // SAT in the local tangent plane; use all four axes (the lateral
    // and longitudinal projects are a broad phase only).
    let (sin_a,cos_a) = ya.dsin_cos();
    let (sin_b,cos_b) = yb.dsin_cos();
    let limit = |x: f64, y: f64| {
        let xa = x*cos_a+y*sin_a;
        let ya = y*cos_a-x*sin_a;
        let xb = x*cos_b+y*sin_b;
        let yb = y*cos_b-x*sin_b;
        (x*s+y*t).abs() < xa.abs()*lengths.0+ya.abs()*widths.0
            + xb.abs()*lengths.1+yb.abs()*widths.1 + ROOM_M
    };
    limit(cos_a,sin_a) && limit(-sin_a,cos_a) &&
    limit(cos_b,sin_b) && limit(-sin_b,cos_b)
}

#[derive(Clone, Copy)]
struct Screen {
    contact_at: f64,
    /// Conflict caused by crossing strips. Same-lane closure should use
    /// longitudinal control without pushing the follower into a neighbour.
    lateral_conflict: bool,
    legal: bool,
    speed: f64,
    donor: Option<Lead>,
    relevant: u32,
}

impl Screen {
    fn clear(self) -> bool { self.contact_at.is_infinite() }
}

/// One physical progress alternative. Starting fast and selecting a
/// lower pace leaves the driver abreast of a rear vehicle for longer.
#[derive(Clone, Copy)]
struct Progress {
    speed:f64,
    decel:f64,
    goal:f64,
    delay:f64,
}
impl Progress {
    fn distance(self,time:f64)->f64 {
        if self.decel<=0.0 || self.goal>=self.speed || time<=self.delay {
            return self.speed*time;
        }
        let braking=(time-self.delay).min((self.speed-self.goal)/self.decel);
        let v_end=self.speed-self.decel*braking;
        self.speed*self.delay + 0.5*(self.speed+v_end)*braking
            + v_end*(time-self.delay-braking)
    }
}
struct Geometry<'a> {
    track: &'a Track,
    corridor: &'a Corridor,
    envelope: &'a PerformanceEnvelope,
    self_ctx: RoadContext<'a>,
    ego_s: f64,
    speed: f64,
    yaw: f64,
    slope: f64,
    braking: f64,
    reaction: f64,
}

impl Geometry<'_> {
    fn continuation(&self) -> Strip {
        let ego = self.self_ctx.stabilise;
        let k = self.track.frame_at(self.ego_s).curvature.abs();
        let lat = self.envelope.max_lat_accel(self.speed, 0.0, 1.0, 1.0);
        let available = (0.70 * lat - k * self.speed * self.speed).max(0.15 * lat);
        let span = (self.speed * RESPONSE_S)
            .max(1.5 * self.slope.abs() * self.speed * self.speed / available.max(0.1))
            .max(4.0);
        Strip { s0: self.ego_s, t0: ego.t, slope: self.slope, span }
    }

    // The original contact sweep deliberately looks at nearby bodies.
    // Longitudinal braking assurance has a different reach: a fast car may
    // already need to respond to a braking lead tens of metres away. Qualify
    // it on this same candidate route, not on the previous racing line.
    fn visible_braking_lead(&self, route: &dyn Fn(f64) -> (f64,f64)) -> Option<(f64,Lead)> {
        let c=self.self_ctx;
        let advance=self.track.signed_delta_s(c.view.ego_s(),self.ego_s);
        let reaction=(self.reaction-c.delay).max(0.0);
        let mut best = f64::INFINITY;
        let mut donor = None;
        let (el,ew)=projected_half_extents(c.half_length,c.half_width,self.yaw);
        // A stationary hypothetical front at this distance is already
        // beyond stopping reach; no real brake donor farther out binds.
        let reach=self.speed*reaction + 0.5*self.speed*self.speed/self.braking.max(0.1)
            + D0_M + 2.0*el;
        for car in c.view.relative_cars(self.track) {
            if car.ds<=0.0 || car.ds>reach {continue;}
            let decel=c.lead_model.decel(car.id);
            if decel<=f64::EPSILON {continue;}
            let vl0=car.s_dot.max(0.0);
            let dt=c.delay.min(vl0/decel);
            let vl=(vl0-decel*dt).max(0.0);
            let ds=car.ds-advance + 0.5*(vl0+vl)*dt;
            if ds<=0.0 || ds>reach {continue;}
            let (cl,cw)=projected_half_extents(car.half_length,car.half_width,car.yaw_rel);
            let peer_t=car.t+car.t_dot*c.delay.min(RESPONSE_S);
            let crossing=self.track.wrap_s(self.ego_s+ds);
            // Same measured occupied ribbon and still on the proposed path
            // at the lead's station. Do not predict that either will
            // return to the line merely so we can regulate its speed.
            if (peer_t-c.stabilise.t).abs()>ew+cw+ROOM_M
                || (peer_t-route(crossing).0).abs()>ew+cw+ROOM_M {
                continue;
            }
            let gap=ds-el-cl;
            let cap=stopping_room_cap(vl,decel,gap,self.braking,reaction);
            if cap<best {
                best=cap;
                donor=Some(Lead{id:car.id,gap,ds,speed:vl});
            }
        }
        donor.map(|lead|(best,lead))
    }

    fn screen(&self, route: &dyn Fn(f64) -> (f64,f64), neighbours: &[PerceivedCar], strip: Option<Strip>) -> Screen {
        let coast=Progress {speed:self.speed,decel:0.0,goal:self.speed,delay:0.0};
        let mut out=self.screen_motion(route,neighbours,strip,coast);
        if let Some((cap,lead))=self.visible_braking_lead(route) {
            if cap<out.speed {
                out.speed=cap;
                out.donor=Some(lead);
                out.relevant|=1_u32.checked_shl(lead.id).unwrap_or(0);
            }
        }
        if neighbours.is_empty() {return out;}
        let observed=self.self_ctx.observed_decel.min(self.braking).max(0.0);
        // Reserve the incumbent along both physically credible variants:
        // continuation of a currently felt brake application, or slowing
        // enough to respect its own freshly computed longitudinal bound.
        let already=Progress {decel:observed,goal:(self.speed-observed*RESPONSE_S).max(0.0),..coast};
        let commanded=Progress {decel:self.braking,goal:out.speed.min(self.speed),delay:self.reaction,..coast};
        for motion in [already,commanded] {
            if motion.decel<=0.0 || motion.goal>=self.speed {continue;}
            let tested=self.screen_motion(route,neighbours,strip,motion);
            out.contact_at=out.contact_at.min(tested.contact_at);
            out.lateral_conflict|=tested.lateral_conflict;
            out.legal&=tested.legal;
            out.relevant|=tested.relevant;
            if tested.speed<out.speed {
                out.speed=tested.speed;
                out.donor=tested.donor;
            }
        }
        out
    }

    fn screen_motion(&self, route: &dyn Fn(f64) -> (f64,f64), neighbours: &[PerceivedCar],
        strip: Option<Strip>, motion:Progress) -> Screen
    {
        let v = self.speed;
        let ego = self.self_ctx;
        let r0 = route(self.ego_s);
        // The actual body starts at its observed centre and tangent, not
        // at an instantaneous jump to the tactical intent. Let the tracking
        // correction fade as the rack acquires the route.
        let error = ego.stabilise.t - r0.0;
        let rate_error = v * (self.slope - r0.1);
        let mut out = Screen {
            contact_at: f64::INFINITY, lateral_conflict: false, legal: true,
            speed: f64::INFINITY, donor: None, relevant: 0,
        };
        let s0 = ego.view.ego_s();
        let ego_since_view = self.track.signed_delta_s(s0, self.ego_s);
        for i in 0..=SWEEP_STEPS {
            let time = SWEEP_S * i as f64 / SWEEP_STEPS as f64;
            let progress=motion.distance(time);
            let station = self.track.wrap_s(self.ego_s + progress);
            let (line, tangent) = route(station);
            let u = (time / RESPONSE_S).min(1.0);
            let d = (1.0-u) * (1.0-u);
            let t = line + d * (error * (1.0+2.0*u) + rate_error * time);
            let yaw = if i == 0 { self.yaw } else {
                (tangent + d * (self.slope - r0.1)).datan()
            };
            let (el, ew) = projected_half_extents(ego.half_length, ego.half_width, yaw);
            let (low, high) = self.corridor.white_bounds(station);
            // White bounds already include the model's static half-width.
            // An angled body needs the extra projected width.
            let wander = (ew - ego.half_width).max(0.0);
            if i > 0 && strip.is_some() {
                let k = strip.unwrap().curvature(self.track, station);
                let lat = self.envelope.max_lat_accel(self.speed,0.0,1.0,1.0);
                if t < low + wander || t > high - wander || v*v*k.abs() > lat {
                    out.legal = false;
                }
            }

            for c in neighbours {
                let (cl, cw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
                let observed_v = c.s_dot.max(0.0);
                // Measured peer brake, not a guessed line or a permanent bad
                // speed. Carry observed lateral drift only as long as it has
                // support; retain a larger lateral reach during that period.
                let decel = ego.lead_model.decel(c.id).max(0.0);
                let seen = time + ego.delay;
                let v_time = if decel > 0.0 { seen.min(observed_v/decel) } else { seen };
                let peer_v = (observed_v - decel*v_time).max(0.0);
                let peer_s = c.ds - ego_since_view + 0.5 * (observed_v + peer_v) * v_time;
                let peer_t = c.t + c.t_dot * seen.min(RESPONSE_S);
                let ds = peer_s - progress;
                let both_l = el + cl;
                let both_w = ew + cw;
                let side = t - peer_t;
                // Broad projected footprint also gives an interpretable
                // margin. Narrow-phase oriented tests in frozen regression
                // cases ensure true overlaps are not accidental bystanders.
                if side.abs() > both_w + ROOM_M { continue; }
                // Do not give a lateral neighbour fictitious stopping
                // authority once it has passed fully behind the body.
                if ds >= -both_l - ROOM_M {
                    out.relevant |= 1_u32.checked_shl(c.id).unwrap_or(0);
                }
                if ds.abs() < both_l + ROOM_M && footprints_overlap(ds, -side, yaw,
                    (ego.half_length,c.half_length), c.yaw_rel, (ego.half_width,c.half_width)) {
                    out.contact_at = out.contact_at.min(time);
                    // Do not author an avoidance swerve for an ordinary
                    // following event. Test lateral displacement from the
                    // currently occupied ribbons rather than path labels.
                    let side_before = ego.stabilise.t - c.t;
                    out.lateral_conflict |= side_before.abs() > both_w + ROOM_M
                        || (side_before - side).abs() > ROOM_M;
                }
                // Longitudinal authority only for the same occupied strip
                // and only for the body ahead (a rear-side neighbour can
                // still veto a path without making this one slow down).
                if ds <= 0.0 || peer_s <= 0.0 || peer_v >= v { continue; }
                let room = peer_s - both_l - ROOM_M - peer_v * time;
                let cap = latest_approach(peer_v, room, self.braking, self.reaction);
                if cap < out.speed {
                    out.speed = cap;
                    out.donor = Some(Lead { id: c.id, gap: room, ds: peer_s, speed: peer_v });
                }
            }
        }
        out
    }
}

/// Both cars keep the same clock and have different braking capabilities.
fn stopping_room_cap(vl:f64,al:f64,gap:f64,ae:f64,tau:f64)->f64 {
    let ae=ae.max(0.1);
    let lead_stop=vl.max(0.0).powi(2)/(2.0*al.max(f64::EPSILON));
    let allowed=(gap-D0_M+lead_stop).max(0.0);
    let at=ae*tau.max(0.0);
    (at*at+2.0*ae*allowed).sqrt()-at
}

/// Relative-motion stopping distance: d = Δv * reaction + Δv²/(2a).
/// Includes no artificial standstill pace or fixed speed retention.
fn latest_approach(peer_speed: f64, room: f64, braking: f64, reaction: f64) -> f64 {
    let bt = braking.max(0.1)*reaction.max(0.0);
    peer_speed + (bt*bt + 2.0*braking.max(0.1)*room.max(0.0)).sqrt() - bt
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn choose(
    c: RoadContext<'_>, track: &Track, corridor: &Corridor, traj: &Trajectory,
    envelope: &PerformanceEnvelope, braking: f64, reaction: f64,
    nominal: &dyn Fn(f64) -> (f64,f64), held: Option<Strip>,
) -> Choice {
    let ego_s = c.stabilise.s;
    let speed = c.stabilise.speed.max(0.0);
    let yaw = c.stabilise.heading_error + traj.heading_offset_at(ego_s);
    let slope = (yaw - c.stabilise.sideslip).clamp(-0.70, 0.70).dtan()
        * (1.0 - track.frame_at(ego_s).curvature * c.stabilise.t).max(0.5);
    let geo = Geometry { track, corridor, envelope, self_ctx: c, ego_s, speed, yaw, slope, braking, reaction };
    let neighbours: Vec<_> = c.view.relative_cars(track).filter(|p| {
        let reach = 9.0 + (speed - p.s_dot).abs() * (SWEEP_S + c.delay);
        // Audit alongside and any possible closing car. Also concern
        // the immediate car ahead near equal speed: a single observation
        // is not evidence it cannot brake before the next review.
        p.ds.abs() < reach && (c.stabilise.t - p.t).abs() < 12.0
    }).collect();

    let proposed = geo.screen(nominal, &neighbours, None);
    // A compatible tactical route wins. Do not switch back while the old
    // strip is safe and the original route would cut through another body.
    let keep = held.map(|p| {
        let f = |s| (p.t(track,s), p.sample(track,s).1);
        (p, geo.screen(&f, &neighbours, Some(p)))
    });
    let mut choice = (None, proposed);
    if let Some((p, s)) = keep {
        // Equal outcomes favour keeping the already acquired strip until
        // tactical path and strip aim near the same position/tangent.
        let ahead = track.wrap_s(ego_s + speed*RESPONSE_S + 4.0);
        let compatible = (nominal(ahead).0 - p.t(track,ahead)).abs() <= 0.8;
        if s.legal && (!compatible || !proposed.clear()) && s.contact_at >= proposed.contact_at {
            choice = (Some(p), s);
        }
    }
    if proposed.lateral_conflict && !choice.1.clear() {
        let p = geo.continuation();
        let f = |s| (p.t(track,s), p.sample(track,s).1);
        let s = geo.screen(&f, &neighbours, Some(p));
        // Brake on the actual proposed route if neither option is legal;
        // don't point a closing car into an unverified new ribbon.
        if s.legal && (s.clear() || s.contact_at >= choice.1.contact_at + RESPONSE_S) {
            choice = (Some(p), s);
        }
    }
    Choice {
        strip: choice.0, speed: choice.1.speed, donor: choice.1.donor,
        observed: neighbours.iter().fold(0, |mask, c| mask | 1_u32.checked_shl(c.id).unwrap_or(0)),
        relevant: choice.1.relevant,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_road_strip_can_be_safe_when_coasting_but_intersect_while_braking() {
        let constant=Progress{speed:29.0,decel:0.0,goal:29.0,delay:0.0};
        let measured=Progress{speed:29.0,decel:4.0,goal:25.0,delay:0.2};
        let t=1.6;
        let rear=-3.0+26.0*t;
        let overlaps=|ego:Progress| footprints_overlap(rear-ego.distance(t),1.8,
            0.1,(2.325,2.325),-0.04,(0.955,0.955));
        assert!(!overlaps(constant));
        assert!(overlaps(measured));
    }

    #[test]
    fn measured_cut_is_overlap_but_parallel_route_is_not() {
        // #10/#11 in V15, at the approximately colliding frame of the
        // frozen physical contract. Positive relative ds does not imply
        // full longitudinal clearance with two ~4.65m road coupes.
        let hit = |t,yaw| footprints_overlap(3.90, t, yaw, (2.325,2.325), 0.0, (0.955,0.955));
        assert!(hit(-1.39, 0.22));
        assert!(!hit(-3.47, 0.0));
    }

    #[test]
    fn actual_ribbon_has_braking_authority_only_ahead() {
        let track = sim_track::load_track(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json")).unwrap();
        let params = sim_vehicle::VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/road_mustang.spec.json"
        )).unwrap();
        let corridor = Corridor::from_track(&track, 2.0, 0.5 * params.dimensions.width, 0.20);
        let envelope = PerformanceEnvelope::from_params(&params);
        let stabilise = PerceivedSelf { t: -3.1, speed: 33.0, ..PerceivedSelf::zeroed() };
        let view = TrafficView::empty();
        let lead_model = LeadModel::new();
        let self_ctx = RoadContext { view: &view, lead_model: &lead_model, stabilise: &stabilise,
            half_length: 2.325, half_width: 0.955, delay: 0.1, observed_decel:0.0 };
        let geo = Geometry { track: &track, corridor: &corridor, envelope: &envelope,
            self_ctx, ego_s: 0.0, speed: 33.0, yaw: 0.0, slope: 0.0, braking: 8.0, reaction: 0.3 };
        let path = |_| (-3.1, 0.0);
        let car = PerceivedCar {id: 3, ds: 8.0, t: -3.1, s_dot: 24.0, t_dot: 0.0,
            yaw_rel: 0.0, half_length: 2.325, half_width: 0.955};
        let in_lane = geo.screen(&path,&[car],None);
        assert!(in_lane.speed < geo.speed);
        assert_eq!(in_lane.donor.unwrap().id, 3);
        let next = geo.screen(&path,&[PerceivedCar {t: 0.0, ..car}],None);
        assert!(next.speed.is_infinite() && next.clear());
        assert_eq!(next.relevant, 0);
        let rear = geo.screen(&path,&[PerceivedCar {ds: -9.0,..car}],None);
        assert!(rear.speed.is_infinite() && rear.clear());
        assert_eq!(rear.relevant, 0);
        // The delayed rear centre can still physically overlap after
        // extrapolation. It matters for steering even without a brake cap.
        let overlapping_rear = geo.screen(&path,&[PerceivedCar {ds: -5.0,..car}],None);
        assert!(overlapping_rear.speed.is_infinite() && !overlapping_rear.clear());
    }

    #[test]
    fn parallel_capture_is_not_a_moving_reference_offset() {
        let track = sim_track::load_track(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json")).unwrap();
        let p = Strip {s0: 870.0, t0: -5.0, slope: 0.2, span: 20.0};
        assert_eq!(p.sample(&track, 870.0), (-5.0, 0.2, 0.0));
        assert_eq!(p.sample(&track, 890.0), (-3.0, 0.0, -0.0));
        assert_eq!(p.sample(&track, 985.0), p.sample(&track, 890.0));
    }

    #[test]
    fn adverse_lead_requires_braking_room_well_before_overlap() {
        let cap=stopping_room_cap(44.86,7.06,36.24,7.73,0.16);
        assert!(cap<51.92);
        let inv=cap*0.16+cap*cap/(2.0*7.73);
        assert!((inv-(36.24-D0_M+44.86_f64.powi(2)/(2.0*7.06))).abs()<1e-10);
        assert!(stopping_room_cap(44.86,0.4,36.24,7.73,0.16)>51.92);
    }

    #[test]
    fn pace_budget_inverts_relative_stopping_distance() {
        let cap = latest_approach(24.0,8.0,7.0,0.35);
        let closing = cap-24.0;
        assert!((closing*0.35+closing*closing/14.0-8.0).abs() < 1e-10);
        assert_eq!(latest_approach(24.0,0.0,7.0,0.35),24.0);
    }
}
