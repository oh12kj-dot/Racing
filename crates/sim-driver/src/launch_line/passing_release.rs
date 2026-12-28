//! Confined to the Formula launch StartYield brake request.
//! No access to other drivers' selected trajectories or unobserved future positions.
use super::*;
use crate::traffic_gate::projected_half_extents;
use sim_math::DetMath;

#[derive(Clone, Copy)]
struct Sample {
    id: u32,
    tick: u64,
    ds: f64,
    side: f64,
    speed: f64,
    lat: f64,
    last_behind: Option<u64>,
}

#[derive(Clone, Copy, Debug)]
struct Release {
    id: u32,
    sign: bool,
    start: u64,
    last_seen: u64,
    last_preferred: u64,
}

#[derive(Default)]
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub(crate) struct History {
    samples: Vec<Sample>,
    prior_samples: Vec<Sample>,
    next: u64,
    release: Option<Release>,
}

fn brake_release(
    previous: &mut Option<Release>,
    id: u32,
    sign: bool,
    tick: u64,
    react_ticks: u64,
    preferred: bool,
    hard: bool,
) -> bool {
    if !hard {
        *previous = None;
        return false;
    }
    let current =
        previous.filter(|p| p.id == id && p.sign == sign && tick.saturating_sub(p.last_seen) <= 1);
    if preferred {
        *previous = Some(Release {
            id,
            sign,
            start: current.map_or(tick, |p| p.start),
            last_seen: tick,
            last_preferred: tick,
        });
        return true;
    }
    // Time-limited continuity only when our physical check passes *now*,
    // for the same already observed pass and uninterrupted observations.
    // A true cut-in, a third car or the physical envelope losing clearance
    // invalidates the release immediately, not after a timer.
    if let Some(mut c) = current.filter(|p| {
        tick.saturating_sub(p.start) >= react_ticks
            && tick.saturating_sub(p.last_preferred) <= react_ticks
    }) {
        c.last_seen = tick;
        *previous = Some(c);
        true
    } else {
        *previous = None;
        false
    }
}

fn travel(speed: f64, accel: f64, seconds: f64) -> f64 {
    let dt = if accel < 0. {
        seconds.min(speed / -accel)
    } else {
        seconds
    };
    (speed + 0.5 * accel * dt) * dt
}

/// Lower bound on the gap using the smaller of the instantaneous range rate
/// and the two-observation rate. The front car may brake and the ego may
/// accelerate, independent of both drivers' presently observed pedals.
fn lower_gap(
    ds: f64,
    ego_v: f64,
    lead_v: f64,
    measured_rate: f64,
    brake: f64,
    drive: f64,
    dt: f64,
) -> f64 {
    let lead_v = lead_v.min(ego_v + measured_rate).max(0.);
    ds + travel(lead_v, -brake, dt) - travel(ego_v, drive, dt)
}

fn separated(
    longitudinal: f64,
    measured_t: f64,
    yaw_t: f64,
    own_lo: f64,
    own_hi: f64,
    combined_hwidth: f64,
    lead_is_left: bool,
) -> bool {
    let lateral = if lead_is_left {
        measured_t.min(yaw_t) - own_hi
    } else {
        own_lo - measured_t.max(yaw_t)
    };
    longitudinal > 0. || lateral > combined_hwidth
}

impl History {
    pub(crate) fn clear(&mut self) {
        self.samples.clear();
        self.prior_samples.clear();
        self.next = 0;
        self.release = None;
    }

    pub(crate) fn observe(
        &mut self,
        obs: &DriverObservation<'_>,
        view: &TrafficView,
        own: &PerceivedSelf,
        react: f64,
    ) {
        if obs.sim_tick < self.next {
            return;
        }
        let ts = obs.sim_tick;
        let contact_reach = 2. * obs.ego_half_length + 2. * own.speed * react;
        let old = &self.samples;
        let next = view
            .relative_cars(obs.track)
            .filter(|car| {
                car.ds.abs() < contact_reach
                    && (car.t - own.t).abs() < 4. * (car.half_width + obs.ego_half_width)
            })
            .map(|car| Sample {
                id: car.id,
                tick: ts,
                ds: car.ds,
                side: car.t - own.t,
                speed: car.s_dot,
                lat: car.t_dot,
                last_behind: if car.ds < 0. {
                    Some(ts)
                } else {
                    old.iter()
                        .find(|x| x.id == car.id)
                        .and_then(|x| x.last_behind)
                },
            })
            .collect();
        self.prior_samples = std::mem::replace(&mut self.samples, next);
        self.next = ts + (react / crate::SIM_DT).ceil().max(1.) as u64;
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn certify_pass(
        &mut self,
        obs: &DriverObservation<'_>,
        view: &TrafficView,
        own: &PerceivedSelf,
        env: &PerformanceEnvelope,
        react: f64,
        id: u32,
        path: LateralPath,
        next_offset: f64,
        pedal_lag: f64,
    ) -> bool {
        let Some(age) = view
            .snapshot()
            .age_ticks()
            .map(|t| t as f64 * crate::SIM_DT)
        else {
            return false;
        };
        let Some(last) = self.samples.iter().find(|x| x.id == id).copied() else {
            return false;
        };
        let Some(car) = view.car(id, obs.track) else {
            return false;
        };
        let Some(behind) = last.last_behind else {
            return false;
        };
        let sample_age = |p: Sample| obs.sim_tick.saturating_sub(p.tick) as f64 * crate::SIM_DT;
        // Do not turn a single 1/60 s position-noise sample into lateral
        // acceleration when a reaction-rate observation has just rotated.
        // Use a second, older valid sighting until the newest is old enough.
        // Current lateral velocity/yaw, body bounds and third traffic still
        // enter the physical check on this exact current frame.
        let Some(prev) = [
            Some(last),
            self.prior_samples.iter().find(|x| x.id == id).copied(),
        ]
        .into_iter()
        .flatten()
        .find(|&x| sample_age(x) >= 0.67 * react) else {
            return false;
        };
        let elapsed = sample_age(prev);
        let elapsed_behind = obs.sim_tick.saturating_sub(behind) as f64 * crate::SIM_DT;
        let v = own.speed.max(0.);
        let side = car.t - own.t;
        if elapsed <= 0.
            || elapsed > 2. * react + crate::SIM_DT
            || elapsed_behind > 4. * (age + react)
            || car.ds <= 0.
            || car.ds <= prev.ds
            || car.s_dot <= v
            || prev.side * side <= 0.
            || v <= 1.
        {
            return false;
        }
        let tr = obs.track;
        let s0 = tr.wrap_s(own.s);
        let road_heading = own.heading_error + obs.trajectory.heading_offset_at(s0);
        let ego_lat = v * (road_heading - own.sideslip).dsin();
        let (own_l, own_w) =
            projected_half_extents(obs.ego_half_length, obs.ego_half_width, road_heading);
        let (other_l, other_w) =
            projected_half_extents(car.half_length, car.half_width, car.yaw_rel);
        if side.abs() < own_w + other_w {
            return false;
        }
        let gap_rate = (car.ds - prev.ds) / elapsed;
        let side_rate = (side - prev.side) / elapsed;
        let horizon = age + react + pedal_lag.max(react);
        if !horizon.is_finite() || horizon <= 0. {
            return false;
        }
        let keep_y_error = own.t - obs.trajectory.t_at(s0) - path.dt(tr, s0);
        // Envelope of plausible road-vehicle response. Source vehicle grip is unobserved:
        // reserve 10% above own available braking and include detected deceleration.
        let front_brake = (1.1 * env.tyre_brake_decel(car.s_dot, 0., 1., 0.))
            .max((prev.speed - car.s_dot) / elapsed)
            .max(0.);
        let drive = env.drive_accel(v, 0., 1., 0.).max(0.);
        let delta = (horizon / 0.05).ceil().max(1.);
        let step = horizon / delta;
        let rates_disagreement =
            (side_rate - (car.t_dot - ego_lat)).abs() + (car.t_dot - prev.lat).abs();
        let left = side > 0.;
        let mut preferred = true;
        let mut hard = true;
        let mut note_long = f64::INFINITY;
        let mut note_side = f64::INFINITY;
        let behind = travel(v, -env.tyre_brake_decel(v, 0., 1., 0.).max(0.), horizon);
        for j in 0..=(delta as usize) {
            let dt = j as f64 * step;
            let end_early = travel(v, -front_brake, dt);
            let end_late = travel(v, drive, dt);
            // Include all active-path stations reachable under braking/drive,
            // and the next existing side-room command. Don't infer a rival path.
            let mut own_lo = f64::INFINITY;
            let mut own_hi = f64::NEG_INFINITY;
            let mut wl = own_w;
            let mut ll = own_l;
            for d in [end_early, v * dt, end_late] {
                let at = tr.wrap_s(s0 + d);
                let ref_t = obs.trajectory.t_at(at);
                let held = ref_t + path.dt(tr, at) + keep_y_error;
                // Bound the possible immediate driver's target, not another
                // driver's future motion. Use current alignment in both.
                let aim = ref_t + next_offset + keep_y_error;
                own_lo = own_lo.min(held).min(aim);
                own_hi = own_hi.max(held).max(aim);
                let yaw = obs.trajectory.heading_offset_at(at) + path.dt1(tr, at).datan();
                let foot = projected_half_extents(obs.ego_half_length, obs.ego_half_width, yaw);
                wl = wl.max(foot.1);
                ll = ll.max(foot.0);
            }
            let st = tr.wrap_s(s0 + v * dt);
            let yaw_reserve = (wl - obs.ego_half_width).max(0.);
            if [-ll, 0., ll].into_iter().any(|d| {
                let (right, left) = obs.corridor.white_bounds(tr.wrap_s(st + d));
                own_lo - yaw_reserve < right || own_hi + yaw_reserve > left
            }) {
                hard = false;
                break;
            }
            let measured_t = car.t + car.t_dot * dt;
            let yaw_t = car.t + car.s_dot * car.yaw_rel.dsin() * dt;
            /* Verify occupied physical path, not the extra lateral steering
             * buffer used when CHOOSING a side-clearance manoeuvre. That
             * independent 0.60 m protection and every actuator cap remain. */
            let side_margin = wl
                + other_w
                + IN_PATH_MARGIN_M
                + dt * rates_disagreement
                + (car.t_dot.abs() + v * road_heading.dsin().abs()) * step;
            let long_margin = lower_gap(car.ds, v, car.s_dot, gap_rate, front_brake, drive, dt)
                - ll
                - other_l
                - SIDE_CLEARANCE_M
                - step * ((v - car.s_dot).abs() + (front_brake + drive) * dt);
            note_long = note_long.min(long_margin);
            let side_space = if left {
                measured_t.min(yaw_t) - own_hi
            } else {
                own_lo - measured_t.max(yaw_t)
            };
            note_side = note_side.min(side_space - side_margin);
            let physical_side = side_margin - (IN_PATH_MARGIN_M - TRACKING_RESERVE_M);
            preferred &= separated(
                long_margin,
                measured_t,
                yaw_t,
                own_lo,
                own_hi,
                side_margin,
                left,
            );
            if !separated(
                long_margin,
                measured_t,
                yaw_t,
                own_lo,
                own_hi,
                physical_side,
                left,
            ) || view.relative_cars(tr).filter(|it| it.id != id).any(|it| {
                let (pl, pw) = projected_half_extents(it.half_length, it.half_width, it.yaw_rel);
                let near = it.ds + travel(it.s_dot.max(0.), -front_brake, dt) - end_late;
                let far = it.ds + travel(it.s_dot.max(0.), drive, dt) - behind.min(end_early);
                let y0 = it.t + it.t_dot * dt;
                let y1 = it.t + it.s_dot * it.yaw_rel.dsin() * dt;
                let reserve = SIDE_CLEARANCE_M + 0.25;
                near <= ll + pl + reserve
                    && far >= -ll - pl - reserve
                    && y0.min(y1) <= own_hi + wl + pw + reserve
                    && y0.max(y1) >= own_lo - wl - pw - reserve
            }) {
                hard = false;
                break;
            }
        }
        let now = obs.sim_tick;
        let react_ticks = (react / crate::SIM_DT).ceil().max(1.) as u64;
        let used = brake_release(
            &mut self.release,
            id,
            left,
            now,
            react_ticks,
            preferred,
            hard,
        );
        if std::env::var_os("F1_PASSING_RELEASE_DIAG").is_some() {
            eprintln!("F1_REACH,{now},{},{s0:.3},{},{:.3},{side:.3},{gap_rate:.3},{note_long:.3},{note_side:.3},{front_brake:.3},{elapsed:.3},{rates_disagreement:.4},{preferred},{hard},{used}",
                obs.ego_id + 1, id + 1, car.ds);
        }
        used
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separated_passing_not_discarded_at_one_body_length() {
        for gap in [4.8, 5.0, 5.2, 8.0] {
            let long = lower_gap(gap, 66., 75., 7., 17., 4., 0.85) - 5.;
            assert!(separated(long, 2.7, 2.65, -0.05, 0.08, 2.2, true));
        }
    }

    #[test]
    fn same_lane_braking_front_cannot_be_called_separated_by_initial_gap() {
        // A 9 m gap and no initial closing are not enough if genuine braking
        // could close the protected space before the driver reacts.
        let long = lower_gap(9., 66., 66., 0., 17., 4., 0.85) - 5.;
        assert!(long < 0.);
        assert!(!separated(long, 0.12, 0.15, -0.05, 0.08, 2.2, true));
    }

    #[test]
    fn entrant_crossing_is_not_ignored_on_either_side() {
        assert!(!separated(-0.5, 2.8, 1.5, -0.05, 0.08, 2.2, true));
        assert!(!separated(-0.5, -2.8, -1.5, -0.08, 0.05, 2.2, false));
    }

    #[test]
    fn numerical_flicker_has_one_short_grace_only_if_geometry_still_clear() {
        let mut r = None;
        for tick in 1..=12 {
            assert!(brake_release(&mut r, 6, true, tick, 6, true, true));
        }
        for tick in 13..=18 {
            assert!(brake_release(&mut r, 6, true, tick, 6, false, true));
        }
        assert!(!brake_release(&mut r, 6, true, 19, 6, false, true));
    }

    #[test]
    fn sudden_real_cut_in_or_observation_change_cancels_immediately() {
        for (next_id, sign, tick, hard) in [
            (6, true, 13, false),
            (7, true, 13, true),
            (6, false, 13, true),
            (6, true, 14, true),
        ] {
            let mut r = None;
            for t in 1..=12 {
                assert!(brake_release(&mut r, 6, true, t, 6, true, true));
            }
            assert!(!brake_release(&mut r, next_id, sign, tick, 6, false, hard));
        }
    }

    #[test]
    fn stationary_body_and_no_reverse_trajectory() {
        assert_eq!(travel(0., -18., 1.0), 0.);
        let long = lower_gap(8., 60., 0., -60., 18., 4., 0.8) - 5.;
        assert!(!separated(long, 0.0, 0.0, -0.05, 0.08, 2.2, true));
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
