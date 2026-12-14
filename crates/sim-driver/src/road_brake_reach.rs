//! Longitudinal braking assurance for an actually occupied dry ROAD grid
//! ribbon. No steering, path ownership or target-offset choice is changed.
use crate::interaction::{Lead, D0_M};
use crate::perception::PerceivedSelf;
use crate::predictive::LeadModel;
use crate::traffic_gate::projected_half_extents;
use crate::traffic_view::TrafficView;
use sim_track::Track;

pub(crate) const OPENING_REACH_M: f64 = 1250.0;
const ROOM_M: f64 = 0.20;
const VISIBLE_DRIFT_S: f64 = 0.65;

#[derive(Clone, Copy)]
pub(crate) struct RoadBrakeReach<'a> {
    pub track: &'a Track,
    pub view: &'a TrafficView,
    pub stabilise: &'a PerceivedSelf,
    pub lead_model: &'a LeadModel,
    pub half_length: f64,
    pub half_width: f64,
    pub yaw: f64,
    pub braking: f64,
    pub reaction: f64,
    pub delay: f64,
}

impl RoadBrakeReach<'_> {
    // A fast car can need to respond to a braking lead before the
    // ordinary following-gap law is active. Qualify the evidence on
    // this actual selected route, not merely its default racing line.
    pub(crate) fn observed_braking_lead(&self, route: &dyn Fn(f64) -> f64) -> Option<(f64, Lead)> {
        let c = self;
        let advance = self.track.signed_delta_s(c.view.ego_s(), c.stabilise.s);
        // Advance the old sample to the same clock as the ego body;
        // do not charge the elapsed part of preview again as actuation.
        let reaction = (self.reaction - c.delay).max(0.0);
        let mut best = f64::INFINITY;
        let mut donor = None;
        let (el, ew) = projected_half_extents(c.half_length, c.half_width, c.yaw);
        // A stationary hypothetical front at this distance is already
        // beyond stopping reach; no real brake donor farther out binds.
        let reach = c.stabilise.speed.max(0.0) * reaction
            + 0.5 * c.stabilise.speed.max(0.0) * c.stabilise.speed.max(0.0) / self.braking.max(0.1)
            + D0_M
            + 2.0 * el;
        for car in c.view.relative_cars(self.track) {
            if car.ds <= 0.0 || car.ds > reach {
                continue;
            }
            let decel = c.lead_model.decel(car.id);
            if decel <= f64::EPSILON {
                continue;
            }
            let vl0 = car.s_dot.max(0.0);
            let dt = c.delay.min(vl0 / decel);
            let vl = (vl0 - decel * dt).max(0.0);
            let ds = car.ds - advance + 0.5 * (vl0 + vl) * dt;
            if ds <= 0.0 || ds > reach {
                continue;
            }
            let (cl, cw) = projected_half_extents(car.half_length, car.half_width, car.yaw_rel);
            let peer_t = car.t + car.t_dot * c.delay.min(VISIBLE_DRIFT_S);
            let crossing = self.track.wrap_s(c.stabilise.s + ds);
            // Same measured occupied ribbon and still on the proposed path
            // at the lead's station. Do not predict that either will
            // return to the line merely so we can regulate its speed.
            if (peer_t - c.stabilise.t).abs() > ew + cw + ROOM_M
                || (peer_t - route(crossing)).abs() > ew + cw + ROOM_M
            {
                continue;
            }
            let gap = ds - el - cl;
            let cap = stopping_room_cap(vl, decel, gap, self.braking, reaction);
            if cap < best {
                best = cap;
                donor = Some(Lead {
                    id: car.id,
                    gap,
                    ds,
                    speed: vl,
                });
            }
        }
        donor.map(|lead| (best, lead))
    }
}

/// Both cars keep the same clock and have different braking capabilities.
fn stopping_room_cap(vl: f64, al: f64, gap: f64, ae: f64, tau: f64) -> f64 {
    let ae = ae.max(0.1);
    let lead_stop = vl.max(0.0).powi(2) / (2.0 * al.max(f64::EPSILON));
    let allowed = (gap - D0_M + lead_stop).max(0.0);
    let at = ae * tau.max(0.0);
    (at * at + 2.0 * ae * allowed).sqrt() - at
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adverse_lead_requires_brake_before_the_bumpers_meet() {
        let cap = stopping_room_cap(44.86, 7.06, 36.24, 7.73, 0.16);
        assert!(cap < 51.92);
        assert!(
            (cap * 0.16 + cap * cap / (2.0 * 7.73)
                - (36.24 - D0_M + 44.86_f64.powi(2) / (2.0 * 7.06)))
                .abs()
                < 1e-10
        );
        assert!(stopping_room_cap(44.86, 0.4, 36.24, 7.73, 0.16) > 51.92);
    }
}
