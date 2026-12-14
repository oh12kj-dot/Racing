//! Occupied road strips during a standing-grid handoff. The ego follows its
//! held or candidate merge path; other cars follow their observed motion, not
//! an assumed return to the racing line. The same sweep tests a merge and the
//! braking space of an intersecting front car.
use crate::interaction::{safe_speed, D0_M};
use crate::perception::PerceivedCar;
use crate::traffic_gate::{projected_half_extents, LAT_ACCEL_ALLOWANCE, LON_ACCEL_ALLOWANCE};
use crate::SIM_DT;

pub(crate) struct OpeningCorridor {
    pub lateral: f64,
    pub speed: f64,
    pub yaw: f64,
    pub half_length: f64,
    pub half_width: f64,
    pub observation_age: f64,
    pub reaction: f64,
    pub braking: f64,
    pub lateral_pad: f64,
}

impl OpeningCorridor {
    /// Keep acceleration uncertainty on the observed neighbour; never extend
    /// measured braking beyond standstill.
    fn peer(car: &PerceivedCar, decel: f64, seconds: f64) -> (f64, f64) {
        let v0 = car.s_dot.max(0.0);
        let t = if decel > 0.0 {
            seconds.min(v0 / decel)
        } else {
            seconds
        };
        let speed = (v0 - decel * t).max(0.0);
        (car.ds + (v0 + speed) * t * 0.5, speed)
    }

    /// Two cars share the same place at the same time. The ego tracking-error
    /// hull contains both continuation of its present error and convergence
    /// onto its chosen path. Longitudinal allowance is the braking space for
    /// pace decisions or the physical stand-off for a lateral merge.
    fn overlaps(
        &self,
        path: &dyn Fn(f64) -> f64,
        car: &PerceivedCar,
        decel: f64,
        horizon: f64,
        uncertain_future: bool,
        allowed_gap: impl Fn(f64) -> f64,
    ) -> bool {
        let (ego_l, ego_w) = projected_half_extents(self.half_length, self.half_width, self.yaw);
        let (peer_l, peer_w) = projected_half_extents(car.half_length, car.half_width, car.yaw_rel);
        let error = self.lateral - path(0.0);
        let n = (horizon / SIM_DT).ceil() as u32;
        for tick in 0..=n {
            let future = (f64::from(tick) * SIM_DT).min(horizon);
            let seconds = self.observation_age + future;
            let d = self.speed * seconds;
            let (peer_s, peer_v) = Self::peer(car, decel, seconds);
            let relative_s = peer_s - d;
            let uncertainty_s = 0.5 * LON_ACCEL_ALLOWANCE * self.observation_age.powi(2);
            let length = ego_l + peer_l + uncertainty_s;
            if relative_s < -length - D0_M || relative_s > length + allowed_gap(peer_v) {
                continue;
            }
            let centre = path(d) + 0.5 * error;
            let peer_t = car.t + car.t_dot * seconds;
            let lateral_horizon = if uncertain_future {
                seconds
            } else {
                self.observation_age
            };
            let uncertainty_t = 0.5 * LAT_ACCEL_ALLOWANCE * lateral_horizon.powi(2);
            let width = ego_w + peer_w + 0.5 * error.abs() + self.lateral_pad + uncertainty_t;
            if (peer_t - centre).abs() <= width {
                return true;
            }
        }
        false
    }

    /// A real observed occupied strip, not a possible lateral swing by a
    /// currently parallel far-away car. Used to veto or accept a line change,
    /// never to waive longitudinal braking.
    pub(crate) fn observed_crossing(
        &self,
        path: &dyn Fn(f64) -> f64,
        car: &PerceivedCar,
        decel: f64,
        horizon: f64,
    ) -> bool {
        self.overlaps(path, car, decel, horizon, false, |_| D0_M)
    }

    /// A proposed lateral merge has to leave physical room throughout the
    /// transition, including to an approaching rear car.
    pub(crate) fn merge_clear(
        &self,
        path: &dyn Fn(f64) -> f64,
        car: &PerceivedCar,
        decel: f64,
        merge_time: f64,
    ) -> bool {
        !self.overlaps(path, car, decel, merge_time + self.reaction, true, |_| D0_M)
    }

    /// A faster car can still cut across the ego's body before it has
    /// actually pulled clear. In this branch require projected body overlap,
    /// not a possible future lateral deviation or a desired following gap.
    fn passing_while_crossing(
        &self,
        path: &dyn Fn(f64) -> f64,
        car: &PerceivedCar,
        decel: f64,
        preview: f64,
    ) -> Option<f64> {
        let (own_l, own_w) = projected_half_extents(self.half_length, self.half_width, self.yaw);
        let (car_l, car_w) = projected_half_extents(car.half_length, car.half_width, car.yaw_rel);
        let length = own_l + car_l;
        let error = self.lateral - path(0.0);
        let age = self.observation_age;
        let lag_uncertainty = 0.5 * LAT_ACCEL_ALLOWANCE * age * age;
        let width = own_w + car_w + 0.5 * error.abs() + self.lateral_pad + lag_uncertainty;
        let (at_now, speed_now) = Self::peer(car, decel, age);
        let distance_now = at_now - self.speed * age;
        if distance_now <= 0.0 || (distance_now > length && decel == 0.0 && speed_now >= self.speed)
        {
            return None;
        }
        let samples = (preview / SIM_DT).ceil() as u32;
        for sample in 0..=samples {
            let future = (f64::from(sample) * SIM_DT).min(preview);
            let seconds = age + future;
            let d = self.speed * seconds;
            let (s, _) = Self::peer(car, decel, seconds);
            let gap = s - d;
            if (0.0..=length).contains(&gap)
                && (car.t + car.t_dot * seconds - path(d) - 0.5 * error).abs() <= width
            {
                let missing_room = length + D0_M - gap;
                return Some((self.speed - missing_room / future.max(self.reaction)).max(0.0));
            }
        }
        None
    }

    /// Only an ahead vehicle that is closing into the *selected* strip can
    /// impose this additional target. Ordinary in-path checks remain active.
    pub(crate) fn crossing_cap(
        &self,
        path: &dyn Fn(f64) -> f64,
        car: &PerceivedCar,
        decel: f64,
        max_preview: f64,
    ) -> Option<f64> {
        let (_, peer_at_reaction) = Self::peer(car, decel, self.observation_age + self.reaction);
        let closing = self.speed - peer_at_reaction;
        if closing <= 0.0 {
            return self.passing_while_crossing(path, car, decel, max_preview);
        }
        if car.ds <= 0.0 {
            return None;
        }
        let a = self.braking.max(1.0);
        let horizon = (self.reaction + closing / a).min(max_preview);
        let (ego_l, _) = projected_half_extents(self.half_length, self.half_width, self.yaw);
        let (peer_l, _) = projected_half_extents(car.half_length, car.half_width, car.yaw_rel);
        let space = D0_M + closing * self.reaction + closing * closing / (2.0 * a);
        // Reject far-away cars before sampling the actual paths. Charge all
        // observed closing projected over the response, not expected opening.
        if car.ds > ego_l + peer_l + space + (self.observation_age + horizon) * closing {
            return None;
        }
        if !self.overlaps(path, car, decel, horizon, true, |v| {
            let dv = (self.speed - v).max(0.0);
            D0_M + dv * self.reaction + dv * dv / (2.0 * a)
        }) {
            return None;
        }
        let (peer_s, _) = Self::peer(car, decel, self.observation_age);
        let gap = peer_s - self.speed * self.observation_age - ego_l - peer_l;
        Some(safe_speed(
            peer_at_reaction,
            gap,
            self.speed,
            a,
            self.reaction,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car(ds: f64, t: f64, speed: f64, side: f64) -> PerceivedCar {
        PerceivedCar {
            id: 1,
            ds,
            t,
            s_dot: speed,
            t_dot: side,
            yaw_rel: 0.0,
            half_length: 2.4,
            half_width: 0.94,
        }
    }

    #[test]
    fn faster_car_cutting_before_its_tail_is_clear_requires_pace_yield() {
        let held = |_| -0.02;
        let ego = OpeningCorridor {
            lateral: -0.02,
            speed: 26.46,
            yaw: 0.0,
            half_length: 2.40,
            half_width: 0.94,
            observation_age: 17.0 / 60.0,
            reaction: 0.22,
            braking: 7.0,
            lateral_pad: 0.3,
        };
        let c = car(2.54, -3.49, 31.74, 4.41);
        assert!(ego.crossing_cap(&held, &c, 0.0, 2.5).unwrap() < ego.speed);
        assert!(ego
            .crossing_cap(&held, &car(2.54, -3.49, 31.74, -4.41), 0.0, 2.5)
            .is_none());
        assert!(ego
            .crossing_cap(&held, &car(9.0, -3.49, 31.74, 4.41), 0.0, 2.5)
            .is_none());
        assert!(ego
            .crossing_cap(&held, &car(-4.0, -3.49, 31.74, 4.41), 0.0, 2.5)
            .is_none());
    }

    #[test]
    fn actual_occupied_strips_govern_road_handoff() {
        let held = |_| -4.0;
        let ego = OpeningCorridor {
            lateral: -4.0,
            speed: 34.0,
            yaw: 0.0,
            half_length: 2.4,
            half_width: 0.94,
            observation_age: 0.25,
            reaction: 0.48,
            braking: 7.0,
            lateral_pad: 0.3,
        };
        let parallel = car(8.0, 0.0, 30.0, 0.0);
        assert!(ego.crossing_cap(&held, &parallel, 0.0, 2.5).is_none());
        let crossing = car(8.0, 0.0, 30.0, -3.6);
        assert!(ego.crossing_cap(&held, &crossing, 0.0, 2.5).is_some());
        let lead = car(8.596, -4.0, 31.460, -0.001);
        assert!(ego.crossing_cap(&held, &lead, 4.0, 2.5).unwrap() < ego.speed);
        let merge = |d: f64| (-4.0 + d / 14.0).min(0.0);
        assert!(ego.crossing_cap(&merge, &parallel, 0.0, 2.5).is_some());
        let rear = car(-10.0, 0.0, 40.0, 0.0);
        assert!(!ego.merge_clear(&merge, &rear, 0.0, 1.3));
        assert!(ego.crossing_cap(&held, &rear, 0.0, 2.5).is_none());
        assert!(ego
            .crossing_cap(&held, &car(8.0, -4.0, 45.0, 0.0), 0.0, 2.5)
            .is_none());
    }
}
