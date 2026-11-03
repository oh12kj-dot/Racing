//! A6 lane-change harness (Phase 6A, `phase6a/spec.rs`): `controller_high_speed_stability.rs`
//! (`run_case`, `evaluate`, the 30-case spec, criteria 1-4) copied with ONLY these changes:
//!
//! - the physical vehicle is built with `Vehicle::new_with_init` from the calibrated compound made
//!   constant-grip (`eta_heat = c_flex = k_wear = 0`, `T_env = T0 = 90 C`) with `start_tyre_wear`
//!   `A6_WEAR0` and fuel off (true `g = f_w(0.9)` for the whole case); `By` is nominal;
//! - the Driver gets the compound brief, the constant dash a sensor would show at 90 C with
//!   `stint_laps = A6_STINT_LAPS`, and the spec's `ProfileFamily` (`dash` / `profile_family` of
//!   the observation); for the discriminating variant `Driver::force_g_plan(Some(1.0))`;
//! - the track is passed in instead of being reloaded per case; `evaluate` also returns the
//!   numeric overshoot and tracking error for the A6 classification.
//!
//! Nothing else (speed hold, start stations, event timing, record windows, criteria) differs.
#![allow(dead_code)]

use crate::spec;
use sim_core::{RacingLine, Track, TrackGround};
use sim_line::{default_grip_grid, default_mass_grid, PerformanceEnvelope};
use std::path::PathBuf;

use sim_driver::{
    BlueFlagSignal, CompoundBrief, DashReading, Driver, DriverModel, DriverObservation,
    LateralPath, NeighbourTruth, YieldState, SIM_DT,
};
use sim_line::ProfileFamily;
use sim_math::{Quat, Rng, Vec3};
use sim_track::load_track;
use sim_vehicle::{
    AeroWake, ControlInput, TyreCompoundParams, Vehicle, VehicleInit, VehicleParams, WheelIndex,
    PHYSICS_DT,
};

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
pub enum Case {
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

pub struct Sample {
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

pub struct Record {
    samples: Vec<Sample>,
    /// Criteria reference time `t0` [s].
    t0: f64,
    /// Time of the step [s] (0 for the heading case).
    event_time: f64,
}

pub struct Outcome {
    pub verdicts: [Result<String, String>; 4],
    pub detail: String,
    /// Criterion 2 overshoot [m] and criterion 3 tracking error [m] (numbers behind the verdicts).
    pub overshoot_m: f64,
    pub track_err_m: f64,
}

pub fn params() -> VehicleParams {
    VehicleParams::from_json_str(include_str!(
        "../../../../assets/vehicles/gt_proto_a.spec.json"
    ))
    .expect("gt_proto_a loads")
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

/// The two A6 variants of the Driver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    /// Perception on: the belief `g_plan` of the dash and the compound brief.
    Perception,
    /// `g_plan` forced to `A6_FORCED_G_PLAN` (the discriminating check).
    Forced,
}

/// The calibrated compound made constant-grip (see the module doc).
pub fn const_grip_compound() -> TyreCompoundParams {
    let mut c = sim_core::ConsumablesConfig::race_default()
        .compound
        .expect("tyre model on");
    c.eta_heat = 0.0;
    c.c_flex = 0.0;
    c.k_wear_per_j = 0.0;
    c.t_env_c = spec::A6_TEMP_C;
    c
}

fn run_case(
    track: &Track,
    line: &RacingLine,
    family: &ProfileFamily,
    v_hold: f64,
    case: Case,
    excited: bool,
    variant: Variant,
) -> Result<Record, String> {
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
        (-frame.tangent.z).atan2(frame.tangent.x) + traj.heading_offset_at(start_s) + yaw_dist;
    let pos = frame.position + frame.lateral * t_start + Vec3::Y * p.mass.cg_height;
    let fwd = Quat::from_axis_angle(Vec3::Y, yaw) * Vec3::X;
    // Plant mismatch (second ruling on P5-A2): only the physical `Vehicle` gets the scaled
    // lateral stiffness `By`. `p` (nominal) still feeds the Driver, so its controller model
    // (and the racing line above) is designed on the nominal spec.
    let compound = const_grip_compound();
    let init = VehicleInit {
        compound: Some(compound),
        fuel_kg: None,
        start_tyre_temp_c: Some(spec::A6_TEMP_C),
        start_tyre_wear: spec::A6_WEAR0,
    };
    let mut vehicle = Vehicle::new_with_init(p.clone(), pos, yaw, fwd * v_hold, init)
        .map_err(|e| format!("vehicle: {e:?}"))?;
    let dash = DashReading {
        tyre_temp_c: [spec::A6_TEMP_C, spec::A6_TEMP_C],
        fuel_kg: 0.0,
        stint_laps: spec::A6_STINT_LAPS,
        compound_id: sim_core::COMPOUND_GT_SLICK_MEDIUM,
    };

    let model = DriverModel {
        consistency: 1.0,
        error_rate: 0.0,
        ..DriverModel::balanced()
    };
    let mut driver = Driver::new(
        model,
        &p,
        Rng::from_seed(spec::A6_DRIVER_SEED).derive("driver:00"),
    )
    .map_err(|e| format!("driver: {e:?}"))?;
    driver.set_compound_brief(Some(CompoundBrief::from_series(&compound)));
    if variant == Variant::Forced {
        driver.force_g_plan(Some(spec::A6_FORCED_G_PLAN));
    }

    let mut ground = TrackGround::new(track);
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
            sim_tick: tick,
            blue_flag: signal,
            track,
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
            dash: Some(dash),
            profile_family: Some(family),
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
                    let from = o.lateral.dt(track, o.lateral.start_s());
                    over = (tgt - from).signum() * (coord.t - (t_ref + tgt));
                    if path.is_none() && matches!(o.lateral, LateralPath::Settling(_)) {
                        path = Some((o.lateral.start_s(), o.lateral.span()));
                        event_tick = Some(tick);
                        event_time = tick as f64 * SIM_DT;
                    }
                } else if event_tick.is_none() && o.lateral.is_complete(track, s) {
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
                t_ref + o.lateral.dt(track, s)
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
            .atan2(st.velocity.dot(st.forward()).max(1e-3));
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

pub fn evaluate(case: Case, rec: &Record) -> Outcome {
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
        overshoot_m: over,
        track_err_m: max_err,
        verdicts: [v1, v2, v3, v4],
        detail: format!(
            "t0={t0:.2}s s_end={s_end:.0} v=[{vmin:.1},{vmax:.1}] yaw_max={ymax:.3} rad/s"
        ),
    }
}

/// One A6 case result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Pass,
    NearMiss,
    Hard,
}

/// The A6 case classes (decided in `spec.rs` before any run).
pub fn classify(
    overshoot_m: f64,
    track_err_m: f64,
    verdicts: &[Result<String, String>; 4],
) -> Class {
    if verdicts[0].is_err() || verdicts[3].is_err() {
        return Class::Hard;
    }
    if overshoot_m > spec::A6_NEAR_FACTOR * MAX_OVERSHOOT_M
        || track_err_m > spec::A6_NEAR_FACTOR * MAX_PLAN_ERR_M
    {
        return Class::Hard;
    }
    if overshoot_m > MAX_OVERSHOOT_M || track_err_m > MAX_PLAN_ERR_M {
        return Class::NearMiss;
    }
    Class::Pass
}

/// Runs the 30-case spec of the harness for one variant. Returns `(name, class, detail)` per case.
pub fn run_spec(variant: Variant) -> Vec<(String, Class, String)> {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads");
    let p = params();
    let line = RacingLine::generate(&track, &p, RacingLine::DEFAULT_STEP_M);
    let family = ProfileFamily::generate(
        line.trajectory(),
        &track,
        &PerformanceEnvelope::from_params(&p),
        line.step_m(),
        &default_grip_grid(),
        &default_mass_grid(p.mass.total_kg, p.fuel.capacity_kg),
    );
    let mut out = Vec::new();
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
            match run_case(&track, &line, &family, v, case, excited, variant) {
                Err(e) => out.push((name, Class::Hard, format!("RUN FAILED: {e}"))),
                Ok(rec) => {
                    let o = evaluate(case, &rec);
                    let class = classify(o.overshoot_m, o.track_err_m, &o.verdicts);
                    let bad: Vec<String> = o
                        .verdicts
                        .iter()
                        .filter_map(|r| r.as_ref().err().cloned())
                        .collect();
                    out.push((
                        name,
                        class,
                        format!(
                            "{} overshoot={:.3} m track_err={:.3} m violated=[{}]",
                            o.detail,
                            o.overshoot_m,
                            o.track_err_m,
                            bad.join("; ")
                        ),
                    ));
                }
            }
        }
    }
    out
}
