//! Preregistered two-car straight fixture of Phase 5 slice P5-1
//! (`docs/phase-5-engagement.md`, "P5-1"; ADR-0009).
//!
//! COMMITTED BEFORE THE FIXTURE RUNNER EXISTS AND BEFORE ANY RUN OF IT. After the first
//! run, no seed, position, ability value, event window, brake level, duration, tolerance
//! or predicate in this file may change. A failing fixture keeps its evidence
//! (`target/phase5-p5-1/`) and is reported as failed; nothing is tuned afterwards.
//!
//! # What is tested
//!
//! The attacker (the follower) follows a slower lead on the long straight of Aoyama
//! (about 360 m to 900 m after the start/finish line). The lead runs 2.0 m to the left
//! of the reference line, so the two cars' lines are about 2 m apart. When the straight
//! gain of the attacker turns positive, its Assess must enter Setup and Setup must bring
//! its line to within 1.0 m of the lead's through an owner-Engagement offset path.
//!
//! # Common setup
//!
//! - Track `assets/tracks/aoyama_ring.track.json`, vehicle `gt_proto_a`, the default
//!   World (aero wake on, traffic avoidance on). 240 Hz physics, 60 Hz decisions. The
//!   run lasts [`DURATION_S`] simulated seconds.
//! - `Rng::from_seed(RACE_SEED)`, one `driver_rng` per car in spawn order. No seed is
//!   ever retried. Every `DriverModel` is `DriverModel::balanced()` except the values
//!   below (and `error_rate = 0`).
//! - Cars start at rest on the reference line at `s_from_sf_m` past the start/finish
//!   line. The lead is [`LEAD`], the attacker [`ATTACKER`]. The World's lateral offset
//!   target of the lead is [`LEAD_LATERAL_OFFSET_M`] from the first tick.
//!
//! # The scripted event (a slower car ahead)
//!
//! Natural Following never produces a positive gain (see the pre-registration note). The
//! fixture therefore scripts one event on the lead, in the style of the `Hold` overrides
//! of the B2 fixtures: on the first decision tick on which the lead's station is in
//! `[EVENT_FROM_S_M, EVENT_TO_S_M)`, its Driver is not run for [`EVENT_TICKS`] ticks and
//! the lead receives its own last Driver output with `throttle = 0` and
//! `brake = EVENT_BRAKE`. After that its Driver runs again. Nothing is written into the
//! attacker's Driver.
//!
//! # Predicates (all must hold; the fixture PASSES only if they do)
//!
//! Evaluated on the attacker's `Driver::engagement()` read after every decision tick, and
//! the true track coordinates `t` of both cars (`|Delta t| = |t_lead - t_attacker|`).
//!
//! - **P1 `SetupEntered`.** The attacker's belief is in `Setup` on at least one tick.
//! - **P2 `MisalignedAtEntry`.** On the first tick of the first Setup phase,
//!   `|Delta t| > ALIGN_TOL_M` (the scenario really needs the alignment).
//! - **P3 `Aligned`.** In the first Setup phase, at some tick no later than
//!   [`ALIGN_WITHIN_S`] after its first tick, `|Delta t| <= ALIGN_TOL_M`. The phase must
//!   still be Setup on that tick.
//! - **P4 `NoContact`.** At no tick do the oriented bounding boxes of any two cars
//!   overlap, and no state is non-finite.
//! - **P5 `Repeatable`.** A second run gives the same trace digest.
//!
//! P3 and P4 are evaluated even when P1 fails, but a failed P1 fails the fixture.
//!
//! # Evidence recorded (not predicates)
//!
//! The phase timeline of the attacker (tick, phase, opponent, gain, closing, wake
//! factor, benefit, straight length and time, requested offset); `|Delta t|` at Setup
//! entry, one second later and at its minimum within the phase; the attacker's wake
//! `cd_mult` averaged over the Following ticks before Setup (belief exists, phase Assess)
//! and over the Setup ticks with `|Delta t| <= ALIGN_TOL_M`; the attacker's engagement
//! counters at the end; the attacker's and lead's speeds and stations at the event.
//!
//! # Pre-registration note (facts known before this commit)
//!
//! The geometry of this fixture was chosen from exploratory runs of the Driver as it was
//! being written, which exercised the Assess gain (and, in the later brake-event scans,
//! the eligibility to enter Setup) but did not look at `|Delta t|` after Setup or at
//! `cd_mult`:
//!
//! - Natural two-car runs (standing start, lead 6.5 m to 150 m ahead, lead pace 0.0 to
//!   1.0, lead lateral offset 0 or 2 m, attacker aggression 1.0 and overtaking skill 1.0,
//!   120 s each, 10 configurations): the per-run maximum Assess gain ranged from -18.7 m
//!   to -29.1 m (typically -50 to -90 m on the straight). The attacker follows the
//!   lead at the lead's speed or slower (closing about 0 to -6 m/s) and the slipstream
//!   benefit (at most about 2.8 m/s over the straight time of about 8 s) cannot cover
//!   `gap + 4.72 m + margin_commit`. In the two registered 60-minute 24-car races of
//!   TASK-4-9 no car entered Setup. The unscripted situation therefore never reaches
//!   Setup.
//! - The scripted lead slowdown below produces a transient closing speed. The window and
//!   level were taken from the brake-event scan whose Assess gain was positive for at
//!   least 30 ticks after the belief's Assess dwell (42 eligible ticks, first at
//!   17.85 s, maximum gain +63 m) for a lead slowdown at s = 400 m, 5 s, brake 0.7.
//!   Other scanned settings (3 s at 0.35; 4 s and 5 s at 0.5 from s = 450 m) had no
//!   eligible tick, and 6 s at 0.35 and 4 s at 1.0 from s = 500 m had 3 and 6.
//!   Setup outcomes (alignment, `cd_mult`) were not looked at.

pub const RACE_SEED: u64 = 0x5100_0001;
/// Simulated duration of the run [s].
pub const DURATION_S: f64 = 60.0;

/// Ability values of a car: `(pace, braking_skill, cornering_skill)`; the rest of the
/// `DriverModel` is `balanced()` with `error_rate = 0`, except where noted.
#[derive(Clone, Copy, Debug)]
pub struct CarSpec {
    pub name: &'static str,
    /// Spawn station relative to the start/finish line [m] (negative is behind it).
    pub s_from_sf_m: f64,
    pub skill: (f64, f64, f64),
    pub aggression: f64,
    pub overtaking_skill: f64,
}

/// The slower car ahead (`VehicleId(0)`): minimum pace, 8 m ahead of the attacker.
pub const LEAD: CarSpec = CarSpec {
    name: "lead",
    s_from_sf_m: -52.0,
    skill: (0.0, 1.0, 1.0),
    aggression: 0.5,
    overtaking_skill: 0.5,
};

/// The attacker (`VehicleId(1)`): maximum pace, aggression and overtaking skill.
pub const ATTACKER: CarSpec = CarSpec {
    name: "attacker",
    s_from_sf_m: -60.0,
    skill: (1.0, 1.0, 1.0),
    aggression: 1.0,
    overtaking_skill: 1.0,
};

/// World lateral offset target of the lead [m], from the first tick.
pub const LEAD_LATERAL_OFFSET_M: f64 = 2.0;

/// The lead slowdown starts on the first decision tick with the lead's station in
/// `[EVENT_FROM_S_M, EVENT_TO_S_M)` [m].
pub const EVENT_FROM_S_M: f64 = 400.0;
pub const EVENT_TO_S_M: f64 = 500.0;
/// Number of decision ticks the lead is overridden (5.0 s).
pub const EVENT_TICKS: u64 = 300;
/// Brake pedal of the override (throttle is 0).
pub const EVENT_BRAKE: f64 = 0.7;

/// Alignment tolerance `|Delta t|` [m] (contract D2).
pub const ALIGN_TOL_M: f64 = 1.0;
/// Time allowed after the first Setup tick to reach the alignment [s].
pub const ALIGN_WITHIN_S: f64 = 10.0;
