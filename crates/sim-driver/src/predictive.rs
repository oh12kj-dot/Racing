//! Predictive safety bound (ADR-0012, `docs/predictive-safety.md`).
//!
//! The worst-case bound `v_S` of [`crate::interaction`] assumes the lead may brake at the
//! ego's full capacity at any moment. A racing driver follows closer because he knows where
//! and how hard the car ahead will brake. This module is that knowledge, built only from the
//! ego's [`crate::TrafficView`] (ADR-0009: nothing is shared between drivers):
//!
//! * a **pace estimate** `p_c` per car: the exponential mean (3.0 s) of the ratio of the
//!   car's perceived speed to the reference speed profile at its station, clamped to
//!   `[0.80, 1.05]`, initialised at 1.0 when the car first appears;
//! * the **expected speed** `v_c,exp(s) = min(p_c min_W v_ref, v_c + a_acc dt)` over the
//!   anticipation window `W(s, v) = [s - 30 m, s + v T_early]` (Amendment 1) and the
//!   predicted lead trajectory (0.1 s steps over 6 s);
//! * the **expected-behaviour bound** `v_P`: the largest ego speed (24 bisection steps over
//!   `[0, v_cap]`) whose predicted trajectory keeps the predicted bumper gap at or above
//!   `d_pred = 1.0 m` to the predicted lead for the whole horizon;
//! * the **anomaly fallback**: a car that brakes much harder than the profile requires
//!   anywhere in its window, is far below its windowed pace (not during the first 30 s of
//!   the race), satisfies the stop or spin predicates (4-1 / 4-2), or is outside the
//!   track limits is anomalous; the flag is latched until it has been clear for 2.0 s. For an
//!   anomalous car the worst-case `v_S` applies (and the Avoidance emergency trigger of
//!   [`crate::decision`] is evaluated against it as before).
//!
//! Nothing here draws a random number or writes a vehicle state. A tick without other cars
//! touches no state, so single-car runs are unchanged bit for bit.

use crate::decision::{stop_or_spin, HazardContext};
use crate::perception::PerceivedCar;
use crate::SIM_DT;
use sim_line::{PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_track::{Track, TrackCoord};

/// Time constant of the pace estimate [s].
pub(crate) const PACE_TAU_S: f64 = 3.0;
/// Lowest pace ratio.
pub(crate) const PACE_MIN: f64 = 0.80;
/// Highest pace ratio.
pub(crate) const PACE_MAX: f64 = 1.05;
/// Step of the predicted trajectories [s].
pub(crate) const PREDICT_STEP_S: f64 = 0.1;
/// Horizon `T_h` of the predicted trajectories [s].
pub(crate) const PREDICT_HORIZON_S: f64 = 6.0;
/// Steps over the horizon.
const PREDICT_STEPS: usize = (PREDICT_HORIZON_S / PREDICT_STEP_S + 0.5) as usize;
/// Bisection iterations of `v_P`.
pub(crate) const BISECT_ITERS: usize = 24;
/// Predicted bumper gap kept to the predicted lead, `d_pred` [m].
pub(crate) const D_PRED_M: f64 = 1.0;
/// Deceleration above what the expected profile implies that marks an anomaly [m/s^2].
pub(crate) const ANOMALY_DECEL_EXCESS_MPS2: f64 = 3.0;
/// How long that excess must hold [ticks] (0.1 s).
pub(crate) const ANOMALY_DECEL_TICKS: u32 = 6;
/// Speed below this fraction of `p_c v_ref` marks an anomaly.
pub(crate) const ANOMALY_SLOW_RATIO: f64 = 0.85;
/// How long an anomaly must have been clear before the latch is released [ticks] (2.0 s).
pub(crate) const ANOMALY_CLEAR_TICKS: u32 = 120;
/// Distance behind the car that the anticipation window reaches [m] (Amendment 1).
pub(crate) const WINDOW_BEHIND_M: f64 = 30.0;
/// How early a driver starts braking before the profile's braking point [s]; the window
/// reaches `v T_early` ahead of the car (Amendment 1).
pub(crate) const T_EARLY_S: f64 = 1.0;
/// Largest spacing of the samples of the window [m] (the profile's own grid is 2 m).
const WINDOW_STEP_M: f64 = 2.0;
/// Half-width of the central difference of the profile slope [m].
const PROFILE_SLOPE_HALF_M: f64 = 2.5;
/// Lowest reference speed used in a ratio [m/s].
const V_REF_FLOOR_MPS: f64 = 1.0;
/// Drop of the profile inside the window that still counts as non-decreasing [m/s].
const NONDECREASING_TOL_MPS: f64 = 1.0e-3;

/// What the profile does over the anticipation window of a car.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WindowStats {
    /// Lowest reference speed over the window [m/s].
    pub min_v: f64,
    /// Largest deceleration the profile requires anywhere in the window [m/s^2] (>= 0).
    pub max_decel: f64,
    /// Whether the profile is non-decreasing over the whole window.
    pub non_decreasing: bool,
}

/// Samples of the window `W(s, v) = [s - 30 m, s + v T_early]`: the station of the first
/// sample and the spacing (at most [`WINDOW_STEP_M`]; both ends are sampled), and the count.
fn window_samples(s: f64, v: f64) -> (f64, f64, usize) {
    let start = s - WINDOW_BEHIND_M;
    let len = WINDOW_BEHIND_M + v.max(0.0) * T_EARLY_S;
    let n = ((len / WINDOW_STEP_M).ceil() as usize).max(1);
    (start, len / n as f64, n)
}

/// Lowest reference speed over the anticipation window of a car at `s` with speed `v`
/// (`W` wraps through the track's station math).
pub(crate) fn window_min_v(profile: &SpeedProfile, track: &Track, s: f64, v: f64) -> f64 {
    let (start, step, n) = window_samples(s, v);
    (0..=n)
        .map(|i| profile.v_at(track.wrap_s(start + step * i as f64)))
        .fold(f64::INFINITY, f64::min)
        .max(V_REF_FLOOR_MPS)
}

/// The profile over the anticipation window of a car at `s` with speed `v`.
pub(crate) fn window_stats(profile: &SpeedProfile, track: &Track, s: f64, v: f64) -> WindowStats {
    let (start, step, n) = window_samples(s, v);
    let mut min_v = f64::INFINITY;
    let mut max_decel = 0.0_f64;
    let mut running_max = f64::NEG_INFINITY;
    let mut non_decreasing = true;
    for i in 0..=n {
        let st = start + step * i as f64;
        let vr = profile.v_at(track.wrap_s(st));
        min_v = min_v.min(vr);
        if vr < running_max - NONDECREASING_TOL_MPS {
            non_decreasing = false;
        }
        running_max = running_max.max(vr);
        let slope = (profile.v_at(track.wrap_s(st + PROFILE_SLOPE_HALF_M))
            - profile.v_at(track.wrap_s(st - PROFILE_SLOPE_HALF_M)))
            / (2.0 * PROFILE_SLOPE_HALF_M);
        max_decel = max_decel.max(-vr * slope);
    }
    WindowStats {
        min_v: min_v.max(V_REF_FLOOR_MPS),
        max_decel,
        non_decreasing,
    }
}

/// Per-car state of one observer.
#[derive(Clone, Copy, Debug)]
struct CarState {
    /// Pace estimate `p_c`.
    pace: f64,
    /// Perceived speed of the previous tick [m/s].
    prev_speed: Option<f64>,
    /// Consecutive ticks on which the deceleration excess exceeded the threshold.
    decel_ticks: u32,
    /// The latched anomaly flag.
    anomalous: bool,
    /// Consecutive ticks the anomaly conditions have been clear while latched.
    clear_ticks: u32,
    /// The criterion that set the latch (telemetry): 0 deceleration, 1 speed, 2 stop or
    /// spin, 3 outside the limits.
    onset_reason: u8,
}

/// Read-only telemetry of the lead model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PredictiveStatus {
    /// Number of anomaly latches set (rising edges over all cars).
    pub anomaly_onsets: u32,
    /// The latest rising edge: the car id and the decision tick it was detected on.
    pub last_onset: Option<(u32, u64)>,
    /// Number of cars whose anomaly flag is currently latched.
    pub anomalous_now: u32,
    /// Rising edges by the first true criterion: deceleration, speed, 4-1 / 4-2 stop or
    /// spin, outside the track limits.
    pub onsets_by_reason: [u32; 4],
    /// Currently latched cars by the criterion that set the latch (same order).
    pub latched_by_reason: [u32; 4],
}

/// What the lead model reads on each update.
pub(crate) struct UpdateCtx<'a> {
    /// Decision tick (telemetry only).
    pub tick: u64,
    /// Track.
    pub track: &'a Track,
    /// Reference speed profile.
    pub profile: &'a SpeedProfile,
    /// Ego station (perceived) [m].
    pub ego_s: f64,
    /// Ego speed (perceived) [m/s].
    pub ego_speed: f64,
    /// The hazard context of the 4-1 / 4-2 predicates.
    pub hazard: &'a HazardContext<'a>,
}

/// Pace estimates and anomaly flags of the observed cars (keyed by car id).
pub(crate) struct LeadModel {
    cars: Vec<Option<CarState>>,
    onsets: u32,
    onsets_by_reason: [u32; 4],
    last_onset: Option<(u32, u64)>,
}

impl LeadModel {
    /// A model that has seen no car.
    pub(crate) fn new() -> LeadModel {
        LeadModel {
            cars: Vec::new(),
            onsets: 0,
            onsets_by_reason: [0; 4],
            last_onset: None,
        }
    }

    /// The pace estimate `p_c` of `id` (1.0 for a car not seen yet).
    pub(crate) fn pace(&self, id: u32) -> f64 {
        self.state(id).map_or(1.0, |s| s.pace)
    }

    /// Whether the anomaly flag of `id` is latched.
    pub(crate) fn is_anomalous(&self, id: u32) -> bool {
        self.state(id).is_some_and(|s| s.anomalous)
    }

    /// Test hook: latches the anomaly flag of `id` (a car the model has seen or not).
    #[cfg(test)]
    pub(crate) fn force_anomalous(&mut self, id: u32) {
        let i = id as usize;
        if self.cars.len() <= i {
            self.cars.resize(i + 1, None);
        }
        let mut st = self.cars[i].unwrap_or(CarState {
            pace: 1.0,
            prev_speed: None,
            decel_ticks: 0,
            anomalous: false,
            clear_ticks: 0,
            onset_reason: 0,
        });
        st.anomalous = true;
        self.cars[i] = Some(st);
    }

    /// Test hook: sets the pace estimate of `id` (clamped like the estimate itself).
    #[cfg(test)]
    pub(crate) fn force_pace(&mut self, id: u32, pace: f64) {
        self.force_anomalous(id);
        if let Some(Some(st)) = self.cars.get_mut(id as usize) {
            st.anomalous = false;
            st.pace = pace.clamp(PACE_MIN, PACE_MAX);
        }
    }

    /// Telemetry.
    pub(crate) fn status(&self) -> PredictiveStatus {
        PredictiveStatus {
            anomaly_onsets: self.onsets,
            last_onset: self.last_onset,
            anomalous_now: self.cars.iter().flatten().filter(|s| s.anomalous).count() as u32,
            onsets_by_reason: self.onsets_by_reason,
            latched_by_reason: {
                let mut by = [0u32; 4];
                for s in self.cars.iter().flatten().filter(|s| s.anomalous) {
                    by[s.onset_reason as usize] += 1;
                }
                by
            },
        }
    }

    fn state(&self, id: u32) -> Option<&CarState> {
        self.cars.get(id as usize).and_then(|s| s.as_ref())
    }

    /// One update from a complete view: `cars` in any order (the state is per id). A car that
    /// is absent from the view is forgotten, so it starts again at pace 1.0 when it returns.
    pub(crate) fn update(&mut self, cars: impl Iterator<Item = PerceivedCar>, ctx: &UpdateCtx<'_>) {
        let mut seen: Vec<u32> = Vec::new();
        for c in cars {
            seen.push(c.id);
            let id = c.id as usize;
            if self.cars.len() <= id {
                self.cars.resize(id + 1, None);
            }
            let mut st = self.cars[id].unwrap_or(CarState {
                pace: 1.0,
                prev_speed: None,
                decel_ticks: 0,
                anomalous: false,
                clear_ticks: 0,
                onset_reason: 0,
            });
            let s_abs = ctx.track.wrap_s(ctx.ego_s + c.ds);
            let v_ref = ctx.profile.v_at(s_abs).max(V_REF_FLOOR_MPS);
            let v_c = c.s_dot.max(0.0);

            // Pace estimate: updated only where the profile does not fall over the window,
            // so a braking lead does not drag it down.
            let w = window_stats(ctx.profile, ctx.track, s_abs, v_c);
            if w.non_decreasing {
                let alpha = 1.0 - (-SIM_DT / PACE_TAU_S).exp();
                st.pace = (st.pace + alpha * (v_c / v_ref - st.pace)).clamp(PACE_MIN, PACE_MAX);
            }

            // Deceleration beyond what the profile requires anywhere in the window.
            let a_obs = st.prev_speed.map_or(0.0, |p| (p - c.s_dot) / SIM_DT);
            st.prev_speed = Some(c.s_dot);
            if a_obs - w.max_decel > ANOMALY_DECEL_EXCESS_MPS2 {
                st.decel_ticks = st.decel_ticks.saturating_add(1);
            } else {
                st.decel_ticks = 0;
            }

            let hard_brake = st.decel_ticks >= ANOMALY_DECEL_TICKS;
            let too_slow = v_c < ANOMALY_SLOW_RATIO * st.pace * w.min_v;
            let stop_spin = stop_or_spin(&c, ctx.ego_s, ctx.ego_speed, ctx.hazard);
            let outside = !ctx.track.is_within_limits(TrackCoord::new(s_abs, c.t));
            if hard_brake || too_slow || stop_spin || outside {
                if !st.anomalous {
                    st.onset_reason = if hard_brake {
                        0
                    } else if too_slow {
                        1
                    } else if stop_spin {
                        2
                    } else {
                        3
                    };
                    let r = st.onset_reason as usize;
                    self.onsets_by_reason[r] = self.onsets_by_reason[r].saturating_add(1);
                    self.onsets = self.onsets.saturating_add(1);
                    self.last_onset = Some((c.id, ctx.tick));
                }
                st.anomalous = true;
                st.clear_ticks = 0;
            } else if st.anomalous {
                st.clear_ticks += 1;
                if st.clear_ticks >= ANOMALY_CLEAR_TICKS {
                    st.anomalous = false;
                    st.clear_ticks = 0;
                }
            }
            self.cars[id] = Some(st);
        }
        // Cars no longer in the view are forgotten.
        for (id, slot) in self.cars.iter_mut().enumerate() {
            if slot.is_some() && !seen.contains(&(id as u32)) {
                *slot = None;
            }
        }
    }
}

/// What the expected-behaviour bound reads.
pub(crate) struct PredictCtx<'a> {
    /// Pace estimates and anomaly flags.
    pub model: &'a LeadModel,
    /// Reference speed profile (the lead's expected pace and the ego's own profile).
    pub profile: &'a SpeedProfile,
    /// Performance envelope (the lead's longitudinal acceleration).
    pub envelope: &'a PerformanceEnvelope,
    /// Reference trajectory (curvature along the lead's path).
    pub trajectory: &'a Trajectory,
}

/// The predicted lead trajectory: travelled arc length `x_c(t_k)` [m] at `t_k = k dt`,
/// `k = 0..=steps`. The expected speed is `min(p_c min_W v_ref, v_acc)` over the anticipation
/// window `W` of the lead's current predicted speed, with `v_acc` the speed reached by accelerating from `v_c` with the envelope's longitudinal acceleration at the
/// lead's own speed and curvature (never negative).
pub(crate) fn lead_trajectory(
    ctx: &PredictCtx<'_>,
    track: &Track,
    s0: f64,
    v_c: f64,
    pace: f64,
) -> [f64; PREDICT_STEPS + 1] {
    let mut x = [0.0; PREDICT_STEPS + 1];
    let mut v_acc = v_c.max(0.0);
    let mut v_cur = v_c.max(0.0);
    for k in 0..PREDICT_STEPS {
        let s = track.wrap_s(s0 + x[k]);
        let v_exp = (pace * window_min_v(ctx.profile, track, s, v_cur))
            .min(v_acc)
            .max(0.0);
        v_cur = v_exp;
        x[k + 1] = x[k] + v_exp * PREDICT_STEP_S;
        let a_acc = ctx
            .envelope
            .drive_accel(v_acc, 0.0, 1.0, ctx.trajectory.curvature_at(s))
            .max(0.0);
        v_acc += a_acc * PREDICT_STEP_S;
    }
    x
}

/// The smallest predicted bumper gap over the horizon [m] when the ego, now at `ego_s` with
/// the speed `u`, holds `u` for `tau` and then follows the lower of braking at `a_brake` and
/// its own profile, against the predicted lead trajectory `xc` (`gap` is the bumper gap now).
///
/// Only the prediction steps `k >= k_from` count (`k = 0` is now, with the gap `gap`; step `k`
/// is the time `k dt`). `k_from = 0` is the whole horizon and is bitwise the function before the
/// committed pass (Phase 5 redesign §2.3); a later `k_from` is the window after the lead has
/// reached a conflict station ([`conflict_bound`]). An empty window (`k_from` beyond the
/// horizon) gives `+inf`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn min_predicted_gap(
    ctx: &PredictCtx<'_>,
    track: &Track,
    ego_s: f64,
    xc: &[f64; PREDICT_STEPS + 1],
    gap: f64,
    a_brake: f64,
    tau: f64,
    u: f64,
    k_from: usize,
) -> f64 {
    let mut x = 0.0_f64;
    let mut min_gap = if k_from == 0 { gap } else { f64::INFINITY };
    for k in 0..PREDICT_STEPS {
        let t = k as f64 * PREDICT_STEP_S;
        let v_e = if t < tau {
            u
        } else {
            (u - a_brake * (t - tau))
                .max(0.0)
                .min(ctx.profile.v_at(track.wrap_s(ego_s + x)))
        };
        x += v_e * PREDICT_STEP_S;
        if k + 1 >= k_from {
            min_gap = min_gap.min(gap + xc[k + 1] - x);
        }
    }
    min_gap
}

/// The expected-behaviour bound `v_P` [m/s] against one normal car: the largest current
/// ego speed `u` in `[0, v_cap]` (24 bisection steps) for which the predicted bumper gap
/// stays at or above `min(d_pred, g)` over the horizon (`g` is the bumper gap now, so the
/// bound never asks for more than the room that exists). The ego holds `u` for `tau`, then
/// the lower of braking at `a_brake` and its own profile ([`min_predicted_gap`]). `+inf`
/// when even `v_cap` is fine.
pub(crate) fn expected_bound(
    ctx: &PredictCtx<'_>,
    track: &Track,
    ego_s: f64,
    c: &PerceivedCar,
    gap: f64,
    a_brake: f64,
    tau: f64,
) -> f64 {
    let s_c = track.wrap_s(ego_s + c.ds);
    let xc = lead_trajectory(ctx, track, s_c, c.s_dot, ctx.model.pace(c.id));
    let g_req = D_PRED_M.min(gap);
    let v_cap = ctx.profile.v_at(track.wrap_s(ego_s));
    let feasible =
        |u: f64| min_predicted_gap(ctx, track, ego_s, &xc, gap, a_brake, tau, u, 0) >= g_req;
    if feasible(v_cap) {
        return f64::INFINITY;
    }
    let (mut lo, mut hi) = (0.0_f64, v_cap);
    for _ in 0..BISECT_ITERS {
        let mid = 0.5 * (lo + hi);
        if feasible(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// The first prediction step `k_x` at which the predicted lead trajectory `xc` (travelled arc
/// length from the lead's station now) has reached `dx` metres, the distance from the lead to
/// the conflict station along the track; `0` when the lead is already there (`dx <= 0`) and
/// `None` when it does not get there within the horizon.
pub(crate) fn conflict_step(xc: &[f64; PREDICT_STEPS + 1], dx: f64) -> Option<usize> {
    if dx <= 0.0 {
        return Some(0);
    }
    xc.iter().position(|&x| x >= dx)
}

/// The conflict bound `v_X` [m/s] (Phase 5 redesign §2.3): the largest current ego speed `u` in
/// `[0, v_cap]` (24 bisection steps) for which `gap + xc[k] - x_e[k] >= g_req` holds for every
/// prediction step `k >= k_x`, where `k_x` is the first step at which the predicted lead has
/// reached the conflict station `s_x` (a wrapped station) and `x_e` is the ego's predicted
/// trajectory of [`min_predicted_gap`]. `g_req = min(d_pred, max(gap, 0))`. `+inf` when the
/// lead does not reach `s_x` within the horizon, or when `v_cap` is feasible.
///
/// It is a bound against a lead the ego is *not* in path of (the ego is on the attack line): it
/// only guarantees that, if the ego is not alongside by the time the lead reaches `s_x`, it can
/// be behind it there. The caller composes it with `min`, so it can only lower a speed.
/// `d_pred` is the predicted gap kept in place of [`D_PRED_M`] (the attacker's risk margin,
/// Amendment R1; `D_PRED_M` at risk 0).
#[allow(clippy::too_many_arguments)]
pub(crate) fn conflict_bound(
    ctx: &PredictCtx<'_>,
    track: &Track,
    ego_s: f64,
    c: &PerceivedCar,
    gap: f64,
    s_x: f64,
    a_brake: f64,
    tau: f64,
    d_pred: f64,
) -> f64 {
    let s_c = track.wrap_s(ego_s + c.ds);
    let xc = lead_trajectory(ctx, track, s_c, c.s_dot, ctx.model.pace(c.id));
    let Some(k_x) = conflict_step(&xc, track.signed_delta_s(s_c, s_x)) else {
        return f64::INFINITY;
    };
    let g_req = d_pred.min(gap.max(0.0));
    let v_cap = ctx.profile.v_at(track.wrap_s(ego_s));
    // Step 0 is the gap now, which `u` cannot change (and which a half-overlapped, negative
    // gap could never satisfy); only the predicted steps count.
    let k_from = k_x.max(1);
    let feasible =
        |u: f64| min_predicted_gap(ctx, track, ego_s, &xc, gap, a_brake, tau, u, k_from) >= g_req;
    if feasible(v_cap) {
        return f64::INFINITY;
    }
    let (mut lo, mut hi) = (0.0_f64, v_cap);
    for _ in 0..BISECT_ITERS {
        let mid = 0.5 * (lo + hi);
        if feasible(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

#[cfg(test)]
mod tests;
