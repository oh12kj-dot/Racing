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
use sim_math::DetMath;
use sim_track::{Track, TrackCoord};

/// Racecraft v2: a car slower than this stands [m/s] ...
const STANDING_MPS: f64 = 0.5;
/// ... and after this long it is an obstacle (5 s).
pub(crate) const STOOD_TICKS: u32 = 300;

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
pub(crate) const PREDICT_STEPS: usize = (PREDICT_HORIZON_S / PREDICT_STEP_S + 0.5) as usize;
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
/// Overtaking v3 realistic R2: a car accelerating at least this much is not marked by the speed
/// criterion with the switch on (a slow exit is not a breakdown) [m/s^2].
pub(crate) const SLOW_ACCEL_WAIVER_MPS2: f64 = 1.0;
/// How long an anomaly must have been clear before the latch is released [ticks] (2.0 s).
pub(crate) const ANOMALY_CLEAR_TICKS: u32 = 120;
/// Contract M2 (`docs/overtaking-inventory.md` G): a car latched by hard braking or slowness
/// alone that still moves at this share of the reference speed or more is a slow car (a
/// mistake), not a breakdown.
pub(crate) const MISTAKE_MOVING_RATIO: f64 = 0.5;
/// Racecraft v2: a running car brakes no harder than this [m/s^2].
pub(crate) const RUNNING_DECEL_MPS2: f64 = 6.0;
/// Racecraft v2: how far ahead a braking zone is followed to its lowest speed, and the step [m].
const CORNER_REACH_M: f64 = 150.0;
const CORNER_STEP_M: f64 = 10.0;
/// Racecraft v2: a car that holds its speed in a slow queue for this long is still racing [ticks],
/// and how long braking without a slower place ahead is expected to go on [s].
const SLOW_TICKS: u32 = 60;
const T_KEEP_DAB_S: f64 = 0.5;
/// Racecraft v2: a car is in a queue with another one this close ahead (centres) that is not this
/// much faster.
const QUEUE_GAP_M: f64 = 8.0;
const QUEUE_GAP_S: f64 = 1.0;
const QUEUE_FASTER_MPS: f64 = 5.0;
/// Distance behind the car that the anticipation window reaches [m] (Amendment 1).
pub(crate) const WINDOW_BEHIND_M: f64 = 30.0;
/// How early a driver starts braking before the profile's braking point [s]; the window
/// reaches `v T_early` ahead of the car (Amendment 1).
pub(crate) const T_EARLY_S: f64 = 1.0;
/// Time constant of the observed-deceleration mean of a car [s] (Phase 6C section 18).
pub(crate) const DECEL_TAU_S: f64 = 0.1;
/// How long the predicted lead keeps its observed deceleration [s] (Phase 6C section 18): the
/// same 1 s as [`T_EARLY_S`], the early braking the anticipation window already allows.
pub(crate) const T_KEEP_BRAKING_S: f64 = T_EARLY_S;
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

/// Overtaking v2 S2 (docs/overtaking-v2.md 6.13): the deceleration a car at `s` with speed `v`
/// needs to reach, at any station ahead in its window, the speed the detector itself still
/// calls normal there (`ANOMALY_SLOW_RATIO * pace * v_ref`) [m/s^2] (0 if none is needed). A
/// slower driver braking to its own corner speed is not braking anomalously hard.
pub(crate) fn slow_driver_allowance(
    profile: &SpeedProfile,
    track: &Track,
    s: f64,
    v: f64,
    pace: f64,
) -> f64 {
    let (start, step, n) = window_samples(s, v);
    let v = v.max(0.0);
    let mut a = 0.0_f64;
    for i in 0..=n {
        let st = start + step * i as f64;
        let d = st - s;
        if d <= 1.0 {
            continue;
        }
        let v_ok = ANOMALY_SLOW_RATIO * pace * profile.v_at(track.wrap_s(st));
        if v_ok < v {
            a = a.max((v * v - v_ok * v_ok) / (2.0 * d));
        }
    }
    a
}

/// Lowest reference speed over the anticipation window of a car at `s` with speed `v`
/// (`W` wraps through the track's station math).
pub(crate) fn window_min_v(profile: &SpeedProfile, track: &Track, s: f64, v: f64) -> f64 {
    let (start, step, n) = window_samples(s, v);
    let at = |i: usize| track.wrap_s(start + step * i as f64);
    // The lowest is often at an end; a stretch that cannot be lower is left out (same result).
    let mut low = profile.v_at(at(0)).min(profile.v_at(at(n)));
    let mut i = 1;
    while i < n {
        let s = at(i);
        let (bound, reach) = profile.low_ahead(s);
        if bound >= low {
            i += (reach / step) as usize + 1;
        } else {
            low = low.min(profile.v_at(s));
            i += 1;
        }
    }
    low.max(V_REF_FLOOR_MPS)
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

/// Racecraft v2: the lowest reference speed of the braking zone at `s` (the speed at `s` itself
/// where the profile does not fall), at most [`CORNER_REACH_M`] ahead.
fn braking_zone_min_v(profile: &SpeedProfile, track: &Track, s: f64) -> f64 {
    let mut v = profile.v_at(track.wrap_s(s));
    let mut x = CORNER_STEP_M;
    while x <= CORNER_REACH_M {
        let next = profile.v_at(track.wrap_s(s + x));
        if next >= v {
            break;
        }
        v = next;
        x += CORNER_STEP_M;
    }
    v.max(V_REF_FLOOR_MPS)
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
    /// Mean of the observed deceleration over [`DECEL_TAU_S`] [m/s^2] (negative while
    /// accelerating).
    decel: f64,
    /// Realistic R2: the latch was set, and held since, by the speed criterion alone.
    speed_only: bool,
    /// Contract M2: a stop, spin or excursion was seen while latched.
    breakdown: bool,
    /// Contract M2: the latest speed over the reference speed.
    ratio: f64,
    /// Racecraft v2: moves forward, points forward, on the track, not flagged ...
    forward: bool,
    /// ... and not braking hard.
    running: bool,
    /// Racecraft v2: the latest speed over the lowest speed of the braking zone it is in (0 unless
    /// it runs close behind another car): a car that slowed early behind others is on its way into
    /// the corner.
    corner_ratio: f64,
    /// Racecraft v2: ticks since the anomaly latch was set.
    normal_ticks: u32,
    /// Racecraft v2: ticks since it was last quick enough or gaining speed.
    slow_ticks: u32,
    /// Racecraft v2: ticks it has stood still in a row.
    stood_ticks: u32,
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
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub(crate) struct LeadModel {
    cars: Vec<Option<CarState>>,
    onsets: u32,
    onsets_by_reason: [u32; 4],
    last_onset: Option<(u32, u64)>,
    /// Overtaking v2 S2: the hard-braking test allows a slower driver's braking to its own
    /// corner speed. `false` keeps ADR-0012's detector bitwise.
    slow_allowance: bool,
    /// Overtaking v3 realistic R2: the speed criterion skips an accelerating car. `false` keeps
    /// the detector bitwise.
    slow_accel_waiver: bool,
    /// Test hook (the realistic two-car test): no car is marked while set (the rolling spawn's
    /// first second without drive).
    suspended: bool,
    /// Contract M2: a latched car that is only slow and still moving counts as a slow normal
    /// car. `false` keeps the detector's consumers bitwise.
    mistake_not_breakdown: bool,
    /// Racecraft v2: a running car that is quick enough or gaining speed is not a breakdown.
    running_not_broken: bool,
    /// Racecraft v2 (contract 3.5 F), also while the columns of the grid are held.
    stood_is_obstacle: bool,
    /// Racecraft v2: the ego's planned braking at 0, 10, ... 100 m/s [m/s^2]. `None`: the braking
    /// at the present speed is assumed all the way down.
    brakes: Option<[f64; 11]>,
}

impl LeadModel {
    /// A model that has seen no car.
    pub(crate) fn new() -> LeadModel {
        LeadModel {
            cars: Vec::new(),
            onsets: 0,
            slow_allowance: false,
            slow_accel_waiver: false,
            suspended: false,
            mistake_not_breakdown: false,
            running_not_broken: false,
            stood_is_obstacle: false,
            brakes: None,
            onsets_by_reason: [0; 4],
            last_onset: None,
        }
    }

    /// The pace estimate `p_c` of `id` (1.0 for a car not seen yet).
    /// Contract M2: for a slow latched car, at most its present share of the reference speed
    /// (it is predicted to stay slow).
    pub(crate) fn pace(&self, id: u32) -> f64 {
        self.state(id).map_or(1.0, |s| {
            if self.slow_not_broken(s)
                || (self.racing(s) && s.anomalous && -s.decel < SLOW_ACCEL_WAIVER_MPS2)
            {
                s.pace.min(s.ratio)
            } else {
                s.pace
            }
        })
    }

    /// Contract M2: latched by hard braking or slowness only, nothing worse seen, still moving.
    fn slow_not_broken(&self, s: &CarState) -> bool {
        self.mistake_not_breakdown && s.anomalous && !s.breakdown && s.ratio >= MISTAKE_MOVING_RATIO
    }

    /// Racecraft v2 (contract 3.5 A): running, and at half the reference speed or gaining speed.
    fn racing(&self, s: &CarState) -> bool {
        self.running_not_broken && s.running && s.slow_ticks <= SLOW_TICKS
    }

    /// Racecraft v2: whether `id` is a running car (false with the switch off).
    pub(crate) fn is_running(&self, id: u32) -> bool {
        self.running_not_broken && self.state(id).is_some_and(|s| s.running)
    }

    /// Racecraft v2 (contract 3.5 F): `id` has stood still so long that it is an obstacle, not the
    /// tail of a queue (false with the switch off).
    pub(crate) fn has_stood(&self, id: u32) -> bool {
        self.stood_is_obstacle && self.state(id).is_some_and(|s| s.stood_ticks >= STOOD_TICKS)
    }

    /// Racecraft v2: whether `id` is on the track and points forward, however hard it brakes.
    pub(crate) fn is_forward(&self, id: u32) -> bool {
        self.running_not_broken && self.state(id).is_some_and(|s| s.forward)
    }

    /// Racecraft v2: whether `id` races normally however slow it is (false with the switch off).
    pub(crate) fn is_racing(&self, id: u32) -> bool {
        self.state(id).is_some_and(|s| self.racing(s))
    }

    /// Racecraft v2: `(is slow for the road, has a car ahead of it)`.
    pub(crate) fn slow_racing(&self, id: u32) -> (bool, bool) {
        self.state(id).map_or((false, false), |s| {
            (self.racing(s) && s.anomalous, s.corner_ratio > 0.0)
        })
    }

    /// Racecraft v2: the most `id` is expected to accelerate: a car that looks
    /// broken but races, or did a moment ago, no more than it is seen to (`+inf` for every other).
    pub(crate) fn accel_limit(&self, id: u32) -> f64 {
        self.state(id)
            .filter(|s| self.racing(s) && s.normal_ticks < ANOMALY_CLEAR_TICKS)
            .map_or(f64::INFINITY, |s| (-s.decel).max(0.0))
    }

    pub(crate) fn set_brakes(&mut self, brakes: Option<[f64; 11]>) {
        self.brakes = brakes;
    }

    pub(crate) fn set_stood_is_obstacle(&mut self, on: bool) {
        self.stood_is_obstacle = on;
    }

    pub(crate) fn set_running_not_broken(&mut self, on: bool) {
        self.running_not_broken = on;
    }

    /// Contract M2: a latched car that is only slow and still moving is a slow normal car.
    pub(crate) fn set_mistake_not_breakdown(&mut self, on: bool) {
        self.mistake_not_breakdown = on;
    }

    /// The observed deceleration of `id` [m/s^2], at least 0 (0 for a car not seen yet).
    pub(crate) fn decel(&self, id: u32) -> f64 {
        self.state(id).map_or(0.0, |s| s.decel.max(0.0))
    }

    /// Overtaking v2 S2: allow a slower driver's braking to its own corner speed.
    pub(crate) fn set_slow_allowance(&mut self, on: bool) {
        self.slow_allowance = on;
    }

    /// Overtaking v3 realistic R2: the speed criterion does not mark an accelerating car.
    pub(crate) fn set_slow_accel_waiver(&mut self, on: bool) {
        self.slow_accel_waiver = on;
    }

    /// Telemetry: `(mean deceleration (negative accelerating), pace)` of `id`.
    pub(crate) fn raw_decel_pace(&self, id: u32) -> Option<(f64, f64)> {
        self.state(id).map(|s| (s.decel, s.pace))
    }

    /// Test hook: while set, no car is marked anomalous (and a latch is dropped).
    pub(crate) fn set_suspended(&mut self, on: bool) {
        self.suspended = on;
    }

    /// Whether the anomaly flag of `id` is latched.
    pub(crate) fn is_anomalous(&self, id: u32) -> bool {
        self.state(id)
            .is_some_and(|s| s.anomalous && !self.slow_not_broken(s) && !self.racing(s))
    }

    /// Test hook (the G2 rows): releases every anomaly latch. The first ticks after a rolling
    /// spawn latch the car ahead as stopped for 2 s, which is no property of the pair.
    pub(crate) fn clear_anomalies(&mut self) {
        for st in self.cars.iter_mut().flatten() {
            st.anomalous = false;
            st.clear_ticks = 0;
            st.decel_ticks = 0;
        }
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
            decel: 0.0,
            speed_only: false,
            breakdown: false,
            ratio: 1.0,
            forward: false,
            running: false,
            corner_ratio: 0.0,
            normal_ticks: ANOMALY_CLEAR_TICKS,
            slow_ticks: 0,
            stood_ticks: 0,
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
            anomalous_now: self
                .cars
                .iter()
                .flatten()
                .filter(|s| s.anomalous && !self.slow_not_broken(s) && !self.racing(s))
                .count() as u32,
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
        let cars: Vec<PerceivedCar> = cars.collect();
        for c in cars.iter().copied() {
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
                decel: 0.0,
                speed_only: false,
                breakdown: false,
                ratio: 1.0,
                forward: false,
                running: false,
                corner_ratio: 0.0,
                normal_ticks: ANOMALY_CLEAR_TICKS,
                slow_ticks: 0,
                stood_ticks: 0,
            });
            let s_abs = ctx.track.wrap_s(ctx.ego_s + c.ds);
            let v_ref = ctx.profile.v_at(s_abs).max(V_REF_FLOOR_MPS);
            let v_c = c.s_dot.max(0.0);
            st.ratio = v_c / v_ref;

            // Pace estimate: updated only where the profile does not fall over the window,
            // so a braking lead does not drag it down.
            let w = window_stats(ctx.profile, ctx.track, s_abs, v_c);
            if w.non_decreasing {
                let alpha = 1.0 - (-SIM_DT / PACE_TAU_S).dexp();
                st.pace = (st.pace + alpha * (v_c / v_ref - st.pace)).clamp(PACE_MIN, PACE_MAX);
            }

            // Deceleration beyond what the profile requires anywhere in the window.
            let a_obs = st.prev_speed.map_or(0.0, |p| (p - c.s_dot) / SIM_DT);
            st.prev_speed = Some(c.s_dot);
            st.decel += (1.0 - (-SIM_DT / DECEL_TAU_S).dexp()) * (a_obs - st.decel);
            let allowed = if self.slow_allowance {
                w.max_decel.max(slow_driver_allowance(
                    ctx.profile,
                    ctx.track,
                    s_abs,
                    v_c,
                    st.pace,
                ))
            } else {
                w.max_decel
            };
            if a_obs - allowed > ANOMALY_DECEL_EXCESS_MPS2 {
                st.decel_ticks = st.decel_ticks.saturating_add(1);
            } else {
                st.decel_ticks = 0;
            }

            let hard_brake = st.decel_ticks >= ANOMALY_DECEL_TICKS;
            let too_slow = v_c < ANOMALY_SLOW_RATIO * st.pace * w.min_v
                && !(self.slow_accel_waiver && -st.decel >= SLOW_ACCEL_WAIVER_MPS2);
            let stop_spin = stop_or_spin(&c, ctx.ego_s, ctx.ego_speed, ctx.hazard);
            let outside = !ctx.track.is_within_limits(TrackCoord::new(s_abs, c.t));
            st.forward = self.running_not_broken
                && !outside
                && crate::decision::points_forward(&c, ctx.ego_s, ctx.hazard);
            st.running = st.forward && st.decel <= RUNNING_DECEL_MPS2;
            // Only in a queue: a car slow on its own is slow for a reason of its own.
            let queued = || {
                cars.iter().any(|o| {
                    let ahead = o.ds - c.ds;
                    ahead > 0.0
                        && ahead <= QUEUE_GAP_M + QUEUE_GAP_S * v_c
                        && o.s_dot <= c.s_dot + QUEUE_FASTER_MPS
                })
            };
            st.corner_ratio = if st.running && queued() {
                v_c / braking_zone_min_v(ctx.profile, ctx.track, s_abs)
            } else {
                0.0
            };
            if self.suspended {
                st.anomalous = false;
                st.clear_ticks = 0;
            } else if hard_brake || too_slow || stop_spin || outside {
                if !st.anomalous {
                    st.breakdown = false;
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
                    st.speed_only = st.onset_reason == 1;
                }
                st.speed_only &= !(hard_brake || stop_spin || outside);
                st.breakdown |= stop_spin || outside;
                st.anomalous = true;
                st.clear_ticks = 0;
            } else if st.anomalous {
                st.clear_ticks += 1;
                // Realistic R2: a car latched by its speed alone is released once it accelerates
                // (the slow exit is over; the normal prediction starts from its own speed).
                let accelerating = self.slow_accel_waiver && -st.decel >= SLOW_ACCEL_WAIVER_MPS2;
                if st.clear_ticks >= ANOMALY_CLEAR_TICKS || (st.speed_only && accelerating) {
                    st.anomalous = false;
                    st.clear_ticks = 0;
                }
            }
            let going = st.ratio.max(st.corner_ratio) >= MISTAKE_MOVING_RATIO
                || -st.decel >= SLOW_ACCEL_WAIVER_MPS2;
            // Between the track's own edges: a car in its pit box is nobody's obstacle.
            let edges = ctx.track.frame_at(s_abs);
            let on_track = c.t <= edges.width_left && c.t >= -edges.width_right;
            st.stood_ticks =
                if on_track && c.s_dot.abs() < STANDING_MPS && c.t_dot.abs() < STANDING_MPS {
                    st.stood_ticks.saturating_add(1)
                } else {
                    0
                };
            st.slow_ticks = if going {
                0
            } else {
                st.slow_ticks.saturating_add(1)
            };
            st.normal_ticks = if st.anomalous {
                0
            } else {
                st.normal_ticks.saturating_add(1)
            };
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

/// How the expected speed of the lead is built (Phase 5 GT-style design, G1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LeadMode {
    /// ADR-0012: `p_c min_W v_ref` over the anticipation window (bitwise the original).
    Normal,
    /// The braking duel for the engagement pair: the lead brakes where the track says it brakes,
    /// at the planner's planning deceleration scaled by `k_b` (no 1 s early window).
    Mirror { k_b: f64 },
}

/// The pair expectation `(k_b, d_pair)` of the engagement opponent (G1): the mirror braking model
/// with the factor `k_b` and the predicted gap `d_pair` kept in place of [`D_PRED_M`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PairExpect {
    pub k_b: f64,
    pub d_pair: f64,
}

/// `v_mb(s)` of the mirror braking model for a lead at the station `s0 + x` with speed `v`:
/// `min over s' in [s, s + H] of sqrt(v_ref(s')^2 + 2 k_b a_plan(s') (s' - s))`, scanned every
/// [`MIRROR_STEP_M`]. `H` is the planner's braking horizon at `v`; `a_plan` is the planner's
/// planning deceleration (`deliverable_brake_decel` with the reference curvature, skill 1) of ego's
/// envelope. The per-station values are tabulated once per trajectory (`samples`).
struct MirrorTable<'a> {
    ctx: &'a PredictCtx<'a>,
    track: &'a Track,
    s0: f64,
    k_b: f64,
    /// Scan step [m] ([`MIRROR_STEP_M`], the planner's, except for the ownership prediction).
    step: f64,
    /// `(v_ref, a_plan)` at `s0 + j step`.
    samples: Vec<(f64, f64)>,
}

/// Scan step of the mirror braking model [m] (the planner's horizon step).
pub(crate) const MIRROR_STEP_M: f64 = 5.0;

/// The planner's planning deceleration at a station of the reference: `deliverable_brake_decel`
/// with the reference speed and curvature, skill 1, full grip [m/s^2].
pub(crate) fn plan_decel(ctx: &PredictCtx<'_>, track: &Track, s: f64) -> f64 {
    let s = track.wrap_s(s);
    crate::controller::deliverable_brake_decel(
        ctx.envelope,
        ctx.profile.v_at(s),
        ctx.trajectory.curvature_at(s),
        1.0,
        1.0,
    )
}

impl<'a> MirrorTable<'a> {
    fn sample(&mut self, j: usize) -> (f64, f64) {
        while self.samples.len() <= j {
            let st = self
                .track
                .wrap_s(self.s0 + self.samples.len() as f64 * self.step);
            self.samples.push((
                self.ctx.profile.v_at(st),
                plan_decel(self.ctx, self.track, st),
            ));
        }
        self.samples[j]
    }

    /// `v_mb` at the travelled distance `x` from `s0` for a lead at speed `v`.
    fn v_mb(&mut self, x: f64, v: f64) -> f64 {
        let s = self.track.wrap_s(self.s0 + x);
        let a_ref =
            (crate::controller::deliverable_brake_decel(self.ctx.envelope, v, 0.0, 1.0, 1.0)
                * self.k_b)
                .max(crate::planner::A_BRAKE_FLOOR);
        let h = crate::planner::braking_horizon(v, a_ref);
        let mut best = self.ctx.profile.v_at(s);
        let j0 = (x / self.step).ceil() as usize;
        let mut j = j0;
        loop {
            let d = j as f64 * self.step - x;
            if d > h {
                break;
            }
            let (vr, a) = self.sample(j);
            let reach = (vr * vr + 2.0 * self.k_b * a * d.max(0.0)).sqrt();
            if reach < best {
                best = reach;
            }
            j += 1;
        }
        best.max(V_REF_FLOOR_MPS)
    }
}

/// The predicted lead trajectory: travelled arc length `x_c(t_k)` [m] at `t_k = k dt`,
/// `k = 0..=steps`. The expected speed is `min(p_c v_base, v_acc)`, with `v_base` the lowest
/// reference speed `min_W v_ref` over the anticipation window `W` of the lead's current predicted
/// speed ([`LeadMode::Normal`]) or the mirror braking model ([`LeadMode::Mirror`]), and `v_acc` the
/// speed reached by accelerating from `v_c` with the envelope's longitudinal acceleration at the
/// lead's own speed and curvature (never negative).
#[cfg(test)]
pub(crate) fn lead_trajectory(
    ctx: &PredictCtx<'_>,
    track: &Track,
    s0: f64,
    v_c: f64,
    pace: f64,
    mode: LeadMode,
) -> [f64; PREDICT_STEPS + 1] {
    lead_trajectory_braking(ctx, track, s0, v_c, pace, mode, 0.0)
}

/// [`lead_trajectory`] for a lead seen braking at `decel` [m/s^2] (Phase 6C section 18): in
/// [`LeadMode::Normal`] any positive deceleration is kept for [`T_KEEP_BRAKING_S`]. In
/// [`LeadMode::Mirror`] the same cap applies when the observation exceeds
/// [`OWN_BRAKING_DECEL_MPS2`]. While the cap holds, speed is at most `v_c - decel t` (floored at
/// zero), and subsequent acceleration starts from the speed reached during braking.
/// `decel = 0` is bitwise `lead_trajectory` (test-only).
pub(crate) fn lead_trajectory_braking(
    ctx: &PredictCtx<'_>,
    track: &Track,
    s0: f64,
    v_c: f64,
    pace: f64,
    mode: LeadMode,
    decel: f64,
) -> [f64; PREDICT_STEPS + 1] {
    lead_trajectory_limited(ctx, track, s0, v_c, pace, mode, decel, f64::INFINITY)
}

/// [`lead_trajectory_braking`] for a lead that gains speed at `a_max` at most.
#[allow(clippy::too_many_arguments)]
pub(crate) fn lead_trajectory_limited(
    ctx: &PredictCtx<'_>,
    track: &Track,
    s0: f64,
    v_c: f64,
    pace: f64,
    mode: LeadMode,
    decel: f64,
    a_max: f64,
) -> [f64; PREDICT_STEPS + 1] {
    let keep = match mode {
        LeadMode::Normal => decel > 0.0,
        LeadMode::Mirror { .. } => decel > OWN_BRAKING_DECEL_MPS2,
    };
    let keep_s = match mode {
        // Hard braking, and braking where the car's own pace falls, goes on; a dab on a straight
        // does not.
        LeadMode::Normal if ctx.model.running_not_broken => {
            let v = v_c.max(0.0);
            let soon = window_min_v(
                ctx.profile,
                track,
                track.wrap_s(s0 + v * T_KEEP_BRAKING_S),
                v,
            );
            if pace * soon < v - 2.0 || decel > RUNNING_DECEL_MPS2 {
                T_KEEP_BRAKING_S
            } else {
                T_KEEP_DAB_S
            }
        }
        _ => T_KEEP_BRAKING_S,
    };
    let mut x = [0.0; PREDICT_STEPS + 1];
    let mut v_acc = v_c.max(0.0);
    let mut v_cur = v_c.max(0.0);
    let mut table = match mode {
        LeadMode::Normal => None,
        LeadMode::Mirror { k_b } => Some(MirrorTable {
            ctx,
            track,
            s0,
            k_b,
            step: MIRROR_STEP_M,
            samples: Vec::new(),
        }),
    };
    for k in 0..PREDICT_STEPS {
        let t = k as f64 * PREDICT_STEP_S;
        if keep && t < keep_s {
            v_acc = v_acc.min((v_c.max(0.0) - decel * t).max(0.0));
        }
        let s = track.wrap_s(s0 + x[k]);
        let v_base = match &mut table {
            None => window_min_v(ctx.profile, track, s, v_cur),
            Some(t) => t.v_mb(x[k], v_cur),
        };
        let v_exp = (pace * v_base).min(v_acc).max(0.0);
        v_cur = v_exp;
        x[k + 1] = x[k] + v_exp * PREDICT_STEP_S;
        let a_acc = ctx
            .envelope
            .drive_accel(v_acc, 0.0, 1.0, ctx.trajectory.curvature_at(s))
            .max(0.0)
            .min(a_max);
        v_acc += a_acc * PREDICT_STEP_S;
    }
    x
}

/// Scan step of the braking look-ahead in the ownership prediction [m]: finer than the planner's
/// 5 m, so that the prediction does not move by metres with the phase of the grid.
pub(crate) const OWN_SCAN_STEP_M: f64 = 1.0;

/// A lead seen braking harder than this keeps its measured deceleration for a second in the
/// ownership prediction [m/s^2] (overtaking v3 G2).
pub(crate) const OWN_BRAKING_DECEL_MPS2: f64 = 2.0;

/// Overtaking v3 G2 (`docs/overtaking-v3-g2.md`, P): the mirror-braking trajectory of the
/// opponent over `steps` steps of [`PREDICT_STEP_S`] (a longer, separate scan: the 6 s horizon of
/// [`lead_trajectory_braking`] is not changed). `x[k]` is the arc length travelled at `k dt`.
/// The expected speed is `min(p_c v_mb, v_acc)` as in [`LeadMode::Mirror`]; a lead seen braking
/// above [`OWN_BRAKING_DECEL_MPS2`] keeps that measured deceleration for [`T_KEEP_BRAKING_S`]
/// (its speed is at most `v_c - decel t` then), as [`lead_trajectory_braking`] does in the
/// normal mode.
#[allow(clippy::too_many_arguments)]
pub(crate) fn mirror_trajectory_long(
    ctx: &PredictCtx<'_>,
    track: &Track,
    s0: f64,
    v_c: f64,
    pace: f64,
    k_b: f64,
    decel: f64,
    steps: usize,
) -> Vec<f64> {
    mirror_trajectory_long_terms(ctx, track, s0, v_c, pace, k_b, decel, steps, None)
}

/// Number of steps of [`MirrorTerms`] recorded for the diagnosis.
pub const MIRROR_TERM_STEPS: usize = 20;

/// Telemetry only (OK1 diagnosis): per step `k`, `[pace v_mb, v_mb, v_at(s), v_cur - a_brake dt,
/// a_brake, v_acc, v_exp, v_c]` of [`mirror_trajectory_long`].
pub type MirrorTerms = [[f64; 8]; MIRROR_TERM_STEPS];

/// [`mirror_trajectory_long`] that also records the terms of its first steps into `sink`
/// (the arithmetic is the same with or without it).
#[allow(clippy::too_many_arguments)]
pub(crate) fn mirror_trajectory_long_terms(
    ctx: &PredictCtx<'_>,
    track: &Track,
    s0: f64,
    v_c: f64,
    pace: f64,
    k_b: f64,
    decel: f64,
    steps: usize,
    mut sink: Option<&mut MirrorTerms>,
) -> Vec<f64> {
    let keep = decel > OWN_BRAKING_DECEL_MPS2;
    let mut x = vec![0.0; steps + 1];
    let mut v_acc = v_c.max(0.0);
    let mut v_cur = v_c.max(0.0);
    let mut table = MirrorTable {
        ctx,
        track,
        s0,
        k_b,
        step: OWN_SCAN_STEP_M,
        samples: Vec::new(),
    };
    for k in 0..steps {
        let t = k as f64 * PREDICT_STEP_S;
        if keep && t < T_KEEP_BRAKING_S {
            v_acc = v_acc.min((v_c.max(0.0) - decel * t).max(0.0));
        }
        let s = track.wrap_s(s0 + x[k]);
        let v_base = table.v_mb(x[k], v_cur);
        // The mirror speed is the speed the lead should have; it cannot lose more than its brakes
        // deliver in a step (without the limit it drops by 15 m/s in one step and then oscillates).
        let a_brake = crate::controller::deliverable_brake_decel(
            ctx.envelope,
            v_cur,
            ctx.trajectory.curvature_at(s),
            1.0,
            1.0,
        );
        let v_exp = (pace * v_base)
            .max(v_cur - a_brake * PREDICT_STEP_S)
            .min(v_acc)
            .max(0.0);
        if let Some(t) = sink.as_deref_mut().and_then(|m| m.get_mut(k)) {
            *t = [
                pace * v_base,
                v_base,
                ctx.profile.v_at(s),
                v_cur - a_brake * PREDICT_STEP_S,
                a_brake,
                v_acc,
                v_exp,
                v_c,
            ];
        }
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
    gap_down_to(
        ctx,
        track,
        ego_s,
        xc,
        gap,
        a_brake,
        tau,
        u,
        k_from,
        f64::NEG_INFINITY,
    )
}

/// [`min_predicted_gap`], but it may stop at the first gap below `enough`.
#[allow(clippy::too_many_arguments)]
fn gap_down_to(
    ctx: &PredictCtx<'_>,
    track: &Track,
    ego_s: f64,
    xc: &[f64; PREDICT_STEPS + 1],
    gap: f64,
    a_brake: f64,
    tau: f64,
    u: f64,
    k_from: usize,
    enough: f64,
) -> f64 {
    let mut x = 0.0_f64;
    let mut braked = u;
    let mut min_gap = if k_from == 0 { gap } else { f64::INFINITY };
    for k in 0..PREDICT_STEPS {
        let t = k as f64 * PREDICT_STEP_S;
        let v_e = if t < tau {
            u
        } else if let Some(table) = &ctx.model.brakes {
            let n = (braked / 10.0).clamp(0.0, 10.0 - 1e-9);
            let (i, f) = (n as usize, n - n.floor());
            // Weaker brakes only: in a bend the slower car could brake harder, but the limit must
            // not rise above the one without the table.
            let a = (table[i] + f * (table[i + 1] - table[i])).min(a_brake);
            braked = (braked - a * (t - tau).min(PREDICT_STEP_S)).max(0.0);
            braked.min(ctx.profile.v_at(track.wrap_s(ego_s + x)))
        } else {
            (u - a_brake * (t - tau))
                .max(0.0)
                .min(ctx.profile.v_at(track.wrap_s(ego_s + x)))
        };
        x += v_e * PREDICT_STEP_S;
        if k + 1 >= k_from {
            min_gap = min_gap.min(gap + xc[k + 1] - x);
            if min_gap < enough {
                break;
            }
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
    pair: Option<PairExpect>,
) -> f64 {
    let (xc, d_req) = expected_trajectory(ctx, track, ego_s, c, pair);
    expected_bound_xc(ctx, track, ego_s, &xc, gap, a_brake, tau, d_req)
}

/// The lead trajectory of [`expected_bound`] and the gap it keeps.
pub(crate) fn expected_trajectory(
    ctx: &PredictCtx<'_>,
    track: &Track,
    ego_s: f64,
    c: &PerceivedCar,
    pair: Option<PairExpect>,
) -> ([f64; PREDICT_STEPS + 1], f64) {
    let s_c = track.wrap_s(ego_s + c.ds);
    let (mode, d_req) = match pair {
        None => (LeadMode::Normal, D_PRED_M),
        Some(p) => (LeadMode::Mirror { k_b: p.k_b }, p.d_pair),
    };
    let xc = lead_trajectory_limited(
        ctx,
        track,
        s_c,
        c.s_dot,
        ctx.model.pace(c.id),
        mode,
        ctx.model.decel(c.id),
        ctx.model.accel_limit(c.id),
    );
    (xc, d_req)
}

/// Racecraft v2 (contract 3.5 C2): the same trajectory seen [`LIFT_AHEAD_STEPS`] later, and the
/// distance covered until then.
pub(crate) fn trajectory_later(xc: &[f64; PREDICT_STEPS + 1]) -> ([f64; PREDICT_STEPS + 1], f64) {
    let x = xc[LIFT_AHEAD_STEPS];
    let last = xc[PREDICT_STEPS] - xc[PREDICT_STEPS - 1];
    let later = std::array::from_fn(|k| {
        let n = k + LIFT_AHEAD_STEPS;
        if n <= PREDICT_STEPS {
            xc[n] - x
        } else {
            xc[PREDICT_STEPS] + last * (n - PREDICT_STEPS) as f64 - x
        }
    });
    (later, x)
}

/// Racecraft v2: the driver looks this many prediction steps ahead for a limit (0.6 s).
pub(crate) const LIFT_AHEAD_STEPS: usize = 6;

/// Racecraft v2 (contract 3.5 C2): the least constant braking, from `lag` on, that keeps the gap at
/// `min(1 m, gap)` behind a car that follows `xc` (with `worst` also behind one that keeps slowing at
/// `decel` until it stands); at most `a_max` [m/s^2].
pub(crate) fn needed_decel(
    xc: &[f64; PREDICT_STEPS + 1],
    v_c: f64,
    decel: f64,
    gap: f64,
    v: f64,
    lag: f64,
    a_max: f64,
    worst: bool,
    blocked: &dyn Fn(f64) -> bool,
) -> f64 {
    let keep = D_PRED_M.min(gap);
    let stop = if decel > 0.0 {
        v_c / decel
    } else {
        f64::INFINITY
    };
    let ok = |a: f64| {
        (1..=PREDICT_STEPS).all(|k| {
            let t = k as f64 * PREDICT_STEP_S;
            let b = (t - lag)
                .max(0.0)
                .min(if a > 0.0 { v / a } else { f64::INFINITY });
            let x = if t < lag {
                v * t
            } else {
                v * lag + v * b - 0.5 * a * b * b
            };
            let tc = t.min(stop);
            let slowing = if worst {
                v_c * tc - 0.5 * decel * tc * tc
            } else {
                f64::INFINITY
            };
            gap + xc[k].min(slowing) - x >= keep || !blocked(t)
        })
    };
    if ok(0.0) {
        return 0.0;
    }
    let (mut lo, mut hi) = (0.0, a_max);
    for _ in 0..12 {
        let mid = 0.5 * (lo + hi);
        if ok(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    hi
}

/// [`expected_bound`] against a given lead trajectory `xc` and required gap `d_req` (the same
/// bisection; also used by the telemetry with a hindsight trajectory).
#[allow(clippy::too_many_arguments)]
pub(crate) fn expected_bound_xc(
    ctx: &PredictCtx<'_>,
    track: &Track,
    ego_s: f64,
    xc: &[f64; PREDICT_STEPS + 1],
    gap: f64,
    a_brake: f64,
    tau: f64,
    d_req: f64,
) -> f64 {
    let g_req = d_req.min(gap);
    let v_cap = ctx.profile.v_at(track.wrap_s(ego_s));
    let feasible =
        |u: f64| gap_down_to(ctx, track, ego_s, xc, gap, a_brake, tau, u, 0, g_req) >= g_req;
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
    mode: LeadMode,
) -> f64 {
    let s_c = track.wrap_s(ego_s + c.ds);
    let xc = lead_trajectory_limited(
        ctx,
        track,
        s_c,
        c.s_dot,
        ctx.model.pace(c.id),
        mode,
        ctx.model.decel(c.id),
        ctx.model.accel_limit(c.id),
    );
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

#[cfg(test)]
mod lead_braking_tests {
    use super::*;

    #[test]
    fn measured_braking_uses_the_threshold_only_in_mirror_mode() {
        let track = sim_track::load_track(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/tracks/aoyama_ring.track.json"),
        )
        .expect("bundled circuit loads");
        let params = sim_vehicle::VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        ))
        .expect("bundled vehicle loads");
        let corridor =
            sim_line::Corridor::from_track(&track, 2.0, 0.5 * params.dimensions.width, 0.20);
        let trajectory = Trajectory::reference(&corridor, &track, 2.0);
        let envelope = PerformanceEnvelope::from_params(&params);
        let profile = SpeedProfile::generate(&trajectory, &track, &envelope, 2.0);
        let ctx = PredictCtx {
            model: &LeadModel::new(),
            profile: &profile,
            envelope: &envelope,
            trajectory: &trajectory,
        };
        let mirror = LeadMode::Mirror { k_b: 1.0 };
        let normal = LeadMode::Normal;
        let speed = 10.0;
        let predict =
            |mode, decel| lead_trajectory_braking(&ctx, &track, 0.0, speed, 1.0, mode, decel);
        let threshold = OWN_BRAKING_DECEL_MPS2;
        let below = threshold.next_down();
        let above = threshold.next_up();

        assert_eq!(predict(mirror, below), predict(mirror, 0.0));
        assert_eq!(predict(mirror, threshold), predict(mirror, 0.0));
        assert_eq!(
            predict(normal, 0.0),
            lead_trajectory(&ctx, &track, 0.0, speed, 1.0, normal)
        );
        for (mode, decel) in [(mirror, above), (normal, below)] {
            let capped = predict(mode, decel);
            let expected_second_step = (2.0 * speed - decel * PREDICT_STEP_S) * PREDICT_STEP_S;
            assert!((capped[2] - expected_second_step).abs() < 1e-12);
            assert!(capped[2] < predict(mode, 0.0)[2]);
        }
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
