//! Gate T: the traffic gate of the B2 hybrid blue-flag yielding contract
//! (`docs/phase-4-blue-flag-b2-hybrid.md`, "Gates / T").
//!
//! Given the full delayed [`TrafficSnapshot`], gate T asks whether any other car can
//! reach the ego's planned path during the maneuver:
//!
//! - **Prediction.** Every car keeps its snapshot s-speed (`s_dot`) and t-rate
//!   (`t_dot`). The prediction starts at the sample tick, so at ego time `x` (seconds
//!   from now) a car has moved `age + x` seconds from its sampled state. The ego keeps
//!   its constant speed `v` along `s` and follows the planned lateral path, so its
//!   station is `start_s + v x` and its `t` is the trajectory `t` plus the path offset.
//! - **Horizon.** `tau = length / v + reaction_time`, where `length` is the remaining
//!   maneuver length (including any hold probe the caller appends). `tau` only sets
//!   the end of the checked horizon: ego times `x` run over `[0, tau]`, and after the
//!   planned path ends the ego keeps its final constant offset at constant speed.
//! - **Uncertainty (contract Amendments 2026-10-24).** It is evaluated at each
//!   prediction time `t = age + x`, measured from the snapshot sample tick:
//!   `U_s(t) = 1/2 * 2.0 * t^2` longitudinally (Amendment 3: the relative longitudinal
//!   allowance, symmetric with the lateral one; the earlier unbounded relative 1 g made
//!   gate T and any close-range trigger mutually exclusive) and
//!   `U_t(t) = 1/2 * 2.0 * t^2` laterally. It is not the full-horizon `tau` at every
//!   sample. Revalidation every tick and Avoidance are the backstop for hard braking.
//! - **Conflict.** At some ego time `|ds| <= hl_ego + hl_car + 10 m + U_s` and
//!   `|dt| <= hw_ego + hw_car + 1 m + U_t`, with `hl`/`hw` the half length/width
//!   projected on the track axes by each body's yaw. Both comparisons are inclusive.
//!   All station differences use [`sim_track::Track::signed_delta_s`].
//! - **Passer exemption.** The pass corridor is `T(s) +- half` around the reference
//!   trajectory (Amendment 5, item 1). The passer is skipped at an ego time only while
//!   its predicted offset from the trajectory (at its own predicted station) is inside
//!   the corridor and the ego's offset at that same time is outside it. During an
//!   outward move the ego is inside the corridor until it
//!   leaves it, so the passer conflicts exactly when its predicted gap
//!   `gap(t) = gap0 - closing t - 1/2 * 2.0 * t^2` reaches the sum of the projected
//!   half lengths plus 10 m before the ego leaves the corridor (Amendment 3, item 3;
//!   `passer_gap_at`).
//!
//! The ego is sampled once per simulation tick of ego time (and at the exact end of
//! the maneuver), so at the worst relative speed (about 100 m/s) it moves under 2 m
//! between samples, well under the smallest conflict window.

use crate::lateral::{GeometryCtx, LateralPath};
use crate::snapshot::{SnapshotIssue, TrafficSnapshot};
use crate::SIM_DT;

/// Longitudinal (relative) acceleration allowance of the uncertainty box [m/s^2]
/// (Amendment 3, item 2: symmetric with the lateral allowance).
pub(crate) const LON_ACCEL_ALLOWANCE: f64 = 2.0;
/// Lateral acceleration allowance of the uncertainty box [m/s^2].
pub(crate) const LAT_ACCEL_ALLOWANCE: f64 = 2.0;
/// Longitudinal margin added to the sum of projected half lengths [m].
pub(crate) const LON_MARGIN_M: f64 = 10.0;
/// Lateral margin added to the sum of projected half widths [m].
pub(crate) const LAT_MARGIN_M: f64 = 1.0;
/// Slowest ego speed the gate accepts [m/s]; slower is rejected as invalid input
/// (the horizon `length / v` is not meaningful and the check fails closed).
pub(crate) const MIN_SPEED_MPS: f64 = 1.0;
/// Upper bound on ego time samples; beyond it the input is rejected.
const MAX_STEPS: f64 = 200_000.0;

/// The passer's pass corridor and its identity (contract Amendment 5, item 1).
///
/// The passer is expected on the racing line, so the corridor is built around the
/// **reference trajectory**, not around the passer's instantaneous `t`: at station `s` it
/// is `T(s) +- half` (closed), with `half` the sum of both projected half widths plus 1 m.
/// In terms of the offset `q = t - T(s)` from the trajectory it is the constant interval
/// `[-half, half]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PassCorridor {
    pub id: u32,
    /// Half width of the corridor around the reference trajectory [m].
    pub half: f64,
}

impl PassCorridor {
    /// `half = ego projected half width + passer projected half width + 1 m`.
    pub(crate) fn around(
        id: u32,
        ego_projected_half_width: f64,
        passer_projected_half_width: f64,
    ) -> Self {
        Self {
            id,
            half: ego_projected_half_width + passer_projected_half_width + LAT_MARGIN_M,
        }
    }

    /// Whether a body at trajectory offset `q` is inside the (closed) corridor.
    pub(crate) fn contains(&self, q: f64) -> bool {
        q.abs() <= self.half
    }

    /// Whether a body at trajectory offset `q` is outside the corridor. The boundary
    /// counts as outside (the open interior is the only "inside" for the ego); NaN is not
    /// outside, so a NaN offset never earns the exemption.
    pub(crate) fn clears(&self, q: f64) -> bool {
        q.abs() >= self.half
    }
}

/// Why gate T could not give an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrafficIncomplete {
    /// The snapshot is incomplete.
    Snapshot(SnapshotIssue),
    /// A non-finite or out-of-range input (speed, length, reaction time, path, ...).
    InvalidInput,
}

/// Outcome of gate T.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrafficReason {
    /// No other car can reach the ego's planned path.
    Ok,
    /// Coverage or input was insufficient: the caller must defer.
    Incomplete(TrafficIncomplete),
    /// This car (the first in time, then lowest id) conflicts.
    Conflict { car: u32 },
}

/// Gate T result with the numbers behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TrafficReport {
    pub reason: TrafficReason,
    /// Horizon `length / v + reaction_time` [s] (0 when not computed).
    pub tau: f64,
    /// Longitudinal uncertainty half extent at the last checked prediction time [m].
    pub uncertainty_s: f64,
    /// Lateral uncertainty half extent at the last checked prediction time [m].
    pub uncertainty_t: f64,
    /// Ego time samples examined.
    pub samples: usize,
    /// Cars considered.
    pub cars: usize,
    /// Ego time of the conflict [s from now].
    pub conflict_time: Option<f64>,
    /// Whether the passer exemption applies at ego time 0 (telemetry only: it never
    /// changes the verdict). `None` without a passer corridor or without the passer
    /// in the snapshot.
    pub passer_exempt_now: Option<bool>,
}

impl TrafficReport {
    fn new(reason: TrafficReason) -> Self {
        Self {
            reason,
            tau: 0.0,
            uncertainty_s: 0.0,
            uncertainty_t: 0.0,
            samples: 0,
            cars: 0,
            conflict_time: None,
            passer_exempt_now: None,
        }
    }

    /// Gate T passed.
    #[cfg(test)]
    pub(crate) fn pass(&self) -> bool {
        self.reason == TrafficReason::Ok
    }
}

/// What gate T checks.
pub(crate) struct TrafficQuery<'a> {
    pub snapshot: &'a TrafficSnapshot,
    /// The ego's planned lateral path (offset from the trajectory).
    pub path: &'a LateralPath,
    /// Ego station at the start of the checked interval (wrapped) [m].
    pub start_s: f64,
    /// Remaining maneuver length along `s` [m].
    pub length: f64,
    /// Ego speed, held constant [m/s].
    pub speed: f64,
    /// Reaction time added to the horizon [s].
    pub reaction_time: f64,
    pub passer: Option<PassCorridor>,
    /// Own margins for one car (the Engagement's latched lead during Commit and Alongside).
    pub lead: Option<LeadMargin>,
}

/// Replacement conflict margins for one car (P5-2 Amendment 1, item 3): they replace
/// [`LON_MARGIN_M`] and [`LAT_MARGIN_M`] for that car only. The per-time uncertainty
/// (`U_s`, `U_t`) is unchanged, and every other car keeps the standard margins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LeadMargin {
    pub id: u32,
    /// Longitudinal margin added to the sum of projected half lengths [m].
    pub lon_margin: f64,
    /// Lateral margin added to the sum of projected half widths [m].
    pub lat_margin: f64,
}

/// Predicted station gap of a passer behind the ego at prediction time `t` [m]
/// (Amendment 3, item 3): `gap0 - closing t - 1/2 * LON_ACCEL_ALLOWANCE * t^2`, with
/// `gap0` the gap at the snapshot sample and `closing` the passer's speed minus the
/// ego's. Gate T's longitudinal difference of a passer in its own lane equals minus this
/// value.
#[cfg(test)]
pub(crate) fn passer_gap_at(gap0: f64, closing: f64, t: f64) -> f64 {
    gap0 - closing * t - 0.5 * LON_ACCEL_ALLOWANCE * t * t
}

/// Half length and half width of a body of half dimensions `(hl, hw)` yawed by
/// `yaw` relative to the track axes, projected on those axes.
pub(crate) fn projected_half_extents(hl: f64, hw: f64, yaw: f64) -> (f64, f64) {
    let (sin, cos) = (yaw.sin().abs(), yaw.cos().abs());
    (hl * cos + hw * sin, hl * sin + hw * cos)
}

/// Whether a car whose predicted offsets from the ego are `(ds, dt)` conflicts
/// with box thresholds `(limit_s, limit_t)` already including the uncertainty.
/// Both comparisons are inclusive.
pub(crate) fn within_boxes(ds: f64, dt: f64, limit_s: f64, limit_t: f64) -> bool {
    ds.abs() <= limit_s && dt.abs() <= limit_t
}

/// Gate T over `query`.
pub(crate) fn check_traffic(ctx: &GeometryCtx<'_>, query: &TrafficQuery<'_>) -> TrafficReport {
    let invalid = TrafficReport::new(TrafficReason::Incomplete(TrafficIncomplete::InvalidInput));
    if let Some(issue) = query.snapshot.issue() {
        return TrafficReport::new(TrafficReason::Incomplete(TrafficIncomplete::Snapshot(
            issue,
        )));
    }
    let (v, length, reaction) = (query.speed, query.length, query.reaction_time);
    if !(v.is_finite()
        && v >= MIN_SPEED_MPS
        && length.is_finite()
        && length >= 0.0
        && reaction.is_finite()
        && reaction >= 0.0
        && query.start_s.is_finite()
        && query
            .passer
            .is_none_or(|p| p.half.is_finite() && p.half >= 0.0)
        && query
            .lead
            .is_none_or(|l| l.lon_margin.is_finite() && l.lon_margin >= 0.0)
        && query
            .lead
            .is_none_or(|l| l.lat_margin.is_finite() && l.lat_margin >= 0.0))
    {
        return invalid;
    }
    let maneuver_time = length / v;
    let tau = maneuver_time + reaction;
    let steps = (tau / SIM_DT).ceil();
    if !(tau.is_finite() && steps <= MAX_STEPS) {
        return invalid;
    }
    let steps = steps as usize;
    let age = query.snapshot.age_ticks().unwrap_or(0) as f64 * SIM_DT;
    let track = ctx.track;
    let (ego_hl, ego_hw) = (ctx.vehicle_length / 2.0, ctx.vehicle_width / 2.0);
    let start = track.wrap_s(query.start_s);

    let mut report = TrafficReport::new(TrafficReason::Ok);
    report.tau = tau;
    report.cars = query.snapshot.cars().len();

    for k in 0..=steps {
        let x = (k as f64 * SIM_DT).min(tau);
        // Prediction time from the snapshot sample tick, and the reachable-set boxes at it.
        let lead = age + x;
        let uncertainty_s = 0.5 * LON_ACCEL_ALLOWANCE * lead * lead;
        let uncertainty_t = 0.5 * LAT_ACCEL_ALLOWANCE * lead * lead;
        report.uncertainty_s = uncertainty_s;
        report.uncertainty_t = uncertainty_t;
        let s_ego = track.wrap_s(start + v * x);
        let q = query.path.dt(track, s_ego);
        let slope = query.path.dt1(track, s_ego);
        let h = ctx.trajectory.heading_offset_at(s_ego);
        let t_ego = ctx.trajectory.t_at(s_ego) + q;
        let yaw = (h.tan() + slope).atan();
        if !(t_ego.is_finite() && yaw.is_finite()) {
            return invalid;
        }
        let (ego_pl, ego_pw) = projected_half_extents(ego_hl, ego_hw, yaw);
        report.samples += 1;
        let exemption = |car: &crate::perception::NeighbourTruth| {
            query.passer.is_some_and(|p| {
                if p.id != car.id {
                    return false;
                }
                // The passer's offset from the reference trajectory at its own predicted
                // station, and the ego's offset from it at the ego station (path offset).
                let s_car = track.wrap_s(car.s + car.s_dot * lead);
                let q_car = car.t + car.t_dot * lead - ctx.trajectory.t_at(s_car);
                p.contains(q_car) && p.clears(q)
            })
        };
        if k == 0 {
            // Telemetry for the exemption-toggle counter, taken before any early return.
            if let Some(p) = query.passer {
                report.passer_exempt_now = query
                    .snapshot
                    .cars()
                    .iter()
                    .find(|c| c.id == p.id)
                    .map(exemption);
            }
        }
        for car in query.snapshot.cars() {
            let s_car = track.wrap_s(car.s + car.s_dot * lead);
            let t_car = car.t + car.t_dot * lead;
            let (car_pl, car_pw) =
                projected_half_extents(car.half_length, car.half_width, car.yaw_rel);
            if exemption(car) {
                continue;
            }
            let ds = track.signed_delta_s(s_ego, s_car);
            let dt = t_car - t_ego;
            let (lon_margin, lat_margin) = match query.lead {
                Some(l) if l.id == car.id => (l.lon_margin, l.lat_margin),
                _ => (LON_MARGIN_M, LAT_MARGIN_M),
            };
            let limit_s = ego_pl + car_pl + lon_margin + uncertainty_s;
            let limit_t = ego_pw + car_pw + lat_margin + uncertainty_t;
            // NaN compares false everywhere, so it would pass: fail closed instead.
            if !(ds.is_finite() && dt.is_finite() && limit_s.is_finite() && limit_t.is_finite()) {
                return invalid;
            }
            if within_boxes(ds, dt, limit_s, limit_t) {
                report.reason = TrafficReason::Conflict { car: car.id };
                report.conflict_time = Some(x);
                return report;
            }
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perception::NeighbourTruth;
    use crate::planner::OffsetPath;
    use crate::snapshot::SnapshotBuffer;
    use sim_line::{Corridor, PerformanceEnvelope, Trajectory};
    use sim_track::{load_track, Track};
    use sim_vehicle::VehicleParams;

    const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
    const STEP_M: f64 = 2.0;

    struct Fx {
        track: Track,
        corridor: Corridor,
        trajectory: Trajectory,
        envelope: PerformanceEnvelope,
        length: f64,
        width: f64,
    }

    impl Fx {
        fn new() -> Fx {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("..")
                .join("assets")
                .join("tracks")
                .join("aoyama_ring.track.json");
            let track = load_track(path).expect("bundled circuit loads");
            let params = VehicleParams::from_json_str(SPEC_JSON).expect("spec loads");
            let corridor =
                Corridor::from_track(&track, STEP_M, 0.5 * params.dimensions.width, 0.20);
            let trajectory = Trajectory::reference(&corridor, &track, STEP_M);
            let envelope = PerformanceEnvelope::from_params(&params);
            Fx {
                track,
                corridor,
                trajectory,
                envelope,
                length: params.dimensions.length,
                width: params.dimensions.width,
            }
        }

        fn ctx(&self) -> GeometryCtx<'_> {
            GeometryCtx::new(
                &self.track,
                &self.corridor,
                &self.trajectory,
                &self.envelope,
                self.length,
                self.width,
                STEP_M,
                &[],
            )
        }

        /// Constant-offset path: the ego sits at the reference line plus `hold`.
        fn hold(&self, start: f64, hold: f64) -> LateralPath {
            LateralPath::Offset(OffsetPath {
                start_s: start,
                start_offset: hold,
                target: hold,
                l_trans: 10.0,
            })
        }

        /// A hold path that puts the ego at track `t == 0.0` exactly at `s == 0`.
        fn centre_at_zero(&self) -> LateralPath {
            self.hold(0.0, -self.trajectory.t_at(0.0))
        }
    }

    fn car(id: u32, s: f64, t: f64, s_dot: f64) -> NeighbourTruth {
        NeighbourTruth {
            s,
            t,
            speed: s_dot,
            id,
            s_dot,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.4,
            half_width: 0.95,
        }
    }

    /// A complete snapshot of `others` for the ego (id 0), sampled `delay` ticks ago.
    /// Ids that the test does not use are filled with cars far off to the side.
    fn snapshot_of(others: &[NeighbourTruth], delay: usize) -> TrafficSnapshot {
        let n = others.iter().map(|c| c.id + 1).max().unwrap_or(1);
        let roster: Vec<NeighbourTruth> = (1..n)
            .map(|id| {
                others
                    .iter()
                    .find(|c| c.id == id)
                    .copied()
                    .unwrap_or_else(|| car(id, 0.0, 1000.0, 0.0))
            })
            .collect();
        let mut b = SnapshotBuffer::new(delay);
        for tick in 0..=delay as u64 {
            b.push(tick, 0, n, &roster);
        }
        let snap = b.snapshot(delay as u64);
        assert!(snap.is_complete(), "{:?}", snap.issue());
        snap
    }

    fn query<'a>(
        snapshot: &'a TrafficSnapshot,
        path: &'a LateralPath,
        start_s: f64,
        length: f64,
        speed: f64,
        reaction: f64,
    ) -> TrafficQuery<'a> {
        TrafficQuery {
            snapshot,
            path,
            start_s,
            length,
            speed,
            reaction_time: reaction,
            passer: None,
            lead: None,
        }
    }

    fn reason(fx: &Fx, q: &TrafficQuery<'_>) -> TrafficReason {
        check_traffic(&fx.ctx(), q).reason
    }

    /// Ego half extents at `s == 0` on a hold path (zero slope), as the gate computes them.
    fn ego_extents(fx: &Fx) -> (f64, f64) {
        let h = fx.trajectory.heading_offset_at(0.0);
        projected_half_extents(fx.length / 2.0, fx.width / 2.0, (h.tan() + 0.0).atan())
    }

    fn next_up(x: f64) -> f64 {
        f64::from_bits(x.to_bits() + 1)
    }

    #[test]
    fn projected_extents_follow_the_yaw() {
        let (l, w) = projected_half_extents(2.4, 0.95, 0.0);
        assert_eq!((l, w), (2.4, 0.95));
        let (l, w) = projected_half_extents(2.4, 0.95, std::f64::consts::FRAC_PI_2);
        assert!((l - 0.95).abs() < 1e-12 && (w - 2.4).abs() < 1e-12);
        let (l1, w1) = projected_half_extents(2.4, 0.95, 0.3);
        let (l2, w2) = projected_half_extents(2.4, 0.95, -0.3);
        assert_eq!((l1, w1), (l2, w2), "symmetric in the sign of the yaw");
        assert!(l1 > 2.4 * 0.3f64.cos() && w1 > 0.95 * 0.3f64.cos());
    }

    #[test]
    fn incomplete_snapshot_defers_with_its_issue() {
        let fx = Fx::new();
        let path = fx.centre_at_zero();
        let others = [car(1, 500.0, 0.0, 30.0), car(2, 900.0, 0.0, 30.0)];
        let build = |list: &[NeighbourTruth], ego: u32, n: u32| {
            let mut b = SnapshotBuffer::new(0);
            b.push(0, ego, n, list);
            b.snapshot(0)
        };
        let mut nan = others;
        nan[1].s = f64::NAN;
        let cases: [(TrafficSnapshot, SnapshotIssue); 5] = [
            (build(&others[..1], 0, 3), SnapshotIssue::Missing),
            (
                build(&[others[0], others[0]], 0, 3),
                SnapshotIssue::Duplicate,
            ),
            (build(&nan, 0, 3), SnapshotIssue::InvalidCar),
            (
                build(&[others[0], others[0], others[0]], 0, 2),
                SnapshotIssue::Overflow,
            ),
            (
                SnapshotBuffer::new(5).snapshot(0),
                SnapshotIssue::SampleMissing,
            ),
        ];
        for (snap, issue) in &cases {
            assert_eq!(snap.issue(), Some(*issue));
            let r = check_traffic(&fx.ctx(), &query(snap, &path, 0.0, 30.0, 20.0, 0.35));
            assert_eq!(
                r.reason,
                TrafficReason::Incomplete(TrafficIncomplete::Snapshot(*issue))
            );
            assert!(!r.pass());
        }
    }

    #[test]
    fn invalid_inputs_fail_closed() {
        let fx = Fx::new();
        let path = fx.centre_at_zero();
        let snap = snapshot_of(&[car(1, 400.0, 0.0, 30.0)], 0);
        let incomplete = TrafficReason::Incomplete(TrafficIncomplete::InvalidInput);
        for (start, len, v, rt) in [
            (0.0, 30.0, 0.5, 0.35),
            (0.0, 30.0, 0.0, 0.35),
            (0.0, 30.0, f64::NAN, 0.35),
            (0.0, 30.0, f64::INFINITY, 0.35),
            (0.0, -1.0, 20.0, 0.35),
            (0.0, f64::NAN, 20.0, 0.35),
            (0.0, f64::INFINITY, 20.0, 0.35),
            (0.0, 30.0, 20.0, -0.1),
            (0.0, 30.0, 20.0, f64::NAN),
            (f64::NAN, 30.0, 20.0, 0.35),
            (0.0, 1.0e9, 20.0, 0.35),
        ] {
            let q = query(&snap, &path, start, len, v, rt);
            assert_eq!(reason(&fx, &q), incomplete, "{start} {len} {v} {rt}");
        }
        let mut q = query(&snap, &path, 0.0, 30.0, 20.0, 0.35);
        q.passer = Some(PassCorridor { id: 1, half: -1.0 });
        assert_eq!(reason(&fx, &q), incomplete);
        q.passer = Some(PassCorridor {
            id: 1,
            half: f64::NAN,
        });
        assert_eq!(reason(&fx, &q), incomplete);
        // A valid input on the same snapshot is answered.
        let q = query(&snap, &path, 0.0, 30.0, 20.0, 0.35);
        assert_eq!(reason(&fx, &q), TrafficReason::Ok);
    }

    #[test]
    fn ego_is_excluded_and_a_lone_car_is_clear() {
        let fx = Fx::new();
        let path = fx.centre_at_zero();
        // The roster lists the ego (id 0) exactly where the ego is: it must not conflict.
        let mut b = SnapshotBuffer::new(0);
        let roster = [car(0, 0.0, 0.0, 20.0), car(1, 700.0, 0.0, 30.0)];
        b.push(0, 0, 2, &roster);
        let snap = b.snapshot(0);
        assert!(snap.is_complete() && snap.cars().len() == 1);
        let q = query(&snap, &path, 0.0, 30.0, 20.0, 0.35);
        assert_eq!(reason(&fx, &q), TrafficReason::Ok);
        // The same position under another id is a conflict.
        let snap = snapshot_of(&[car(5, 0.0, 0.0, 20.0)], 0);
        let q = query(&snap, &path, 0.0, 30.0, 20.0, 0.35);
        assert_eq!(reason(&fx, &q), TrafficReason::Conflict { car: 5 });
        // Nobody else: complete and clear, with no cars examined.
        let snap = snapshot_of(&[], 0);
        let r = check_traffic(&fx.ctx(), &query(&snap, &path, 0.0, 30.0, 20.0, 0.35));
        assert!(r.pass() && r.cars == 0 && r.samples > 1);
    }

    /// With `length = 0` and `reaction_time = 0` there is one sample at ego time 0
    /// and no uncertainty, so the thresholds are exactly the projected half-extent
    /// sums plus the margins. The comparisons are inclusive.
    #[test]
    fn thresholds_are_inclusive_and_exact() {
        let fx = Fx::new();
        let path = fx.centre_at_zero();
        let (ego_l, ego_w) = ego_extents(&fx);
        let (car_l, car_w) = projected_half_extents(2.4, 0.95, 0.0);
        let limit_s = ego_l + car_l + LON_MARGIN_M + 0.0;
        let limit_t = ego_w + car_w + LAT_MARGIN_M + 0.0;
        let check = |c: NeighbourTruth| {
            let snap = snapshot_of(&[c], 0);
            let r = check_traffic(&fx.ctx(), &query(&snap, &path, 0.0, 0.0, 20.0, 0.0));
            assert_eq!((r.samples, r.uncertainty_s, r.uncertainty_t), (1, 0.0, 0.0));
            r.reason
        };
        let hit = TrafficReason::Conflict { car: 1 };
        // Longitudinal, ahead: exactly on the threshold conflicts, one ulp beyond does not.
        assert_eq!(check(car(1, limit_s, 0.0, 0.0)), hit);
        assert_eq!(check(car(1, next_up(limit_s), 0.0, 0.0)), TrafficReason::Ok);
        assert_eq!(check(car(1, limit_s - 1e-9, 0.0, 0.0)), hit);
        // Longitudinal, behind (wrapped through the seam): a small margin each way.
        let l = fx.track.length();
        assert_eq!(check(car(1, l - limit_s + 1e-6, 0.0, 0.0)), hit);
        assert_eq!(
            check(car(1, l - limit_s - 1e-6, 0.0, 0.0)),
            TrafficReason::Ok
        );
        // Lateral: exactly on the threshold on either side conflicts, an ulp beyond does not.
        assert_eq!(check(car(1, 0.0, limit_t, 0.0)), hit);
        assert_eq!(check(car(1, 0.0, -limit_t, 0.0)), hit);
        assert_eq!(check(car(1, 0.0, next_up(limit_t), 0.0)), TrafficReason::Ok);
        assert_eq!(
            check(car(1, 0.0, -next_up(limit_t), 0.0)),
            TrafficReason::Ok
        );
        // Both boxes are needed: far in either axis alone is clear.
        assert_eq!(
            check(car(1, limit_s, next_up(limit_t), 0.0)),
            TrafficReason::Ok
        );
        assert_eq!(
            check(car(1, next_up(limit_s), limit_t, 0.0)),
            TrafficReason::Ok
        );
        assert_eq!(check(car(1, limit_s, limit_t, 0.0)), hit);
        // A yawed car projects wider: the threshold grows with its yaw.
        let mut yawed = car(1, 0.0, 0.0, 0.0);
        yawed.yaw_rel = 0.5;
        let (_, yawed_w) = projected_half_extents(2.4, 0.95, 0.5);
        let wide = ego_w + yawed_w + LAT_MARGIN_M + 0.0;
        assert!(wide > limit_t + 0.1);
        yawed.t = wide;
        assert_eq!(check(yawed), hit);
        yawed.t = next_up(wide);
        assert_eq!(check(yawed), TrafficReason::Ok);
    }

    /// P5-2 Amendment 1, item 3: the lead margins replace the standard ones for that car only.
    /// With one sample and no uncertainty the thresholds are the projected half-extent sums plus
    /// the margin in use; the comparisons stay inclusive.
    #[test]
    fn the_lead_margins_replace_the_standard_ones_for_the_lead_only() {
        let fx = Fx::new();
        let path = fx.centre_at_zero();
        let (ego_l, ego_w) = ego_extents(&fx);
        let (car_l, car_w) = projected_half_extents(2.4, 0.95, 0.0);
        let s_min = 0.75;
        let lead = LeadMargin {
            id: 1,
            lon_margin: 0.0,
            lat_margin: s_min,
        };
        let limit_s = ego_l + car_l;
        let limit_t = ego_w + car_w + s_min;
        let check = |cars: &[NeighbourTruth], lead: Option<LeadMargin>| {
            let snap = snapshot_of(cars, 0);
            let mut q = query(&snap, &path, 0.0, 0.0, 20.0, 0.0);
            q.lead = lead;
            check_traffic(&fx.ctx(), &q).reason
        };
        let hit = TrafficReason::Conflict { car: 1 };
        // Longitudinal: no +10 m. Exactly on the sum of the half lengths conflicts, an ulp
        // beyond does not; the standard margin would still conflict at 5 m beyond.
        assert_eq!(check(&[car(1, limit_s, 0.0, 0.0)], Some(lead)), hit);
        assert_eq!(
            check(&[car(1, next_up(limit_s), 0.0, 0.0)], Some(lead)),
            TrafficReason::Ok
        );
        assert_eq!(check(&[car(1, limit_s + 5.0, 0.0, 0.0)], None), hit);
        assert_eq!(
            check(&[car(1, limit_s + 5.0, 0.0, 0.0)], Some(lead)),
            TrafficReason::Ok
        );
        // Lateral: sum of the half widths plus s_min (the standard 1 m is replaced).
        assert_eq!(check(&[car(1, 0.0, limit_t, 0.0)], Some(lead)), hit);
        assert_eq!(check(&[car(1, 0.0, -limit_t, 0.0)], Some(lead)), hit);
        assert_eq!(
            check(&[car(1, 0.0, next_up(limit_t), 0.0)], Some(lead)),
            TrafficReason::Ok
        );
        // 0.1 m beyond s_min but inside the standard 1 m: only the standard gate conflicts.
        assert_eq!(check(&[car(1, 0.0, limit_t + 0.1, 0.0)], None), hit);
        assert_eq!(
            check(&[car(1, 0.0, limit_t + 0.1, 0.0)], Some(lead)),
            TrafficReason::Ok
        );
        // Another car with the same state keeps the standard margins even when a lead is set.
        let other = |id: u32, s: f64| {
            let mut c = car(id, s, 0.0, 0.0);
            c.id = id;
            c
        };
        let lead2 = LeadMargin { id: 2, ..lead };
        assert_eq!(
            check(
                &[other(1, limit_s + 5.0), car(2, 900.0, 0.0, 0.0)],
                Some(lead2)
            ),
            hit
        );
        // With both cars present, the lead is judged tight and the other one standard.
        let both = [other(1, limit_s + 5.0), other(2, limit_s + 5.0)];
        assert_eq!(check(&both, Some(lead)), TrafficReason::Conflict { car: 2 });
        // The per-time reach is unchanged: the uncertainty still grows as t^2 for the lead.
        let snap = snapshot_of(&[car(1, limit_s + 3.0, 0.0, 20.0)], 0);
        let q = TrafficQuery {
            lead: Some(lead),
            ..query(&snap, &path, 0.0, 40.0, 20.0, 0.35)
        };
        let r = check_traffic(&fx.ctx(), &q);
        assert_eq!(
            r.reason, hit,
            "3 m beyond the sum is reached once U_s(t) >= 3 m"
        );
        let t_hit = r.conflict_time.expect("time");
        assert!(
            (0.5 * LON_ACCEL_ALLOWANCE * t_hit * t_hit - 3.0).abs() < 0.1,
            "{t_hit}"
        );
    }

    #[test]
    fn invalid_lead_margins_fail_closed() {
        let fx = Fx::new();
        let path = fx.centre_at_zero();
        let snap = snapshot_of(&[car(1, 400.0, 0.0, 30.0)], 0);
        let incomplete = TrafficReason::Incomplete(TrafficIncomplete::InvalidInput);
        for (lon, lat) in [
            (-0.1, 0.5),
            (0.0, -0.5),
            (f64::NAN, 0.5),
            (0.0, f64::NAN),
            (f64::INFINITY, 0.5),
        ] {
            let mut q = query(&snap, &path, 0.0, 30.0, 20.0, 0.35);
            q.lead = Some(LeadMargin {
                id: 1,
                lon_margin: lon,
                lat_margin: lat,
            });
            assert_eq!(reason(&fx, &q), incomplete, "{lon} {lat}");
        }
        let mut q = query(&snap, &path, 0.0, 30.0, 20.0, 0.35);
        q.lead = Some(LeadMargin {
            id: 1,
            lon_margin: 0.0,
            lat_margin: 0.5,
        });
        assert_eq!(reason(&fx, &q), TrafficReason::Ok);
    }

    /// Contract Amendments 2026-10-24: the uncertainty box is evaluated at each
    /// prediction time `t = age + x` from the snapshot sample tick, not at the
    /// full horizon `tau` for every sample, and the longitudinal allowance is the
    /// relative 2.0 m/s^2 of Amendment 3 (`U_s(t) = t^2`). A car that moves with the
    /// ego keeps a fixed offset, so it conflicts exactly when `U(t)` has grown past
    /// the gap.
    #[test]
    fn uncertainty_grows_with_the_prediction_time() {
        let fx = Fx::new();
        let v = 20.0;
        let (length, reaction) = (60.0, 0.35);
        let tau = length / v + reaction;
        let path = fx.hold(100.0, 0.0);
        let t0 = fx.trajectory.t_at(100.0);
        // Half lengths plus the margin; the projected extents differ from these by
        // well under the slack used below (the yaw is tiny here).
        let base_s = fx.length / 2.0 + 2.4 + LON_MARGIN_M;
        let tol = SIM_DT + 0.02;
        assert_eq!(LON_ACCEL_ALLOWANCE, 2.0);
        for (extra, age_ticks) in [(1.5_f64, 0usize), (6.0, 0), (4.0, 6)] {
            let snap = snapshot_of(&[car(1, 100.0 + base_s + extra, t0, v)], age_ticks);
            let age = age_ticks as f64 * SIM_DT;
            let r = check_traffic(&fx.ctx(), &query(&snap, &path, 100.0, length, v, reaction));
            assert!((r.tau - tau).abs() < 1e-12);
            // First prediction time t with 0.5*2.0*t^2 >= extra, as ego time x = t - age.
            // The car moves with the ego, but its sample is `age` older: the gap grew by v*age.
            let gap = extra + v * age;
            let x_expected = ((2.0 * gap / LON_ACCEL_ALLOWANCE).sqrt() - age).max(0.0);
            assert_eq!(
                r.reason,
                TrafficReason::Conflict { car: 1 },
                "{extra} {r:?}"
            );
            let x = r.conflict_time.unwrap();
            assert!(
                (x - x_expected).abs() <= tol,
                "x {x} vs {x_expected} ({extra})"
            );
            // Never the full-horizon reading: the box at the conflict is the small one.
            let lead = age + x;
            assert!((r.uncertainty_s - 0.5 * LON_ACCEL_ALLOWANCE * lead * lead).abs() < 1e-9);
            assert!(r.uncertainty_s < 0.5 * LON_ACCEL_ALLOWANCE * tau * tau);
        }
        // Beyond the largest box of the horizon (t = age + tau) there is no conflict.
        let us_end = 0.5 * LON_ACCEL_ALLOWANCE * tau * tau;
        let snap = snapshot_of(&[car(1, 100.0 + base_s + us_end + 1.0, t0, v)], 0);
        let r = check_traffic(&fx.ctx(), &query(&snap, &path, 100.0, length, v, reaction));
        assert!(r.pass(), "{r:?}");
        assert!(
            (r.uncertainty_s - us_end).abs() < 1e-9,
            "last sample is tau"
        );
        // A car inside the full-horizon box (about 11 m) but outside the box of the
        // early samples is found only later in time.
        let snap = snapshot_of(&[car(1, 100.0 + base_s + 8.0, t0, v)], 0);
        let r = check_traffic(&fx.ctx(), &query(&snap, &path, 100.0, length, v, reaction));
        assert!(r.conflict_time.unwrap() > 1.5, "{r:?}");

        // Laterally: U_t(t) = t^2 (2.0 m/s^2 allowance), a short stretch keeps the
        // reference line flat. A car beside the ego conflicts when t^2 >= extra.
        let (length, reaction) = (5.0, 3.0);
        let tau = length / v + reaction;
        let base_t = fx.width / 2.0 + 0.95 + LAT_MARGIN_M;
        for extra in [1.0_f64, 4.0] {
            let snap = snapshot_of(&[car(1, 100.0, t0 + base_t + extra, v)], 0);
            let r = check_traffic(&fx.ctx(), &query(&snap, &path, 100.0, length, v, reaction));
            assert_eq!(
                r.reason,
                TrafficReason::Conflict { car: 1 },
                "{extra} {r:?}"
            );
            let x = r.conflict_time.unwrap();
            assert!(
                (x - extra.sqrt()).abs() <= tol,
                "x {x} vs {} ({extra})",
                extra.sqrt()
            );
        }
        let snap = snapshot_of(&[car(1, 100.0, t0 + base_t + tau * tau + 1.0, v)], 0);
        let r = check_traffic(&fx.ctx(), &query(&snap, &path, 100.0, length, v, reaction));
        assert!(r.pass(), "{r:?}");
        assert!((r.uncertainty_t - tau * tau).abs() < 1e-9);
    }

    /// Amendment 3, item 2: the relative longitudinal allowance is the lateral one,
    /// `1/2 * 2.0 * t^2`, so a car at the same distance beyond the thresholds in either
    /// axis conflicts at the same prediction time.
    #[test]
    fn the_longitudinal_and_lateral_allowances_are_the_same_function_of_time() {
        let fx = Fx::new();
        let v = 20.0;
        let (length, reaction) = (60.0, 0.35);
        let path = fx.hold(100.0, 0.0);
        let t0 = fx.trajectory.t_at(100.0);
        let base_s = fx.length / 2.0 + 2.4 + LON_MARGIN_M;
        let base_t = fx.width / 2.0 + 0.95 + LAT_MARGIN_M;
        let tol = SIM_DT + 0.02;
        for extra in [0.25_f64, 1.0, 4.0, 9.0] {
            let along = snapshot_of(&[car(1, 100.0 + base_s + extra, t0, v)], 0);
            let r_s = check_traffic(&fx.ctx(), &query(&along, &path, 100.0, length, v, reaction));
            let beside = snapshot_of(&[car(1, 100.0, t0 + base_t + extra, v)], 0);
            let r_t = check_traffic(
                &fx.ctx(),
                &query(&beside, &path, 100.0, length, v, reaction),
            );
            let (x_s, x_t) = (r_s.conflict_time.unwrap(), r_t.conflict_time.unwrap());
            assert!((x_s - extra.sqrt()).abs() <= tol, "{extra}: {x_s}");
            assert!((x_t - extra.sqrt()).abs() <= tol, "{extra}: {x_t}");
            assert!((x_s - x_t).abs() <= tol);
        }
        // The old unbounded relative 1 g would have found a car 6 m beyond the box at
        // 1.1 s; the 2.0 m/s^2 allowance reaches it only at sqrt(6) = 2.45 s.
        let along = snapshot_of(&[car(1, 100.0 + base_s + 6.0, t0, v)], 0);
        let r = check_traffic(&fx.ctx(), &query(&along, &path, 100.0, length, v, reaction));
        assert!(r.conflict_time.unwrap() > 2.0, "{r:?}");
    }

    /// Amendment 3, item 3: during an outward move the ego is inside the passer's pass
    /// corridor until it leaves it, and the passer is a conflict exactly when
    /// `gap(t) = gap0 - closing t - 1/2 * 2.0 * t^2` reaches the sum of the projected
    /// half lengths plus 10 m before that moment. Afterwards the passer is exempt.
    #[test]
    fn the_passer_conflicts_during_the_outward_move_by_the_gap_formula() {
        let fx = Fx::new();
        let v = 40.0;
        let start = 400.0; // the long straight: the reference line is flat
        let t0 = fx.trajectory.t_at(start);
        let (q, l_trans) = (6.0, 80.0);
        let path = LateralPath::Offset(OffsetPath {
            start_s: start,
            start_offset: 0.0,
            target: q,
            l_trans,
        });
        let corridor = PassCorridor::around(7, fx.width / 2.0, 0.95);
        // The ego time at which the outward path leaves the corridor (on the gate's grid).
        let exit = (0..)
            .map(|k| k as f64 * SIM_DT)
            .find(|x| {
                let s = fx.track.wrap_s(start + v * x);
                corridor.clears(path.dt(&fx.track, s))
            })
            .unwrap();
        assert!(exit > 0.5 && exit < 2.5, "exit {exit}");
        let limit = fx.length / 2.0 + 2.4 + LON_MARGIN_M;
        let run = |gap0: f64, closing: f64| {
            let passer = car(7, start - gap0, t0, v + closing);
            let snap = snapshot_of(&[passer], 0);
            let mut q = query(&snap, &path, start, l_trans + 5.0, v, 0.35);
            q.passer = Some(corridor);
            check_traffic(&fx.ctx(), &q)
        };
        for closing in [3.0_f64, 1.0, 0.0, -0.5] {
            // gap(t) is concave: its least value before `exit` is at t = 0 or t = exit.
            let boundary = limit + (closing * exit + exit * exit).max(0.0);
            assert!(
                (passer_gap_at(boundary, closing, exit) - limit).abs() < 1e-9
                    || passer_gap_at(boundary, closing, 0.0) == limit
            );
            // Above the boundary the passer never reaches the margin before the exit.
            let clear = run(boundary + 1.5, closing);
            assert_eq!(clear.reason, TrafficReason::Ok, "{closing}: {clear:?}");
            assert_eq!(clear.passer_exempt_now, Some(false));
            // Below it the margin is reached before the exit.
            let hit = run(boundary - 1.5, closing);
            assert_eq!(
                hit.reason,
                TrafficReason::Conflict { car: 7 },
                "{closing}: {hit:?}"
            );
            let x = hit.conflict_time.unwrap();
            assert!(x <= exit + SIM_DT, "conflict at {x} after the exit {exit}");
            assert!(
                passer_gap_at(boundary - 1.5, closing, x) <= limit + 0.5,
                "{closing}"
            );
        }
        // The formula itself.
        assert_eq!(passer_gap_at(50.0, 3.0, 0.0), 50.0);
        assert!((passer_gap_at(50.0, 3.0, 2.0) - (50.0 - 6.0 - 4.0)).abs() < 1e-12);
        assert!((passer_gap_at(50.0, -0.5, 2.0) - (50.0 + 1.0 - 4.0)).abs() < 1e-12);
        // A passer that would be inside the margin only after the exit is exempt: the same
        // car with the ego path already outside the corridor never conflicts.
        let outside = LateralPath::Offset(OffsetPath {
            start_s: start,
            start_offset: q,
            target: q,
            l_trans: 10.0,
        });
        let passer = car(7, start - 12.0, t0, v + 3.0);
        let snap = snapshot_of(&[passer], 0);
        let mut qry = query(&snap, &outside, start, 60.0, v, 0.35);
        qry.passer = Some(corridor);
        assert_eq!(check_traffic(&fx.ctx(), &qry).reason, TrafficReason::Ok);
        qry.passer = None;
        assert_eq!(
            check_traffic(&fx.ctx(), &qry).reason,
            TrafficReason::Conflict { car: 7 }
        );
    }

    #[test]
    fn data_age_shifts_the_prediction() {
        let fx = Fx::new();
        let path = fx.centre_at_zero();
        let (ego_l, _) = ego_extents(&fx);
        let limit_s = ego_l + 2.4 + LON_MARGIN_M;
        // The sample sits 2 m beyond the box and moves toward the ego at 30 m/s.
        let sample = limit_s + 2.0;
        let mk = |delay: usize| {
            let snap = snapshot_of(&[car(1, sample, 0.0, -30.0)], delay);
            assert_eq!(snap.age_ticks(), Some(delay as u64));
            check_traffic(&fx.ctx(), &query(&snap, &path, 0.0, 0.0, 20.0, 0.0)).reason
        };
        // Age 0: not yet in the box. Age 6 ticks (0.1 s): moved 3 m, inside.
        assert_eq!(mk(0), TrafficReason::Ok);
        assert_eq!(mk(6), TrafficReason::Conflict { car: 1 });
        assert_eq!(mk(1), TrafficReason::Ok, "1 tick moves 0.5 m only");
        assert_eq!(mk(5), TrafficReason::Conflict { car: 1 }, "2.5 m moved");
    }

    #[test]
    fn station_math_wraps_over_the_seam() {
        let fx = Fx::new();
        let l = fx.track.length();
        let start = l - 8.0;
        let path = fx.hold(start, 0.0);
        let t0 = fx.trajectory.t_at(start);
        let v = 30.0;
        // The ego runs through the start/finish seam during the check.
        let at = |s: f64, s_dot: f64| {
            let snap = snapshot_of(&[car(1, fx.track.wrap_s(s), t0, s_dot)], 0);
            reason(&fx, &query(&snap, &path, start, 30.0, v, 0.0))
        };
        // 12 m ahead of the ego, past the seam (raw numbers are a lap apart).
        assert_eq!(at(start + 12.0, v), TrafficReason::Conflict { car: 1 });
        // 12 m behind the ego (before the seam) conflicts the same way.
        assert_eq!(at(start - 12.0, v), TrafficReason::Conflict { car: 1 });
        // Far ahead (past the seam) and far behind are clear.
        assert_eq!(at(start + 60.0, v), TrafficReason::Ok);
        assert_eq!(at(start - 60.0, v), TrafficReason::Ok);
        // A static car just past the seam is reached by the ego mid-maneuver.
        assert_eq!(at(start + 24.0, 0.0), TrafficReason::Conflict { car: 1 });
        // A car moving with the ego that is far behind stays clear across the seam.
        assert_eq!(at(start - 40.0, v), TrafficReason::Ok);
    }

    #[test]
    fn first_conflict_in_time_then_lowest_id() {
        let fx = Fx::new();
        let v = 20.0;
        let path = fx.hold(200.0, 0.0);
        let t0 = fx.trajectory.t_at(200.0);
        // Car 1 is far ahead and static: reached only late in the maneuver.
        // Car 9 travels with the ego, inside the box from the start.
        let snap = snapshot_of(
            &[car(1, 200.0 + 80.0, t0, 0.0), car(9, 200.0 + 12.0, t0, v)],
            0,
        );
        let r = check_traffic(&fx.ctx(), &query(&snap, &path, 200.0, 60.0, v, 0.0));
        assert_eq!(r.reason, TrafficReason::Conflict { car: 9 });
        assert_eq!(r.conflict_time, Some(0.0));
        // Without car 9, car 1 is found later in time.
        let snap = snapshot_of(&[car(1, 200.0 + 80.0, t0, 0.0)], 0);
        let r = check_traffic(&fx.ctx(), &query(&snap, &path, 200.0, 60.0, v, 0.0));
        assert_eq!(r.reason, TrafficReason::Conflict { car: 1 });
        assert!(r.conflict_time.unwrap() > 1.0);
        // At the same time the lowest id is reported.
        let snap = snapshot_of(
            &[car(6, 200.0 + 12.0, t0, v), car(3, 200.0 + 13.0, t0, v)],
            0,
        );
        let r = check_traffic(&fx.ctx(), &query(&snap, &path, 200.0, 60.0, v, 0.0));
        assert_eq!(r.reason, TrafficReason::Conflict { car: 3 });
    }

    #[test]
    fn passer_is_exempt_only_inside_its_corridor_while_the_ego_is_outside() {
        let fx = Fx::new();
        let v = 20.0;
        let start = 300.0;
        let t0 = fx.trajectory.t_at(start);
        let reaction = 3.0; // a wide lateral box: the passer conflicts without the exemption
        let (ego_pw, car_pw) = (fx.width / 2.0, 0.95);
        // The passer runs 8 m behind the ego, in the ego's original lane.
        let passer = car(7, start - 8.0, t0, v);
        let other = car(8, start - 8.0, t0, v);
        let corridor = PassCorridor::around(7, ego_pw, car_pw);
        let run = |offset: f64, cars: &[NeighbourTruth], corridor: Option<PassCorridor>| {
            let path = fx.hold(start, offset);
            let snap = snapshot_of(cars, 0);
            let mut q = query(&snap, &path, start, 5.0, v, reaction);
            q.passer = corridor;
            check_traffic(&fx.ctx(), &q).reason
        };
        // Offset 4 m: the ego is outside the corridor (its half span is under 3.5 m).
        assert!(corridor.half < 4.0 - 0.5);
        assert_eq!(
            run(4.0, &[passer], None),
            TrafficReason::Conflict { car: 7 }
        );
        assert_eq!(run(4.0, &[passer], Some(corridor)), TrafficReason::Ok);
        assert_eq!(run(-4.0, &[passer], Some(corridor)), TrafficReason::Ok);
        // The ego inside the corridor: no exemption.
        assert_eq!(
            run(1.0, &[passer], Some(corridor)),
            TrafficReason::Conflict { car: 7 }
        );
        assert_eq!(
            run(0.0, &[passer], Some(corridor)),
            TrafficReason::Conflict { car: 7 }
        );
        // The passer outside its own corridor (12 m off the reference line): no exemption.
        let off_line = car(7, start - 8.0, t0 + 12.0, v);
        assert_eq!(
            run(4.0, &[off_line], Some(corridor)),
            TrafficReason::Conflict { car: 7 }
        );
        // The exemption belongs to the passer's id only.
        assert_eq!(
            run(4.0, &[other], Some(corridor)),
            TrafficReason::Conflict { car: 8 }
        );
        assert_eq!(
            run(4.0, &[passer, other], Some(corridor)),
            TrafficReason::Conflict { car: 8 }
        );
    }

    /// The corridor is a closed interval for the passer, and the ego counts as
    /// outside on its boundary. The corridor is `T(s) +- half`: the offsets are measured
    /// from the reference trajectory.
    #[test]
    fn passer_exemption_boundaries() {
        let fx = Fx::new();
        let t0 = fx.trajectory.t_at(0.0);
        let reaction = 0.0; // one sample at ego time 0, no uncertainty
                            // `ego_q`: the ego's offset from the trajectory (a hold path); the passer's own
                            // offset is what the gate computes from its `t`.
        let run = |half: f64, ego_q: f64, p: NeighbourTruth| {
            let path = fx.hold(0.0, ego_q);
            assert_eq!(path.dt(&fx.track, 0.0), ego_q, "the hold offset is exact");
            let snap = snapshot_of(&[p], 0);
            let mut q = query(&snap, &path, 0.0, 0.0, 20.0, reaction);
            q.passer = Some(PassCorridor { id: 7, half });
            check_traffic(&fx.ctx(), &q).reason
        };
        let passer = car(7, 0.0, t0 + 1.0, 0.0);
        // Ego offset 3.0 sits on `half`: outside, so the passer inside is exempt.
        assert_eq!(run(3.0, 3.0, passer), TrafficReason::Ok);
        // A hair inside the corridor: the ego is within it, no exemption.
        assert_eq!(
            run(next_up(3.0), 3.0, passer),
            TrafficReason::Conflict { car: 7 }
        );
        // The same on the low side.
        let low = car(7, 0.0, t0 - 1.0, 0.0);
        assert_eq!(run(3.0, -3.0, low), TrafficReason::Ok);
        assert_eq!(
            run(next_up(3.0), -3.0, low),
            TrafficReason::Conflict { car: 7 }
        );
        // The passer on the corridor edge is inside (closed); a hair outside is not.
        let edge = car(7, 0.0, t0 + 4.9, 0.0);
        let qe = edge.t - t0;
        assert_eq!(run(qe, 5.0, edge), TrafficReason::Ok);
        assert_eq!(
            run(f64::from_bits(qe.to_bits() - 1), 5.0, edge),
            TrafficReason::Conflict { car: 7 }
        );
        // The corridor follows the reference line: the same offsets give the same
        // verdicts at another station, where the line runs elsewhere.
        let s2 = 1500.0;
        let t2 = fx.trajectory.t_at(s2);
        assert!((t2 - t0).abs() > 1.0, "the reference line differs here");
        let path = fx.hold(s2, 3.0);
        let p2 = car(7, s2, t2 + 1.0, 0.0);
        let snap = snapshot_of(&[p2], 0);
        let mut q = query(&snap, &path, s2, 0.0, 20.0, reaction);
        q.passer = Some(PassCorridor { id: 7, half: 3.0 });
        assert_eq!(reason(&fx, &q), TrafficReason::Ok);
        q.passer = Some(PassCorridor {
            id: 7,
            half: next_up(3.0),
        });
        assert_eq!(reason(&fx, &q), TrafficReason::Conflict { car: 7 });
    }

    /// The exemption telemetry (Amendment 2, item 4) reports the exemption state at ego
    /// time 0 without changing any verdict, also when another car ends the check first.
    #[test]
    fn exemption_telemetry_reports_the_state_at_ego_time_zero() {
        let fx = Fx::new();
        let t0 = fx.trajectory.t_at(0.0);
        let path = fx.hold(0.0, 3.0); // the ego stands 3 m from the line
        let passer = car(7, 0.0, t0 + 1.0, 0.0);
        let snap = snapshot_of(&[passer], 0);
        let report = |snap: &TrafficSnapshot, corridor: Option<PassCorridor>| {
            let mut q = query(snap, &path, 0.0, 0.0, 20.0, 0.0);
            q.passer = corridor;
            check_traffic(&fx.ctx(), &q)
        };
        let c = |half: f64| Some(PassCorridor { id: 7, half });
        // No corridor: nothing to report.
        assert_eq!(report(&snap, None).passer_exempt_now, None);
        // Ego offset 3.0 on `half` is outside the corridor: exempt.
        let r = report(&snap, c(3.0));
        assert_eq!(
            (r.reason, r.passer_exempt_now),
            (TrafficReason::Ok, Some(true))
        );
        // A hair inside: no exemption, and the verdict is the conflict.
        let r = report(&snap, c(next_up(3.0)));
        assert_eq!(
            (r.reason, r.passer_exempt_now),
            (TrafficReason::Conflict { car: 7 }, Some(false))
        );
        // A corridor for a car that is not in the snapshot.
        let mut q = query(&snap, &path, 0.0, 0.0, 20.0, 0.0);
        q.passer = Some(PassCorridor { id: 99, half: 3.0 });
        assert_eq!(check_traffic(&fx.ctx(), &q).passer_exempt_now, None);
        // Another car (lower id) ends the check first: the passer state is still known.
        let blocker = car(1, 0.0, t0 + 3.0, 0.0);
        let snap2 = snapshot_of(&[blocker, passer], 0);
        let r = report(&snap2, c(3.0));
        assert_eq!(
            (r.reason, r.passer_exempt_now),
            (TrafficReason::Conflict { car: 1 }, Some(true))
        );
    }

    #[test]
    fn pass_corridor_is_the_reference_line_plus_minus_widths_and_margin() {
        let c = PassCorridor::around(4, 0.9, 1.0);
        assert_eq!(c.id, 4);
        assert_eq!(c.half, 0.9 + 1.0 + 1.0);
        // Closed for a passer, open for the ego: the boundary counts as outside.
        assert!(c.contains(c.half) && c.contains(-c.half) && c.contains(0.0));
        assert!(!c.contains(next_up(c.half)));
        assert!(c.clears(c.half) && c.clears(-c.half) && c.clears(next_up(c.half)));
        assert!(!c.clears(0.0) && !c.clears(f64::from_bits(c.half.to_bits() - 1)));
        // NaN is neither inside for a passer nor outside for the ego.
        assert!(!c.contains(f64::NAN) && !c.clears(f64::NAN));
    }
}
