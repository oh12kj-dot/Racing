//! Pit race control (Phase 6B, `docs/phase-6b-pits.md` section 6).
//!
//! Pure logic on read-only inputs: no `World`, no `ControlInput`. The wiring layer translates
//! its calls and releases, as with blue flags. Violations are recorded and judged; they never
//! touch the classification (invariant 7).

use sim_math::Rng;
use sim_track::{BoxClass, PitLaneDef};

/// The pit rules of a race.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitRules {
    /// The mandatory window opens [s after green].
    pub window_open_s: f64,
    /// The mandatory window closes [s after green].
    pub window_close_s: f64,
    /// Minimum stationary time [s].
    pub min_stationary_s: f64,
    /// A car is called when it passes this `s` on the lap it is due [m].
    pub call_s: f64,
    /// Decision ticks per second.
    pub ticks_per_s: f64,
}

/// Near the end of the window a car is called even if its planned lap has not come [s]. The
/// strategist (`strategy.rs`) plans against the same margin.
pub(crate) const WINDOW_LAST_CALL_MARGIN_S: f64 = 150.0;
/// The call gate's length after `call_s` [m].
const CALL_GATE_M: f64 = 200.0;
/// The crew's release: the lane must be clear this far behind the box [m] ...
const RELEASE_BEHIND_M: f64 = 40.0;
/// ... and this far ahead of it [m] ...
const RELEASE_AHEAD_M: f64 = 5.0;
/// ... from this far inside the fast lane [m], across the lane and the bays (Amendment 2).
const RELEASE_LANE_HALF_M: f64 = 2.5;
/// The pit call ends this far after the exit road (Amendment 2): the exit give-way may still be
/// holding the car off the line there [m].
const DONE_AFTER_ROAD_M: f64 = 300.0;
/// Stationary this long outside the box while called is a violation [s].
const STOPPED_OUTSIDE_S: f64 = 5.0;
/// Standing still [m/s].
const STOPPED_MPS: f64 = 0.1;
/// A released car counts as moving for this long even if it stands [ticks].
const RELEASED_ROLLING_TICKS: u64 = 300;
/// Past the box by more than this while called, the stop is over [m].
const PAST_BOX_M: f64 = 5.0;
/// Near the box: within this along the lane [m].
const NEAR_BOX_M: f64 = 5.0;
/// An off-mark stop takes this much longer: the crew moves its equipment [s].
const OFF_MARK_EXTRA_S: f64 = 3.0;
/// A stop not released this long after first entering the limit zone is released at once [s].
const STOP_DEADLINE_S: f64 = 180.0;
/// A called car that has not reached the limit zone this long after its call wants retiring [s]
/// (contract section 16.3).
const REACH_ZONE_DEADLINE_S: f64 = 180.0;
/// Released and moved less than `STUCK_MOVE_M` for this long: the car is stuck [s].
const STUCK_S: f64 = 60.0;
const STUCK_MOVE_M: f64 = 0.5;
/// After a release, a car this close alongside is an unsafe release: along [m] ...
const UNSAFE_DS_M: f64 = 5.0;
/// ... across [m] ...
const UNSAFE_DT_M: f64 = 2.2;
/// ... for this long after the release [s].
const UNSAFE_WATCH_S: f64 = 3.0;

/// The plan of a field's stops. A placeholder for 6C: randomness acts on the cause (the lap
/// called, the crew's time), from its own series.
#[derive(Clone, Debug, PartialEq)]
pub struct PitPlan {
    /// The lap count from which each car is due.
    pub stop_lap: Vec<u32>,
    /// Each car's tyre change time [s].
    pub tyre_time_s: Vec<f64>,
    /// Each car's box index.
    pub box_index: Vec<u32>,
}

impl PitPlan {
    /// Draws the plan of `n` cars: a stop lap uniform over `laps.0..=laps.1` and a tyre time
    /// normal(24, 1.5) clamped to 20..32 s, each car from its own series of `race`.
    pub fn for_field(race: &Rng, n: usize, laps: (u32, u32)) -> PitPlan {
        let mut stop_lap = Vec::with_capacity(n);
        let mut tyre_time_s = Vec::with_capacity(n);
        for i in 0..n {
            let mut r = race.derive(&format!("pit:{i:02}"));
            stop_lap.push(r.range_i64(i64::from(laps.0), i64::from(laps.1)) as u32);
            tyre_time_s.push(r.normal(24.0, 1.5).clamp(20.0, 32.0));
        }
        PitPlan {
            stop_lap,
            tyre_time_s,
            box_index: (0..n as u32).collect(),
        }
    }
}

/// One car's input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitCarInput {
    /// Completed laps.
    pub laps: u32,
    /// Centreline `s` [m].
    pub s: f64,
    /// Lateral `t` [m].
    pub t: f64,
    /// Forward speed [m/s].
    pub speed: f64,
    /// Services completed by the vehicle.
    pub services_done: u32,
    /// The car has retired.
    pub retired: bool,
}

/// A car's state in the pit procedure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PitState {
    /// Not called yet.
    Out,
    /// Called, on the way to and in the box.
    Called,
    /// Released, on the way out.
    Released,
    /// Stop complete and back on the racing line.
    Done,
    /// Retired without completing the stop.
    Dnf,
}

/// A recorded violation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PitViolation {
    /// Above the limit in the zone.
    Speeding,
    /// Called outside the window.
    MissedWindow,
    /// A car alongside just after the release.
    UnsafeRelease,
    /// Stationary near the box, not in it, while called.
    StoppedOutsideBox,
    /// The stop ended without service.
    StopUnserved,
}

/// How a stop ended (`docs/phase-6b-pit-procedure.md` section 7.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopOutcome {
    /// Served on its mark.
    Served,
    /// Served in its own box, off the mark.
    ServedOffMark,
    /// Left without service.
    Unserved,
}

#[derive(Clone, Debug)]
struct Car {
    state: PitState,
    called_tick: Option<u64>,
    stationary_from: Option<u64>,
    stationary_ticks: u64,
    released_tick: Option<u64>,
    services_at_call: u32,
    stopped_outside_ticks: u64,
    stops: u32,
    max_zone_speed: f64,
    zone_entered: Option<u64>,
    entry_lap: Option<u32>,
    first_entry_lap: Option<u32>,
    outcome: Option<StopOutcome>,
    forced: bool,
    progress_s: f64,
    progress_tick: u64,
    wants_retire: bool,
    /// The controller's paused total at the call, at the zone entry and at the last progress
    /// (6B Open 10: the deadlines count only time in which the race runs).
    paused_at_call: u64,
    paused_at_zone: u64,
    paused_at_progress: u64,
    /// An UnsafeRelease was reported for the current release (at most one per release).
    unsafe_reported: bool,
}

/// Which cars may be called and how the call window is measured.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PitCallPolicy {
    /// Preserve the original lap plan and wall-clock fallback.
    #[default]
    Legacy,
    /// No automatic pit calls, regardless of the race clock.
    Disabled,
    /// One compulsory entry between the first and last active racing laps.
    Laps {
        /// Earliest permitted active lap.
        first: u32,
        /// Latest permitted active lap, inclusive.
        last: u32,
    },
    /// The same window, but a car enters only when its team calls it, once at most. Staying out,
    /// or failing to stop, is no violation.
    Optional {
        /// Earliest permitted active lap.
        first: u32,
        /// Latest permitted active lap, inclusive.
        last: u32,
    },
}

impl PitCallPolicy {
    /// The first and last lap of a stop, for the policies that count laps.
    pub fn window(self) -> Option<(u32, u32)> {
        match self {
            PitCallPolicy::Laps { first, last } | PitCallPolicy::Optional { first, last } => {
                Some((first, last))
            }
            PitCallPolicy::Legacy | PitCallPolicy::Disabled => None,
        }
    }
}

/// Pit race control of a field.
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub struct PitControl {
    def: PitLaneDef,
    rules: PitRules,
    plan: PitPlan,
    /// Per car: the classes of a race have their own windows.
    policy: Vec<PitCallPolicy>,
    /// Per car: the least time standing in the box [s].
    min_stationary_s: Vec<f64>,
    anticipate_fast_lane: bool,
    swept_release_forecast: bool,
    accelerating_pit_traffic: Vec<bool>,
    motion_sample: Option<(u64, Vec<PitCarInput>)>,
    prior_motion: Option<(u64, Vec<PitCarInput>)>,
    advanced_laps: std::collections::BTreeSet<u32>,
    length: f64,
    cars: Vec<Car>,
    violations: Vec<(u64, usize, PitViolation)>,
    /// Ticks so far in which the race did not run ([`PitControl::update_running`]).
    paused: u64,
    last_tick: Option<u64>,
}

impl PitControl {
    /// A control for the field in `plan`.
    pub fn new(def: PitLaneDef, rules: PitRules, plan: PitPlan, length: f64) -> PitControl {
        let n = plan.stop_lap.len();
        PitControl {
            def,
            rules,
            plan,
            policy: vec![PitCallPolicy::Legacy; n],
            min_stationary_s: vec![rules.min_stationary_s; n],
            anticipate_fast_lane: false,
            swept_release_forecast: false,
            accelerating_pit_traffic: vec![false; n],
            motion_sample: None,
            prior_motion: None,
            advanced_laps: std::collections::BTreeSet::new(),
            length,
            cars: vec![
                Car {
                    state: PitState::Out,
                    called_tick: None,
                    stationary_from: None,
                    stationary_ticks: 0,
                    released_tick: None,
                    services_at_call: 0,
                    stopped_outside_ticks: 0,
                    stops: 0,
                    max_zone_speed: 0.0,
                    zone_entered: None,
                    entry_lap: None,
                    first_entry_lap: None,
                    outcome: None,
                    forced: false,
                    progress_s: 0.0,
                    progress_tick: 0,
                    wants_retire: false,
                    paused_at_call: 0,
                    paused_at_zone: 0,
                    paused_at_progress: 0,
                    unsafe_reported: false,
                };
                n
            ],
            violations: Vec::new(),
            paused: 0,
            last_tick: None,
        }
    }

    /// Select the automatic-call policy before the race starts.
    pub fn set_call_policy(&mut self, policy: PitCallPolicy) {
        self.policy.fill(policy);
    }

    /// The rules of the cars of one class, where the classes differ: the window, the least time
    /// standing in the box [s], and [`PitControl::set_accelerating_pit_traffic`].
    pub fn set_class_rules(
        &mut self,
        cars: std::ops::Range<usize>,
        policy: PitCallPolicy,
        min_stationary_s: f64,
        accelerating_traffic: bool,
    ) {
        self.policy[cars.clone()].fill(policy);
        self.min_stationary_s[cars.clone()].fill(min_stationary_s);
        self.accelerating_pit_traffic[cars].fill(accelerating_traffic);
    }

    /// Wait for a sufficiently long gap to pull from the box into the fast lane.
    pub fn set_fast_lane_release_forecast(&mut self, enabled: bool) {
        self.anticipate_fast_lane = enabled;
    }

    /// Select a spatiotemporal bay-exit forecast instead of the gap heuristic.
    /// This switch is independent of the legacy fast-lane headway setting.
    pub fn set_swept_release_forecast(&mut self, enabled: bool) {
        self.swept_release_forecast = enabled;
        self.motion_sample = None;
        self.prior_motion = None;
    }

    /// Use a speed-limited acceleration sweep for Formula fast-lane traffic.
    pub fn set_accelerating_pit_traffic(&mut self, enabled: bool) {
        self.accelerating_pit_traffic.fill(enabled);
    }

    /// Active racing lap when the car first reached the actual pit lane.
    pub fn entry_lap(&self, i: usize) -> Option<u32> {
        self.cars[i].first_entry_lap.or(self.cars[i].entry_lap)
    }

    /// Entry of the current cycle, distinct from the first mandatory entry.
    pub fn current_entry_lap(&self, i: usize) -> Option<u32> {
        self.cars[i].entry_lap
    }

    /// Is a car within the normal pit call gate before the entry ramp?
    pub fn at_call_gate(&self, s: f64) -> bool {
        sim_math::wrap_periodic(s - self.rules.call_s, self.length) <= CALL_GATE_M
    }

    /// Offer one extra early strategic call per lap while the normal groups
    /// are staggered. The last lap remains a hard deadline. This never
    /// changes an active call, requests a second stop, or overrides the gate.
    pub fn advance_for_strategy(&mut self, i: usize, lap: u32, s: f64) -> bool {
        let PitCallPolicy::Laps { first, last } = self.policy[i] else {
            return false;
        };
        if !self.at_call_gate(s)
            || !(first..last).contains(&lap)
            || self.advanced_laps.contains(&lap)
            || self.cars[i].state != PitState::Out
            || self.plan.stop_lap[i] <= lap
        {
            return false;
        }
        self.plan.stop_lap[i] = lap;
        self.advanced_laps.insert(lap);
        true
    }

    /// Accept an independent team's call at the legal gate. The controller still
    /// owns entry, service and release, and the deadline remains the last lap.
    pub fn call_for_team_strategy(&mut self, i: usize, lap: u32, s: f64) -> bool {
        let Some((first, last)) = self.policy.get(i).and_then(|p| p.window()) else {
            return false;
        };
        if !self.at_call_gate(s)
            || !(first..=last).contains(&lap)
            || self
                .cars
                .get(i)
                .is_none_or(|car| car.state != PitState::Out)
        {
            return false;
        }
        self.plan.stop_lap[i] = lap;
        true
    }

    /// Begin a further optional cycle only at a legal gate after the previous served stop.
    /// The caller owns the race-length and benefit checks. No old caller invokes this.
    pub fn begin_extra_cycle(&mut self, i: usize, lap: u32, race_laps: u32, s: f64) -> bool {
        if race_laps < 10 || lap >= race_laps || !self.at_call_gate(s) {
            return false;
        }
        let Some(car) = self.cars.get_mut(i) else {
            return false;
        };
        if car.state != PitState::Done
            || car.wants_retire
            || car.stops == 0
            || car.stops >= 3
            || car.entry_lap.is_none_or(|previous| previous >= lap)
        {
            return false;
        }
        let stops = car.stops;
        let first_entry_lap = car.first_entry_lap.or(car.entry_lap);
        let max_zone_speed = car.max_zone_speed;
        *car = Car {
            state: PitState::Out,
            called_tick: None,
            stationary_from: None,
            stationary_ticks: 0,
            released_tick: None,
            services_at_call: 0,
            stopped_outside_ticks: 0,
            stops,
            max_zone_speed,
            zone_entered: None,
            entry_lap: None,
            first_entry_lap,
            outcome: None,
            forced: false,
            progress_s: 0.0,
            progress_tick: 0,
            wants_retire: false,
            paused_at_call: 0,
            paused_at_zone: 0,
            paused_at_progress: 0,
            unsafe_reported: false,
        };
        // Only the first cycle was the mandatory window. Further calls remain optional.
        self.policy[i] = PitCallPolicy::Optional {
            first: lap,
            last: lap,
        };
        self.plan.stop_lap[i] = lap;
        true
    }

    /// The box of car `i`: `(box_s, box_offset_m from the fast lane)`.
    pub fn box_of(&self, i: usize) -> (f64, f64) {
        (
            self.def.box_s(self.plan.box_index[i], self.length),
            self.def.box_t - self.def.lane_t,
        )
    }

    /// One tick of a running race: [`PitControl::update_running`] with `running == true`.
    pub fn update(&mut self, tick: u64, green_tick: Option<u64>, cars: &[PitCarInput]) {
        self.update_running(tick, green_tick, true, cars);
    }

    /// One tick. `green_tick` is the green flag's tick, `None` before it. `running` is whether
    /// the race runs (`RaceState::Green`). While it does not (all cars held), the deadlines
    /// (reaching the zone, the stop, stuck after the release) and the stopped-outside count do
    /// not advance (6B Open 10). With `running` always true this is the earlier rule, bit for bit.
    pub fn update_running(
        &mut self,
        tick: u64,
        green_tick: Option<u64>,
        running: bool,
        cars: &[PitCarInput],
    ) {
        let Some(green) = green_tick else {
            return;
        };
        assert_eq!(
            cars.len(),
            self.cars.len(),
            "PitControl::update_running: car count mismatch with PitControl::new"
        );
        if !running {
            self.paused += tick.saturating_sub(self.last_tick.unwrap_or(tick));
        }
        self.last_tick = Some(tick);
        let paused = self.paused;
        let t_s = tick.saturating_sub(green) as f64 / self.rules.ticks_per_s;
        if self.swept_release_forecast && running {
            // Fixed sampling window filters frame jitter. Decisions use the
            // complete previous snapshot, never the car-loop iteration order.
            let interval = (0.25 * self.rules.ticks_per_s).ceil() as u64;
            if self
                .motion_sample
                .as_ref()
                .is_none_or(|(t, _)| tick.saturating_sub(*t) >= interval)
            {
                self.prior_motion = self.motion_sample.replace((tick, cars.to_vec()));
            }
        }

        for i in 0..self.cars.len() {
            let c = cars[i];
            let d_call = sim_math::wrap_periodic(c.s - self.rules.call_s, self.length);
            let d_box = {
                let (box_s, _) = self.box_of(i);
                sim_math::signed_delta_periodic(c.s, box_s, self.length)
            };
            let policy = self.policy[i];
            let state = self.cars[i].state;
            if c.retired && state != PitState::Done {
                self.cars[i].state = PitState::Dnf;
                continue;
            }
            // An optional call may be passed by on the track beside the lane: no speeding there.
            let passing_by = state == PitState::Called
                && matches!(policy, PitCallPolicy::Optional { .. })
                && self.cars[i].entry_lap.is_none();
            if matches!(state, PitState::Called | PitState::Released)
                && !passing_by
                && self.def.in_limit_zone(c.s, self.length)
            {
                let car = &mut self.cars[i];
                car.max_zone_speed = car.max_zone_speed.max(c.speed);
                if c.speed > self.def.limit_mps {
                    self.violations.push((tick, i, PitViolation::Speeding));
                }
            }
            match state {
                PitState::Out => {
                    let due = match policy {
                        PitCallPolicy::Legacy => {
                            t_s >= self.rules.window_open_s
                                && (c.laps >= self.plan.stop_lap[i]
                                    || t_s >= self.rules.window_close_s - WINDOW_LAST_CALL_MARGIN_S)
                        }
                        PitCallPolicy::Disabled => false,
                        PitCallPolicy::Laps { first, last } => {
                            if c.laps > last && running {
                                self.violations.push((tick, i, PitViolation::MissedWindow));
                                self.cars[i].wants_retire = true;
                                self.cars[i].state = PitState::Dnf;
                            }
                            running
                                && (first..=last).contains(&c.laps)
                                && c.laps >= self.plan.stop_lap[i].clamp(first, last)
                        }
                        // Only the lap its team named; a missed call is not made up for.
                        PitCallPolicy::Optional { first, last } => {
                            running
                                && (first..=last).contains(&c.laps)
                                && c.laps == self.plan.stop_lap[i]
                        }
                    };
                    if due && d_call <= CALL_GATE_M {
                        if policy == PitCallPolicy::Legacy && t_s > self.rules.window_close_s {
                            self.violations.push((tick, i, PitViolation::MissedWindow));
                        }
                        let car = &mut self.cars[i];
                        car.state = PitState::Called;
                        car.called_tick = Some(tick);
                        car.paused_at_call = paused;
                        car.services_at_call = c.services_done;
                    }
                }
                PitState::Called => {
                    let (box_s, _) = self.box_of(i);
                    let class = self.def.box_class(c.s, c.t, box_s, self.length);
                    let in_box = class != BoxClass::Outside;
                    let stopped = c.speed < STOPPED_MPS;
                    let ds = -d_box;
                    let per_s = self.rules.ticks_per_s;
                    let actual_lane = self.def.contains(c.s, c.t, self.length)
                        && (c.t - self.def.lane_t).abs() <= self.def.lane_half_width;
                    if self.cars[i].entry_lap.is_none()
                        && actual_lane
                        && self.def.lane_weight(c.s, self.length) > 0.
                        && (self.def.in_limit_zone(c.s, self.length)
                            || c.t > self.def.entry_join_t + self.def.lane_half_width * 0.5)
                    {
                        self.cars[i].entry_lap = Some(c.laps);
                        if self.cars[i].first_entry_lap.is_none() {
                            self.cars[i].first_entry_lap = Some(c.laps);
                        }
                    }
                    if matches!(policy, PitCallPolicy::Laps { last, .. } if c.laps > last)
                        && self.cars[i].entry_lap.is_none()
                        && running
                    {
                        self.violations.push((tick, i, PitViolation::MissedWindow));
                        self.cars[i].wants_retire = true;
                        self.cars[i].state = PitState::Dnf;
                        continue;
                    }
                    // An optional call is withdrawn once the car, still on the track, is past its box
                    // or its lap. Until it is in the lane, no rule of the stop applies to it.
                    if matches!(policy, PitCallPolicy::Optional { .. })
                        && self.cars[i].entry_lap.is_none()
                    {
                        let car = &mut self.cars[i];
                        let held = paused - car.paused_at_call;
                        let late = car.called_tick.is_some_and(|k| {
                            tick.saturating_sub(k).saturating_sub(held) as f64
                                >= REACH_ZONE_DEADLINE_S * per_s
                        });
                        if running && (late || ds > 0.0 || c.laps > self.plan.stop_lap[i]) {
                            car.state = PitState::Done;
                        }
                        continue;
                    }
                    if self.def.in_limit_zone(c.s, self.length)
                        && self.cars[i].zone_entered.is_none()
                        && (policy.window().is_none() || actual_lane)
                    {
                        self.cars[i].zone_entered = Some(tick);
                        self.cars[i].paused_at_zone = paused;
                    }
                    let car = &mut self.cars[i];
                    let held_since_call = paused - car.paused_at_call;
                    if car.zone_entered.is_none()
                        && car.called_tick.is_some_and(|k| {
                            tick.saturating_sub(k).saturating_sub(held_since_call) as f64
                                >= REACH_ZONE_DEADLINE_S * per_s
                        })
                    {
                        if matches!(policy, PitCallPolicy::Optional { .. }) {
                            car.state = PitState::Done;
                            continue;
                        }
                        car.wants_retire = true;
                    }
                    if stopped && in_box {
                        let car = &mut self.cars[i];
                        car.stationary_from.get_or_insert(tick);
                        car.stationary_ticks += 1;
                    }
                    let near_outside = stopped && !in_box && ds.abs() <= NEAR_BOX_M;
                    self.cars[i].stopped_outside_ticks = if near_outside {
                        self.cars[i].stopped_outside_ticks + u64::from(running)
                    } else {
                        0
                    };
                    let car = &self.cars[i];
                    let service_done = c.services_done > car.services_at_call;
                    let need_s = self.min_stationary_s[i]
                        + if class == BoxClass::OffMark {
                            OFF_MARK_EXTRA_S
                        } else {
                            0.0
                        };
                    let waited = car.stationary_ticks as f64 >= need_s * per_s;
                    let served = |class: BoxClass| {
                        if class == BoxClass::OnMark {
                            StopOutcome::Served
                        } else {
                            StopOutcome::ServedOffMark
                        }
                    };
                    let held_since_zone = paused - car.paused_at_zone;
                    let deadline = car.zone_entered.is_some_and(|z| {
                        tick.saturating_sub(z).saturating_sub(held_since_zone) as f64
                            >= STOP_DEADLINE_S * per_s
                    });
                    if stopped && in_box && service_done && waited && self.lane_clear(i, tick, cars)
                    {
                        self.release(i, tick, c.s, served(class));
                    } else if car.stopped_outside_ticks as f64 >= STOPPED_OUTSIDE_S * per_s {
                        self.violations
                            .push((tick, i, PitViolation::StoppedOutsideBox));
                        self.violations.push((tick, i, PitViolation::StopUnserved));
                        self.release(i, tick, c.s, StopOutcome::Unserved);
                    } else if ds > PAST_BOX_M {
                        self.violations.push((tick, i, PitViolation::StopUnserved));
                        self.release(i, tick, c.s, StopOutcome::Unserved);
                    } else if deadline {
                        let outcome = if service_done {
                            served(class)
                        } else {
                            self.violations.push((tick, i, PitViolation::StopUnserved));
                            StopOutcome::Unserved
                        };
                        self.release(i, tick, c.s, outcome);
                        self.cars[i].forced = true;
                    }
                }
                PitState::Released => {
                    if let Some(released) = self.cars[i].released_tick {
                        let watch = (UNSAFE_WATCH_S * self.rules.ticks_per_s) as u64;
                        // At most one report per release; `released_tick` stays the release's
                        // own tick (6B Open 2).
                        if !self.cars[i].unsafe_reported
                            && tick.saturating_sub(released) <= watch
                            && self.car_alongside(i, cars)
                        {
                            self.cars[i].unsafe_reported = true;
                            self.violations.push((tick, i, PitViolation::UnsafeRelease));
                        }
                    }
                    let car = &mut self.cars[i];
                    if (c.s - car.progress_s).abs() >= STUCK_MOVE_M {
                        car.progress_s = c.s;
                        car.progress_tick = tick;
                        car.paused_at_progress = paused;
                    } else if tick
                        .saturating_sub(car.progress_tick)
                        .saturating_sub(paused - car.paused_at_progress)
                        as f64
                        >= STUCK_S * self.rules.ticks_per_s
                    {
                        car.wants_retire = true;
                    }
                    let past_road = sim_math::wrap_periodic(c.s - self.def.exit_end_s, self.length);
                    if !self.def.on_road(c.s, self.length)
                        && d_call > CALL_GATE_M
                        && past_road >= DONE_AFTER_ROAD_M
                    {
                        if matches!(policy, PitCallPolicy::Laps { .. }) && car.stops != 1 {
                            car.wants_retire = true;
                            car.state = PitState::Dnf;
                        } else {
                            car.state = PitState::Done;
                        }
                    }
                }
                PitState::Done | PitState::Dnf => {}
            }
        }
    }

    fn release(&mut self, i: usize, tick: u64, s: f64, outcome: StopOutcome) {
        let car = &mut self.cars[i];
        car.state = PitState::Released;
        car.released_tick = Some(tick);
        car.unsafe_reported = false;
        car.outcome = Some(outcome);
        car.progress_s = s;
        car.progress_tick = tick;
        car.paused_at_progress = self.paused;
        if outcome != StopOutcome::Unserved {
            car.stops += 1;
        }
    }

    fn lane_clear(&self, i: usize, tick: u64, cars: &[PitCarInput]) -> bool {
        let (box_s, _) = self.box_of(i);
        cars.iter().enumerate().all(|(j, o)| {
            if j == i || o.retired {
                return true;
            }
            let d = sim_math::signed_delta_periodic(box_s, o.s, self.length);
            // Only a moving car can be released into; a car standing is waiting and holding for
            // it could deadlock (Amendment 1). The band covers the lane and the bays, and a car
            // already released counts as moving before it rolls (Amendment 2).
            let in_band = o.t >= self.def.lane_t - RELEASE_LANE_HALF_M
                && o.t <= self.def.box_t + self.def.bay_half_width;
            // A released car counts as moving before it rolls, not for good: one that stands holds
            // no release, or it and a car it waits for would wait for each other.
            let rolling_soon = self.cars[j].state == PitState::Released
                && self.cars[j]
                    .released_tick
                    .is_some_and(|r| tick.saturating_sub(r) <= RELEASED_ROLLING_TICKS);
            if !self.swept_release_forecast {
                let rear = if self.anticipate_fast_lane {
                    RELEASE_BEHIND_M.max(o.speed.min(self.def.limit_mps) * 4.1 + 6.0)
                } else {
                    RELEASE_BEHIND_M
                };
                return !(in_band
                    && (o.speed > STOPPED_MPS || rolling_soon)
                    && d >= -rear
                    && d <= RELEASE_AHEAD_M);
            }
            if !o.s.is_finite() || !o.t.is_finite() || !o.speed.is_finite() {
                return false;
            }
            // Reserve a recently released box even if its driver has not yet
            // moved. Older stationary cars remain non-blocking to avoid a
            // mutual hold, except for a physical obstruction in our bay.
            if rolling_soon && in_band && (-40.0..=22.0).contains(&d) {
                return false;
            }
            // Moving cars outside the reservation still get a swept-path test.
            if o.speed <= STOPPED_MPS {
                return !(d.abs() < 5.0 && (o.t - cars[i].t).abs() < 2.4);
            }
            let trend = self.prior_motion.as_ref().and_then(|(stamp, frame)| {
                let dt = tick.saturating_sub(*stamp) as f64 / self.rules.ticks_per_s;
                let previous = frame.get(j)?;
                (dt >= 0.2 && dt <= 0.8 && previous.t.is_finite()).then(|| (o.t - previous.t) / dt)
            });
            // Cars outside the pit road other than plausible approaches must
            // not block merely because they are moving on the main circuit.
            let bias = trend.unwrap_or(0.0).clamp(-2.0, 2.0);
            if o.t < self.def.lane_t - 3.4 && !(bias > 0.45 && o.t > self.def.lane_t - 5.0) {
                return true;
            }
            if o.t > self.def.box_t + self.def.bay_half_width + 1.2 {
                return true;
            }
            let speed = o.speed.max(0.0);
            let acceleration = self
                .prior_motion
                .as_ref()
                .and_then(|(stamp, frame)| {
                    let dt = tick.saturating_sub(*stamp) as f64 / self.rules.ticks_per_s;
                    let previous = frame.get(j)?;
                    (dt >= 0.2 && dt <= 0.8 && previous.speed.is_finite())
                        .then_some((speed - previous.speed) / dt)
                })
                .unwrap_or(0.0);
            // Swept envelopes over each 0.15 s interval, expanded for body
            // length/width, acceleration error and launch/steering variation.
            // Preserve a tail gap while ego accelerates after reaching the lane.
            !(0..32).any(|k| {
                let t = k as f64 * 0.15;
                let end = t + 0.15;
                let ego_lo = (0.5 * 1.65 * (t - 0.35).max(0.0).powi(2)).min(t * 8.5);
                let ego_hi = (0.5 * 3.1 * end * end).min(end * 12.0);
                let other_lo = d + (speed * t - 0.50 * t * t).max(0.0);
                let other_hi = d + if self.accelerating_pit_traffic[j]
                    && self.cars[j].state == PitState::Released
                    && d < 0.0
                    && acceleration > 1.0
                    // This rate model describes acceleration along the fast lane,
                    // not another car still turning out of a bay.
                    && (o.t - self.def.lane_t).abs() <= sim_track::pit::BAY_HANDBACK_LATERAL_M
                {
                    // The fast-lane limiter caps speed, not displacement above
                    // coasting. Integrate the same launch acceleration envelope
                    // as the exiting car, then coast at the pit limit.
                    let a = (acceleration + 2.0).clamp(3.1, 6.0);
                    let limit = self.def.limit_mps.max(speed);
                    let accelerating = end.min((limit - speed) / a);
                    let limited = speed * accelerating
                        + 0.5 * a * accelerating * accelerating
                        + limit * (end - accelerating);
                    // Preserve every potential overlap already seen by the original sweep.
                    limited.max(speed * end + (0.55 * end * end).min(7.0))
                } else {
                    speed * end + (0.55 * end * end).min(7.0)
                };
                let longitudinal = other_hi + 5.8 >= ego_lo && other_lo - 5.8 <= ego_hi;
                let lane = self.def.lane_t;
                let bay = cars[i].t;
                let toward_lane = |clock: f64, duration: f64| {
                    bay + (lane - bay) * (clock / duration).clamp(0.0, 1.0)
                };
                let ego_t1 = toward_lane(end, 1.9);
                let ego_t2 = toward_lane((t - 0.35).max(0.0), 3.7);
                let predicted = o.t + bias * (t + 0.075).min(1.2);
                let uncertainty = if trend.is_some() {
                    0.45 + 0.27 * end
                } else {
                    0.7 + 0.30 * end
                };
                let lateral = predicted + uncertainty + 2.15 >= ego_t1.min(ego_t2)
                    && predicted - uncertainty - 2.15 <= ego_t1.max(ego_t2);
                longitudinal && lateral
            })
        })
    }

    fn car_alongside(&self, i: usize, cars: &[PitCarInput]) -> bool {
        let me = cars[i];
        cars.iter().enumerate().any(|(j, o)| {
            if j == i || o.retired {
                return false;
            }
            let d = sim_math::wrap_periodic(o.s - me.s, self.length);
            let d = d.min(self.length - d);
            d <= UNSAFE_DS_M && (o.t - me.t).abs() <= UNSAFE_DT_M && o.speed > STOPPED_MPS
        })
    }

    /// Sets the lap from which a car is due: a strategist's box call (Phase 6C). The window and
    /// the last call stay as they are.
    pub fn set_stop_lap(&mut self, i: usize, lap: u32) {
        if self.policy[i] == PitCallPolicy::Legacy {
            self.plan.stop_lap[i] = lap;
        }
    }

    /// The tick a called car first entered the limit zone.
    pub fn zone_entered_tick(&self, i: usize) -> Option<u64> {
        self.cars[i].zone_entered
    }

    /// Calls car `i` now, wherever it is (fixtures that start a car near its box).
    pub fn call_now(&mut self, i: usize, tick: u64, services_done: u32) {
        let car = &mut self.cars[i];
        car.state = PitState::Called;
        car.called_tick = Some(tick);
        car.services_at_call = services_done;
    }

    /// How the car's stop ended, once it has.
    pub fn outcome(&self, i: usize) -> Option<StopOutcome> {
        self.cars[i].outcome
    }

    /// Whether the car was released by the stop's deadline.
    pub fn forced_release(&self, i: usize) -> bool {
        self.cars[i].forced
    }

    /// Whether the car is stuck after its release and should be retired.
    pub fn wants_retire(&self, i: usize) -> bool {
        self.cars[i].wants_retire
    }

    /// The car's state.
    pub fn state(&self, i: usize) -> PitState {
        self.cars[i].state
    }

    /// Whether the car holds a pit call (called or on the way out).
    pub fn is_called(&self, i: usize) -> bool {
        matches!(self.cars[i].state, PitState::Called | PitState::Released)
    }

    /// Whether the crew has released the car.
    pub fn is_released(&self, i: usize) -> bool {
        self.cars[i].state == PitState::Released
    }

    /// Completed stops of the car.
    pub fn stops(&self, i: usize) -> u32 {
        self.cars[i].stops
    }

    /// The tick the car was released.
    pub fn released_tick(&self, i: usize) -> Option<u64> {
        self.cars[i].released_tick
    }

    /// The tick the car was called.
    pub fn called_tick(&self, i: usize) -> Option<u64> {
        self.cars[i].called_tick
    }

    /// Stationary time in the box [s].
    pub fn stationary_s(&self, i: usize) -> f64 {
        self.cars[i].stationary_ticks as f64 / self.rules.ticks_per_s
    }

    /// Largest speed in the limit zone while called [m/s].
    pub fn max_zone_speed(&self, i: usize) -> f64 {
        self.cars[i].max_zone_speed
    }

    /// The car's crew time from the plan [s].
    pub fn tyre_time_s(&self, i: usize) -> f64 {
        self.plan.tyre_time_s[i]
    }

    /// Every recorded violation as `(tick, car, kind)`.
    pub fn violations(&self) -> &[(u64, usize, PitViolation)] {
        &self.violations
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const L: f64 = 4138.0;

    fn def() -> PitLaneDef {
        PitLaneDef {
            entry_start_s: 3660.0,
            limit_start_s: 3780.0,
            limit_end_s: 120.0,
            exit_end_s: 520.0,
            entry_join_t: 6.0,
            exit_join_t: -6.5,
            lane_t: 15.0,
            lane_half_width: 3.5,
            box_first_s: 3790.0,
            box_spacing_m: 15.0,
            box_count: 24,
            box_t: 20.0,
            bay_half_width: 2.5,
            garage_front_t: None,
            bay_lead_m: 25.0,
            limit_mps: 16.6667,
            cap_mps: 16.0,
            cap_lead_m: 20.0,
            entry_decel_mps2: 8.0,
        }
    }

    fn rules() -> PitRules {
        PitRules {
            window_open_s: 10.0,
            window_close_s: 1000.0,
            min_stationary_s: 2.0,
            call_s: 3300.0,
            ticks_per_s: 60.0,
        }
    }

    fn ctl(n: usize, lap: u32) -> PitControl {
        PitControl::new(
            def(),
            rules(),
            PitPlan {
                stop_lap: vec![lap; n],
                tyre_time_s: vec![1.0; n],
                box_index: (0..n as u32).collect(),
            },
            L,
        )
    }

    #[cfg(feature = "snapshot-tools")]
    #[test]
    fn checkpoint_sensitivity_pit_reservation() {
        use sim_snapshot::{Decoder, Encoder, OwnerCodec};

        fn bytes(control: &PitControl) -> Vec<u8> {
            let mut bytes = Vec::new();
            PitControlCheckpointCodec::write(control, &mut Encoder::new(&mut bytes)).unwrap();
            bytes
        }

        let mut live = ctl(1, 4);
        let initial = live.called_tick(0);
        live.call_now(0, 600, 0);
        let checkpoint = bytes(&live);
        let mut decoder = Decoder::new(&checkpoint);
        let mut restored = PitControlCheckpointCodec::read(&mut decoder).unwrap();
        decoder.finish().unwrap();
        assert_eq!(bytes(&restored), checkpoint);
        assert_eq!(restored.state(0), PitState::Called);
        assert_eq!(restored.called_tick(0), Some(600));
        assert_ne!(restored.called_tick(0), initial);
        restored.cars[0].called_tick = initial;
        assert_ne!(
            bytes(&restored),
            checkpoint,
            "pit-call reset escaped the fingerprint"
        );
    }

    #[test]
    fn desktop_pit_call_rules_use_active_laps_not_clock() {
        let mut off = ctl(1, 3);
        off.set_call_policy(PitCallPolicy::Disabled);
        off.update(100_000, Some(0), &[car(5, 3300.0, 0.0, 25.0, 0)]);
        assert_eq!(off.state(0), PitState::Out);

        let mut mandatory = ctl(1, 4);
        mandatory.set_call_policy(PitCallPolicy::Laps { first: 3, last: 5 });
        mandatory.set_stop_lap(0, 1); // cannot override the short-format plan
        mandatory.update(100_000, Some(0), &[car(2, 3300.0, 0.0, 25.0, 0)]);
        mandatory.update(100_001, Some(0), &[car(3, 3300.0, 0.0, 25.0, 0)]);
        assert_eq!(mandatory.state(0), PitState::Out);
        mandatory.update_running(100_002, Some(0), false, &[car(4, 3300.0, 0.0, 25.0, 0)]);
        assert_eq!(mandatory.state(0), PitState::Out);
        mandatory.update(100_003, Some(0), &[car(4, 3300.0, 0.0, 25.0, 0)]);
        assert_eq!(mandatory.state(0), PitState::Called);
        // Main straight and parallel pit lane share s: only the latter counts.
        mandatory.update(100_004, Some(0), &[car(4, 3780.0, 0.0, 16.0, 0)]);
        assert_eq!(mandatory.entry_lap(0), None);
        assert_eq!(mandatory.zone_entered_tick(0), None);
        mandatory.update(100_005, Some(0), &[car(4, 3780.0, 15.0, 16.0, 0)]);
        assert_eq!(mandatory.entry_lap(0), Some(4));
        assert_eq!(mandatory.zone_entered_tick(0), Some(100_005));

        let mut last = ctl(2, u32::MAX);
        last.set_call_policy(PitCallPolicy::Laps { first: 3, last: 5 });
        last.update(
            1000,
            Some(0),
            &[car(5, 3301.0, 0.0, 25.0, 0), car(6, 30.0, 0.0, 25.0, 0)],
        );
        assert_eq!(last.state(0), PitState::Called);
        assert_eq!(last.state(1), PitState::Dnf);
        assert!(last.wants_retire(1));
    }

    /// An optional stop is called by the team only, missed without a penalty, and withdrawn when
    /// the car does not make it into the lane on that lap.
    #[test]
    fn an_optional_stop_is_never_owed() {
        let mut c = ctl(3, u32::MAX);
        c.set_call_policy(PitCallPolicy::Optional { first: 3, last: 5 });
        assert!(!c.advance_for_strategy(0, 3, 3310.0));
        assert!(!c.call_for_team_strategy(0, 2, 3310.0));
        assert!(!c.call_for_team_strategy(0, 6, 3310.0));
        assert!(c.call_for_team_strategy(0, 4, 3310.0));
        let at = |lap, s, t| car(lap, s, t, 25.0, 0);
        // Nobody else is called, on any lap of the window.
        c.update(
            100,
            Some(0),
            &[at(4, 3310.0, 0.0), at(3, 3310.0, 0.0), at(5, 3310.0, 0.0)],
        );
        assert_eq!(c.state(0), PitState::Called);
        assert_eq!((c.state(1), c.state(2)), (PitState::Out, PitState::Out));
        // It stays on the track, past every box and the line: the call is gone, the car races on.
        for k in 0..170u32 {
            let s = 3310.0 + 5.0 * f64::from(k);
            let (over, s) = (u32::from(s >= L), s % L);
            c.update(
                101 + u64::from(k),
                Some(0),
                &[
                    at(4 + over, s, 0.0),
                    at(3 + over, s, 0.0),
                    at(5 + over, s, 0.0),
                ],
            );
            assert_ne!(c.state(0), PitState::Released);
        }
        assert_eq!(c.state(0), PitState::Done);
        assert!((0..3).all(|i| !c.wants_retire(i) && c.stops(i) == 0));
        assert!(c.violations().is_empty());
        assert!(!c.is_called(0));
    }

    /// Held on the entry ramp until the deadline, an optional stop is given up, not the race.
    #[test]
    fn an_optional_stop_held_on_the_ramp_is_given_up() {
        for optional in [true, false] {
            let mut c = ctl(1, u32::MAX);
            let (first, last) = (3, 5);
            c.set_call_policy(if optional {
                PitCallPolicy::Optional { first, last }
            } else {
                PitCallPolicy::Laps { first, last }
            });
            assert!(c.call_for_team_strategy(0, 4, 3310.0));
            c.update(100, Some(0), &[car(4, 3310.0, 0.0, 25.0, 0)]);
            let ticks = (REACH_ZONE_DEADLINE_S * c.rules.ticks_per_s) as u64;
            for k in 1..=ticks + 1 {
                c.update(100 + k, Some(0), &[car(4, 3750.0, 12.0, 0.0, 0)]);
            }
            assert!(c.cars[0].entry_lap.is_some() && c.cars[0].zone_entered.is_none());
            assert_eq!(c.state(0) == PitState::Done, optional);
            assert_eq!(c.wants_retire(0), !optional);
        }
    }

    #[test]
    fn strategic_extra_calls_remain_limited_for_lapped_traffic() {
        let mut control = ctl(4, 5);
        control.set_call_policy(PitCallPolicy::Laps { first: 3, last: 5 });
        assert!(!control.advance_for_strategy(0, 3, 3100.0));
        assert!(control.advance_for_strategy(0, 3, 3310.0));
        assert!(!control.advance_for_strategy(1, 3, 3310.0));
        assert!(control.advance_for_strategy(2, 4, 3310.0));
        assert!(!control.advance_for_strategy(1, 3, 3310.0));
        assert!(!control.advance_for_strategy(3, 4, 3310.0));
        assert!(!control.advance_for_strategy(3, 5, 3310.0));
    }

    #[test]
    fn separate_teams_can_call_on_the_same_lap_without_a_global_quota() {
        let mut control = ctl(3, 5);
        control.set_call_policy(PitCallPolicy::Laps { first: 3, last: 5 });
        assert!(!control.call_for_team_strategy(0, 2, 3300.0));
        assert!(!control.call_for_team_strategy(0, 3, 3100.0));
        assert!(control.call_for_team_strategy(0, 3, 3310.0));
        assert!(control.call_for_team_strategy(1, 3, 3330.0));
        control.update(
            1000,
            Some(0),
            &[
                car(3, 3310.0, 0.0, 25.0, 0),
                car(3, 3330.0, 0.0, 25.0, 0),
                car(3, 3300.0, 0.0, 25.0, 0),
            ],
        );
        assert_eq!(control.state(0), PitState::Called);
        assert_eq!(control.state(1), PitState::Called);
        assert_eq!(control.state(2), PitState::Out);
        assert!(!control.call_for_team_strategy(0, 4, 3310.0));
    }
    fn car(laps: u32, s: f64, t: f64, speed: f64, done: u32) -> PitCarInput {
        PitCarInput {
            laps,
            s,
            t,
            speed,
            services_done: done,
            retired: false,
        }
    }

    #[test]
    fn plan_is_deterministic_inside_the_laps_and_clamps_the_crew() {
        let race = Rng::from_seed(7);
        let a = PitPlan::for_field(&race, 24, (16, 20));
        assert_eq!(a, PitPlan::for_field(&race, 24, (16, 20)));
        assert!(a.stop_lap.iter().all(|l| (16..=20).contains(l)));
        assert!(a.tyre_time_s.iter().all(|t| (20.0..=32.0).contains(t)));
    }

    #[test]
    fn called_only_inside_the_window_on_the_due_lap() {
        let mut c = ctl(1, 3);
        // Before the window.
        c.update(60, Some(0), &[car(5, 3310.0, 0.0, 40.0, 0)]);
        assert_eq!(c.state(0), PitState::Out);
        // In the window, not due.
        c.update(1200, Some(0), &[car(2, 3310.0, 0.0, 40.0, 0)]);
        assert_eq!(c.state(0), PitState::Out);
        // Due, away from the gate.
        c.update(1201, Some(0), &[car(3, 1000.0, 0.0, 40.0, 0)]);
        assert_eq!(c.state(0), PitState::Out);
        // Due at the gate.
        c.update(1202, Some(0), &[car(3, 3310.0, 0.0, 40.0, 0)]);
        assert_eq!(c.state(0), PitState::Called);
        assert!(c.violations().is_empty());
    }

    #[test]
    fn last_call_before_the_window_closes_and_a_late_call_is_a_violation() {
        let mut c = ctl(1, 99);
        // 900 s is inside the last-call margin of a 1000 s window.
        c.update(54_000, Some(0), &[car(5, 3310.0, 0.0, 40.0, 0)]);
        assert_eq!(c.state(0), PitState::Called);
        let mut c = ctl(1, 3);
        c.update(61_000, Some(0), &[car(5, 3310.0, 0.0, 40.0, 0)]);
        assert_eq!(c.violations()[0].2, PitViolation::MissedWindow);
    }

    fn called(n: usize) -> PitControl {
        let mut c = ctl(n, 0);
        let v: Vec<_> = (0..n).map(|_| car(1, 3310.0, 0.0, 40.0, 0)).collect();
        c.update(1000, Some(0), &v);
        c
    }

    #[test]
    fn swept_release_distinguishes_through_and_working_side_traffic() {
        let mut p = ctl(2, 3);
        p.set_swept_release_forecast(true);
        let (s, _) = p.box_of(0);
        let mut rows = [car(3, s, 20.0, 0.0, 0), car(3, s - 30.0, 19.8, 2.0, 0)];
        assert!(p.lane_clear(0, 0, &rows));
        rows[1].t = 15.0;
        rows[1].speed = 15.0;
        assert!(!p.lane_clear(0, 0, &rows));
        rows[1].t = 5.0;
        assert!(p.lane_clear(0, 0, &rows));
        rows[1].t = f64::NAN;
        assert!(!p.lane_clear(0, 0, &rows));
        rows[1] = car(3, s - 15.0, 20.0, 0.0, 0);
        assert!(p.lane_clear(0, 0, &rows));
        p.cars[1].state = PitState::Released;
        p.cars[1].released_tick = Some(0);
        assert!(!p.lane_clear(0, 0, &rows));
    }

    #[test]
    fn formula_release_predicts_a_fast_lane_car_accelerating_from_a_queue() {
        let mut p = ctl(2, 3);
        p.set_swept_release_forecast(true);
        let (s, _) = p.box_of(0);
        let mut rows = [car(3, s, 20.0, 0.0, 0), car(3, s - 49.5, 15.3, 9.328, 0)];
        assert!(p.lane_clear(0, 24, &rows));
        p.set_accelerating_pit_traffic(true);
        assert!(p.lane_clear(0, 24, &rows));
        p.cars[1].state = PitState::Released;
        p.cars[1].released_tick = Some(0);
        let mut previous = rows;
        previous[1].speed = 7.4;
        p.prior_motion = Some((0, previous.to_vec()));
        assert!(!p.lane_clear(0, 24, &rows));
        rows[1].s = s - 95.0;
        assert!(p.lane_clear(0, 24, &rows));
        rows[1].s = s - 49.5;
        rows[1].t = 5.0;
        assert!(p.lane_clear(0, 24, &rows));
    }

    #[test]
    fn fast_lane_release_considers_the_trailing_cars_arrival_time() {
        let mut p = ctl(2, 3);
        let (s, _) = p.box_of(0);
        let mut others = [
            car(3, s, 20.0, 0.0, 0),
            car(3, (s - 43.0).rem_euclid(p.length), 15.0, 15.85, 0),
        ];
        assert!(p.lane_clear(0, 0, &others));
        p.set_fast_lane_release_forecast(true);
        assert!(!p.lane_clear(0, 0, &others));
        others[1].s = (s - 78.0).rem_euclid(p.length);
        assert!(p.lane_clear(0, 0, &others));
    }

    #[test]
    fn release_needs_service_time_and_a_clear_lane() {
        let mut c = called(2);
        let (box_s, _) = c.box_of(0);
        let far = car(1, 1000.0, 0.0, 40.0, 0);
        // Service done, but not long enough stationary.
        c.update(1001, Some(0), &[car(1, box_s, 20.0, 0.0, 1), far]);
        assert_eq!(c.state(0), PitState::Called);
        for k in 0..130 {
            let traffic = car(1, box_s - 20.0, 15.0, 16.0, 0);
            c.update(1002 + k, Some(0), &[car(1, box_s, 20.0, 0.0, 1), traffic]);
        }
        // A car in the lane behind holds it.
        assert_eq!(c.state(0), PitState::Called);
        c.update(1200, Some(0), &[car(1, box_s, 20.0, 0.0, 1), far]);
        assert_eq!(c.state(0), PitState::Released);
        assert_eq!(c.stops(0), 1);
    }

    /// Cars 0 and 1 are in the box with the service done and enough stationary time.
    fn ready_pair() -> (PitControl, f64) {
        let mut c = called(2);
        let (box_s, _) = c.box_of(0);
        let far = car(1, 1000.0, 0.0, 40.0, 0);
        for k in 0..119 {
            c.update(1001 + k, Some(0), &[car(1, box_s, 20.0, 0.0, 1), far]);
        }
        assert_eq!(c.state(0), PitState::Called);
        (c, box_s)
    }

    #[test]
    fn a_car_pulling_out_of_the_bay_upstream_holds_the_release_and_a_parked_one_does_not() {
        let (mut c, box_s) = ready_pair();
        let me = car(1, box_s, 20.0, 0.0, 1);
        // Moving in the bay band, off the lane's old 2.5 m band, 15 m upstream.
        c.update(1120, Some(0), &[me, car(1, box_s - 15.0, 18.5, 3.0, 0)]);
        assert_eq!(c.state(0), PitState::Called);
        // The same place, standing.
        c.update(1121, Some(0), &[me, car(1, box_s - 15.0, 18.5, 0.0, 0)]);
        assert_eq!(c.state(0), PitState::Released);
    }

    #[test]
    fn a_car_released_but_not_yet_rolling_holds_the_neighbours_release() {
        let mut c = called(2);
        let (box0, _) = c.box_of(0);
        // Two ready cars, the second 15 m downstream, both still standing.
        let a = car(1, box0, 20.0, 0.0, 1);
        let b = car(1, box0 + 15.0, 20.0, 0.0, 1);
        let mut released_together = false;
        for k in 0..130 {
            c.update(1001 + k, Some(0), &[a, b]);
            released_together |= c.is_released(0) && c.is_released(1);
        }
        assert!(c.is_released(0));
        assert!(!released_together, "the second waits for the first");
    }

    #[test]
    fn a_released_car_that_stands_holds_no_release_after_five_seconds() {
        let mut c = called(2);
        let (box0, _) = c.box_of(0);
        let a = car(1, box0, 20.0, 0.0, 1);
        let b = car(1, box0 + 15.0, 20.0, 0.0, 1);
        for k in 0..121 {
            c.update(1001 + k, Some(0), &[a, b]);
        }
        assert!(c.is_released(0) && !c.is_released(1));
        // Car 0 pulled up behind car 1's bay and stands there.
        let stuck = car(1, box0 + 8.0, 17.8, 0.0, 1);
        for k in 121..420 {
            c.update(1001 + k, Some(0), &[stuck, b]);
        }
        assert!(!c.is_released(1), "within 5 s of the release");
        c.update(1001 + 425, Some(0), &[stuck, b]);
        assert!(c.is_released(1));
    }

    #[test]
    fn no_release_without_the_service() {
        let mut c = called(1);
        let (box_s, _) = c.box_of(0);
        for k in 0..600 {
            c.update(1001 + k, Some(0), &[car(1, box_s, 20.0, 0.0, 0)]);
        }
        assert_eq!(c.state(0), PitState::Called);
    }

    #[test]
    fn speeding_in_the_zone_is_recorded_and_not_outside_it() {
        let mut c = called(1);
        c.update(1001, Some(0), &[car(1, 3700.0, 8.0, 40.0, 0)]);
        assert!(c.violations().is_empty());
        c.update(1002, Some(0), &[car(1, 3800.0, 15.0, 16.7, 0)]);
        assert_eq!(c.violations()[0].2, PitViolation::Speeding);
        assert_eq!(c.max_zone_speed(0), 16.7);
    }

    #[test]
    fn standing_near_the_box_but_outside_it_ends_the_stop_unserved_once() {
        let mut c = called(1);
        let (box_s, _) = c.box_of(0);
        // On the lane beside the box: 299 ticks is not yet 5 s.
        for k in 0..299 {
            c.update(1001 + k, Some(0), &[car(1, box_s, 15.0, 0.0, 0)]);
        }
        assert_eq!(c.state(0), PitState::Called);
        for k in 299..400 {
            c.update(1001 + k, Some(0), &[car(1, box_s, 15.0, 0.0, 0)]);
        }
        assert_eq!(c.state(0), PitState::Released);
        assert_eq!(c.outcome(0), Some(StopOutcome::Unserved));
        assert_eq!(c.stops(0), 0);
        let count = |k| c.violations().iter().filter(|v| v.2 == k).count();
        assert_eq!(count(PitViolation::StoppedOutsideBox), 1);
        assert_eq!(count(PitViolation::StopUnserved), 1);
    }

    #[test]
    fn standing_in_a_queue_before_the_box_is_no_violation() {
        let mut c = called(1);
        let (box_s, _) = c.box_of(0);
        for k in 0..2000 {
            c.update(1001 + k, Some(0), &[car(1, box_s - 30.0, 15.0, 0.0, 0)]);
        }
        assert_eq!(c.state(0), PitState::Called);
        assert!(c.violations().is_empty());
    }

    #[test]
    fn an_off_mark_stop_is_served_three_seconds_later() {
        let mut c = called(1);
        let (box_s, _) = c.box_of(0);
        let me = car(1, box_s + 2.7, 20.4, 0.0, 1);
        // min_stationary 2 s + 3 s = 300 ticks.
        for k in 0..299 {
            c.update(1001 + k, Some(0), &[me]);
        }
        assert_eq!(c.state(0), PitState::Called);
        c.update(1300, Some(0), &[me]);
        assert_eq!(c.outcome(0), Some(StopOutcome::ServedOffMark));
        assert_eq!(c.stops(0), 1);
    }

    #[test]
    fn past_the_box_while_called_ends_the_stop_unserved() {
        let mut c = called(1);
        let (box_s, _) = c.box_of(0);
        c.update(1001, Some(0), &[car(1, box_s + 5.1, 15.0, 10.0, 0)]);
        assert_eq!(c.outcome(0), Some(StopOutcome::Unserved));
    }

    #[test]
    fn the_deadline_releases_at_exactly_180_s_whatever_the_lane() {
        let mut c = called(2);
        let (box_s, _) = c.box_of(0);
        // Served in the box, a car always on the lane behind holds the release.
        let me = car(1, box_s, 20.0, 0.0, 1);
        let traffic = car(1, box_s - 20.0, 15.0, 16.0, 0);
        let z = 2000u64;
        for k in 0..(180 * 60) {
            c.update(z + k, Some(0), &[me, traffic]);
        }
        assert_eq!(c.state(0), PitState::Called);
        assert!(!c.forced_release(0));
        c.update(z + 180 * 60, Some(0), &[me, traffic]);
        assert_eq!(c.state(0), PitState::Released);
        assert!(c.forced_release(0));
        assert_eq!(c.outcome(0), Some(StopOutcome::Served));
    }

    #[test]
    fn a_car_stuck_after_its_release_wants_retiring_at_60_s() {
        let mut c = called(1);
        let (box_s, _) = c.box_of(0);
        let me = car(1, box_s, 20.0, 0.0, 1);
        let mut t = 1001;
        while c.state(0) != PitState::Released {
            c.update(t, Some(0), &[me]);
            t += 1;
        }
        let released = c.released_tick(0).unwrap();
        for k in t..(released + 3600) {
            c.update(k, Some(0), &[me]);
            assert!(!c.wants_retire(0));
        }
        c.update(released + 3600, Some(0), &[me]);
        assert!(c.wants_retire(0));
        assert_eq!(c.outcome(0), Some(StopOutcome::Served), "no second outcome");
    }

    #[test]
    fn a_called_car_that_never_reaches_the_zone_wants_retiring_180_s_after_the_call() {
        let mut c = called(1);
        // Called at tick 1000. Standing on the track, before the zone.
        let me = car(1, 3400.0, 0.0, 0.0, 0);
        for k in 1001..(1000 + 180 * 60) {
            c.update(k, Some(0), &[me]);
            assert!(!c.wants_retire(0), "tick {k}");
        }
        c.update(1000 + 180 * 60, Some(0), &[me]);
        assert!(c.wants_retire(0));
        assert_eq!(c.state(0), PitState::Called);
        assert_eq!(
            c.outcome(0),
            None,
            "not a stop's end: the retirement ends it"
        );
    }

    #[test]
    fn a_called_car_rolling_slowly_before_the_zone_has_the_same_deadline() {
        let mut c = called(1);
        for k in 1001..=(1000 + 180 * 60) {
            let s = 3400.0 + (k - 1000) as f64 * 0.01;
            c.update(k, Some(0), &[car(1, s, 0.0, 0.6, 0)]);
        }
        assert!(c.wants_retire(0));
    }

    #[test]
    fn once_in_the_zone_only_the_stops_own_deadline_applies() {
        let mut c = called(1);
        let (box_s, _) = c.box_of(0);
        // In the zone within the 180 s; standing in a queue well past 180 s from the call.
        let me = car(1, box_s - 8.0, 15.0, 0.0, 0);
        for k in 1001..=(1000 + 180 * 60 + 600) {
            c.update(k, Some(0), &[me]);
        }
        assert!(!c.wants_retire(0));
    }

    #[test]
    fn unsafe_release_is_recorded_and_done_after_the_road() {
        let mut c = called(2);
        let (box_s, _) = c.box_of(0);
        let far = car(1, 1000.0, 0.0, 40.0, 0);
        for k in 0..130 {
            c.update(1001 + k, Some(0), &[car(1, box_s, 20.0, 0.0, 1), far]);
        }
        assert_eq!(c.state(0), PitState::Released);
        c.update(
            1140,
            Some(0),
            &[car(1, box_s, 18.0, 3.0, 1), car(1, box_s, 17.0, 16.0, 0)],
        );
        assert!(c
            .violations()
            .iter()
            .any(|v| v.2 == PitViolation::UnsafeRelease));
        // Amendment 2: the call lasts 300 m past the exit road.
        c.update(1141, Some(0), &[car(2, 600.0, -6.0, 50.0, 1), far]);
        assert_eq!(c.state(0), PitState::Released);
        c.update(1142, Some(0), &[car(2, 820.0, -6.0, 50.0, 1), far]);
        assert_eq!(c.state(0), PitState::Done);
    }

    #[test]
    fn an_unsafe_release_is_reported_once_and_keeps_the_release_tick() {
        // 6B Open 2: the report no longer rewrites `released_tick`.
        let mut c = called(2);
        let (box_s, _) = c.box_of(0);
        let far = car(1, 1000.0, 0.0, 40.0, 0);
        for k in 0..130 {
            c.update(1001 + k, Some(0), &[car(1, box_s, 20.0, 0.0, 1), far]);
        }
        assert_eq!(c.state(0), PitState::Released);
        let released = c.released_tick(0).unwrap();
        for k in 0..60 {
            c.update(
                1131 + k,
                Some(0),
                &[car(1, box_s, 18.0, 3.0, 1), car(1, box_s, 17.0, 16.0, 0)],
            );
        }
        assert_eq!(c.released_tick(0), Some(released));
        let n = c
            .violations()
            .iter()
            .filter(|v| v.2 == PitViolation::UnsafeRelease)
            .count();
        assert_eq!(n, 1);
    }

    #[test]
    fn the_deadline_to_reach_the_zone_does_not_run_while_the_race_is_held() {
        // 6B Open 10: called at 1000, held (race not running) for 200 s, then running.
        let mut c = called(1);
        let me = car(1, 3400.0, 0.0, 0.0, 0);
        let held = 200 * 60;
        for k in 1001..=(1000 + held) {
            c.update_running(k, Some(0), false, &[me]);
        }
        assert!(!c.wants_retire(0), "held time does not count");
        for k in (1001 + held)..(1000 + held + 180 * 60) {
            c.update_running(k, Some(0), true, &[me]);
            assert!(!c.wants_retire(0), "tick {k}");
        }
        c.update_running(1000 + held + 180 * 60, Some(0), true, &[me]);
        assert!(c.wants_retire(0), "180 s of running race");
    }

    #[test]
    fn the_stop_deadline_does_not_run_while_the_race_is_held() {
        let mut c = called(2);
        let (box_s, _) = c.box_of(0);
        let me = car(1, box_s, 20.0, 0.0, 1);
        let traffic = car(1, box_s - 20.0, 15.0, 16.0, 0);
        let z = 2000u64;
        let held = 60 * 60;
        c.update_running(z, Some(0), true, &[me, traffic]);
        for k in 1..=held {
            c.update_running(z + k, Some(0), false, &[me, traffic]);
        }
        for k in (held + 1)..(held + 180 * 60) {
            c.update_running(z + k, Some(0), true, &[me, traffic]);
        }
        assert_eq!(c.state(0), PitState::Called, "60 s held do not count");
        c.update_running(z + held + 180 * 60, Some(0), true, &[me, traffic]);
        assert!(c.forced_release(0));
    }

    #[test]
    fn a_retired_car_is_dnf_and_a_finished_one_stays_done() {
        let mut c = called(1);
        let mut x = car(1, 3400.0, 0.0, 0.0, 0);
        x.retired = true;
        c.update(1001, Some(0), &[x]);
        assert_eq!(c.state(0), PitState::Dnf);
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;

#[cfg(feature = "snapshot-tools")]
#[doc(hidden)]
pub use checkpoint_schema::PitControlCheckpointCodec;
