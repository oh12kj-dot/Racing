//! A launch route is an alternative to following a slower car in its grid file.
//! Never choose a direction from a slot, rank, clock or random number.

use crate::interaction::EgoBody;
use crate::lateral::{LaneMerge, LanePath};
use crate::perception::PerceivedCar;
use crate::traffic_gate::projected_half_extents;
use crate::traffic_view::TrafficView;
use crate::SIM_DT;
use sim_track::Track;

#[derive(Default)]
pub(crate) struct Approach {
    last: Option<(u64, u64, u32, f64, f64)>,
}

impl Approach {
    /// Follow one real closing gap for an observation interval. Switching
    /// side, switching opponents, stale or skipped observations restart proof.
    pub fn observe(&mut self, ctx: &Launch<'_>, lane: &LanePath) -> Option<LaneMerge> {
        let prior = self.last.take();
        let (route, lead) = ctx.select(lane)?;
        let now = ctx.view.snapshot().sample_tick()?;
        let delay = ctx.view.snapshot().age_ticks()?.max(1);
        let (start, ds) = match prior {
            Some((last, start, id, side, ds))
                if last + 1 == now && id == lead.id && side * route.target > 0. =>
            {
                (start, ds)
            }
            _ => (now, lead.ds),
        };
        self.last = Some((now, start, lead.id, route.target, ds));
        (now - start >= delay && ds - lead.ds >= ctx.ego.half_width * 0.5).then_some(route)
    }
}

pub(crate) struct Launch<'a> {
    pub track: &'a Track,
    pub view: &'a TrafficView,
    pub ego: EgoBody,
    pub s: f64,
    pub t: f64,
    pub speed: f64,
    pub wet: bool,
}

impl Launch<'_> {
    pub fn select(&self, lane: &LanePath) -> Option<(LaneMerge, PerceivedCar)> {
        if !self.view.is_complete()
            || !(14.0..44.0).contains(&self.speed)
            || self.ego.yaw_rel.abs() > 0.16
            || (self.t - lane.t_lane).abs() > 0.9
        {
            return None;
        }
        let lead = self
            .view
            .relative_cars(self.track)
            .filter(|c| c.ds > 0. && c.ds < 32. && (c.t - self.t).abs() < 1.65)
            .min_by(|a, b| a.ds.total_cmp(&b.ds))?;
        // At the observed closing rate the time taken to move over must buy
        // at least one car length. Do not dive at a merely transient gap.
        let closing = self.speed - lead.s_dot;
        let time = if self.wet { 2.6 } else { 2.3 };
        // A short closing burst across an open gap is not itself pressure.
        // Require the same bumper headway we use to recognise a pressing rival.
        if crate::interaction::bumper_gap(&lead, self.ego.half_length)
            > self.speed * crate::driver::PRESSURE_GAP_S
            || lead.t_dot.abs() > 0.95
            || lead.yaw_rel.abs() > 0.15
            || closing * time < self.ego.half_length + lead.half_length
            || closing > 8.
            || lead.s_dot < 10.
            || lead.ds - 2.5 * closing > 5.0 + 0.44 * self.speed
        {
            return None;
        }
        [1., -1.]
            .into_iter()
            .filter_map(|side| self.route(lane, lead, side, time))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, p)| (p, lead))
    }

    /// Do not give up a viable passing lane just to slot in behind a
    /// slower rival. This can only postpone a merge, never authorise one.
    pub fn keep_route(&self, lane: &LanePath, line: &sim_line::Trajectory) -> bool {
        if !self.view.is_complete() || self.speed < 20. || self.ego.yaw_rel.abs() > 0.12 {
            return false;
        }
        let x = lane.x(self.track, self.s);
        let v = self.speed;
        if (lane.lane_t(x) - self.t).abs() > 0.85 {
            return false;
        }
        let (h, w) =
            projected_half_extents(self.ego.half_length, self.ego.half_width, self.ego.yaw_rel);
        let Some(tau) = self.view.snapshot().age_ticks().map(|a| a as f64 * SIM_DT) else {
            return false;
        };
        let mut advantage = false;
        for c in self.view.relative_cars(self.track) {
            if c.ds.abs() > 85. {
                continue;
            }
            let (oh, ow) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
            let ref_t = line.t_at(self.track.wrap_s(self.s + c.ds));
            let closing = v - c.s_dot;
            if c.ds > 0.
                && closing > 1.
                && c.ds - h - oh - 1.5 * closing < v * 0.45
                && (ref_t - c.t).abs() < w + ow
                && (c.t - self.t).abs() > w + ow + 0.85
            {
                advantage = true;
            }
            for i in 0..=6 {
                let u = i as f64 * 0.25;
                let dt = u + tau;
                let ds = c.ds - closing * dt;
                let rel = c.t + c.t_dot * dt.min(0.7) - lane.lane_t(x + u * v);
                if ds > -h - oh - 3. && ds < h + oh + 0.5 * v && rel.abs() < w + ow + 0.65 {
                    return false;
                }
            }
        }
        advantage
            && (0..=6).all(|i| {
                let d = v * i as f64 * 0.25;
                let t = lane.lane_t(x + d);
                let f = self.track.frame_at(self.track.wrap_s(self.s + d));
                f.curvature.abs() < 0.003
                    && t + w + 0.85 < f.width_left
                    && t - w - 0.85 > -f.width_right
            })
    }

    fn route(
        &self,
        lane: &LanePath,
        lead: PerceivedCar,
        side: f64,
        time: f64,
    ) -> Option<(f64, LaneMerge)> {
        let (h, w) =
            projected_half_extents(self.ego.half_length, self.ego.half_width, self.ego.yaw_rel);
        let (_, lead_w) = projected_half_extents(lead.half_length, lead.half_width, lead.yaw_rel);
        let target = lead.t + side * (lead_w + w + 1.05);
        let shift = target - lane.t_lane;
        if !(1.8..=4.5).contains(&(side * shift)) {
            return None;
        }
        let span = (time * (self.speed + 5.)).max(68.);
        let x = lane.x(self.track, self.s);
        let path = LaneMerge {
            x_m: x,
            l_m: span,
            target: shift,
        };
        let mut margin: f64 = 6.;
        for i in 0..=12 {
            let station = self.track.wrap_s(self.s + span * i as f64 / 12.);
            if !lane.paired_hold(self.track, station) {
                return None;
            }
            let road = self.track.frame_at(station);
            margin = margin.min((road.width_left - target).min(road.width_right + target) - w);
            if margin < 0.85 {
                return None;
            }
        }
        let age = self.view.snapshot().age_ticks()? as f64 * SIM_DT;
        for c in self.view.relative_cars(self.track) {
            if c.ds.abs() > 75. {
                continue;
            }
            let (oh, ow) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
            // A staggered neighbour can be just behind when the turn-in begins and
            // be beside by the time the route carries us into its file.
            if c.id != lead.id
                && side * (c.t - self.t) > 1.05
                && (target - c.t).abs() < w + ow + 0.95
                && c.ds > -14.0 - (c.s_dot - self.speed).max(0.) * time
                && c.ds < lead.ds + 12.
            {
                return None;
            }
            for i in 0..=14 {
                let dt = time * i as f64 / 12.;
                let rel = c.s_dot - self.speed;
                let ds = c.ds + rel * (dt + age);
                let longitudinal = ds.abs() - h - oh - rel.abs() * time / 24.;
                let lateral = c.t + c.t_dot * (dt + age).min(0.65);
                let ego_t = self.t + (target - self.t) * path.ease(x + dt / time * span).0;
                let width = (ego_t - lateral).abs() - w - ow;
                if longitudinal < 1.6 && width < 0.65 {
                    return None;
                }
                if c.id != lead.id
                    && ds > 0.
                    && ds < lead.ds + 4.
                    && (target - lateral).abs() < w + ow + 0.55
                {
                    return None;
                }
            }
        }
        Some((margin - shift.abs() * 0.4, path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lateral::LateralPath;
    use crate::perception::NeighbourTruth;
    use crate::snapshot::SnapshotBuffer;
    use crate::traffic_view::TrafficNoise;
    use sim_line::{Corridor, Trajectory};
    use sim_math::Rng;
    use sim_track::load_track;

    #[test]
    fn lanes_are_admitted_by_the_available_gap_not_the_grid() {
        let track = load_track(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/tracks/aoyama_ring.track.json"),
        )
        .unwrap();
        let corridor = Corridor::from_track(&track, 2., 1., 0.2);
        let line = Trajectory::reference(&corridor, &track, 2.);
        for side in [-1., 1.] {
            let car = |id, ds, t, speed| NeighbourTruth {
                id,
                s: 60.0 + ds,
                t: side * t,
                speed,
                s_dot: speed,
                t_dot: 0.,
                yaw_rel: 0.,
                half_length: 2.4,
                half_width: 1.,
                withdrawn: false,
            };
            let lead = car(1, 18., 0., 27.);
            let rear = car(3, -24., 3.1, 27.);
            let lane = LanePath::new(&track, &line, &corridor, 20., 0., 1., true);
            let check = |front, other, wet, count| {
                let mut b = SnapshotBuffer::new(0);
                let cars = [car(0, 0., 0., 30.), front, car(2, -1., -4.1, 31.), other];
                b.push(0, 0, count, &cars);
                let view = TrafficNoise::new([0.; 5]).perceive(
                    &b.snapshot(0),
                    60.,
                    &track,
                    &mut Rng::from_seed(7),
                );
                Launch {
                    track: &track,
                    view: &view,
                    ego: EgoBody {
                        half_length: 2.4,
                        half_width: 1.,
                        yaw_rel: 0.,
                    },
                    s: 60.,
                    t: 0.,
                    speed: 30.,
                    wet,
                }
                .select(&lane)
                .map(|(p, _)| p)
            };
            let r = check(lead, rear, false, 4).expect("open lane");
            assert!((r.target * side - 3.05).abs() < 1e-6);
            assert!(check(lead, rear, true, 4).unwrap().l_m > r.l_m);
            assert_eq!(check(lead, rear, false, 5), None, "incomplete view");
            assert_eq!(
                check(car(1, 18., 0., 31.), rear, false, 4),
                None,
                "no closing"
            );
            assert_eq!(
                check(car(1, 28., 0., 24.), rear, false, 4),
                None,
                "still outside the pressing headway"
            );
            assert_eq!(
                check(car(1, 7., 0., 25.), rear, false, 4),
                None,
                "no room to leave"
            );
            assert_eq!(
                check(
                    NeighbourTruth {
                        t_dot: side * 1.3,
                        ..lead
                    },
                    rear,
                    false,
                    4
                ),
                None,
                "lead moving"
            );
            for (ds, speed) in [(-28., 40.), (-10., 30.), (0., 29.), (22., 25.)] {
                assert_eq!(
                    check(lead, car(3, ds, 3., speed), false, 4),
                    None,
                    "occupied ds {ds}"
                );
            }
            let mut chosen = lane;
            chosen.launch = Some(r);
            let initial = LateralPath::Lane(lane);
            let separate = LateralPath::Lane(chosen);
            for s in [50., 59.9, 60.] {
                assert_eq!(initial.dt(&track, s), separate.dt(&track, s));
                assert_eq!(initial.dt1(&track, s), separate.dt1(&track, s));
                assert_eq!(initial.dt2(&track, s), separate.dt2(&track, s));
            }
            let mut last = 0.;
            for i in 0..=100 {
                let s = 60. + r.l_m * i as f64 / 100.;
                let delta = (separate.dt(&track, s) - initial.dt(&track, s)) * side;
                assert!(delta >= last - 1e-8 && delta <= 3.05 + 1e-8);
                last = delta;
            }
            assert!((last - 3.05).abs() < 1e-8);
            chosen.merge = Some(LaneMerge {
                x_m: 280.,
                l_m: 150.,
                target: 0.,
            });
            let merged = LateralPath::Lane(chosen);
            for s in [280., 299.9, 300.] {
                assert_eq!(merged.dt(&track, s), separate.dt(&track, s));
                assert_eq!(merged.dt1(&track, s), separate.dt1(&track, s));
                assert_eq!(merged.dt2(&track, s), separate.dt2(&track, s));
            }
            assert_eq!(merged.dt(&track, 450.), 0.);
            assert_eq!(merged.dt1(&track, 450.), 0.);
            assert_eq!(merged.dt2(&track, 450.), 0.);
        }
    }

    #[test]
    fn do_not_wait_without_both_space_and_a_slower_car_on_the_line() {
        let track = load_track(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/tracks/aoyama_ring.track.json"),
        )
        .unwrap();
        let corridor = Corridor::from_track(&track, 2., 1., 0.2);
        let line = Trajectory::reference(&corridor, &track, 2.);
        let mut lane = LanePath::new(&track, &line, &corridor, 0., line.t_at(0.), 1., true);
        lane.launch = Some(LaneMerge {
            x_m: 75.,
            l_m: 95.,
            target: 3.3,
        });
        let s = 560.;
        let t = lane.lane_t(s);
        let car = |id, ds, t, speed| NeighbourTruth {
            id,
            s: s + ds,
            t,
            speed,
            s_dot: speed,
            t_dot: 0.,
            yaw_rel: 0.,
            half_length: 2.4,
            half_width: 1.,
            withdrawn: false,
        };
        let should_wait = |line_speed, third| {
            let mut b = SnapshotBuffer::new(0);
            let cars = [
                car(0, 0., t, 45.),
                car(1, 24., line.t_at(s + 24.), line_speed),
                third,
            ];
            b.push(0, 0, 3, &cars);
            let view = TrafficNoise::new([0.; 5]).perceive(
                &b.snapshot(0),
                s,
                &track,
                &mut Rng::from_seed(7),
            );
            Launch {
                track: &track,
                view: &view,
                ego: EgoBody {
                    half_length: 2.4,
                    half_width: 1.,
                    yaw_rel: 0.,
                },
                s,
                t,
                speed: 45.,
                wet: false,
            }
            .keep_route(&lane, &line)
        };
        let clear = car(2, -26., t, 42.);
        assert!(should_wait(40., clear));
        assert!(!should_wait(46., clear));
        assert!(!should_wait(40., car(2, 16., t, 41.)));
        assert!(!should_wait(40., car(2, -13., t, 53.)));
    }
}
