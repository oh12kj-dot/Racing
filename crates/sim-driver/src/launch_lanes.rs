//! Compare the two feasible green launch paths: the current physical grid
//! corridor and the normal merge to the line. A score is only a lateral
//! choice. It cannot change a longitudinal cap or authorize an overtake.
use crate::driver::DriverObservation;
use crate::lateral::LateralPath;
use crate::perception::{PerceivedCar, PerceivedSelf};
use crate::traffic_gate::projected_half_extents;
use crate::traffic_view::TrafficView;
use sim_math::DetMath;

const SAMPLE_DT_S: f64 = 0.20;
const SAMPLES: usize = 13;
const MIN_CLOSING_MPS: f64 = 1.20;
const MIN_SAVING_MPS: f64 = 1.40;
// A modest *reachable* speed increase used only for comparing lane choices,
// never requested of the longitudinal controller.
const FORWARD_RESERVE_ACCEL_MPS2: f64 = 0.90;

struct PathCompare<'a, 'b> {
    obs: &'a DriverObservation<'b>,
    s: f64,
    speed: f64,
    starting_error: f64,
    cars: Vec<PerceivedCar>,
}

impl PathCompare<'_, '_> {
    fn score_path(&self, path: LateralPath, held: bool) -> Option<f64> {
        let obs = self.obs;
        let mut loss = 0.0f64;
        for i in 0..SAMPLES {
            let time = i as f64 * SAMPLE_DT_S;
            let s = obs.track.wrap_s(self.s + self.speed * time);
            let t = obs.trajectory.t_at(s) + path.dt(obs.track, s) + self.starting_error;
            let yaw = (obs.trajectory.heading_offset_at(s).dtan() + path.dt1(obs.track, s)).datan();
            let allowed_gain = (obs.speed_profile.v_at(s) - self.speed)
                .clamp(0.0, FORWARD_RESERVE_ACCEL_MPS2 * time);
            let advance = 0.5 * allowed_gain * time;
            let (long, lateral) = projected_half_extents(obs.ego_half_length, obs.ego_half_width, yaw);
            // White corridor bounds already erode by static half-width; also
            // cover extra yawed width at centre and both bumper stations.
            let extra = (lateral - obs.ego_half_width).max(0.0);
            if ![-long, 0.0, long].into_iter().all(|ds| {
                let (right, left) = obs.corridor.white_bounds(obs.track.wrap_s(s + ds));
                t - extra >= right && t + extra <= left
            }) {
                return None;
            }
            for c in &self.cars {
                let (l, w) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
                let other_t = c.t + c.t_dot * time;
                // Slightly grow the perceived motion sleeve with horizon so
                // close parallel cars do not look safely separated by noise.
                let lat_room = lateral + w + 0.40 + 0.18 * time;
                if (t - other_t).abs() >= lat_room {
                    continue;
                }
                let ds = c.ds + (c.s_dot - self.speed) * time;
                let possible_ds = ds - advance;
                // Cover both continuing at today's speed and the modest
                // feasible acceleration that the clear route might permit.
                if held && ds > -(long + l + 0.40) && possible_ds < long + l + 0.40 {
                    return None;
                }
                if c.ds <= 0.0 || ds <= 0.0 {
                    continue;
                }
                let bumper = possible_ds - (long + l);
                let closing = self.speed + allowed_gain - c.s_dot;
                if closing < MIN_CLOSING_MPS {
                    continue;
                }
                let comfort = 3.0 + 0.50 * self.speed;
                let pressure = (1.0 - bumper / comfort).clamp(0.0, 1.0);
                loss = loss.max(pressure * closing);
            }
        }
        Some(loss)
    }
}

/// The held lane must remain clear and have a meaningful measured pace
/// advantage over the actual proposed merge, not just be a different offset.
pub(crate) fn compare_launch_lanes(
    obs: &DriverObservation<'_>,
    view: &TrafficView,
    perceived: &PerceivedSelf,
    held: LateralPath,
    merged: LateralPath,
) -> Option<(f64, f64)> {
    let s = obs.track.wrap_s(perceived.s);
    let starting_error = perceived.t - obs.trajectory.t_at(s) - held.dt(obs.track, s);
    if starting_error.abs() > 0.40 {
        return None;
    }
    let comparison = PathCompare {
        obs,
        s,
        speed: perceived.speed.max(0.0),
        starting_error,
        cars: view.relative_cars(obs.track).collect(),
    };
    let hold_cost = comparison.score_path(held, true)?;
    let merge_cost = comparison.score_path(merged, false)?;
    (hold_cost <= 0.95 && merge_cost > hold_cost + MIN_SAVING_MPS)
        .then_some((hold_cost, merge_cost))
}
