//! Preregistered unscripted two-car fixture P5-1g of Phase 5
//! (`docs/phase-5-engagement.md`, "Amendment 6", item 4; ADR-0009).
//!
//! COMMITTED BEFORE THE FIXTURE RUNNER EXISTS AND BEFORE ANY RUN OF IT. After the first
//! run, no seed, position, ability value, duration, tolerance or predicate in this file may
//! change. A failing fixture keeps its evidence (`target/phase5-p5-1g/`) and is reported as
//! failed; nothing is tuned afterwards. Amendment 6 item 5 applies to a failed gap
//! predicate: the user is informed before any further amendment.
//!
//! # What is tested
//!
//! Amendment 6 adds the attacker phase **Pressure**. A driver that is held up by a lead
//! (the ordinary Following term binds, `v_target_following < v_target_free`, for at least
//! 50% of the last 5 s of the same lead) enters Pressure with no gain prediction. In
//! Pressure, in every section of the lap, the Following term is replaced by
//! `v_target = min(v_free, f1_kinematic_v_cap, v_hold)`, with
//! `v_hold = v_lead + 0.6 (gap - g_close)` when `gap <= g_close + 5 m` and
//! `g_close = MIN_GAP_M + T_close v`, `T_close = 0.20 s + 0.20 s (1 - aggression)`. The
//! lateral line move (Setup) is a sub-state of Pressure on straights. This fixture checks
//! that a faster attacker following a slower lead, with no scripted event, enters
//! Pressure, closes up to the close-up gap within two laps of the entry without losing its
//! own corner pace on the way, runs in the slipstream on a straight and does so without
//! contact. The setup is that of P5-1b to P5-1f.
//!
//! # Common setup (identical to P5-1b to P5-1f)
//!
//! - Track `assets/tracks/aoyama_ring.track.json`, vehicle `gt_proto_a`, the default World
//!   (aero wake on, traffic avoidance on). 240 Hz physics, 60 Hz decisions. The run lasts
//!   [`DURATION_S`] simulated seconds.
//! - `Rng::from_seed(RACE_SEED)`, one `driver_rng` per car in spawn order. No seed is ever
//!   retried. Every `DriverModel` is `DriverModel::balanced()` except the values below (and
//!   `error_rate = 0`). The lead has `pace` 0, the attacker `pace` 1; `braking_skill` and
//!   `cornering_skill` are 1 for both; the attacker has `aggression` 1 and
//!   `overtaking_skill` 1, the lead 0.5 each.
//! - Cars start at rest on the reference line at `s_from_sf_m` past the start/finish line,
//!   the lead 8 m ahead of the attacker.
//! - **No scripted event.** No Driver is overridden, no control is injected, no World lateral
//!   offset target is set.
//!
//! # Duration
//!
//! [`DURATION_S`] = 360 s (21600 decision ticks), up from the 120 s of P5-1b to P5-1f,
//! because the gap predicate allows two laps after the entry. From the P5-1f evidence one
//! lap takes about 105 s for the lead (it covered 3510 m in 90 s) and the attacker is no
//! slower; the Pressure entry needs 5 s of held-up evidence from the first Following tick
//! (in P5-1f the attacker was already in Assess at tick 135). 360 s covers an entry at
//! 140 s and the two laps after it (about 210 s) with margin. If the entry comes so late
//! that fewer than two laps remain, the predicate P2 is evaluated on the laps that remain
//! (it can fail for that reason; the duration is not changed).
//!
//! # Definitions (true track coordinates, evaluated after every decision tick)
//!
//! - `gap` = the true centre-to-centre gap `signed_delta_s(attacker.s, lead.s)` [m].
//! - `v` = the attacker's perceived speed (`Driver::perceived().speed`).
//! - `normal_target` = `MIN_GAP_M + intent.target_gap * v` with `intent.target_gap` the
//!   attacker's Decision time gap (`Driver::intent().target_gap`). Reported only.
//! - `g_close` = `MIN_GAP_M + T_close * v`, `T_close = PRESSURE_GAP_TIME_BASE_S +
//!   PRESSURE_GAP_TIME_SPAN_S * (1 - aggression)` with the attacker's `aggression` (1, so
//!   `T_close` = 0.20 s). The hold band is `gap <= g_close + HOLD_BAND_M`.
//! - A **Pressure tick** is a tick on which the attacker's belief phase is `Pressure` or its
//!   sub-state `Setup`. The **entry tick** is the first Pressure tick of the run.
//! - `D(t)`, the **distance since the entry**: the attacker's true station advance summed
//!   from the entry tick (`signed_delta_s` of the successive true stations), so that lap
//!   wrapping stays with the track. The **window** is the Pressure ticks with
//!   `D <= WINDOW_LAPS * track length`.
//! - The section of a tick is read from the reference speed profile
//!   (`World::racing_line().speed_profile()`, `v_at`) at the attacker's **true** station
//!   `s` on the tick: the section is `corner` when `v_at(s + PROFILE_STEP_M) <
//!   v_at(s) - PROFILE_DROP_EPS_MPS` (the profile is decreasing there: the braking zone and
//!   the corner up to the point where the profile stops decreasing), and `straight`
//!   otherwise. The step and tolerance are those of `engagement.rs` (`STRAIGHT_STEP_M`,
//!   `BRAKE_DROP_EPS_MPS`).
//! - **Free-air speed and ratio.** As in P5-1f: each car alone (its own `DriverModel` and
//!   `driver_rng`, spawned at its own `s_from_sf_m`, same World and racing line, wake on, no
//!   other car) is run until its unwrapped station reaches the start/finish line plus two
//!   track lengths; the free-air speed at a station is the true forward speed of the second
//!   lap, linearly interpolated in the station. On each Pressure tick
//!   `attacker_ratio = attacker true forward speed / the attacker's free-air speed at the
//!   attacker's true station`, `lead_ratio` likewise for the lead.
//!
//! # Predicates (all must hold; the fixture PASSES only if they do)
//!
//! - **P1 `PressureEntered`.** The attacker's belief is in `Pressure` or `Setup` on at
//!   least one tick.
//! - **P2 `ReachesCloseGap`.** On at least one Pressure tick of the window,
//!   `gap <= g_close + GAP_SLACK_M` (centre gap; `GAP_SLACK_M` = 5 m, the width of the
//!   Pressure hold band).
//! - **P3 `CornerPaceInPressure`.** The mean of `attacker_ratio` over the Pressure ticks
//!   with section `corner` and `gap > g_close + HOLD_BAND_M` is at least
//!   [`CORNER_RATIO_MIN`], and there is at least one such tick. *Operational definition,
//!   stated before the run:* Amendment 6 says "the attacker's corner speed ratio to its own
//!   free-air speed in Pressure is at least 0.95". Once the attacker is inside the hold band
//!   it is, by design of the Pressure rule, at the lead's speed, and the lead is a slower
//!   car; the ratio then measures the lead's pace and not whether Pressure takes the
//!   attacker's own pace away. The predicate therefore counts the corner ticks on which the
//!   hold term is not limiting (`v_hold` is `+inf` outside the band). The mean over all
//!   Pressure corner ticks is reported as well (**not** a predicate).
//! - **P4 `InSlipstreamOnStraight`.** The attacker's wake `cd_mult` (`World::aero_wake`) is
//!   below 1.0 on at least one Pressure tick with section `straight`.
//! - **P5 `NoContact`.** At no tick do the oriented bounding boxes of any two cars overlap,
//!   and no state is non-finite.
//! - **P6 `Repeatable`.** A second run gives the same trace digest.
//!
//! P2 to P5 are evaluated even when P1 fails (they then fail for lack of a Pressure tick,
//! except P5), but a failed P1 fails the fixture.
//!
//! # Evidence recorded (not predicates)
//!
//! The phase timeline of the attacker (tick, phase, opponent, mode, gap, speeds, free and
//! used target, held-up fraction); for every Pressure phase (a maximal run of Pressure
//! ticks) the first and last tick, the section at entry, the gap, `g_close`, the speeds,
//! the number of straight and corner ticks, the number of Setup sub-state ticks, the gap
//! trajectory every two seconds, the minimum gap, and how it ended (the phase after it,
//! the Decision mode, the true gap, and the counter changes: `pressure_exits_released`,
//! `beliefs_dropped`, `suppressed_ticks`); the first tick at which P2 held, with the time
//! and distance since the entry; the minimum `gap` over the Pressure ticks, overall and per
//! section; `cd_mult` over the Pressure ticks; the held-up fraction at the entry and at the
//! exit; the free-air speed ratios of both cars by section (`straight` / `corner`), for
//! all Pressure ticks, for the ticks outside the hold band and for the ticks inside it;
//! the number of ticks and the mean ratio in the three groups; the attacker's engagement
//! counters at the end.
//!
//! # Pre-registration note (facts known before this commit)
//!
//! No run of this fixture, and no run of the Amendment 6 behaviour in a World, was made
//! before this commit. What was known is the P5-1f result (`docs/phase-5-p5-1f-results.md`:
//! one Setup phase, the gap opening from 20 m to 36 m, the attacker at 0.948 of its own
//! free-air speed on the straight and 0.931 in the corner, the lead at about 1.00) and the
//! reachability diagnostic (4cc1db0: the attacker is 5.6% faster in free air, mostly
//! through corner speed). The setup and seed of P5-1f are kept; `HOLD_BAND_M` and
//! `GAP_SLACK_M` are the 5 m of the Pressure rule; the 0.95 of P3 and the two laps of P2
//! are those of Amendment 6. It is not known whether closing up in every section lets the
//! attacker reach the close-up gap; Amendment 6 item 5 says what follows if it does not.

pub const RACE_SEED: u64 = 0x5100_0002;
/// Simulated duration of the run [s].
pub const DURATION_S: f64 = 360.0;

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

/// `MIN_GAP_M` of `crates/sim-driver/src/decision.rs` [m].
pub const MIN_GAP_M: f64 = 6.0;
/// `T_close` base [s] (Amendment 6 item 2): `T_close = base + span * (1 - aggression)`.
pub const PRESSURE_GAP_TIME_BASE_S: f64 = 0.20;
/// `T_close` aggression span [s].
pub const PRESSURE_GAP_TIME_SPAN_S: f64 = 0.20;
/// Half-width of the Pressure hold band above `g_close` [m].
pub const HOLD_BAND_M: f64 = 5.0;
/// Slack on the close-up gap in P2 [m].
pub const GAP_SLACK_M: f64 = 5.0;
/// Laps after the entry in which P2 must hold.
pub const WINDOW_LAPS: f64 = 2.0;
/// Minimum mean corner ratio to the own free-air speed in P3.
pub const CORNER_RATIO_MIN: f64 = 0.95;
/// Scan step of the section test [m] (`STRAIGHT_STEP_M` of `engagement.rs`).
pub const PROFILE_STEP_M: f64 = 5.0;
/// Decrease of the profile over the step that marks a corner [m/s]
/// (`BRAKE_DROP_EPS_MPS` of `engagement.rs`).
pub const PROFILE_DROP_EPS_MPS: f64 = 1.0e-6;
