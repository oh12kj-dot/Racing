//! A physically continuous alternative to converging on a common start
//! guide while there is still room and speed to race in parallel.
use crate::driver::DriverObservation;
use crate::perception::{PerceivedCar, PerceivedSelf};
use crate::traffic_gate::projected_half_extents;
use sim_line::PerformanceEnvelope;
use sim_math::DetMath;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StableRibbon {
    pub s0: f64,
    pub t0: f64,
    pub d1: f64,
    pub d2: f64,
    pub span: f64,
}

impl StableRibbon {
    pub(crate) fn new(p: &PerceivedSelf, yaw: f64, road_k: f64) -> Option<Self> {
        let scale = 1.0 - road_k * p.t;
        let tangent = (yaw - p.sideslip).dtan();
        let d1 = scale * tangent;
        // yaw rate is positive to the right, as in PerceivedSelf. Keep
        // both current heading direction and its measured yaw curvature.
        let d2 = scale * (-p.yaw_rate / p.speed.max(1.0) - road_k);
        if scale <= 0.8 || d1.abs() > 0.14 || d2.abs() > 0.009 || p.sideslip.abs() > 0.055 {
            return None;
        }
        Some(Self {
            s0: p.s,
            t0: p.t,
            d1,
            d2,
            span: (p.speed * 0.8).clamp(15.0, 33.0),
        })
    }

    pub(crate) fn sample(&self, ds: f64) -> (f64, f64, f64) {
        let u = (ds / self.span).clamp(0.0, 1.0);
        let uu = u * u;
        let uuu = uu * u;
        let uuuu = uu * uu;
        let t = self.t0
            + self.span * self.d1 * (u - uuu + 0.5 * uuuu)
            + self.span * self.span * self.d2 * (0.5 * uu - 2.0 / 3.0 * uuu + 0.25 * uuuu);
        let t1 =
            self.d1 * (1.0 - 3.0 * uu + 2.0 * uuu) + self.span * self.d2 * (u - 2.0 * uu + uuu);
        let t2 = self.d1 / self.span * (6.0 * uu - 6.0 * u) + self.d2 * (1.0 - 4.0 * u + 3.0 * uu);
        (t, t1, t2)
    }

    /// Conservative alternative reachable bodies from the same delayed view.
    /// The driver's configured observation noise and response time govern the
    /// reserve; it does not depend on class, car id, start order or seed.
    pub(crate) fn live_motion_reserve(
        &self, obs: &DriverObservation<'_>, others: &[PerceivedCar], v: f64,
        tau: f64, awareness: f64, brake: f64,
    ) -> (f64, f64, Option<u32>) {
        use crate::perception::{
            SIGMA_DS_MAX, SIGMA_T_DOT_MAX, SIGMA_T_MAX, SIGMA_V_MAX, SIGMA_YAW_REL_MAX,
        };
        let ua = 1.0 - awareness.clamp(0.0, 1.0);
        // 2.576 standard deviations of the configured observation model,
        // expanded before propagation; do not assume the driver's estimates
        // of a peer's station, side speed, and yaw are exact.
        let z = 2.576;
        let mut min_room = f64::INFINITY;
        let mut at_time = 0.0;
        let mut closest = None;
        for j in 0..=24 {
            let time = j as f64 * 0.1;
            // Within one delayed observation plus actuator response an
            // unseen driver can change its input. A firm quarter-g lateral
            // correction is a behavior allowance, separate from sensor error.
            // Further revisits will reassess live traffic using normal laws.
            let response = (0.2 + time).min(tau.max(0.0));
            let lat_change = 0.5 * (0.25 * 9.81) * response * response;
            let lon_change = 0.5 * brake.clamp(2.0, 8.0) * response * response;
            let t_observation = tau + time;
            let lat_sensor = z * ua * ((2.0 * SIGMA_T_MAX * SIGMA_T_MAX)
                + (SIGMA_T_DOT_MAX * t_observation).powi(2)).sqrt();
            let lon_sensor = z * ua * (SIGMA_DS_MAX * SIGMA_DS_MAX
                + (SIGMA_V_MAX * t_observation).powi(2)).sqrt();
            let yaw_error = z * ua * SIGMA_YAW_REL_MAX;
            for a in [0.0, 1.0] {
                let ds = v * time + 0.5 * a * time * time;
                let (t, slope, _) = self.sample(ds);
                let s = obs.track.wrap_s(self.s0 + ds);
                let k = obs.track.frame_at(s).curvature;
                let yaw = (slope / (1.0 - k * t).max(0.8)).datan();
                let (a, b) = projected_half_extents(obs.ego_half_length, obs.ego_half_width, yaw);
                for q in others {
                    let ext = |yaw| projected_half_extents(q.half_length, q.half_width, yaw);
                    let (l1,w1) = ext(q.yaw_rel);
                    let (l2,w2) = ext(q.yaw_rel + yaw_error);
                    let (l3,w3) = ext(q.yaw_rel - yaw_error);
                    let lon = (q.ds + q.s_dot*time - ds).abs() - a - l1.max(l2).max(l3)
                        - lon_sensor - lon_change - 0.30;
                    let lat = (q.t + q.t_dot*time - t).abs() - b - w1.max(w2).max(w3)
                        - lat_sensor - lat_change - 0.35;
                    let margin = lon.max(lat);
                    if margin < min_room {
                        min_room = margin;
                        at_time = time;
                        closest = Some(q.id);
                    }
                }
            }
        }
        (min_room, at_time, closest)
    }

    pub(crate) fn audits(
        &self,
        obs: &DriverObservation<'_>,
        others: &[PerceivedCar],
        v: f64,
        a_brake: f64,
        envelope: &PerformanceEnvelope,
    ) -> (f64, f64, f64, f64, Option<u32>) {
        let mut paint = f64::INFINITY;
        let mut local_grip = f64::INFINITY;
        let mut speed_room = f64::INFINITY;
        let mut separation = f64::INFINITY;
        let mut candidate_id = None;
        // Check the currently visible body interactions separately from the
        // static geometric route. Never claim a distant unknown peer is clear.
        for j in 0..=24 {
            let time = j as f64 * 0.1;
            for acceleration in [0.0, 1.0] {
                let ds = v * time + 0.5 * acceleration * time * time;
                let s = obs.track.wrap_s(self.s0 + ds);
                let (t, slope, _) = self.sample(ds);
                let c = obs.track.frame_at(s).curvature;
                let yaw = (slope / (1.0 - c * t).max(0.8)).datan();
                let (a, b) = projected_half_extents(obs.ego_half_length, obs.ego_half_width, yaw);
                for peer in others {
                    let (pa, pb) =
                        projected_half_extents(peer.half_length, peer.half_width, peer.yaw_rel);
                    let peer_ds = peer.ds + peer.s_dot * time;
                    let lon_room = (peer_ds - ds).abs() - a - pa - 0.30 - 0.50 * time;
                    let lat_room =
                        (peer.t + peer.t_dot * time - t).abs() - b - pb - 0.35 - 0.18 * time;
                    // Positive if at least one dimension separates their
                    // uncertain boxes throughout the sample; one number for audit.
                    let apart = lon_room.max(lat_room);
                    if apart < separation {
                        separation = apart;
                        candidate_id = Some(peer.id);
                    }
                }
            }
        }
        // Aoyama's following brake/turn is beyond the short live forecast.
        // Continue testing possible static road/envelope into the actual bend,
        // using the existing speed profile there, not the current launch speed.
        let n = ((1030.0 - obs.track.wrap_s(self.s0)).max(v * 2.5) / 3.0).ceil() as usize;
        for i in 0..=n {
            let ds = i as f64 * 3.0;
            let s = obs.track.wrap_s(self.s0 + ds);
            let (t, slope, d2) = self.sample(ds);
            let f = obs.track.frame_at(s);
            let scale = (1.0 - f.curvature * t).max(0.8);
            let k = f.curvature / scale + d2;
            let yaw = (slope / scale).datan();
            let (a, b) = projected_half_extents(obs.ego_half_length, obs.ego_half_width, yaw);
            let yaw_width = (b - obs.ego_half_width).max(0.0);
            for along in [-a, 0.0, a] {
                let (right, left) = obs.corridor.white_bounds(obs.track.wrap_s(s + along));
                let t_hull = t + along * yaw.dtan();
                paint = paint.min((t_hull - right).min(left - t_hull) - yaw_width);
            }
            let v_test = (v + ds / v.max(12.0)).min(obs.speed_profile.v_at(s));
            let needed = v_test * v_test * k.abs();
            let available = envelope
                .max_lat_accel(v_test, f.banking, 1.0, k.signum())
                .max(0.1);
            if ds <= v * 2.4 {
                local_grip = local_grip.min(1.0 - needed / available);
            }
            // Use at the future station the lower of the existing profile
            // and the ordinary 80%-grip lateral cap for this actual radius;
            // ask whether it remains comfortably accessible under braking.
            let v_i = v_test
                .min((0.80 * available / k.abs().max(0.00001)).sqrt())
                .min(obs.speed_profile.v_at(s));
            let reachable = (v_i * v_i + 2.0 * (a_brake * 0.6).clamp(2.0, 5.5) * ds).sqrt();
            speed_room = speed_room.min(reachable - v);
        }
        (paint, local_grip, speed_room, separation, candidate_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retains_current_direction_and_yaw_curvature_without_sideways_teleport() {
        let p = PerceivedSelf {
            s: 340.0,
            t: 1.5,
            speed: 33.0,
            sideslip: 0.011,
            yaw_rate: -0.032,
            ..PerceivedSelf::zeroed()
        };
        let yaw = -0.039;
        let road_k = 0.00012;
        let r = StableRibbon::new(&p, yaw, road_k).unwrap();
        let (x, dx, ddx) = r.sample(0.0);
        assert_eq!(x, p.t);
        assert!((dx - (1.0 - road_k * p.t) * (yaw - p.sideslip).dtan()).abs() < 1.0e-12);
        assert!((ddx - (1.0 - road_k * p.t) * (-p.yaw_rate / p.speed - road_k)).abs() < 1.0e-12);
        let (end, d1, d2) = r.sample(r.span);
        assert_eq!((d1, d2), (0.0, 0.0));
        assert_eq!(r.sample(r.span + 35.0), (end, 0.0, 0.0));
        let (_, before, curve_before) = r.sample(r.span - 0.001);
        assert!(before.abs() < 1.0e-7 && curve_before.abs() < 1.0e-5);
    }

    #[test]
    fn sideways_or_already_rotating_car_is_not_an_opportunity() {
        let start = PerceivedSelf {
            speed: 36.0,
            ..PerceivedSelf::zeroed()
        };
        let slip = PerceivedSelf {
            sideslip: 0.07,
            ..start
        };
        assert!(StableRibbon::new(&slip, 0.0, 0.0).is_none());
        assert!(StableRibbon::new(&start, 0.28, 0.0).is_none());
        let turn = PerceivedSelf {
            yaw_rate: 0.5,
            ..start
        };
        assert!(StableRibbon::new(&turn, 0.0, 0.0).is_none());
    }
}
