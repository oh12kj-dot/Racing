//! Common ROAD opening path admission. Tactical stages propose; this last
//! stage gives geometry and pace the same observed occupied route.
use crate::interaction::{Interaction, Lead};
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

/// Edge conditioner for a tactical proposal that genuinely leaves paint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Paint {
    half_width: f64,
}

impl Paint {
    pub(crate) fn detect(track: &Track, s: f64, v: f64, half_width: f64,
        already: bool, t: &dyn Fn(f64) -> f64) -> Option<Self>
    {
        let shape = Self {half_width};
        // Inspect entire two-second forecast, not just the single
        // pursuit point. Retain a previous projection until it is identical
        // throughout the next reachable interval.
        (0..=SWEEP_STEPS).any(|i| {
            let x=track.wrap_s(s+(v*SWEEP_S+4.0)*i as f64/SWEEP_STEPS as f64);
            let (lo,hi)=shape.bounds(track,x);
            let margin=if already {shape.band()} else {0.0};
            let raw=t(x);
            raw<lo+margin || raw>hi-margin
        }).then_some(shape)
    }
    fn band(self) -> f64 { 0.5*self.half_width }
    fn bounds(self, track: &Track,s:f64) -> (f64,f64) {
        let f=track.frame_at(track.wrap_s(s));
        let m=self.half_width+ROOM_M;
        ((m-f.width_right).min(0.0),(f.width_left-m).max(0.0))
    }
    fn ceiling(t:f64, hi:f64, band:f64) -> f64 {
        let base=hi-band;
        if t<=base {return t;}
        if t>=hi+band {return hi;}
        // Unit slope with zero curvature at the beginning; zero slope
        // and curvature at the edge. Never stitch a flat sampled segment.
        let u=(t-base)/(2.0*band);
        base+2.0*band*(u-u*u*u+0.5*u*u*u*u)
    }
    pub(crate) fn t(self,track:&Track,s:f64,raw:f64) -> f64 {
        let (lo,hi)=self.bounds(track,s);
        let band=self.band().min(0.25*(hi-lo)).max(0.01);
        -Self::ceiling(-Self::ceiling(raw,hi,band),-lo,band)
    }
}

/// Curvature and heading of the selected *actual* path. The normal
/// planner/profile keep their existing analytic formulas off this route.
pub(crate) fn projected_geometry(track:&Track,s:f64,path:&dyn Fn(f64)->f64) -> (f64,f64) {
    const H:f64=1.0;
    let t=path(track.wrap_s(s));
    let a=path(track.wrap_s(s-H));
    let b=path(track.wrap_s(s+H));
    let d=(b-a)/(2.0*H);
    let dd=(b+a-2.0*t)/(H*H);
    let k=track.frame_at(s).curvature;
    let r=(1.0-k*t).max(0.5);
    let v2=r*r+d*d;
    (d.datan2(r), (k*(r*r+2.0*d*d)+r*dd)/(v2*v2.sqrt()))
}

/// Continuation of the observed tangent which settles to a constant
/// track-relative lateral coordinate. Initial/final curvature increment
/// is zero; peak |d²t/ds²| = 1.5 |slope| / span.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Strip {
    s0: f64,
    t0: f64,
    slope: f64,
    span: f64,
    shift: f64,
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
        let shift = self.shift;
        let h=self.span;
        (
            self.t0 + h * self.slope * (u - u2*u + 0.5*u2*u2)
                + shift * u2*u*(10.0 + u*(-15.0 + 6.0*u)),
            self.slope * d + (shift / h) * 30.0*u2*(1.0-u)*(1.0-u),
            self.slope * (-6.0*u*(1.0-u)) / h
                + (shift /(h*h))*60.0*u*(1.0-u)*(1.0-2.0*u),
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
    /// Reassess all remaining older brake candidates if the nearest old
    /// donor is physically separated on the chosen path.
    pub reassess: Option<&'a dyn Fn(Choice) -> Interaction>,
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
    fn continuation(&self, shift:f64) -> Strip {
        let ego = self.self_ctx.stabilise;
        let k = self.track.frame_at(self.ego_s).curvature.abs();
        let lat = self.envelope.max_lat_accel(self.speed, 0.0, 1.0, 1.0);
        let available = (0.70 * lat - k * self.speed * self.speed).max(0.15 * lat);
        // Sum upper bounds for the slope removal and quintic lateral
        // translation : a*h² >= 1.5 |slope| h + (10/sqrt(3)) |shift|.
        // This allocates a real lateral-grip budget rather than promising a
        // jump of one car width that cannot be completed in time.
        let a=available.max(0.1)/self.speed.powi(2).max(1.0);
        let b=1.5*self.slope.abs();
        let c=(10.0/3.0_f64.sqrt())*shift.abs();
        let needed=(b+(b*b+4.0*a*c).sqrt())/(2.0*a);
        let span=(self.speed*RESPONSE_S).max(needed).max(4.0);
        Strip { s0: self.ego_s, t0: ego.t, slope: self.slope, span,shift }
    }

    fn screen(&self, route: &dyn Fn(f64) -> (f64,f64), neighbours: &[PerceivedCar], strip: Option<Strip>) -> Screen {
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
            let station = self.track.wrap_s(self.ego_s + time*v);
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
                let ds = peer_s - time * v;
                let both_l = el + cl;
                let both_w = ew + cw;
                let side = t - peer_t;
                // For lateral authority, do not bank on a body already
                // alongside vacating its occupied strip. A visible drift
                // can continue or stop. Sample the nearest point of that
                // ribbon during longitudinal overlap, rather than letting
                // two drivers independently predict the other gives way.
                let occupied_now = c.t + c.t_dot * ego.delay.min(RESPONSE_S);
                let reserve_t = t.clamp(occupied_now.min(peer_t),occupied_now.max(peer_t));
                if ds.abs() < both_l + ROOM_M && footprints_overlap(ds, reserve_t-t, yaw,
                    (ego.half_length,c.half_length), c.yaw_rel, (ego.half_width,c.half_width)) {
                    out.contact_at = out.contact_at.min(time);
                    // A straight leader of an actual following event does
                    // not authorize escape. Crossing currently occupied
                    // lateral ribbons has a genuinely separate solution.
                    let side_before = ego.stabilise.t - occupied_now;
                    out.lateral_conflict |= side_before.abs() > both_w + ROOM_M
                        || (side_before - (t-reserve_t)).abs() > ROOM_M;
                }
                // Do not give the lateral reservation fake longitudinal
                // authority. Only the actually projected moving body, not
                // the candidate's uncertainty ribbon, may set the brake.
                if side.abs() > both_w + ROOM_M { continue; }
                if ds >= -both_l - ROOM_M {
                    out.relevant |= 1_u32.checked_shl(c.id).unwrap_or(0);
                }
                // Longitudinal authority only for the same occupied strip
                // and only for the body ahead (a rear-side neighbour can
                // still veto a path without making this one slow down).
                let age_for_speed = if decel>0.0 {ego.delay.min(observed_v/decel)} else {ego.delay};
                let peer_at_present = c.ds - ego_since_view
                    + observed_v*age_for_speed - 0.5*decel*age_for_speed*age_for_speed;
                if time == 0.0 || peer_at_present <= 0.0 || ds < -both_l { continue; }
                // Compare both bodies at the same future instant. The
                // observed lead already moved along its braking trajectory,
                // so its deceleration also consumes the follower's reserve.
                // A faster sideways vehicle may veto a lane without creating
                // a false hard brake for a currently rearward actor.
                let room = peer_s - both_l - ROOM_M;
                let cap = reachable_approach(room,time,self.braking,self.reaction);
                if cap < out.speed {
                    out.speed = cap;
                    out.donor = Some(Lead {id:c.id,gap:peer_at_present-both_l,ds:peer_at_present,speed:peer_v});
                }
            }
        }
        out
    }
}

/// Maximum initial ego speed whose reaction then full deliverable braking
/// stays behind the already-displaced front footprint at this *same* time.
/// Invert the time-limited integral, or the stopping integral if the
/// admissible car would already have come to rest before the sample.
fn reachable_approach(room:f64,time:f64,braking:f64,reaction:f64)->f64 {
    let t=time.max(1e-6);
    let room=room.max(0.0);
    if t<=reaction {return room/t;}
    let a=braking.max(0.1);
    let dur=t-reaction;
    let boundary=a*dur*reaction+0.5*a*dur*dur;
    if room>=boundary {
        (room+0.5*a*dur*dur)/t
    } else {
        let at=a*reaction;
        (at*at+2.0*a*room).sqrt()-at
    }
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
        let p = geo.continuation(0.0);
        let f = |s| (p.t(track,s), p.sample(track,s).1);
        let hold = geo.screen(&f, &neighbours, Some(p));
        if hold.legal && (hold.clear() || hold.contact_at >= choice.1.contact_at + RESPONSE_S) {
            choice = (Some(p), hold);
        }
        // Continuing in place is not safe when a real occupied strip
        // overlaps it. Try nearby routes only then; never chase an offset
        // for its own sake, or offer it without checking the full traverse.
        if !choice.1.clear() && speed>1.0 {
            let mut escape=None::<(Strip,Screen)>;
            for shift in [c.half_width, -c.half_width, 2.0*c.half_width+ROOM_M,-2.0*c.half_width-ROOM_M] {
                let p=geo.continuation(shift);
                if p.span>speed*SWEEP_S { continue; }
                let f=|s|(p.t(track,s),p.sample(track,s).1);
                let next=geo.screen(&f,&neighbours,Some(p));
                if !next.legal || !next.clear() {continue;}
                if escape.is_none_or(|(prev, result)| {
                    next.speed>result.speed || (next.speed==result.speed && p.shift.abs()<prev.shift.abs())
                }) {
                    escape=Some((p,next));
                }
            }
            if let Some((p,ok))=escape { choice=(Some(p),ok); }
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
    fn assigned_road_hold_does_not_inherit_the_racing_line_s_crossover() {
        let track=sim_track::load_track(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json")).unwrap();
        let corridor=Corridor::from_track(&track,2.0,1.0,0.20);
        let traj=Trajectory::reference(&corridor,&track,2.0);
        let start=track.wrap_s(-35.0);
        let lane=crate::lateral::LanePath::new_road_parallel(&track,&traj,&corridor,start,
            -2.117,1.0,false);
        for station in [220.0,232.0,250.0,870.0,900.0,980.0] {
            let x=lane.x(&track,station);
            assert!((lane.lane_t(x)+2.117).abs()<1e-8, "at {station} {}",lane.lane_t(x));
        }
        let s=232.0;
        let mut merging=lane;
        merging.merge=Some(crate::lateral::LaneMerge {x_m:lane.x(&track,s),l_m:80.0,target:0.0});
        let held=crate::lateral::LateralPath::Lane(lane);
        let merging=crate::lateral::LateralPath::Lane(merging);
        assert_eq!(held.dt(&track,s),merging.dt(&track,s));
        assert_eq!(held.dt1(&track,s),merging.dt1(&track,s));
        assert_eq!(held.dt2(&track,s),merging.dt2(&track,s));
    }

    #[test]
    fn paint_projection_remains_smooth_and_never_cmds_beyond_the_edge() {
        let ceiling = |t| Paint::ceiling(t,6.0,0.5);
        assert_eq!(ceiling(5.0),5.0);
        assert_eq!(ceiling(7.0),6.0);
        assert_eq!(ceiling(6.5),6.0);
        let h=0.0001;
        for (t,rate) in [(5.5,1.0),(6.5,0.0)] {
            assert!(((ceiling(t+h)-ceiling(t-h))/(2.0*h)-rate).abs()<1e-6);
            assert!(((ceiling(t+h)+ceiling(t-h)-2.0*ceiling(t))/(h*h)).abs()<0.001);
        }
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
            half_length: 2.325, half_width: 0.955, delay: 0.1, reassess: None };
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
        let p = Strip {s0: 870.0, t0: -5.0, slope: 0.2, span: 20.0, shift: 0.0};
        assert_eq!(p.sample(&track, 870.0), (-5.0, 0.2, 0.0));
        assert_eq!(p.sample(&track, 890.0), (-3.0, 0.0, -0.0));
        assert_eq!(p.sample(&track, 985.0), p.sample(&track, 890.0));
        let translated=Strip{shift:1.0,..p};
        assert_eq!(translated.sample(&track,870.0),p.sample(&track,870.0));
        assert_eq!(translated.sample(&track,890.0),(-2.0,0.0,0.0));
    }

    #[test]
    fn pace_budget_inverts_both_braking_intervals() {
        let a=7.0;
        let reaction=0.35;
        let t=1.25;
        for d in [0.35,8.0,42.0] {
            let v=reachable_approach(d,t,a,reaction);
            let brake_t=(t-reaction).min(v/a);
            let at_t=v*reaction+v*brake_t-0.5*a*brake_t*brake_t;
            assert!((d-at_t).abs()<1e-10);
        }
        let c0=6.0;
        let vc=26.0;
        let room_if_coast=c0+vc*t;
        let room_if_brake=room_if_coast-0.5*6.0*t*t;
        assert!(reachable_approach(room_if_brake,t,a,reaction)
            < reachable_approach(room_if_coast,t,a,reaction));
    }
}
