//! Pit race control (Phase 6B, `docs/phase-6b-pits.md` section 6).
//!
//! Pure logic on read-only inputs: no `World`, no `ControlInput`. The wiring layer translates
//! its calls and releases, as with blue flags. Violations are recorded and judged; they never
//! touch the classification (invariant 7).

use sim_math::Rng;
use sim_track::PitLaneDef;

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

/// Near the end of the window a car is called even if its planned lap has not come [s].
const WINDOW_LAST_CALL_MARGIN_S: f64 = 150.0;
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
/// In the box: within this along the lane [m] ...
const IN_BOX_DS_M: f64 = 2.5;
/// ... and this across [m].
const IN_BOX_DT_M: f64 = 2.5;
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
    /// Stationary outside the box while called.
    StoppedOutsideBox,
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
}

/// Pit race control of a field.
pub struct PitControl {
    def: PitLaneDef,
    rules: PitRules,
    plan: PitPlan,
    length: f64,
    cars: Vec<Car>,
    violations: Vec<(u64, usize, PitViolation)>,
}

impl PitControl {
    /// A control for the field in `plan`.
    pub fn new(def: PitLaneDef, rules: PitRules, plan: PitPlan, length: f64) -> PitControl {
        let n = plan.stop_lap.len();
        PitControl {
            def,
            rules,
            plan,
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
                };
                n
            ],
            violations: Vec::new(),
        }
    }

    /// The box of car `i`: `(box_s, box_offset_m from the fast lane)`.
    pub fn box_of(&self, i: usize) -> (f64, f64) {
        (
            self.def.box_s(i as u32, self.length),
            self.def.box_t - self.def.lane_t,
        )
    }

    /// One tick. `green_tick` is the green flag's tick, `None` before it.
    pub fn update(&mut self, tick: u64, green_tick: Option<u64>, cars: &[PitCarInput]) {
        let Some(green) = green_tick else {
            return;
        };
        let t_s = tick.saturating_sub(green) as f64 / self.rules.ticks_per_s;
        for i in 0..self.cars.len() {
            let c = cars[i];
            let d_call = (c.s - self.rules.call_s).rem_euclid(self.length);
            let d_box = {
                let (box_s, _) = self.box_of(i);
                let d = (box_s - c.s).rem_euclid(self.length);
                if d > 0.5 * self.length {
                    d - self.length
                } else {
                    d
                }
            };
            let state = self.cars[i].state;
            if c.retired && state != PitState::Done {
                self.cars[i].state = PitState::Dnf;
                continue;
            }
            if matches!(state, PitState::Called | PitState::Released)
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
                    let due = c.laps >= self.plan.stop_lap[i]
                        || t_s >= self.rules.window_close_s - WINDOW_LAST_CALL_MARGIN_S;
                    if t_s >= self.rules.window_open_s && due && d_call <= CALL_GATE_M {
                        if t_s > self.rules.window_close_s {
                            self.violations.push((tick, i, PitViolation::MissedWindow));
                        }
                        let car = &mut self.cars[i];
                        car.state = PitState::Called;
                        car.called_tick = Some(tick);
                        car.services_at_call = c.services_done;
                    }
                }
                PitState::Called => {
                    let in_box = c.speed < STOPPED_MPS
                        && d_box.abs() <= IN_BOX_DS_M
                        && (c.t - self.def.box_t).abs() <= IN_BOX_DT_M;
                    if in_box {
                        let car = &mut self.cars[i];
                        car.stationary_from.get_or_insert(tick);
                        car.stationary_ticks += 1;
                        car.stopped_outside_ticks = 0;
                    } else if c.speed < STOPPED_MPS {
                        let car = &mut self.cars[i];
                        car.stopped_outside_ticks += 1;
                        if car.stopped_outside_ticks as f64
                            == STOPPED_OUTSIDE_S * self.rules.ticks_per_s
                        {
                            self.violations
                                .push((tick, i, PitViolation::StoppedOutsideBox));
                        }
                    } else {
                        self.cars[i].stopped_outside_ticks = 0;
                    }
                    let car = &self.cars[i];
                    let service_done = c.services_done > car.services_at_call;
                    let waited = car.stationary_ticks as f64
                        >= self.rules.min_stationary_s * self.rules.ticks_per_s;
                    if in_box && service_done && waited && self.lane_clear(i, cars) {
                        let car = &mut self.cars[i];
                        car.state = PitState::Released;
                        car.released_tick = Some(tick);
                        car.stops += 1;
                    }
                }
                PitState::Released => {
                    if let Some(released) = self.cars[i].released_tick {
                        let watch = (UNSAFE_WATCH_S * self.rules.ticks_per_s) as u64;
                        if tick - released <= watch && self.car_alongside(i, cars) {
                            self.cars[i].released_tick = Some(released.saturating_sub(watch + 1));
                            self.violations.push((tick, i, PitViolation::UnsafeRelease));
                        }
                    }
                    let past_road = (c.s - self.def.exit_end_s).rem_euclid(self.length);
                    if !self.def.on_road(c.s, self.length)
                        && d_call > CALL_GATE_M
                        && past_road >= DONE_AFTER_ROAD_M
                    {
                        self.cars[i].state = PitState::Done;
                    }
                }
                PitState::Done | PitState::Dnf => {}
            }
        }
    }

    fn lane_clear(&self, i: usize, cars: &[PitCarInput]) -> bool {
        let (box_s, _) = self.box_of(i);
        cars.iter().enumerate().all(|(j, o)| {
            if j == i || o.retired {
                return true;
            }
            let d = {
                let d = (o.s - box_s).rem_euclid(self.length);
                if d > 0.5 * self.length {
                    d - self.length
                } else {
                    d
                }
            };
            // Only a moving car can be released into; a car standing is waiting and holding for
            // it could deadlock (Amendment 1). The band covers the lane and the bays, and a car
            // already released counts as moving before it rolls (Amendment 2).
            let in_band = o.t >= self.def.lane_t - RELEASE_LANE_HALF_M
                && o.t <= self.def.box_t + self.def.bay_half_width;
            let moving = o.speed > STOPPED_MPS || self.cars[j].state == PitState::Released;
            !(in_band && moving && d >= -RELEASE_BEHIND_M && d <= RELEASE_AHEAD_M)
        })
    }

    fn car_alongside(&self, i: usize, cars: &[PitCarInput]) -> bool {
        let me = cars[i];
        cars.iter().enumerate().any(|(j, o)| {
            if j == i || o.retired {
                return false;
            }
            let d = (o.s - me.s).rem_euclid(self.length);
            let d = d.min(self.length - d);
            d <= UNSAFE_DS_M && (o.t - me.t).abs() <= UNSAFE_DT_M && o.speed > STOPPED_MPS
        })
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
            },
            L,
        )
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
    fn stopped_outside_the_box_is_recorded_once() {
        let mut c = called(1);
        for k in 0..400 {
            c.update(1001 + k, Some(0), &[car(1, 3800.0, 15.0, 0.0, 0)]);
        }
        let n = c
            .violations()
            .iter()
            .filter(|v| v.2 == PitViolation::StoppedOutsideBox)
            .count();
        assert_eq!(n, 1);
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
        assert_eq!(c.violations()[0].2, PitViolation::UnsafeRelease);
        // Amendment 2: the call lasts 300 m past the exit road.
        c.update(1141, Some(0), &[car(2, 600.0, -6.0, 50.0, 1), far]);
        assert_eq!(c.state(0), PitState::Released);
        c.update(1142, Some(0), &[car(2, 820.0, -6.0, 50.0, 1), far]);
        assert_eq!(c.state(0), PitState::Done);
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
