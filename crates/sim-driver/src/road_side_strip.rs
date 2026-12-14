//! Opt-in ROAD experiment: a clear absolute strip may hold a car away
//! from the relative nominal line when the latter drifts into traffic.
use crate::lateral::{LateralPath, ENVELOPE_UTIL, SETTLE_TIME_SEPARATION};
use crate::lateral_control::LateralGains;
use crate::perception::PerceivedSelf;
use crate::traffic_gate::projected_half_extents;
use crate::TrafficView;
use sim_line::{Corridor, PerformanceEnvelope, Trajectory};
use sim_math::DetMath;
use sim_track::Track;

const STEP: f64 = 0.075;
const STEPS: u32 = 20;
const MIN_STEER_LEAD_S: f64 = 0.225;
const CONFIRMED_ROOM_M: f64 = 0.10;
const LONG_BUFFER_M: f64 = 0.25;

pub(crate) struct RoadSideStrip<'a> {
    pub view: &'a TrafficView,
    pub short: &'a PerceivedSelf,
    pub delay_s: f64,
    pub last_brake: f64,
    pub verify_motion: bool,
    pub half_length: f64,
    pub half_width: f64,
}

pub(crate) struct Transition<'a> {
    pub envelope: &'a PerformanceEnvelope,
    pub gains: &'a LateralGains,
}

/// Lateral footprint center over the transition, not a snapped target.
#[derive(Clone, Copy)]
struct MotionTube {
    lower: f64,
    upper: f64,
}

impl MotionTube {
    fn distance_to(self, x: f64) -> f64 {
        (self.lower - x).max(x - self.upper).max(0.0)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct StripForecast {
    pub conflict_at: Option<f64>,
    pub strip_clear: bool,
}

impl RoadSideStrip<'_> {
    pub(crate) fn forecast(
        &self,
        track: &Track,
        trajectory: &Trajectory,
        corridor: &Corridor,
        nominal: Option<LateralPath>,
        strip_t: f64,
        transition: Option<Transition<'_>>,
    ) -> StripForecast {
        let q = self.short;
        let v = q.speed.max(0.0);
        let start_yaw = sim_math::wrap_angle(q.heading_error + trajectory.heading_offset_at(q.s));
        if !(12.0..=75.0).contains(&v) || start_yaw.abs() > 0.20 || !q.within_limits {
            return StripForecast::default();
        }
        let (travel_v, drift, authority, response, initial_l, initial_w) = match transition.as_ref()
        {
            Some(model) => {
                let beta = q.sideslip;
                let cosine = beta.dcos();
                if cosine < 0.7 {
                    return StripForecast::default();
                }
                let speed = v / cosine;
                let travel_yaw = start_yaw - beta;
                let drift = speed * travel_yaw.dsin();
                let axial = (speed * travel_yaw.dcos()).max(0.0);
                let response = (SETTLE_TIME_SEPARATION / model.gains.omega_n_min(speed))
                    .max(model.gains.model.lag_time(speed));
                let grip_budget =
                    ENVELOPE_UTIL * (1.0 - self.last_brake.clamp(0.0, 1.0).powi(2)).sqrt();
                let mut correction = f64::INFINITY;
                // Reject strips that are unreachable at current speed without
                // relying on unrequested extra braking or a perfect hand-off.
                for k in 0..=STEPS {
                    let s = track.wrap_s(q.s + axial * k as f64 * STEP);
                    let frame = track.frame_at(s);
                    let denom = 1.0 - frame.curvature * strip_t;
                    if denom < 0.5 {
                        return StripForecast::default();
                    }
                    let feed = frame.curvature / denom * speed * speed;
                    let lat = |direction| {
                        grip_budget
                            * model
                                .envelope
                                .max_lat_accel(speed, frame.banking, 1.0, direction)
                                .min(model.envelope.max_lat_accel(speed, 0.0, 1.0, direction))
                    };
                    let positive = lat(1.0) - feed;
                    let negative = lat(-1.0) + feed;
                    if !(positive.is_finite()
                        && negative.is_finite()
                        && positive > 0.0
                        && negative > 0.0)
                    {
                        return StripForecast::default();
                    }
                    correction = correction.min(if drift >= 0.0 { negative } else { positive });
                }
                let (l, w) = projected_half_extents(self.half_length, self.half_width, start_yaw);
                (axial, drift, correction, response, l, w)
            }
            None => (
                v,
                0.0,
                f64::INFINITY,
                0.0,
                self.half_length,
                self.half_width,
            ),
        };
        let tube_at = |time: f64| {
            if transition.is_none() {
                return MotionTube {
                    lower: strip_t,
                    upper: strip_t,
                };
            }
            let abs = drift.abs();
            let displacement = if abs == 0.0 {
                0.0
            } else {
                let coast = time.min(response);
                let brake = (time - coast).min(abs / authority).max(0.0);
                drift.signum() * (abs * (coast + brake) - 0.5 * authority * brake * brake)
            };
            MotionTube {
                lower: strip_t.min(q.t).min(q.t + displacement),
                upper: strip_t.max(q.t).max(q.t + displacement),
            }
        };
        let path_t =
            |s| trajectory.t_at(s) + nominal.as_ref().map_or(0.0, |path| path.dt(track, s));
        let base = path_t(q.s);
        let mut out = StripForecast {
            conflict_at: None,
            strip_clear: true,
        };
        for k in 0..=STEPS {
            let time = k as f64 * STEP;
            let s = track.wrap_s(q.s + travel_v * time);
            let held = tube_at(time);
            let hold_l = self.half_length.max(initial_l);
            let hold_w = self.half_width.max(initial_w);
            let t = q.t + path_t(s) - base;
            let (r, l) = corridor.limit_bounds(s);
            if held.lower - hold_w < r + CONFIRMED_ROOM_M
                || held.upper + hold_w > l - CONFIRMED_ROOM_M
            {
                out.strip_clear = false;
                return out;
            }
            let t_prime = path_t(track.wrap_s(s + 0.5)) - path_t(track.wrap_s(s - 0.5));
            let frame = track.frame_at(s);
            let yaw = t_prime.datan2((1.0 - frame.curvature * t).max(0.5));
            let (ego_l, ego_w) = projected_half_extents(self.half_length, self.half_width, yaw);
            for car in self.view.cars() {
                if car.withdrawn {
                    continue;
                }
                let age = self.delay_s + time;
                let other_s = track.wrap_s(car.s + car.s_dot * age);
                let ds = track.signed_delta_s(s, other_s).abs();
                let (other_l, other_w) =
                    projected_half_extents(car.half_length, car.half_width, car.yaw_rel);
                if ds <= ego_l + other_l + LONG_BUFFER_M
                    && (t - car.t - car.t_dot * age).abs() < ego_w + other_w
                    && out.conflict_at.is_none()
                {
                    out.conflict_at = Some(time);
                }
                if ds <= hold_l + other_l + LONG_BUFFER_M
                    && held.distance_to(car.t + car.t_dot * age)
                        < hold_w + other_w + CONFIRMED_ROOM_M
                {
                    out.strip_clear = false;
                }
            }
        }
        out
    }

    pub(crate) fn can_enter(forecast: StripForecast) -> bool {
        forecast.strip_clear
            && forecast
                .conflict_at
                .is_some_and(|t| t + 1e-9 >= MIN_STEER_LEAD_S)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{perception::NeighbourTruth, snapshot::SnapshotBuffer, traffic_view::TrafficNoise};
    use sim_math::Rng;
    use sim_track::load_track;

    fn check(margin: f64, blocker: Option<f64>, strip: f64, yaw: Option<f64>) -> StripForecast {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json");
        let track = load_track(path).unwrap();
        let corridor = Corridor::from_track(&track, 5.0, 0.92, 0.15);
        let traj = Trajectory::reference(&corridor, &track, 5.0);
        let s = 825.0;
        let q = PerceivedSelf {
            s,
            t: -5.7,
            speed: 40.0,
            heading_error: yaw.unwrap_or(0.0),
            ..PerceivedSelf::zeroed()
        };
        let car = |id, t| NeighbourTruth {
            withdrawn: false,
            s: s + 14.0,
            t,
            speed: 30.0,
            id,
            s_dot: 30.0,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.2,
            half_width: 0.92,
        };
        let mut cars = vec![car(1, q.t + margin)];
        if let Some(t) = blocker {
            cars.push(car(2, t));
        }
        let mut buffer = SnapshotBuffer::new(0);
        buffer.push(0, 0, (cars.len() + 1) as u32, &cars);
        let raw = buffer.snapshot(0);
        let mut noise = TrafficNoise::new([0.0; 5]);
        let mut rng = Rng::from_seed(1);
        let view = noise.perceive(&raw, s, &track, &mut rng);
        let c = RoadSideStrip {
            view: &view,
            short: &q,
            delay_s: 0.0,
            last_brake: 0.0,
            verify_motion: false,
            half_length: 2.2,
            half_width: 0.92,
        };
        let params = sim_vehicle::VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/road_supra.spec.json"
        ))
        .unwrap();
        let envelope = PerformanceEnvelope::from_params(&params);
        let model = crate::lateral_control::SingleTrack::from_params(
            &params,
            params.steering.time_constant,
        );
        let gains = LateralGains::compute(&model, crate::SIM_DT);
        let t = yaw.map(|_| Transition {
            envelope: &envelope,
            gains: &gains,
        });
        c.forecast(&track, &traj, &corridor, None, strip, t)
    }

    #[test]
    fn strip_may_not_cross_either_traffic_or_boundary() {
        assert!(!check(-2.0, None, -8.8, None).strip_clear);
        assert!(!check(-2.0, Some(-5.6), -5.7, None).strip_clear);
        assert!(check(-2.0, Some(-3.3), -5.7, None).strip_clear);
    }

    #[test]
    fn clear_static_target_is_rejected_if_the_car_cannot_arrest_lateral_motion() {
        assert!(check(-2.0, Some(-3.3), -5.7, Some(0.0)).strip_clear);
        assert!(!check(-2.0, Some(-3.3), -5.7, Some(0.10)).strip_clear);
    }

    #[test]
    fn changing_to_a_strip_requires_a_future_conflict_and_steering_time() {
        assert!(!RoadSideStrip::can_enter(StripForecast {
            conflict_at: None,
            strip_clear: true
        }));
        assert!(!RoadSideStrip::can_enter(StripForecast {
            conflict_at: Some(0.075),
            strip_clear: true
        }));
        assert!(!RoadSideStrip::can_enter(StripForecast {
            conflict_at: Some(0.60),
            strip_clear: false
        }));
        assert!(RoadSideStrip::can_enter(StripForecast {
            conflict_at: Some(0.60),
            strip_clear: true
        }));
    }
}
