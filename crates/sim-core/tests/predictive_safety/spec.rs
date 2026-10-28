//! Preregistered two-car anomaly fixture of the predictive safety bound (ADR-0012,
//! `docs/predictive-safety.md`, acceptance item 3).
//!
//! COMMITTED BEFORE ANY RUN OF THE RUNNER (`predictive_safety_fixture.rs`). After the first
//! run no seed, position, ability value, vehicle spec, duration, threshold or predicate in
//! this file may change. A failing run keeps its evidence and is reported as failed; nothing
//! is tuned afterwards.
//!
//! # Setup
//!
//! - Track `assets/tracks/aoyama_ring.track.json`, the default World (aero wake on, traffic
//!   avoidance on), 240 Hz physics, 60 Hz decisions. `World::attach_variant_racing_lines`;
//!   both cars are variant 0 (`gt_proto_a`). `Rng::from_seed(SEED)`, one `driver_rng` per car
//!   in spawn order. No seed is ever retried.
//! - Every `DriverModel` is `DriverModel::balanced()` except `error_rate = 0` and the values
//!   below (`reaction_time` stays 0.25 s, so the perception delay is 15 ticks).
//! - The lead is `VehicleId(0)`, at rest on the reference line [`LEAD_S_FROM_SF_M`] past the
//!   start/finish line, with `pace` 0 (a slow car). The follower is `VehicleId(1)`, at rest
//!   [`FOLLOWER_S_FROM_SF_M`] past it (8 m behind), with `pace` 1 and `aggression` 1, so
//!   its Pressure time gap is `h = 0.20 s`. Both have `braking_skill` and `cornering_skill`
//!   1. The follower catches the lead and holds Engagement Pressure behind it.
//!
//! # The scripted event (the only one)
//!
//! After every decision tick the runner tests the **trigger**. It is the first tick `T0`
//! (the zero-based `sim_tick` the override is applied on) after which all hold, evaluated on
//! the state after the previous tick:
//!
//! - **E1** the follower's belief phase is Pressure and has been without a break for at
//!   least [`PRESSURE_DWELL_TICKS`] ticks;
//! - **E2** the true centre gap `signed_delta_s(follower.s, lead.s)` is at most
//!   [`TRIGGER_MAX_CENTRE_GAP_M`] (the follower is at its gap);
//! - **E3** the lead's forward speed is at least [`TRIGGER_MIN_LEAD_SPEED_MPS`];
//! - **E4** the lead is on a straight: its own reference speed profile has no decreasing run
//!   (`profile(s + 5 m) < profile(s) - 1e-6 m/s`) at any 5 m step of
//!   `[lead.s, lead.s + STRAIGHT_AHEAD_M]`.
//!
//! From `T0` for [`OVERRIDE_TICKS`] ticks the lead receives, instead of its Driver's output
//! (`World::step_sim_tick_with_overrides`, lead only), the control
//! `steer = (its last steer)`, `throttle = 0`, `brake = 1.0` (the full pedal), `clutch = 0`,
//! `gear = (its last gear)`. The follower is never overridden. The run ends
//! [`OVERRIDE_TICKS`] ticks after `T0`; if the trigger never fires the run lasts
//! [`DURATION_S`].
//!
//! # Definitions
//!
//! - `sep` = the largest separation along the four box axes of the two cars' oriented
//!   bounding boxes (positive: apart). `sep <= 0` is **contact**.
//! - The follower's **perception delay** `D` is [`PERCEPTION_DELAY_TICKS`] ticks
//!   (`ceil(reaction_time / dt)` for `reaction_time = 0.25 s`): the brake onset at `T0`
//!   cannot be seen before `T0 + D`.
//! - The **detection tick** `T_d` is the first tick `>= T0` on which the follower's
//!   `Driver::predictive_status().anomaly_onsets` exceeds its value after the tick `T0 - 1`
//!   and `last_onset` names the lead (`VehicleId(0)`).
//!
//! # Predicates (all must hold)
//!
//! - **F-P0 `Triggered`.** The trigger fires within [`DURATION_S`], and at `T0` the lead is
//!   not already latched anomalous in the follower's view (`anomalous_now == 0` after the
//!   tick `T0 - 1`): the brake is unexpected.
//! - **F-P1 `NoContact`.** `sep > 0` on every tick of the run (start to the end of the
//!   override window), and no vehicle state is non-finite.
//! - **F-P2 `DetectedWithinTwoTenths`.** `T_d` exists and `T_d - T0 - D <= DETECT_MAX_TICKS`
//!   (0.2 s after the brake onset first becomes perceivable).
//! - **F-P3 `Repeatable`.** A second run gives the same trace digest.
//!
//! # Evidence recorded (not predicates)
//!
//! The follower's phase timeline; at `T0` the true centre gap, `sep`, both speeds and the
//! follower's Pressure dwell; `T_d - T0` raw; the smallest `sep` before `T0` (during
//! Pressure) and after `T0`; the follower's greatest brake input; the tick the lead stops
//! (forward speed below 0.5 m/s); anomaly onsets before `T0` (false positives); the
//! follower's final speed.

/// Seed of the fixture.
pub const SEED: u64 = 0xAD00_0012;
/// Longest simulated duration if the trigger never fires [s].
pub const DURATION_S: f64 = 360.0;
/// Spawn station of the lead relative to the start/finish line [m].
pub const LEAD_S_FROM_SF_M: f64 = -52.0;
/// Spawn station of the follower relative to the start/finish line [m].
pub const FOLLOWER_S_FROM_SF_M: f64 = -60.0;
/// Trigger E1: Pressure dwell [ticks] (2 s).
pub const PRESSURE_DWELL_TICKS: u64 = 120;
/// Trigger E2: largest true centre gap [m].
pub const TRIGGER_MAX_CENTRE_GAP_M: f64 = 40.0;
/// Trigger E3: smallest lead speed [m/s].
pub const TRIGGER_MIN_LEAD_SPEED_MPS: f64 = 30.0;
/// Trigger E4: the lead's straight stretch ahead [m].
pub const STRAIGHT_AHEAD_M: f64 = 400.0;
/// Scan step of the straight test [m].
pub const PROFILE_STEP_M: f64 = 5.0;
/// Decrease over the step that marks a braking zone [m/s].
pub const PROFILE_DROP_EPS_MPS: f64 = 1.0e-6;
/// Length of the override window [ticks] (15 s).
pub const OVERRIDE_TICKS: u64 = 900;
/// The follower's perception delay [ticks] (`ceil(0.25 s * 60 Hz)`).
pub const PERCEPTION_DELAY_TICKS: u64 = 15;
/// F-P2: the detection limit after the brake is perceivable [ticks] (0.2 s).
pub const DETECT_MAX_TICKS: u64 = 12;
/// Lead ability: `(pace, braking_skill, cornering_skill)`.
pub const LEAD_SKILL: (f64, f64, f64) = (0.0, 1.0, 1.0);
/// Follower ability: `(pace, braking_skill, cornering_skill)`.
pub const FOLLOWER_SKILL: (f64, f64, f64) = (1.0, 1.0, 1.0);
/// Lead `aggression`.
pub const LEAD_AGGRESSION: f64 = 0.5;
/// Follower `aggression` (Pressure `h = 0.20 s`).
pub const FOLLOWER_AGGRESSION: f64 = 1.0;
