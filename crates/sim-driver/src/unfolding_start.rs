//! Short opening moves on the existing paired start geometry. A vacant lane
//! is useful only when it gains on a measured slower car and the two swept
//! bodies remain clear. The new ribbon itself converges to a usable paired
//! path after turn one, not a fixed displacement carried round later bends.
use crate::lateral::{LaneMerge, LanePath, LateralPath};
use crate::planner::offset_transition_length;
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
            let next_turn = self.track.signed_delta_s(s, 280.0).max(0.0);
            if self.driveable(lane, s, span.max(next_turn), v) {
                score = utility;
                chosen = Some(lane);
            }
        }
        chosen
    }

    /// A legal change onto the solo line can nevertheless discard a better
    /// position. Check whether that change, not an assumed common lane,
    /// would actually put us into worse traffic. Near the next braking entry
    /// ordinary corner positioning and room checks decide instead.
    pub(crate) fn prefer_alternate(
        &self,
        lane: LanePath,
        reaction: f64,
        cars: impl Iterator<Item = PerceivedCar>,
    ) -> bool {
        let s = self.track.wrap_s(self.perceived.s);
        let v = self.perceived.speed.max(0.0);
        if !lane.race_ready(self.track, s) || lane.merge.is_some() || lane.x(self.track, s) >= 780.0 || v < 18.0 {
            return false;
        }
        if [0.7, 1.4, 2.1].into_iter().any(|dt| {
            self.profile.v_at(self.track.wrap_s(s + v * dt)) < 0.95 * v
        }) {
            return false;
        }
        let x = lane.x(self.track, s);
        let g = lane.g(x).0;
        if g.abs() < 1.15 {
            return false;
        }
        let mut return_line = lane;
        return_line.merge = Some(LaneMerge {
            x_m: x,
            l_m: offset_transition_length(-g, v, reaction, self.envelope),
            target: 0.0,
        });
        if !self.driveable(lane, s, (3.5 * v).max(78.0), v) {
            return false;
        }
        let traffic: Vec<_> = cars.filter(|c| (-36.0..78.0).contains(&c.ds)).collect();
        let stay = self.forecast(&lane, &traffic, true).unwrap_or(0.0);
        let blend = self.forecast(&return_line, &traffic, true).unwrap_or(0.0);
        stay > blend + 3.0
    }

    fn path_t(&self, path: LateralPath, s: f64) -> f64 {
        self.trajectory.t_at(s) + path.dt(self.track, s)
    }

    /// The full width, including the yawed nose and tail, has to fit at every
    /// sample through the transition and the first bend; an endpoint is not enough.
    fn driveable(&self, lane: LanePath, s: f64, span: f64, v: f64) -> bool {
        let path = LateralPath::Lane(lane);
        let samples = (span / 4.0).ceil().max(1.0) as usize;
        (0..=samples).all(|k| {
            let at = self.track.wrap_s(s + span * k as f64 / samples as f64);
            let t = self.path_t(path, at);
            let prev = self.path_t(path, self.track.wrap_s(at - 1.0));
            let next = self.path_t(path, self.track.wrap_s(at + 1.0));
            let yaw = ((next - prev) / 2.0).atan();
            let (length, width) = projected_half_extents(self.half_length, self.half_width, yaw);
            if [-length, 0.0, length].into_iter().any(|ds| {
                // The planner corridor already subtracts its vehicle margin.
                // Add this rotated body once, against actual paint at the axle stations.
                let f = self.track.frame_at(self.track.wrap_s(at + ds));
                t - width < -f.width_right + 0.16 || t + width > f.width_left - 0.16
            }) {
                return false;
            }
            let before_corner = self.profile.v_at(at).min(v + 5.0);
            let curve = path.kappa_path(self.track, self.trajectory, at);
            let lat = self.envelope.max_lat_accel(before_corner, 0.0, 1.0, curve.signum());
            before_corner * before_corner * curve.abs() <= 0.90 * lat
        })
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
        let path = LateralPath::Lane(*lane);
        let err = (self.perceived.t - self.path_t(path, s)).clamp(-0.65, 0.65);
        let mut lost = 0.0_f64;
        for k in 1..=14 {
            let dt = k as f64 * 0.25;
            let ego_accel = self.drive(v);
            let drive_time = dt.min(1.5);
            let own_ds = v * dt + ego_accel * drive_time * (dt - 0.5 * drive_time);
            let at = self.track.wrap_s(s + own_ds);
            // LanePath::lane_t is the pre-merge table, not the requested path.
            // Evaluate the actual easing for both choices, or their scores are identical.
            let t = self.path_t(path, at) + err * (1.0 - dt).max(0.0);
            let (r, l) = self.corridor.white_bounds(at);
            if !keep && !(r + 0.30..=l - 0.30).contains(&t) {
                return None;
            }
            for c in cars {
                let (cl, cw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
                let width = self.half_width + cw + 0.55;
                let length = self.half_length + cl + 1.4;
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
