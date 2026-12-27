//! Preregistered high-speed lateral stability specification
//! (`docs/controller-throttle-law.md`, Amendment 1, item 1).
//!
//! The specification is fixed here BEFORE any change of the lateral inner-loop gains. It
//! must not be edited to fit a gain schedule; only the controller is designed against it.
//!
//! # Setup
//!
//! - Track: Aoyama Ring, longest straight, track `s` 240..982 m. The car starts already
//!   moving at the case speed.
//! - Speeds `v` in {40, 50, 60, 70} m/s, held constant for the whole case.
//! - Cases per speed: a `+2.0 m` offset target step, a `-2.0 m` offset target step, and a
//!   `+0.05 rad` initial heading (yaw) disturbance. (`+t` is left.)
//! - The car is the production `Driver` (Perception -> Decision -> Planner -> Controller,
//!   unchanged, default `DriverModel::balanced()` with `consistency = 1` (no steering noise)
//!   and `error_rate = 0`) driving the production `Vehicle` on the production `TrackGround`.
//!   The offset step is the production scenario offset (`DriverObservation::target_offset_m`,
//!   as `World::set_lateral_offset_target` feeds it), so the Planner builds the production
//!   `OffsetPath` with its production transition length. No path or steering is injected.
//!
//! # Geometry adaptation (recorded deviation from the literal text)
//!
//! On this straight the reference trajectory lies at `t = -6.5 m` (the right half; the track
//! limits are +-9 m), so a literal `-2.0 m` step from the reference puts the wheels on the
//! limit line for any controller. The offset cases therefore run about a baseline scenario
//! offset of `+3.0 m` (`t_ref + 3 = -3.5 m`): the car starts on that baseline (the
//! production Planner holds it as a complete OffsetPath), and after the baseline path is
//! complete the target steps by `+2.0 m` (to `+5.0`) or `-2.0 m` (to `+1.0`). Both targets
//! are well inside the track. The heading case starts at `s = 330 m` (where the reference
//! has levelled out) with no offset; the offset cases start at `s = 300 m` (the reference sweeps from t=-2.3 at
//! s=245 to -6.2 at s=300, a start-up transient that is not part of any manoeuvre).
//!
//! # Excited variant of the offset cases (added before any gain change)
//!
//! The clean cases above start where the reference has levelled out. They pass on the
//! pre-schedule tree at 40..60 m/s and fail only marginally at 70 m/s, although the observed
//! defect (B2 fixture 3: yaw-rate peaks growing x1.5 per half-cycle into a spin above
//! ~51 m/s) starts from a large yaw-rate excursion (0.5 rad/s), which the clean cases never
//! produce. The offset cases are therefore also run in an "excited" variant that starts at
//! `s = 245 m`: the production reference trajectory itself sweeps 4 m laterally over the next
//! 55 m there, so the car begins every excited case recovering from a 0.3..0.6 rad/s yaw-rate
//! excursion with no injected disturbance, and then performs the same step. The criteria
//! and the references `t0`, event, and windows are unchanged, so a controller that is only
//! stable for small excitations fails the excited variant.
//!
//! # Settling-interruption cases (added before any controller change, Amendment 2)
//!
//! The gains-only search passed 19/20 cases and still failed B2 fixture 3, which spins at
//! ~51 m/s after an Avoidance-owned R5B settling interrupts the blue-flag Outward
//! `OffsetPath`. One case per v in {50, 60} reproduces that excitation with the production
//! `Driver` and no injected path or steering (`Case::Settle`):
//!
//! - Start `s = 300 m` on the reference trajectory at the held speed `v`.
//! - A blue-flag signal (passer car 1, episode 1) is fed every tick; car 1 is a fabricated
//!   passer on the reference line 25 m behind, 1 m/s faster. The production yielding state
//!   machine starts an Outward `OffsetPath` (transition length 148 m at 60 m/s).
//! - `SETTLE_HAZARD_TICKS` = 30 ticks after the first Outward tick (`HAZARD_OUTWARD_TICKS`
//!   of the B2 fixtures) a stationary car 2 appears 250 m ahead (`HAZARD_AHEAD_M`), on the
//!   lane the Outward path plans for that station (the committed path's target), so the
//!   production Avoidance interrupts the Outward path with an R5B settling (the first
//!   registered pair, span `0.25 L`, is chosen: 37 m at 60 m/s). The Avoidance then hands
//!   the lateral target back and a new `OffsetPath` follows the settling.
//! - The event is the first tick whose plan is a `LateralPath::Settling`; `t0` is the end of
//!   that settling (`start_s + span`), as for the offset cases. The record ends at `t0 + 3.5 s`.
//!
//! Criteria 1, 3 and 4 are exactly those below (planned `t` is the active path's). Criterion 2
//! (overshoot) is the excess of the realised `t` beyond the target of the path active at that
//! sample, in the direction that path moves (the settling terminal offset, then the target of
//! the following path), measured from the event.
//!
//! # Large-step cases (added before any lateral-model change, Phase 5 P5-A2)
//!
//! One clean-start case per step in {+4, -4, +6, -6} m at v in {50, 60} m/s (8 cases), with the
//! criteria below unchanged. The baseline scenario offset stays `+3.0 m` except where a right
//! step would leave the track: the baseline is `max(3.0, |step| - 1.0)` for a right step
//! (`+5.0 m` for -6 m), so the post-step target is `t_ref + base + step` >= `-7.5 m` (limits
//! +-9 m). This is the same kind of geometry adaptation as for the +-2 m cases.
//!
//! # Speed hold (no public `v_target` hook exists)
//!
//! `Planner` has no public hook that pins `v_target`, and `SpeedProfile` has no constructor
//! other than `generate`. Method: the Driver output is used for `steer` and `clutch`; the
//! pedals are replaced by a deterministic speed-hold law (`P + I` on `v_hold - v`, brake
//! only for `v > v_hold + 0.5`), and the gear is `max(Driver gear, lowest gear whose
//! estimated rpm is <= 0.95 * limiter)` so that the Driver's start-up gear ramp (it starts
//! in gear 1) does not distort the hold. The lateral loop (`K_HEADING`, `K_YAW_DAMP`,
//! `loop_gain_scale`, Pure Pursuit, stabilisation delay) sees the real speed, which is the
//! quantity the gain schedule depends on.
//!
//! # Criteria (all must hold for every case)
//!
//! Let `t0` be the criteria reference time: the end of the OffsetPath transition (the
//! planned `start_s + span` station) for the offset cases, and the start of the run for the
//! heading case. The record ends at `t0 + 3.5 s`.
//!
//! 1. No divergence: after `t0` the yaw-rate envelope decreases. The yaw rate is split into
//!    half-cycles at its zero crossings (hysteresis +-0.003 rad/s; the partial half-cycle
//!    that straddles `t0` is dropped for the offset cases); `P_k` is the peak `|r|` of
//!    half-cycle `k`; the cycle amplitude is `A_j = max(P_2j, P_2j+1)`. Violation if any
//!    `A_(j+1) > max(1.05 * A_j + 0.02 rad/s, 0.05 rad/s)` (growth is only counted beyond a
//!    tolerance band of 5 % + 0.02 rad/s, which separates numerical near-neutrality from
//!    growth; lateral-controller-redesign Amendment 1 item 3).
//! 2. Lateral overshoot <= 0.5 m beyond the target. Offset cases: the target is the stepped
//!    scenario offset `t_ref(s) + base + step`; overshoot is the largest excess of the
//!    realised `t` past it in the step direction after the step. Heading case: the target is
//!    the reference trajectory; overshoot is the largest excursion to the side opposite to
//!    the initial drift direction.
//! 3. `|realised t - planned t| <= 0.3 m` for every sample from `t0 + 3.0 s` to the end of
//!    the record. Planned `t` is the Planner's `t_ref + OffsetPath.dt` (heading: `t_ref`).
//! 4. No wheel contact patch beyond the track limits at any sample from the step (heading
//!    case: from the start), and `|body slip| < 0.1 rad` at every such sample (spin check).

use sim_core::{RacingLine, Track, TrackGround};
use sim_driver::{
    BlueFlagSignal, Driver, DriverModel, DriverObservation, LateralPath, NeighbourTruth,
    YieldState, SIM_DT,
};
use sim_math::DetMath;
use sim_math::{Quat, Rng, Vec3};
use sim_track::load_track;
use sim_vehicle::{AeroWake, ControlInput, Vehicle, VehicleParams, WheelIndex, PHYSICS_DT};
use std::path::PathBuf;

const SPEEDS_MPS: [f64; 4] = [40.0, 50.0, 60.0, 70.0];
const STEP_M: f64 = 2.0;
const BASE_OFFSET_M: f64 = 3.0;
/// Large-step cases (Phase 5 P5-A2, `docs/phase-5-overtaking.md`): signed sizes [m], run at 50
/// and 60 m/s from the clean start with the criteria below unchanged.
const LARGE_STEPS_M: [f64; 4] = [4.0, -4.0, 6.0, -6.0];
const HEADING_RAD: f64 = 0.05;
const START_S_STEP_M: f64 = 300.0;
/// Start of the "excited" offset cases (see the module docs).
const START_S_EXCITED_M: f64 = 245.0;
const START_S_HEADING_M: f64 = 330.0;
/// Start of the settling-interruption cases (see the module docs).
const START_S_SETTLE_M: f64 = 300.0;
/// The hazard appears this many ticks after the yielder's first Outward tick
/// (`HAZARD_OUTWARD_TICKS` of the B2 fixtures) ...
const SETTLE_HAZARD_TICKS: u64 = 30;
/// ... this far ahead of the car, at the car's absolute `t` (`HAZARD_AHEAD_M`).
const SETTLE_HAZARD_AHEAD_M: f64 = 250.0;
/// The fabricated passer's initial station gap behind the car [m] and its speed excess [m/s].
const SETTLE_PASSER_GAP_M: f64 = 25.0;
const SETTLE_PASSER_EXCESS_MPS: f64 = 1.0;
const END_S_LIMIT_M: f64 = 975.0;
const EVENT_DELAY_TICKS: u64 = 20;
const SETTLE_S: f64 = 3.0;
const RECORD_AFTER_T0_S: f64 = 3.5;
const MAX_OVERSHOOT_M: f64 = 0.5;
const MAX_PLAN_ERR_M: f64 = 0.3;
const MAX_BODY_SLIP_RAD: f64 = 0.1;
const YAW_FLOOR: f64 = 0.05;
const AMP_GROWTH: f64 = 1.05;
const AMP_BAND: f64 = 0.02;
const YAW_HYST: f64 = 0.003;

#[derive(Clone, Copy, Debug)]
enum Case {
    StepLeft,
    StepRight,
    /// A signed offset step of the given size [m] (Phase 5 P5-A2 large-step cases; see the
    /// module docs).
    Step(f64),
    Heading,
    /// A blue-flag Outward `OffsetPath` interrupted by an Avoidance-owned R5B settling
    /// (the B2 fixture 3 excitation; see the module docs).
    Settle,
}

impl Case {
    fn name(self) -> String {
        match self {
            Case::StepLeft => "step+2.0".to_string(),
            Case::StepRight => "step-2.0".to_string(),
            Case::Step(x) => format!("step{x:+.1}"),
            Case::Heading => "head+0.05".to_string(),
            Case::Settle => "settle".to_string(),
        }
    }
    fn step(self) -> f64 {
        match self {
            Case::StepLeft => STEP_M,
            Case::StepRight => -STEP_M,
            Case::Step(x) => x,
            Case::Heading | Case::Settle => 0.0,
        }
    }
}

struct Sample {
    time: f64,
    s: f64,
    t: f64,
    planned_t: f64,
    target_t: f64,
    yaw_rate: f64,
    slip: f64,
    wheels_in: bool,
    v: f64,
    /// Settle case: excess of the realised `t` beyond the active path's target, in the
    /// direction that path moves (the per-path "overshoot beyond the target").
    over: f64,
}

struct Record {
    samples: Vec<Sample>,
    /// Criteria reference time `t0` [s].
    t0: f64,
    /// Time of the step [s] (0 for the heading case).
    event_time: f64,
}

struct Outcome {
    verdicts: [Result<String, String>; 4],
    detail: String,
}

fn params() -> VehicleParams {
    VehicleParams::from_json_str(include_str!(
        "../../../assets/vehicles/gt_proto_a.spec.json"
    ))
    .expect("gt_proto_a loads")
}

fn track() -> Track {
    load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads")
}

/// Lowest forward gear whose estimated rpm at `speed` is at most `0.95 * limiter`.
fn min_gear(p: &VehicleParams, speed: f64) -> i8 {
    let r = 0.5 * (p.tyre.front.radius + p.tyre.rear.radius);
    let n = p.drivetrain.gear_ratios.len();
    for (i, ratio) in p.drivetrain.gear_ratios.iter().enumerate() {
        let rpm =
            speed / r / (2.0 * std::f64::consts::PI) * ratio * p.drivetrain.final_drive * 60.0;
        if rpm <= 0.95 * p.engine.limiter_rpm {
            return (i + 1) as i8;
        }
    }
    n as i8
}

fn run_case(
    line: &RacingLine,
    v_hold: f64,
    case: Case,
    excited: bool,
    by_scale: f64,
) -> Result<Record, String> {
    let track = track();
    let p = params();
    let traj = line.trajectory();
    let (start_s, base, step, yaw_dist) = match case {
        Case::StepLeft | Case::StepRight | Case::Step(_) => (
            if excited {
                START_S_EXCITED_M
            } else {
                START_S_STEP_M
            },
            // The baseline keeps the post-step target inside the track for right steps larger
            // than 4 m (target t = t_ref + base + step >= -7.5 m).
            BASE_OFFSET_M.max(-case.step() - 1.0),
            case.step(),
            0.0,
        ),
        Case::Heading => (START_S_HEADING_M, 0.0, 0.0, HEADING_RAD),
        Case::Settle => (START_S_SETTLE_M, 0.0, 0.0, 0.0),
    };
    let settle = matches!(case, Case::Settle);
    let frame = track.frame_at(start_s);
    let t_start = traj.t_at(start_s) + base;
    let yaw =
        (-frame.tangent.z).datan2(frame.tangent.x) + traj.heading_offset_at(start_s) + yaw_dist;
    let pos = frame.position + frame.lateral * t_start + Vec3::Y * p.mass.cg_height;
    let fwd = Quat::from_axis_angle(Vec3::Y, yaw) * Vec3::X;
    // Plant mismatch (second ruling on P5-A2): only the physical `Vehicle` gets the scaled
    // lateral stiffness `By`. `p` (nominal) still feeds the Driver, so its controller model
    // (and the racing line above) is designed on the nominal spec.
    let mut plant = p.clone();
    plant.tyre.by *= by_scale;
    let mut vehicle = Vehicle::new_with_velocity(plant, pos, yaw, fwd * v_hold)
        .map_err(|e| format!("vehicle: {e:?}"))?;

    let model = DriverModel {
        consistency: 1.0,
        error_rate: 0.0,
        ..DriverModel::balanced()
    };
    let mut driver = Driver::new(model, &p, Rng::from_seed(0xC0DE_5AFE).derive("driver:00"))
        .map_err(|e| format!("driver: {e:?}"))?;

    // Overtaking v3 S2 (docs/overtaking-v3-s2.md row 3): S2_ON drives the same cases with the S1 tyre and
    // the line-tracking law (the map is measured on the nominal spec).
    if std::env::var("S2_ON").is_ok() {
        vehicle.set_combined_slip(sim_vehicle::CombinedSlip::Similarity);
        let mut q = p.clone();
        q.tyre.combined_slip = sim_vehicle::CombinedSlip::Similarity;
        driver.set_handling(Some(std::sync::Arc::new(sim_line::HandlingMap::measure(
            &q,
        ))));
    }

    let mut ground = TrackGround::new(&track);
    let mut coord = track.world_to_track(vehicle.state().position, Some(start_s));
    let dims = p.dimensions;
    let sub = (SIM_DT / PHYSICS_DT).round() as usize;

    let mut samples: Vec<Sample> = Vec::new();
    let mut integ = 0.0_f64;
    // Offset cases: the tick of the step, armed once the baseline path is complete.
    let mut event_tick: Option<u64> = match case {
        Case::Heading => Some(0),
        _ => None,
    };
    let mut event_time = 0.0_f64;
    let mut path: Option<(f64, f64)> = None; // (start_s, span) of the production step OffsetPath
    let mut t0: Option<f64> = None;
    let mut tick: u64 = 0;
    // Settle case: fabricated traffic. Car 1 is a passer on the reference line behind the car
    // (faster by `SETTLE_PASSER_EXCESS_MPS`), car 2 is a stationary hazard that is parked far
    // away until `SETTLE_HAZARD_TICKS` after the first Outward tick, then appears
    // `SETTLE_HAZARD_AHEAD_M` ahead at the car's absolute `t`.
    let mut outward_tick: Option<u64> = None;
    let mut hazard: Option<(f64, f64)> = None;
    let car_half = (dims.length * 0.5, dims.width * 0.5);
    loop {
        let stepped = event_tick.is_some_and(|e| tick >= e);
        let offset_cmd = if stepped { base + step } else { base };
        let mut traffic: Vec<NeighbourTruth> = Vec::new();
        if settle {
            let ps = track.wrap_s(
                start_s - SETTLE_PASSER_GAP_M
                    + (v_hold + SETTLE_PASSER_EXCESS_MPS) * tick as f64 * SIM_DT,
            );
            traffic.push(NeighbourTruth {
                withdrawn: false,
                s: ps,
                t: traj.t_at(ps),
                speed: v_hold + SETTLE_PASSER_EXCESS_MPS,
                id: 1,
                s_dot: v_hold + SETTLE_PASSER_EXCESS_MPS,
                t_dot: 0.0,
                yaw_rel: 0.0,
                half_length: car_half.0,
                half_width: car_half.1,
            });
            if hazard.is_none() && outward_tick.is_some_and(|o| tick >= o + SETTLE_HAZARD_TICKS) {
                let hs = track.wrap_s(coord.s + SETTLE_HAZARD_AHEAD_M);
                let lane = driver.plan().offset.map_or(0.0, |o| o.lateral.target());
                hazard = Some((hs, traj.t_at(hs) + lane));
            }
            let (hs, ht) = hazard.unwrap_or((track.wrap_s(start_s + 1500.0), 0.0));
            traffic.push(NeighbourTruth {
                withdrawn: false,
                s: hs,
                t: ht,
                speed: 0.0,
                id: 2,
                s_dot: 0.0,
                t_dot: 0.0,
                yaw_rel: 0.0,
                half_length: car_half.0,
                half_width: car_half.1,
            });
        }
        let neighbours: &[NeighbourTruth] = &traffic;
        let signal = settle.then_some(BlueFlagSignal {
            passer: 1,
            episode: 1,
            issue_tick: 0,
            valid_tick: tick,
        });
        let obs = DriverObservation {
            ego_center_x: 0.0,
            sim_tick: tick,
            blue_flag: signal,
            track: &track,
            corridor: line.corridor(),
            trajectory: traj,
            speed_profile: line.speed_profile(),
            state: vehicle.state(),
            coord,
            neighbours,
            ego_id: 0,
            race_car_count: if settle { 3 } else { 1 },
            target_offset_m: offset_cmd,
            avoidance_enabled: true,
            ego_half_length: dims.length * 0.5,
            ego_half_width: dims.width * 0.5,
            own_aero_wake: AeroWake::NEUTRAL,
            laps_completed: if settle { &[0, 0, 0] } else { &[0] },
            dash: None,
            profile_family: None,
            pit: None,
            track_hazards: &[],
        };
        let drv = driver.update(&obs);
        if settle
            && outward_tick.is_none()
            && driver.blue_flag_status().yielding.state == YieldState::Outward
        {
            outward_tick = Some(tick);
        }
        let v = vehicle.state().forward_speed();
        let e = v_hold - v;
        integ = (integ + e * SIM_DT).clamp(-0.6, 0.6);
        let throttle = (0.6 * e + 0.8 * integ).clamp(0.0, 1.0);
        let brake = if e < -0.5 {
            ((-e - 0.5) * 0.2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let input = ControlInput {
            steer: drv.steer,
            throttle: if brake > 0.0 { 0.0 } else { throttle },
            brake,
            clutch: drv.clutch,
            gear: drv.gear.max(min_gear(&p, v)),
            drs: false,
        };
        for _ in 0..sub {
            ground.set_hint(coord.s);
            vehicle.step_with_wake(&input, &ground, &[], AeroWake::NEUTRAL, PHYSICS_DT);
            coord = track.world_to_track(vehicle.state().position, Some(coord.s));
        }
        tick += 1;
        let st = vehicle.state();
        let s = track.wrap_s(coord.s);
        let plan = *driver.plan();
        let t_ref = traj.t_at(s);
        let time_now = tick as f64 * SIM_DT;
        let mut over = 0.0;
        let planned_t = match &plan.offset {
            Some(o) => {
                if settle {
                    let tgt = o.lateral.target();
                    let from = o.lateral.dt(&track, o.lateral.start_s());
                    over = (tgt - from).signum() * (coord.t - (t_ref + tgt));
                    if path.is_none() && matches!(o.lateral, LateralPath::Settling(_)) {
                        path = Some((o.lateral.start_s(), o.lateral.span()));
                        event_tick = Some(tick);
                        event_time = tick as f64 * SIM_DT;
                    }
                } else if event_tick.is_none() && o.lateral.is_complete(&track, s) {
                    event_tick = Some(tick + EVENT_DELAY_TICKS);
                    event_time = (tick + EVENT_DELAY_TICKS) as f64 * SIM_DT;
                }
                if path.is_none()
                    && stepped
                    && step != 0.0
                    && (o.lateral.target() - (base + step)).abs() < 1e-9
                {
                    path = Some((o.lateral.start_s(), o.lateral.span()));
                }
                t_ref + o.lateral.dt(&track, s)
            }
            None => t_ref,
        };
        if settle && std::env::var("HS_TRACE").is_ok() && tick % 6 == 0 {
            let y = driver.blue_flag_status().yielding;
            println!(
                "tick={tick} s={s:.0} t={:+.2} state={:?} note={:?} path={} mode={:?}",
                coord.t,
                y.state,
                y.note,
                match &plan.offset {
                    Some(o) => format!("{:?}/{:.0}", o.lateral.target(), o.lateral.span()),
                    None => "none".to_string(),
                },
                driver.intent().mode
            );
        }
        let target_t = t_ref + if stepped { base + step } else { base };
        let slip = st
            .velocity
            .dot(st.right())
            .datan2(st.velocity.dot(st.forward()).max(1e-3));
        let mut wheels_in = true;
        for w in WheelIndex::ALL {
            let (centre, _) = vehicle.wheel_world_transform(w);
            let contact = centre - st.up() * vehicle.params().tyre_radius(w);
            let c = track.world_to_track(contact, Some(coord.s));
            wheels_in &= track.is_within_limits(c);
        }
        samples.push(Sample {
            time: time_now,
            s,
            t: coord.t,
            planned_t,
            target_t,
            yaw_rate: st.angular_velocity.y,
            slip,
            wheels_in,
            v: st.forward_speed(),
            over,
        });

        if t0.is_none() {
            match case {
                Case::Heading => t0 = Some(0.0),
                _ => {
                    if let Some((ps, span)) = path {
                        if track.signed_delta_s(ps + span, s) >= 0.0 {
                            t0 = Some(time_now);
                        }
                    }
                }
            }
        }
        if !st.position.is_finite() || st.forward_speed() <= 5.0 {
            return Err(format!("aborted at tick {tick}: non-finite or stopped"));
        }
        if t0.is_some_and(|t| time_now >= t + RECORD_AFTER_T0_S) {
            break;
        }
        if s > END_S_LIMIT_M || tick > 60 * 40 {
            break;
        }
    }
    let t0 = t0.ok_or_else(|| "the transition end was never reached".to_string())?;
    let last = samples.last().map_or(0.0, |x| x.time);
    if last < t0 + SETTLE_S + 0.5 {
        return Err(format!(
            "straight too short: the record ends {:.2} s after t0",
            last - t0
        ));
    }
    Ok(Record {
        samples,
        t0,
        event_time,
    })
}

/// Half-cycle peaks of the yaw rate from `from_time` on.
fn half_cycle_peaks(samples: &[Sample], from_time: f64, drop_partial: bool) -> Vec<f64> {
    let mut peaks = Vec::new();
    let mut sign = 0.0_f64;
    let mut cur = 0.0_f64;
    let mut keep = !drop_partial;
    for s in samples.iter().filter(|s| s.time >= from_time) {
        let r = s.yaw_rate;
        if sign == 0.0 {
            if r.abs() > YAW_HYST {
                sign = r.signum();
                cur = r.abs();
            }
            continue;
        }
        if r.signum() == sign || r.abs() <= YAW_HYST {
            cur = cur.max(r.abs());
        } else {
            if keep {
                peaks.push(cur);
            }
            keep = true;
            sign = r.signum();
            cur = r.abs();
        }
    }
    if keep && sign != 0.0 {
        peaks.push(cur);
    }
    peaks
}

fn evaluate(case: Case, rec: &Record) -> Outcome {
    let samples = &rec.samples;
    let t0 = rec.t0;
    // 1. Yaw-rate envelope (cycle amplitudes).
    let peaks = half_cycle_peaks(samples, t0, !matches!(case, Case::Heading));
    let amps: Vec<f64> = peaks
        .chunks(2)
        .map(|c| c.iter().copied().fold(0.0_f64, f64::max))
        .collect();
    let mut v1: Result<String, String> = Ok(format!("amps={amps:.3?}"));
    for w in amps.windows(2) {
        if w[1] > (AMP_GROWTH * w[0] + AMP_BAND).max(YAW_FLOOR) {
            v1 = Err(format!(
                "yaw-rate cycle amplitude grew {:.3} -> {:.3} (amps={amps:.3?})",
                w[0], w[1]
            ));
            break;
        }
    }
    // 2. Overshoot.
    let over = match case {
        Case::StepLeft | Case::StepRight | Case::Step(_) => {
            let sgn = case.step().signum();
            samples
                .iter()
                .filter(|s| s.time >= rec.event_time)
                .map(|s| sgn * (s.t - s.target_t))
                .fold(0.0_f64, f64::max)
        }
        Case::Settle => samples
            .iter()
            .filter(|s| s.time >= rec.event_time)
            .map(|s| s.over)
            .fold(0.0_f64, f64::max),
        Case::Heading => {
            let first = samples
                .iter()
                .take_while(|s| s.time <= 1.5)
                .map(|s| s.t - s.target_t)
                .fold(0.0_f64, |a, x| if x.abs() > a.abs() { x } else { a });
            let d = if first == 0.0 { 1.0 } else { first.signum() };
            samples
                .iter()
                .map(|s| -d * (s.t - s.target_t))
                .fold(0.0_f64, f64::max)
        }
    };
    let v2 = if over <= MAX_OVERSHOOT_M {
        Ok(format!("overshoot={over:.3} m"))
    } else {
        Err(format!("overshoot={over:.3} m > {MAX_OVERSHOOT_M}"))
    };
    // 3. Tracking of the planned t from t0 + 3 s.
    let max_err = samples
        .iter()
        .filter(|s| s.time >= t0 + SETTLE_S)
        .map(|s| (s.t - s.planned_t).abs())
        .fold(0.0_f64, f64::max);
    let v3 = if max_err <= MAX_PLAN_ERR_M {
        Ok(format!("track_err={max_err:.3} m"))
    } else {
        Err(format!("track_err={max_err:.3} m > {MAX_PLAN_ERR_M}"))
    };
    // 4. Limits and spin.
    let man: Vec<&Sample> = samples
        .iter()
        .filter(|s| s.time >= rec.event_time)
        .collect();
    let out_wheels = man.iter().filter(|s| !s.wheels_in).count();
    let max_slip = man.iter().map(|s| s.slip.abs()).fold(0.0_f64, f64::max);
    let v4 = if out_wheels == 0 && max_slip < MAX_BODY_SLIP_RAD {
        Ok(format!("slip_max={max_slip:.3} rad, wheel_out=0"))
    } else {
        Err(format!(
            "wheel_out_samples={out_wheels} slip_max={max_slip:.3} rad"
        ))
    };
    let vmin = samples.iter().map(|s| s.v).fold(f64::INFINITY, f64::min);
    let vmax = samples.iter().map(|s| s.v).fold(0.0_f64, f64::max);
    let ymax = samples
        .iter()
        .map(|s| s.yaw_rate.abs())
        .fold(0.0_f64, f64::max);
    let s_end = samples.last().map_or(0.0, |s| s.s);
    Outcome {
        verdicts: [v1, v2, v3, v4],
        detail: format!(
            "t0={t0:.2}s s_end={s_end:.0} v=[{vmin:.1},{vmax:.1}] yaw_max={ymax:.3} rad/s"
        ),
    }
}

/// Runs every case, returns the table and the failing case names.
///
/// `by_scale` multiplies the physical vehicle's lateral Magic Formula stiffness `By` (the
/// Driver keeps the nominal spec). `gated` lists the criteria (indices into the verdicts:
/// 0 divergence, 1 overshoot, 2 tracking, 3 limits/spin) that decide failure; the others are
/// reported only (`INFO`).
fn run_spec(by_scale: f64, gated: &[usize]) -> (String, Vec<String>) {
    let t = track();
    let p = params();
    let line = RacingLine::generate(&t, &p, RacingLine::DEFAULT_STEP_M);
    let mut table = String::new();
    let mut failures = Vec::new();
    for &v in &SPEEDS_MPS {
        let mut cases = vec![
            (Case::StepLeft, false),
            (Case::StepRight, false),
            (Case::Heading, false),
            (Case::StepLeft, true),
            (Case::StepRight, true),
        ];
        if v == 50.0 || v == 60.0 {
            cases.push((Case::Settle, false));
            for step in LARGE_STEPS_M {
                cases.push((Case::Step(step), false));
            }
        }
        for (case, excited) in cases {
            let name = format!(
                "v={v:.0} {}{}",
                case.name(),
                if excited { " excited" } else { "" }
            );
            match run_case(&line, v, case, excited, by_scale) {
                Err(e) => {
                    table += &format!("{name}: RUN FAILED: {e}\n");
                    failures.push(name);
                }
                Ok(rec) => {
                    let o = evaluate(case, &rec);
                    let labels = ["divergence", "overshoot", "tracking", "limits/spin"];
                    let mut bad: Vec<String> = Vec::new();
                    let mut info: Vec<String> = Vec::new();
                    for (i, (l, r)) in labels.iter().zip(o.verdicts.iter()).enumerate() {
                        if let Err(m) = r {
                            if gated.contains(&i) {
                                bad.push(format!("{l}: {m}"));
                            } else {
                                info.push(format!("{l}: {m}"));
                            }
                        }
                    }
                    let status = if bad.is_empty() { "PASS" } else { "FAIL" };
                    table += &format!("{name}: {status} [{}]\n", o.detail);
                    for r in o.verdicts.iter().flatten() {
                        table += &format!("    ok  {r}\n");
                    }
                    for b in &bad {
                        table += &format!("    BAD {b}\n");
                    }
                    for b in &info {
                        table += &format!("    INFO (not gated) {b}\n");
                    }
                    if !bad.is_empty() {
                        failures.push(name);
                    }
                }
            }
        }
    }
    (table, failures)
}

#[test]
fn controller_high_speed_lateral_stability_spec() {
    let (table, failures) = run_spec(1.0, &[0, 1, 2, 3]);
    println!("{table}");
    assert!(
        failures.is_empty(),
        "high-speed lateral stability spec failed for: {failures:?}\n{table}"
    );
}

/// Time-domain lateral robustness (second ruling on P5-A2, `docs/phase-5-overtaking.md`): the
/// full 30-case spec on a physical vehicle whose lateral Magic Formula stiffness `By` is
/// x0.8, every criterion gated. Data-only change of the plant; the Driver is still built from
/// the nominal spec.
#[test]
#[ignore = "informative per third ruling 2026-10-28: x0.8 24/30 pass (overshoot <=0.579 m vs 0.5, tracking <=0.333 m vs 0.3); Phase 7 prerequisite (grip perception)"]
fn controller_high_speed_lateral_stability_spec_by_x0_8() {
    let (table, failures) = run_spec(0.8, &[0, 1, 2, 3]);
    println!("{table}");
    assert!(
        failures.is_empty(),
        "spec at By x0.8 failed for: {failures:?}\n{table}"
    );
}

/// As above at By x0.6: only no divergence (criterion 1) and no spin / wheel out (criterion
/// 4) are gated. Overshoot and tracking are reported in the table, not gated.
#[test]
#[ignore = "informative per third ruling 2026-10-28: x0.6 right 4-6 m steps at 50-60 m/s leave the track (5 gated fails); Phase 7 prerequisite (grip perception)"]
fn controller_high_speed_lateral_stability_spec_by_x0_6() {
    let (table, failures) = run_spec(0.6, &[0, 3]);
    println!("{table}");
    assert!(
        failures.is_empty(),
        "spec at By x0.6 (divergence/spin/wheel-out) failed for: {failures:?}\n{table}"
    );
}
