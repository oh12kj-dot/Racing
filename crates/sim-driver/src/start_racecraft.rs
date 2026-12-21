//! Racecraft during the green opening: compare a few continuously driveable
//! paths using the same delayed view as the rest of the driver. This selects a
//! route, not a speed cap; ordinary traffic, tyre, flag and recovery control stay
//! authoritative. A lane is not reserved by grid position or by finishing rank.
use crate::lateral::{LanePath, LateralPath};
use crate::perception::{PerceivedCar, PerceivedSelf};
use crate::planner::offset_transition_length;
use crate::predictive::LeadModel;
use crate::traffic_gate::projected_half_extents;
use sim_math::DetMath;
use sim_line::{PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_track::Track;

const STEP_S: f64 = 0.25;
const STEPS: usize = 12;
const BODY_PAD_M: f64 = 0.65;
const BUMPER_PAD_M: f64 = 1.50;

pub(crate) struct Opening<'a> {
    pub track: &'a Track,
    pub trajectory: &'a Trajectory,
    pub profile: &'a SpeedProfile,
    pub envelope: &'a PerformanceEnvelope,
    pub perceived: &'a PerceivedSelf,
    pub leads: &'a LeadModel,
    pub reaction: f64,
    pub half_length: f64,
    pub half_width: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Route {
    Stay,
    Shift { to: f64, span: f64 },
    Release { span: f64, target: f64 },
}

#[derive(Clone, Copy)]
struct Traffic {
    ds: f64,
    lateral: f64,
    speed: f64,
    lateral_speed: f64,
    decel: f64,
    half_length: f64,
    half_width: f64,
}

impl Traffic {
    fn new(c: PerceivedCar, leads: &LeadModel) -> Self {
        let (half_length, half_width) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
        Self {
            ds: c.ds,
            lateral: c.t,
            speed: c.s_dot.max(0.0),
            lateral_speed: c.t_dot,
            decel: leads.decel(c.id).clamp(-4.0, 8.0),
            half_length,
            half_width,
        }
    }

    fn future(self, time: f64) -> (f64, f64) {
        // Trust measured braking for at most one second, then carry the
        // observed pace. Never extrapolate a stopped car backwards.
        let dt = time.min(1.0).min(if self.decel > 0.0 { self.speed / self.decel } else { time });
        let ds = (self.speed - self.decel * dt) * (time - dt)
            + self.speed * dt - 0.5 * self.decel * dt * dt;
        // A short motion forecast, not a prediction that this car wants to
        // drive onto our preferred line. Regular interaction rechecks it
        // every tick, including after this route has been committed.
        (self.ds + ds, self.lateral + self.lateral_speed * time.min(1.25))
    }
}

impl Opening<'_> {
    pub(crate) fn choose(
        &self,
        lane: LanePath,
        cars: impl Iterator<Item = PerceivedCar>,
        allow_shift: bool,
        may_release: bool,
    ) -> Option<LanePath> {
        let s = self.track.wrap_s(self.perceived.s);
        let v = self.perceived.speed.max(0.0);
        if lane.merge.is_some() || !lane.shift_ready(self.track, s) || v < 8.0
            || !self.perceived.within_limits || self.perceived.sideslip.abs() > 0.17
        {
            return None;
        }
        let traffic: Vec<_> = cars
            .filter(|c| (-60.0..150.0).contains(&c.ds))
            .map(|c| Traffic::new(c, self.leads))
            .collect();
        let now = lane.lane_t(lane.x(self.track, s));
        let error = (self.perceived.t - now).clamp(-0.6, 0.6);
        let mut best = self.score(&lane, &traffic, error, true).unwrap_or(-120.0);
        let mut choice = Route::Stay;
        let old_shift = lane.opening_offset();
        let span_for = |delta: f64| {
            offset_transition_length(delta.abs(), v, self.reaction, self.envelope)
                // Reserve tracking time for the near release of the clutch and
                // the faster cars' growth in speed through the change.
                .max(1.9 * v).max(1.875 * delta.abs() / 0.13).max(26.0)
        };
        if allow_shift && best < -3.0 {
            for delta in [-2.8_f64, 2.8, -1.8, 1.8] {
                let to = old_shift + delta;
                if to.abs() > 3.6 {
                    continue;
                }
                let span = span_for(delta);
                let candidate = lane.with_shift(self.track, s, to, span);
                if let Some(score) = self.score(&candidate, &traffic, error, false) {
                    let utility = score - 0.95 * delta.abs();
                    if utility > best + 1.8 && self.swept_clear(&candidate, s, (span + 260.0).max(440.0)) {
                        best = utility;
                        choice = Route::Shift { to, span };
                    }
                }
            }
        }
        if may_release {
            // Leaving grid-mode and moving to the solo line are distinct.
            // Establishing a continuous racing offset opens the usual
            // alongside/defence/pass state machine even when the solo line
            // is occupied. A driver need not occupy any prescribed lane.
            let near = self.track.wrap_s(s + 2.2 * v);
            let stay_offset = lane.lane_t(lane.x(self.track, near)) - self.trajectory.t_at(near);
            let current = lane.lane_t(lane.x(self.track, s)) - self.trajectory.t_at(s);
            let slot = 2.0 * self.half_width + 0.45;
            for target in [0.0, stay_offset.clamp(-slot, slot), -slot, slot] {
                let span = span_for(target - current);
                let candidate = lane.with_release(self.track, s, span, target);
                if let Some(score) = self.score(&candidate, &traffic, error, false) {
                    let pre = self.track.wrap_s(s + (span - 0.25).max(0.0));
                    let (end, slope, _) = candidate.eval(self.track, pre);
                    let continuous = (end - target).abs() < 0.12 && slope.abs() < 0.055;
                    // A modest benefit to handing over now when
                    // clearance is comparable. A shorter movement is preferred.
                    let credit = 1.4 - 0.14 * (target - current).abs();
                    if score + credit > best && continuous {
                        let after = self.track.wrap_s(s + span);
                        let distance = crate::attack::next_corner_exit(
                            self.track, self.trajectory, self.profile, after,
                        ).unwrap_or(140.0).clamp(110.0, 790.0);
                        if !self.swept_clear(&candidate, s, span + distance) {
                            continue;
                        }
                        best = score + credit;
                        choice = Route::Release { span, target };
                    }
                }
            }
        }
        match choice {
            Route::Stay => None,
            Route::Shift { to, span } => Some(lane.with_shift(self.track, s, to, span)),
            Route::Release { span, target } => Some(lane.with_release(self.track, s, span, target)),
        }
    }

    fn legal(&self, lane: &LanePath, s: f64, error: f64) -> bool {
        let t = lane.lane_t(lane.x(self.track, s)) + error;
        let yaw = self.path_yaw(lane, s);
        let (length, width) = projected_half_extents(self.half_length, self.half_width, yaw);
        let r = width + 0.40;
        [-length, 0.0, length].into_iter().all(|ds| {
            let frame = self.track.frame_at(self.track.wrap_s(s + ds));
            t - r >= -frame.width_right && t + r <= frame.width_left
        })
    }

    fn path_yaw(&self, lane: &LanePath, s: f64) -> f64 {
        let q1 = lane.eval(self.track, s).1;
        (self.trajectory.heading_offset_at(s).dtan() + q1).datan()
    }

    fn swept_clear(&self, lane: &LanePath, start: f64, length: f64) -> bool {
        // Cover the whole transition and the following entry/bend, not just
        // the last time sample of traffic prediction. Check the full yawed
        // footprint at each station, including the two ends of the car.
        let samples = (length / 5.0).ceil() as usize;
        let path = LateralPath::Lane(*lane);
        (0..=samples).all(|i| {
            let at = self.track.wrap_s(start + i as f64 * length / samples as f64);
            if !self.legal(lane, at, 0.0) {
                return false;
            }
            // Keeping the body inside is necessary but insufficient: the
            // line cannot buy space by inducing a large artificial hairpin
            // through the next corner. Use the same curvature the planner
            // brakes for, scaled by the vehicle's own available lateral grip.
            let kappa = path.kappa_path(self.track, self.trajectory, at);
            let reference_speed = self.profile.v_at(at);
            let test_v = 0.81 * reference_speed;
            let available = self.envelope.max_lat_accel(
                test_v, self.track.frame_at(at).banking, 1.0, kappa.signum(),
            );
            test_v * test_v * kappa.abs() <= 0.95 * available
        })
    }

    /// Estimate foregone progress over the immediate horizon (metres).
    /// In a candidate change, physical overlap with any car is a veto;
    /// in the incumbent path it is a reason to seek another line.
    fn score(&self, lane: &LanePath, traffic: &[Traffic], error: f64, incumbent: bool) -> Option<f64> {
        let s = self.track.wrap_s(self.perceived.s);
        let mut speed = self.perceived.speed.max(0.0);
        let mut ds = 0.0;
        let mut lost = 0.0_f64;
        for k in 1..=STEPS {
            let dt = k as f64 * STEP_S;
            let at = self.track.wrap_s(s + ds);
            // Preview a modest drive-up, but not acceleration off a corner
            // for which the normal profile already demands a lower speed.
            speed = (speed + 2.5 * STEP_S).min(self.profile.v_at(at));
            ds += speed * STEP_S;
            let at = self.track.wrap_s(s + ds);
            let tracking_error = error * (1.0 - dt).max(0.0);
            if !incumbent && !self.legal(lane, at, tracking_error) {
                return None;
            }
            let t = lane.lane_t(lane.x(self.track, at)) + tracking_error;
            let path_yaw = self.path_yaw(lane, at);
            let (lh, lw) = projected_half_extents(self.half_length, self.half_width, path_yaw);
            for c in traffic {
                let (cs, ct) = c.future(dt);
                let lateral = (ct - t).abs();
                let long = cs - ds;
                if lateral < lw + c.half_width + BODY_PAD_M {
                    let required = lh + c.half_length + BUMPER_PAD_M;
                    if !incumbent && long.abs() < required {
                        return None;
                    }
                    // Same-direction traffic: the projected car ahead reduces
                    // the open acceleration room without demanding a minimum
                    // number of lanes or a prescribed pass.
                    if long > 0.0 || (c.ds > 0.0 && long > -required) {
                        let approach = (speed * 0.4 + required - long).clamp(0.0, 40.0);
                        lost = lost.max(approach);
                    }
                }
            }
        }
        Some(-lost)
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn passing_car() -> Traffic {
        Traffic {
            ds: 10.0,
            lateral: 4.2,
            speed: 40.0,
            lateral_speed: 0.0,
            decel: 0.0,
            half_length: 2.35,
            half_width: 0.95,
        }
    }

    #[test]
    fn projection_tracks_the_observed_crossing_not_the_solo_line() {
        let p = passing_car();
        assert_eq!(p.future(1.0), (50.0, 4.2));
        let crossing = Traffic { lateral_speed: -2.2, ..p };
        assert_eq!(crossing.future(1.0), (50.0, 2.0));
    }

    #[test]
    fn detected_braking_cannot_project_a_stationary_car_backwards() {
        let p = Traffic { speed: 2.0, decel: 8.0, ..passing_car() };
        assert_eq!(p.future(3.0), (10.25, 4.2));
    }
}
