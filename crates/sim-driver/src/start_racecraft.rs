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
const BUMPER_PAD_M: f64 = 2.10;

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
    Release { span: f64 },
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
        let mut best = self.score(lane, &traffic, error, true).unwrap_or(-120.0);
        let mut choice = Route::Stay;
        let old_shift = lane.opening_offset();
        let span_for = |delta: f64| {
            offset_transition_length(delta.abs(), v, self.reaction, self.envelope)
                // Reserve tracking time for the near release of the clutch and
                // the faster cars' growth in speed through the change.
                .max(1.9 * v).max(1.875 * delta.abs() / 0.13).max(26.0)
        };
        let upcoming_brake = [0.8, 1.6, 2.4].into_iter().any(|dt| {
            self.profile.v_at(self.track.wrap_s(s + dt * v)) < 0.97 * v
        });
        if allow_shift && !upcoming_brake && best < -3.0 {
            for delta in [-2.8_f64, 2.8, -1.8, 1.8] {
                let to = old_shift + delta;
                if to.abs() > 3.6 {
                    continue;
                }
                let span = span_for(delta);
                let candidate = lane.with_shift(self.track, s, to, span);
                if let Some(score) = self.score(candidate, &traffic, error, false) {
                    let utility = score - 0.95 * delta.abs();
                    if utility > best + 1.8 && self.swept_clear(candidate, s, span + 135.0) {
                        best = utility;
                        choice = Route::Shift { to, span };
                    }
                }
            }
        }
        if may_release {
            let span = span_for(lane.g(lane.x(self.track, s)).0);
            let can_see_move = span <= v * (STEP_S * STEPS as f64 + 0.7) || traffic.is_empty();
            let candidate = lane.with_release(self.track, s, span);
            if can_see_move {
                if let Some(score) = self.score(candidate, &traffic, error, false) {
                    // The standard line may make sense behind another car, but
                    // only when the time-aligned slot is clear and there is no
                    // stronger reason to retain the alternative path.
                    let credit = 1.4;
                    let clear_handover = |d: f64| candidate.eval(self.track, self.track.wrap_s(s+d)).0.abs() < 0.20;
                    if score + credit > best && clear_handover(span) && clear_handover(span + 15.0)
                        && self.swept_clear(candidate, s, span + 130.0)
                    {
                        choice = Route::Release { span };
                    }
                }
            }
        }
        match choice {
            Route::Stay => None,
            Route::Shift { to, span } => Some(lane.with_shift(self.track, s, to, span)),
            Route::Release { span } => Some(lane.with_release(self.track, s, span)),
        }
    }

    fn legal(&self, lane: LanePath, s: f64, error: f64) -> bool {
        let t = lane.lane_t(lane.x(self.track, s)) + error;
        let yaw = self.path_yaw(&lane, s);
        let (length, width) = projected_half_extents(self.half_length, self.half_width, yaw);
        let r = width + 0.40;
        [-length, 0.0, length].into_iter().all(|ds| {
            let frame = self.track.frame_at(self.track.wrap_s(s + ds));
            t - r >= -frame.width_right && t + r <= frame.width_left
        })
    }

    fn path_yaw(&self, lane: &LanePath, s: f64) -> f64 {
        let q1 = LateralPath::Lane(*lane).dt1(self.track, s);
        (self.trajectory.heading_offset_at(s).dtan() + q1).datan()
    }

    fn swept_clear(&self, lane: LanePath, start: f64, length: f64) -> bool {
        // Cover the whole transition and the following entry/bend, not just
        // the last time sample of traffic prediction. Check the full yawed
        // footprint at each station, including the two ends of the car.
        let samples = (length / 4.0).ceil() as usize;
        (0..=samples).all(|i| {
            let at = self.track.wrap_s(start + i as f64 * length / samples as f64);
            self.legal(lane, at, 0.0)
        })
    }

    /// Estimate foregone progress over the immediate horizon (metres).
    /// In a candidate change, physical overlap with any car is a veto;
    /// in the incumbent path it is a reason to seek another line.
    fn score(&self, lane: LanePath, traffic: &[Traffic], error: f64, incumbent: bool) -> Option<f64> {
        let s = self.track.wrap_s(self.perceived.s);
        let mut speed = self.perceived.speed.max(0.0);
        let mut ds = 0.0;
        let mut lost = 0.0_f64;
        let mut own_path_loss = 0.0;
        let lat_limit = 0.95 * self.envelope.max_lat_accel(speed, 0.0, 1.0, 1.0);
        for k in 1..=STEPS {
            let dt = k as f64 * STEP_S;
            let at = self.track.wrap_s(s + ds);
            // Preview a modest drive-up, but not acceleration off a corner
            // for which the normal profile already demands a lower speed.
            let reference_speed = (speed + 2.5 * STEP_S).min(self.profile.v_at(at));
            let curvature = lane.absolute_curvature(self.track, at);
            // A vacant line that imposes a much tighter radius is not a
            // competitive move. Plan physically attainable progress on it.
            let safe_speed = (lat_limit / curvature.abs().max(1e-8)).sqrt();
            speed = reference_speed.min(safe_speed);
            own_path_loss += (reference_speed - speed) * STEP_S;
            ds += speed * STEP_S;
            let at = self.track.wrap_s(s + ds);
            let tracking_error = error * (1.0 - dt).max(0.0);
            if !incumbent && !self.legal(lane, at, tracking_error) {
                return None;
            }
            let t = lane.lane_t(lane.x(self.track, at)) + tracking_error;
            let path_yaw = self.path_yaw(&lane, at);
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
        Some(-(lost + own_path_loss))
    }
}


/// Locally keep room on an installed start path when the traffic has
/// changed after its commitment. This limits the steering aim only; it
/// neither invents a throttle request nor insists on returning to the line.
pub(crate) fn keep_room(
    perceived: &PerceivedSelf,
    yaw: f64,
    body: (f64, f64),
    lookahead: f64,
    aim: f64,
    cars: impl Iterator<Item = PerceivedCar>,
) -> f64 {
    let speed = perceived.speed.max(0.0);
    let dt = (lookahead / speed.max(5.0)).clamp(0.16, 0.46);
    let (hl, hw) = projected_half_extents(body.0, body.1, yaw);
    let mut left = f64::INFINITY;
    let mut right = f64::NEG_INFINITY;
    for c in cars {
        let (cl, cw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
        let ds_soon = c.ds + (c.s_dot - speed) * dt;
        // Only the swept overlap of front/rear body lengths matters here.
        if c.ds.max(ds_soon) < -(hl + cl + 1.15) || c.ds.min(ds_soon) > hl + cl + 1.15 {
            continue;
        }
        let side = c.t - perceived.t;
        if side.abs() < 0.55 {
            continue; // in-path overlap belongs to longitudinal control
        }
        let other = c.t + (c.t_dot * dt).clamp(-1.4, 1.4);
        let clearance = hw + cw + 0.42;
        if side > 0.0 {
            left = left.min(other - clearance);
        } else {
            right = right.max(other + clearance);
        }
    }
    let safe = if left < right { 0.5 * (left + right) } else { aim.clamp(right, left) };
    // The steering loop stays continuous; the world still applies tyre and
    // steering-rate limits. This is no late, full-width evasive turn.
    aim + (safe - aim).clamp(-1.25, 1.25)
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
