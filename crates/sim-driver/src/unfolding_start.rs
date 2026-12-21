//! Short opening moves on the existing paired start geometry. A vacant lane
//! is useful only when it gains on a measured slower car and the two swept
//! bodies remain clear. The new ribbon itself converges to a usable paired
//! path after turn one, not a fixed displacement carried round later bends.
use crate::lateral::{LanePath, LateralPath};
use crate::perception::{PerceivedCar, PerceivedSelf};
use crate::predictive::LeadModel;
use crate::traffic_gate::projected_half_extents;
use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_track::Track;

pub(crate) struct Opening<'a> {
    pub track: &'a Track,
    pub trajectory: &'a Trajectory,
    pub corridor: &'a Corridor,
    pub perceived: &'a PerceivedSelf,
    pub profile: &'a SpeedProfile,
    pub envelope: &'a PerformanceEnvelope,
    pub leads: &'a LeadModel,
    pub observed_lead: Option<u32>,
    pub compressing: bool,
    pub half_length: f64,
    pub half_width: f64,
}

impl Opening<'_> {
    pub(crate) fn choose(
        &self, base: LanePath, cars: impl Iterator<Item = PerceivedCar>,
    ) -> Option<LanePath> {
        let s = self.track.wrap_s(self.perceived.s);
        let v = self.perceived.speed.max(0.0);
        if !(10.0..37.0).contains(&v)
            || !self.perceived.within_limits || self.perceived.sideslip.abs() > 0.12
            || !base.alternate_available(self.track, s)
        {
            return None;
        }
        let p = base.lane_t(base.x(self.track, s));
        let cars: Vec<_> = cars.filter(|c| (-46.0..72.0).contains(&c.ds)).collect();
        if !cars.iter().any(|c| c.ds > self.half_length + c.half_length
            && c.ds < 13.0 + v
            && (v - c.s_dot >= 1.6
                || (self.compressing && self.observed_lead == Some(c.id)
                    && v + 1.10 * self.drive(v) > c.s_dot + 1.10 * self.accel(c.id) + 1.35))
            && (c.t - self.perceived.t).abs() < self.half_width + c.half_width + 0.40)
        {
            return None;
        }
        let mut score = self.forecast(&base, &cars, true).unwrap_or(0.0);
        let mut chosen = None;
        for t in [-4.05, -2.3, 0.0, 2.3, 4.05] {
            let travel = (t - p).abs();
            if !(1.65..=3.60).contains(&travel) {
                continue;
            }
            let span = (v * 1.6).max(26.0).max(travel * 1.875 / 0.11);
            let lane = base.alternate(self.track, self.trajectory, self.corridor, s, t, span);
            let Some(forecast) = self.forecast(&lane, &cars, false) else { continue };
            let utility = forecast - 0.8 * travel;
            if utility <= score + 1.2 {
                continue;
            }
            let enough_road = (0..=13).all(|k| {
                let at = self.track.wrap_s(s + span * k as f64 / 13.0);
                let path = LateralPath::Lane(lane);
                let before_corner = self.profile.v_at(at).min(v + 5.0);
                let curve = path.kappa_path(self.track, self.trajectory, at);
                let lat = self.envelope.max_lat_accel(before_corner, 0.0, 1.0, curve.signum());
                before_corner * before_corner * curve.abs() <= 0.90 * lat
            });
            if enough_road {
                score = utility;
                chosen = Some(lane);
            }
        }
        chosen
    }

    fn accel(&self, id: u32) -> f64 {
        (-self.leads.decel(id)).clamp(-7.5, 4.2)
    }

    fn drive(&self, v: f64) -> f64 {
        (0.48 * self.envelope.max_power_w / self.envelope.mass_kg / v.max(12.0))
            .clamp(0.75, (3.8 * self.envelope.mu).clamp(1.2, 4.2))
    }

    fn forecast(&self, lane: &LanePath, cars: &[PerceivedCar], keep: bool) -> Option<f64> {
        let s = self.track.wrap_s(self.perceived.s);
        let v = self.perceived.speed.max(0.0);
        let err = (self.perceived.t - lane.lane_t(lane.x(self.track, s))).clamp(-0.65, 0.65);
        let mut lost = 0.0_f64;
        for k in 1..=14 {
            let dt = k as f64 * 0.25;
            let ego_accel = self.drive(v);
            let drive_time = dt.min(1.5);
            let own_ds = v * dt + ego_accel * drive_time * (dt - 0.5 * drive_time);
            let at = self.track.wrap_s(s + own_ds);
            let actual_t = |at: f64| lane.lane_t(lane.x(self.track, self.track.wrap_s(at)));
            let t = actual_t(at) + err * (1.0 - dt).max(0.0);
            let track_a = (1.0 - self.track.frame_at(at).curvature * t).max(0.5);
            let yaw = ((actual_t(at + 1.0) - actual_t(at - 1.0)) / (2.0 * track_a)).atan();
            let (own_l, own_w) = projected_half_extents(self.half_length, self.half_width, yaw);
            if !keep && [-own_l, 0.0, own_l].into_iter().any(|x| {
                let edge = self.track.frame_at(self.track.wrap_s(at + x));
                t - own_w < -edge.width_right + 0.30 || t + own_w > edge.width_left - 0.30
            }) {
                return None;
            }
            for c in cars {
                let (cl, cw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
                let width = own_w + cw + 0.55;
                let length = own_l + cl + 1.4;
                let c_v = c.s_dot.max(0.0);
                let c_a = self.accel(c.id);
                let mut t_a = dt.min(1.1);
                if c_a < 0.0 { t_a = t_a.min(c_v / -c_a); }
                let c_v_end = (c_v + c_a * t_a).max(0.0);
                let other_s = c.ds + c_v_end * (dt - t_a) + (c_v + 0.5 * c_a * t_a) * t_a;
                let other_t = c.t + c.t_dot * dt.min(1.0);
                if (t - other_t).abs() >= width {
                    continue;
                }
                let gap = other_s - own_ds;
                if !keep && gap.abs() < length {
                    return None;
                }
                if (gap > 0.0 || c.ds > 0.0) && v + ego_accel * drive_time - c_v_end > 0.8 {
                    lost = lost.max((length + 0.25 * v - gap).clamp(0.0, 36.0));
                }
            }
        }
        Some(-lost)
    }
}
