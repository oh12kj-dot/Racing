//! Space to finish a side-by-side exit on rain tyres.
//! Optional *additional* room; this never waives the standard overlap or braking checks.

use crate::interaction::EgoBody;
use crate::perception::PerceivedCar;
use crate::traffic_gate::projected_half_extents;
use crate::traffic_view::TrafficView;
use crate::SIM_DT;
use sim_track::Track;

/// A side request farther out than the shoulder cannot be fulfilled here.
/// Don't turn the pointwise hard limit into a lasting offset back INTO the
/// neighbouring car. Planner::clamp_target still clips every actual aim point.
pub(crate) fn reversed_by_limit(wanted: f64, side: f64, limited: f64) -> bool {
    (side - wanted) * (limited - wanted) < 0.0
}

/// On rain tyres, preserve the established pace policy at racing speed and
/// through bends; release only when the road opens and the pair is well below pace.
pub(crate) fn slow_exit(track: &Track, s: f64, speed: f64, profile: f64) -> bool {
    (10.0..30.0).contains(&speed)
        && profile > 1.35 * speed
        && [0., 15., 30., 45.]
            .iter()
            .all(|d| track.frame_at(track.wrap_s(s + d)).curvature.abs() < 0.003)
}

pub(crate) struct InsideLine<'a> {
    pub track: &'a Track,
    pub view: &'a TrafficView,
    pub ego: EgoBody,
    pub s: f64,
    pub t: f64,
    pub speed: f64,
}

impl InsideLine<'_> {
    /// Don't move across another car. For a trailing arrival count projected
    /// lengths and charge closing over the perception delay and one more second.
    fn occupied(&self, outer: u32, side: f64) -> bool {
        let (length, _) =
            projected_half_extents(self.ego.half_length, self.ego.half_width, self.ego.yaw_rel);
        let horizon = self.view.snapshot().age_ticks().unwrap_or(0) as f64 * SIM_DT + 1.0;
        self.view.relative_cars(self.track).any(|n| {
            let across = (n.t - self.t) * side;
            if n.id == outer || n.ds >= 20.0 || across <= -1.0 || across >= 4.5 {
                return false;
            }
            let (other, _) = projected_half_extents(n.half_length, n.half_width, n.yaw_rel);
            let gap = n.ds.abs() - length - other - (n.s_dot - self.speed).max(0.0) * horizon;
            n.ds >= 0.0 || gap < 1.25
        })
    }

    fn shoulder_room(&self, c: PerceivedCar) -> Option<(f64, f64)> {
        let dt = self.t - c.t;
        if !(-1.5..8.0).contains(&c.ds)
            || (c.s_dot - self.speed).abs() > 7.0
            || !(1.6..=4.5).contains(&dt.abs())
        {
            return None;
        }
        let side = dt.signum(); // from the outside car towards the inside
        let f = self.track.frame_at(self.track.wrap_s(self.s + c.ds));
        let width = if side > 0.0 {
            f.width_right
        } else {
            f.width_left
        };
        let (_, hw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
        // Both on the same half, outer car's projected flank in the shoulder band.
        if -side * c.t + hw < width * 0.74 || -side * self.t < 0.0 || self.occupied(c.id, side) {
            return None;
        }
        // Give a shoulder-running neighbour a place to come back to. Carry
        // observed inward motion for half a second, never more than one metre.
        let inward = (side * c.t_dot * 0.5).clamp(0.0, 1.0);
        let anticipated = side * (side * c.t + inward).max(-width + hw + 0.25);
        let shift = anticipated + side * (self.ego.half_width + hw + 1.25);
        let fits = [0., 12., 24., 36.].iter().all(|d| {
            let f = self.track.frame_at(self.track.wrap_s(self.s + d));
            shift > -f.width_right + self.ego.half_width + 0.5
                && shift < f.width_left - self.ego.half_width - 0.5
        });
        fits.then_some((side, shift))
    }

    /// This is an exit from a slow bend, not a new line choice through a
    /// high-speed corner or a command to turn during recovery.
    pub fn open_exit(&self, profile: f64) -> bool {
        self.view.is_complete()
            && self.ego.yaw_rel.abs() < 0.28
            && slow_exit(self.track, self.s, self.speed, profile)
    }

    /// The driver taking the inside also needs to be aligned with the road.
    pub fn bounds(&self, profile: f64, mut room: (f64, f64)) -> (f64, f64) {
        if !self.open_exit(profile) || self.ego.yaw_rel.abs() >= 0.12 {
            return room;
        }
        for c in self.view.relative_cars(self.track) {
            if let Some((side, t)) = self.shoulder_room(c) {
                if side > 0.0 {
                    room.0 = room.0.max(t);
                } else {
                    room.1 = room.1.min(t);
                }
            }
        }
        room
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perception::NeighbourTruth;
    use crate::snapshot::SnapshotBuffer;
    use crate::traffic_view::TrafficNoise;
    use sim_math::Rng;
    use sim_track::load_track;

    #[test]
    fn a_clipped_outward_request_is_not_an_instruction_to_turn_in() {
        for side in [-1., 1.] {
            assert!(reversed_by_limit(8.6 * side, 8.9 * side, 6.9 * side));
            assert!(!reversed_by_limit(5.0 * side, 8.9 * side, 6.9 * side));
            assert!(!reversed_by_limit(5.0 * side, 4.0 * side, 4.0 * side));
            assert!(!reversed_by_limit(5.0 * side, 5.0 * side, 4.0 * side));
        }
    }

    #[test]
    fn room_on_both_sides_only_when_the_inside_route_is_clear() {
        let track = load_track(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/tracks/aoyama_ring.track.json"),
        )
        .unwrap();
        assert!(slow_exit(&track, 3700., 20., 44.));
        assert!(!slow_exit(&track, 3700., 32., 50.));
        assert!(!slow_exit(&track, 3700., 6., 44.));
        assert!(!slow_exit(&track, 3580., 20., 44.));
        let open = (f64::NEG_INFINITY, f64::INFINITY);
        for side in [-1., 1.] {
            let car = |id, ds, t, speed| NeighbourTruth {
                id,
                s: 3700.0 + ds,
                t: side * t,
                speed,
                s_dot: speed,
                t_dot: 0.0,
                yaw_rel: 0.0,
                half_length: 2.4,
                half_width: 1.0,
                withdrawn: false,
            };
            let check = |other, profile| {
                let mut b = SnapshotBuffer::new(0);
                let cars = [car(0, 0., 4.5, 20.), car(1, 1., 7.8, 20.), other];
                b.push(0, 0, 3, &cars);
                let view = TrafficNoise::new([0.0; 5]).perceive(
                    &b.snapshot(0),
                    3700.,
                    &track,
                    &mut Rng::from_seed(7),
                );
                let plan = InsideLine {
                    track: &track,
                    view: &view,
                    s: 3700.,
                    t: side * 4.5,
                    speed: 20.,
                    ego: EgoBody {
                        half_length: 2.4,
                        half_width: 1.,
                        yaw_rel: 0.,
                    },
                };
                plan.bounds(profile, open)
            };
            let receding = car(2, -8., 3., 19.);
            let route = check(receding, 44.);
            let t = if side > 0. { route.1 } else { route.0 };
            assert!((t * side - 3.).abs() < 0.01);
            assert_eq!(check(car(2, -8., 3., 25.), 44.), open);
            assert_eq!(check(car(2, 0., 2., 19.), 44.), open);
            assert_eq!(check(car(2, 14., 3., 15.), 44.), open);
            assert_eq!(check(receding, 24.), open);
        }
    }
}
