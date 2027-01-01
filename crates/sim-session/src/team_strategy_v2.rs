//! Session wiring for strategy_v2. The planner receives only own telemetry and public timing.
use super::*;
use crate::race_setup::{RaceClass, Resolved};
use crate::strategy_course::{ClassStrategy, CourseStrategy};
use crate::strategy_planner::{
    self as planner, Decision, FuelBudget, OwnReading, PublicReading, Rules, TeamPreference,
};

/// Additive read-only strategy status; the FFI owns its C layout.
#[derive(Clone, Debug)]
pub struct StrategyCarStatus {
    pub car: u32,
    pub compound_id: u32,
    pub stint_laps: u32,
    pub stops: u32,
    pub used_mask: u32,
    pub pace_mode: u32,
    pub first: u32,
    pub last: u32,
    pub window_state: u32,
    pub extra_stop_possible: bool,
    pub tick: u64,
}
/// Timestamped facts. 1 start tyre, 2 actual call, 3 tyre fit, 4 pace transition, 5 return, 6 unmet rule at checker, 7 plan intent, 8 entry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrategyEvent {
    pub tick: u64,
    pub car: u32,
    pub kind: u32,
    pub compound_id: u32,
    pub stop_count: u32,
    pub other: u32,
}

fn rule(race: &Resolved, i: usize) -> Rules {
    let part = race
        .parts
        .iter()
        .find(|p| p.cars.contains(&i))
        .expect("class part");
    let policy = part.config.pit_call_policy;
    let (first, last) = policy.window().map_or((None, None), |(f, l)| {
        (
            Some(f),
            Some(race.wear.as_ref().map_or(l, |w| w.last_lap[i].min(l))),
        )
    });
    Rules {
        class: part.class,
        rain: crate::strategy_tyres::rain(race),
        race_laps: part.laps,
        first,
        last,
        mandatory: matches!(policy, PitCallPolicy::Laps { .. }),
        compound_threshold: 15,
        fixed_trial: race.stop_lap.is_some(),
    }
}
fn forecast(course: ClassStrategy, rain: bool) -> planner::Forecast {
    let w = usize::from(rain);
    planner::Forecast {
        pit_loss_s: course.pit_loss_s,
        lap_scale: course.lap_scale[w],
        wear_ratio: course.wear_ratio[w],
    }
}
fn preferences(race: &Resolved, seed: u64) -> Vec<TeamPreference> {
    let mut rng = Rng::from_seed(seed).derive("strategy_v2_team");
    (0..race.field.len())
        .map(|i| {
            let part = race.parts.iter().find(|p| p.cars.contains(&i)).unwrap();
            TeamPreference::from_uniforms(
                rng.next_f64(),
                rng.next_f64(),
                // The place within the class on the grid.
                race.grid.as_ref().map_or(i - part.cars.start, |g| {
                    let own = &g[part.cars.clone()];
                    (g[i] - own.iter().copied().min().unwrap_or(0)) as usize
                }),
                part.cars.len(),
            )
        })
        .collect()
}
fn initial_fuel(race: &Resolved, i: usize, r: Rules) -> Option<FuelBudget> {
    let w = race.wear.as_ref()?;
    let p = w.refuel_per_lap_kg.as_ref()?.get(i).copied()?;
    if p <= 0.0 || r.class == RaceClass::Formula {
        return None;
    }
    let sec_per_kg = race.course_strategy.class(r.class).sec_per_kg;
    Some(FuelBudget {
        fuel_kg: race.start_fuel_kg[i],
        burn_kg_per_lap: p,
        fuel_laps_remaining: f64::from(w.fuel_laps[i]),
        allow_refuel: true,
        tank_kg: 90.0,
        refuel_rate_s_per_kg: w.refuel_s_per_kg[i],
        sec_per_kg_per_lap: sec_per_kg,
    })
}
pub(crate) fn select_initial(race: &mut Resolved, seed: u64) -> Result<(), String> {
    let prefs = preferences(race, seed);
    let ids: Vec<u32> = (0..race.field.len())
        .map(|i| {
            let r = rule(race, i);
            planner::choose_start_for_car(
                r,
                prefs[i],
                forecast(race.course_strategy.class(r.class), r.rain),
                race.wear.as_ref().map_or(1.0, |w| w.tyre_scale[i]),
                initial_fuel(race, i, r),
            )
        })
        .collect();
    race.set_initial_compounds(&ids)
}

#[derive(Clone, Debug)]
struct CarPlan {
    rules: Rules,
    pref: TeamPreference,
    wear_scale: f64,
    brief_extra: f64,
    fuel: Option<FuelPlan>,
    used_mask: u32,
    fit_count: u32,
    last_stops: u32,
    last_state: u32,
    pace: PaceMode,
    decision_lap: u32,
    decision: Option<Decision>,
    called_compound: Option<u32>,
    fuel_deadline: Option<u32>,
    outlap: Option<u32>,
    last_entry: Option<u32>,
    rule_unmet: bool,
    checked: bool,
}
#[derive(Clone, Copy, Debug)]
struct FuelPlan {
    per_lap: f64,
    laps: u32,
    rate: f64,
}
#[derive(Clone)]
pub(crate) struct TeamStrategyV2 {
    cars: Vec<CarPlan>,
    events: Vec<StrategyEvent>,
    fixed_lap: Option<u32>,
    timing: Vec<PublishedTiming>,
    /// Not saved: a resumed race takes it from the race built from the same inputs.
    pub(crate) course: CourseStrategy,
}
#[derive(Clone, Copy, Debug, Default)]
struct PublishedTiming {
    sector: Option<u32>,
    lap: u32,
    recent: Option<(u32, u32, u64)>,
    prior: Option<(u32, u32, u64)>,
}
impl TeamStrategyV2 {
    pub(crate) fn new(race: &Resolved, seed: u64) -> Self {
        // The planner counts with each car's own tyre wear, as the car was spawned.
        let mixed = (race.class == crate::race_setup::RaceClass::Mixed).then_some(race);
        let drivers = crate::race_drivers(&race.config, seed, race.field.len(), mixed);
        let wear_factor = crate::tyre_wear_factors(&race.config, &drivers);
        let pref = preferences(race, seed);
        let cars = (0..race.field.len())
            .map(|i| {
                let r = rule(race, i);
                let id = race.initial_compounds.as_ref().unwrap()[i].id;
                let fuel = initial_fuel(race, i, r).map(|f| FuelPlan {
                    per_lap: f.burn_kg_per_lap,
                    laps: f.fuel_laps_remaining as u32,
                    rate: f.refuel_rate_s_per_kg,
                });
                CarPlan {
                    rules: r,
                    pref: pref[i],
                    wear_scale: race.wear.as_ref().map_or(1.0, |w| w.tyre_scale[i])
                        * wear_factor.as_ref().map_or(1.0, |f| f[i]),
                    brief_extra: race.wear.as_ref().map_or(0.0, |w| w.brief_extra[i]),
                    fuel,
                    used_mask: 1 << id,
                    fit_count: 0,
                    last_stops: 0,
                    last_state: 0,
                    pace: PaceMode::Normal,
                    decision_lap: u32::MAX,
                    decision: None,
                    called_compound: None,
                    fuel_deadline: None,
                    outlap: None,
                    last_entry: None,
                    rule_unmet: false,
                    checked: false,
                }
            })
            .collect();
        let events = race
            .initial_compounds
            .as_ref()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(i, t)| StrategyEvent {
                tick: 0,
                car: i as u32,
                kind: 1,
                compound_id: t.id,
                stop_count: 0,
                other: 0,
            })
            .collect();
        Self {
            cars,
            events,
            fixed_lap: race.stop_lap,
            timing: vec![PublishedTiming::default(); race.field.len()],
            course: race.course_strategy,
        }
    }
    fn own(&self, world: &World, ctl: &PitControl, i: usize, cross: &[Vec<u64>]) -> OwnReading {
        let p = &self.cars[i];
        let e = &world.vehicles()[i];
        let c = e.vehicle.state().consumables;
        let compound = world.car_compound_id(VehicleId(i)).unwrap_or(0);
        let max_temp = c.map_or(0.0, |x| {
            x.tyres.iter().map(|t| t.temp_c).fold(0.0, f64::max)
        });
        let wear = c.map_or(0.0, |x| x.tyres.iter().map(|t| t.wear).fold(0.0, f64::max));
        let hot = e
            .vehicle
            .compound()
            .is_some_and(|t| max_temp > t.t_opt_c + 0.5 * t.d_t_hot_c);
        let course = self.course.class(p.rules.class);
        let usual = course.lap_s[usize::from(p.rules.rain)];
        let pace = cross[i]
            .windows(2)
            .map(|w| (w[1] - w[0]) as f64 / TICKS_PER_S)
            .filter(|&t| t > usual * 0.68 && t < usual * 1.55);
        let best = pace.clone().reduce(f64::min);
        let recent = pace.last();
        let fuel = p.fuel.and_then(|f| {
            c.and_then(|c| c.fuel_kg).map(|fuel_kg| {
                let gone = f64::from(e.laps_completed)
                    + sim_track::distance_from_start_finish(
                        e.coord.s,
                        world.track().start_finish_s(),
                        world.track().length(),
                    ) / world.track().length();
                FuelBudget {
                    fuel_kg,
                    burn_kg_per_lap: f.per_lap,
                    fuel_laps_remaining: (f64::from(f.laps + GRID_LINE_CROSSINGS) - gone).max(0.0),
                    allow_refuel: true,
                    tank_kg: e.vehicle.params().fuel.capacity_kg,
                    refuel_rate_s_per_kg: f.rate,
                    sec_per_kg_per_lap: course.sec_per_kg,
                }
            })
        });
        OwnReading {
            compound,
            used_mask: p.used_mask,
            stops: ctl.stops(i),
            lap: e.laps_completed,
            stint_laps: p
                .outlap
                .map_or(e.laps_completed, |fit| e.laps_completed.saturating_sub(fit)),
            wear,
            wear_scale: p.wear_scale,
            hot,
            pace_loss_s: best.zip(recent).map_or(0.0, |(b, r)| (r - b).max(0.0)),
            fuel,
        }
    }
    // A read-only official sector timing publication. Exact actor coordinates are used only
    // by the timing producer to detect crossing/sector visibility; the team receives no s/t/v.
    fn publish_timing(&mut self, world: &World) {
        let tick = world.sim_tick();
        let sectors = world.track().sector_boundaries().len() as u32 + 1;
        for (i, t) in self.timing.iter_mut().enumerate() {
            let e = &world.vehicles()[i];
            let sector = world.track().sector_of(e.coord.s) as u32;
            let lap = e.laps_completed;
            let forward = t.sector.is_some_and(|old| {
                (sector == old + 1 && lap == t.lap)
                    || (old + 1 == sectors && sector == 0 && lap == t.lap + 1)
            });
            if forward {
                t.prior = t.recent;
                t.recent = Some((lap, sector, tick));
            }
            t.sector = Some(sector);
            t.lap = lap;
        }
    }
    fn public(
        &self,
        i: usize,
        neighbours: Option<(Option<VehicleId>, Option<VehicleId>)>,
        cross: &[Vec<u64>],
        tick: u64,
        lane: u32,
    ) -> PublicReading {
        let Some((front_id, rear_id)) = neighbours else {
            return PublicReading::default();
        };
        let gap = |other: Option<VehicleId>| -> Option<f64> {
            let Some(j) = other else {
                return Some(f64::INFINITY);
            };
            let a = self.timing[i];
            let b = self.timing[j.0];
            let mut pair = None;
            for x in [a.recent, a.prior].into_iter().flatten() {
                for y in [b.recent, b.prior].into_iter().flatten() {
                    if x.0 == y.0
                        && x.1 == y.1
                        && pair.is_none_or(|(_, t0): (u64, u64)| x.2.min(y.2) > t0)
                    {
                        pair = Some((x.2.abs_diff(y.2), x.2.min(y.2)));
                    }
                }
            }
            // S/F timing fallback is the same publicly known crossing, never inferred actor distance.
            if pair.is_none() {
                let n = cross[i].len().min(cross[j.0].len());
                if n >= 2 {
                    let x = cross[i][n - 1];
                    let y = cross[j.0][n - 1];
                    pair = Some((x.abs_diff(y), x.min(y)));
                }
            }
            let (delta, observed) = pair?;
            let age = tick.saturating_sub(observed) as f64 / TICKS_PER_S;
            let g = delta as f64 / TICKS_PER_S;
            trusted_gap(g, age)
        };
        let front = gap(front_id);
        let rear = gap(rear_id);
        PublicReading {
            front_gap_s: front,
            rear_gap_s: rear,
            visible_pit_cars: lane,
            expected_merge_loss_s: rear.map_or(0.5, |g| (3.0 - g).max(0.0) * 0.20),
            next_merge_loss_s: 0.84 * (f64::from(lane) * 0.32).min(2.0),
        }
    }
    // Driver's previous actual restriction and its own observed grip/brake are already
    // available to the team. Ordinary close following or free pace is not a safety veto.
    fn traffic_safety_hold(world: &World, i: usize) -> bool {
        world.driver(VehicleId(i)).is_some_and(|d| {
            let brake = world.last_tick_inputs().get(i).map_or(0.0, |v| v.brake);
            active_traffic_cap(d.target_restriction(), brake, d.perceived().grip_usage_max)
        })
    }
    pub(crate) fn update(
        &mut self,
        world: &mut World,
        ctl: &mut PitControl,
        inputs: &[PitCarInput],
        cross: &[Vec<u64>],
        running: bool,
        global_green: bool,
        hazards: &[bool],
    ) {
        self.publish_timing(world);
        let tick = world.sim_tick();
        let gate = inputs.iter().enumerate().any(|(i, c)| {
            !c.retired && self.cars[i].decision_lap != c.laps && ctl.at_call_gate(c.s)
        });
        let safety_transition = self.cars.iter().enumerate().any(|(i, p)| {
            if p.pace == PaceMode::Normal {
                return false;
            }
            let sector = self.timing[i].sector;
            !global_green
                || !running
                || inputs[i].retired
                || Self::traffic_safety_hold(world, i)
                || world
                    .driver(VehicleId(i))
                    .is_some_and(|d| d.rejoin_status().0)
                || world.track().surface_at(world.vehicles()[i].coord)
                    == sim_track::SurfaceKind::PitLane
                || hazards
                    .iter()
                    .enumerate()
                    .take(inputs.len())
                    .any(|(j, &flag)| flag && sector == self.timing[j].sector)
        });
        let new_call = self.cars.iter().enumerate().any(|(i, p)| {
            ctl.is_called(i)
                && p.pace != PaceMode::Push
                && !Self::traffic_safety_hold(world, i)
                && world.track().surface_at(world.vehicles()[i].coord)
                    != sim_track::SurfaceKind::PitLane
        });
        if !gate && !safety_transition && !new_call && tick % 60 != 0 {
            return;
        }
        let neighbours = class_neighbours(
            world
                .standings()
                .into_iter()
                .filter(|id| !inputs[id.0].retired)
                .map(|id| (id, self.cars[id.0].rules.class)),
        );
        // Published physical occupation only, no rival plan or hidden fuel/tyre values.
        // A same-tick pit-lane occupancy feed: visible users only, without their exact pose.
        let mut on_lane = [false; CARS];
        let mut lane = 0;
        for (i, e) in world.vehicles().iter().enumerate() {
            on_lane[i] = world.track().surface_at(e.coord) == sim_track::SurfaceKind::PitLane;
            lane += u32::from(on_lane[i]);
        }
        // Public flagged incident sectors from the existing race-control hazard observation.
        let mut yellow = vec![false; world.track().sector_boundaries().len() + 1];
        for (j, &flag) in hazards.iter().enumerate().take(inputs.len()) {
            if flag {
                if let Some(sector) = self.timing[j].sector {
                    yellow[sector as usize] = true;
                }
            }
        }
        for i in 0..inputs.len() {
            let c = inputs[i];
            let own = self.own(world, ctl, i, cross);
            let public = self.public(i, neighbours[i], cross, tick, lane);
            let p = &mut self.cars[i];
            let state = ctl.state(i);
            let mut rules = p.rules;
            let initial = own.stops == 0 && state == PitState::Out;
            let extra = own.stops > 0
                && own.stops < 3
                && state == PitState::Done
                && rules.first.is_some()
                && rules.race_laps >= 10
                && own.lap < rules.race_laps;
            if running
                && !c.retired
                && (initial || extra)
                && own.lap > 0
                && p.decision_lap != own.lap
                && ctl.at_call_gate(c.s)
            {
                if extra {
                    rules.mandatory = false;
                    rules.first = Some(own.lap);
                    rules.last = Some(rules.race_laps - 1);
                }
                let mut decision = planner::decide(
                    rules,
                    p.pref,
                    own,
                    public,
                    forecast(self.course.class(rules.class), rules.rain),
                );
                // Fixed diagnostic only: select exactly the prescribed lap, without legacy fallback.
                if let Some(lap) = self.fixed_lap {
                    decision.call = initial && own.lap == lap;
                    decision.compound = own.compound;
                }
                if initial && rules.mandatory && rules.last == Some(own.lap) {
                    decision.call = true;
                }
                if extra && p.fuel_deadline.is_some_and(|l| own.lap >= l) {
                    decision.call = true;
                }
                p.decision_lap = own.lap;
                p.decision = Some(decision);
                if decision.call {
                    let called = if extra {
                        ctl.begin_extra_cycle(i, own.lap, rules.race_laps, c.s)
                    } else {
                        ctl.call_for_team_strategy(i, own.lap, c.s)
                    };
                    if called {
                        p.called_compound = Some(decision.compound);
                        self.events.push(StrategyEvent {
                            tick,
                            car: i as u32,
                            kind: 7,
                            compound_id: decision.compound,
                            stop_count: own.stops,
                            other: own.lap,
                        });
                    }
                }
            }
            let called = ctl.is_called(i);
            let lane_own = on_lane[i];
            let out = p.outlap.is_some_and(|lap| own.lap <= lap);
            let local_yellow = self.timing[i].sector.is_some_and(|k| yellow[k as usize]);
            let own_rejoin = world
                .driver(VehicleId(i))
                .is_some_and(|d| d.rejoin_status().0);
            let traffic_safety = Self::traffic_safety_hold(world, i);
            let mode = if self.fixed_lap.is_some() {
                PaceMode::Normal
            } else {
                planner::pace_mode_with_preference(
                    own,
                    public,
                    p.rules,
                    p.pref,
                    called && !lane_own,
                    out,
                    !global_green
                        || !running
                        || local_yellow
                        || own_rejoin
                        || c.retired
                        || lane_own
                        || traffic_safety,
                )
            };
            if mode != p.pace {
                p.pace = mode;
                world.set_pace_bias(
                    VehicleId(i),
                    match mode {
                        PaceMode::Push => PACE_BIAS_PUSH,
                        PaceMode::Save => PACE_BIAS_SAVE,
                        PaceMode::Normal => 0.0,
                    },
                );
                self.events.push(StrategyEvent {
                    tick,
                    car: i as u32,
                    kind: 4,
                    compound_id: own.compound,
                    stop_count: own.stops,
                    other: pace_number(mode),
                });
            }
        }
    }
    pub(crate) fn request(&mut self, world: &mut World, i: usize, mut req: ServiceRequest) -> bool {
        let p = &mut self.cars[i];
        let id = VehicleId(i);
        let current = world.car_compound_id(id).unwrap_or(0);
        let mut next = p.called_compound.unwrap_or(current);
        if !crate::strategy_tyres::allowed(p.rules.class, p.rules.rain, next) {
            return false;
        }
        if p.rules.mandatory
            && !p.rules.fixed_trial
            && p.rules.race_laps >= p.rules.compound_threshold
            && !p.rules.rain
            && p.rules.class != RaceClass::Road
            && p.used_mask.count_ones() < 2
            && next == current
        {
            next = match p.rules.class {
                RaceClass::Formula => {
                    if current == 7 {
                        8
                    } else {
                        7
                    }
                }
                _ => {
                    if current == 1 {
                        5
                    } else {
                        1
                    }
                }
            };
        }
        // A split is permitted only if the next stop can supply the entire remaining distance
        // even after one lap of delay. This deliberately rejects plans that rely on a third
        // stop merely to survive. The existing 4b/15 start load and normal one-stop quantity stay.
        let previous_deadline = p.fuel_deadline;
        let mut new_deadline = None;
        if let Some(next_lap) = p
            .decision
            .filter(|d| d.call && d.planned_stops >= 2)
            .and_then(|d| d.following_stop_lap)
            .filter(|&l| {
                p.rules.race_laps >= 10
                    && l.saturating_add(1) < p.rules.race_laps
                    && l > world.vehicles()[i].laps_completed
            })
        {
            if let Some(f) = p.fuel {
                let e = &world.vehicles()[i];
                let fuel = e
                    .vehicle
                    .state()
                    .consumables
                    .and_then(|c| c.fuel_kg)
                    .unwrap_or(0.0);
                let gone = f64::from(e.laps_completed)
                    + sim_track::distance_from_start_finish(
                        e.coord.s,
                        world.track().start_finish_s(),
                        world.track().length(),
                    ) / world.track().length();
                let to_next = (f64::from(next_lap + GRID_LINE_CROSSINGS) - gone).max(0.0);
                let remaining = (f64::from(f.laps + GRID_LINE_CROSSINGS) - gone).max(0.0);
                if let Some(split) = safe_split_fuel(
                    fuel,
                    f.per_lap,
                    e.vehicle.params().fuel.capacity_kg,
                    to_next,
                    remaining,
                    req.refuel_kg,
                ) {
                    req.tyre_time_s = req
                        .tyre_time_s
                        .map(|s| s - f.rate * (req.refuel_kg - split));
                    req.refuel_kg = split;
                    new_deadline = Some(next_lap);
                }
            }
        }
        if next == current {
            world.request_service(id, req);
            p.fuel_deadline = new_deadline;
            return true;
        }
        let Some(json) = crate::strategy_tyres::source(next) else {
            return false;
        };
        let Ok(file) = sim_vehicle::TyreCompoundFile::from_json_str(json) else {
            return false;
        };
        let mut params = file.params;
        let base = sim_core::ConsumablesConfig::race_default()
            .compound
            .unwrap();
        let ratio = params.k_wear_per_j / base.k_wear_per_j;
        params.k_wear_per_j *= p.wear_scale;
        req.compound = Some(params);
        let accepted = world.request_strategy_service(id, req, next, ratio, p.brief_extra);
        p.fuel_deadline = if accepted {
            new_deadline
        } else {
            previous_deadline
        };
        accepted
    }
    pub(crate) fn record_fits(&mut self, world: &World, ctl: &PitControl) {
        let tick = world.sim_tick();
        for (i, p) in self.cars.iter_mut().enumerate() {
            let e = &world.vehicles()[i];
            let count = e.vehicle.tyre_fits();
            let id = world.car_compound_id(VehicleId(i)).unwrap_or(0);
            if count > p.fit_count {
                p.fit_count = count;
                p.used_mask |= 1 << id;
                p.outlap = Some(e.laps_completed);
                self.events.push(StrategyEvent {
                    tick,
                    car: i as u32,
                    kind: 3,
                    compound_id: id,
                    stop_count: count,
                    other: e.laps_completed,
                });
            }
            let stop = ctl.stops(i);
            let state = match ctl.state(i) {
                PitState::Out => 0,
                PitState::Called => 1,
                PitState::Released => 2,
                PitState::Done => 3,
                PitState::Dnf => 4,
            };
            if state == 1 && p.last_state != 1 {
                self.events.push(StrategyEvent {
                    tick,
                    car: i as u32,
                    kind: 2,
                    compound_id: p.called_compound.unwrap_or(id),
                    stop_count: stop,
                    other: e.laps_completed,
                });
            }
            p.last_state = state;
            let entry = ctl.current_entry_lap(i);
            if entry != p.last_entry {
                if let Some(l) = entry {
                    self.events.push(StrategyEvent {
                        tick,
                        car: i as u32,
                        kind: 8,
                        compound_id: id,
                        stop_count: stop,
                        other: l,
                    });
                }
                p.last_entry = entry;
            }
            if ctl.state(i) == PitState::Done && stop > p.last_stops {
                p.last_stops = stop;
                p.called_compound = None;
                self.events.push(StrategyEvent {
                    tick,
                    car: i as u32,
                    kind: 5,
                    compound_id: id,
                    stop_count: stop,
                    other: e.laps_completed,
                });
            }
        }
    }
    // Report rule obligations at the real checker without introducing a new penalty or changing rank.
    pub(crate) fn record_checker(&mut self, world: &World, ctl: &PitControl, i: usize) {
        let p = &mut self.cars[i];
        if p.checked {
            return;
        }
        p.checked = true;
        let needs_two = p.rules.mandatory
            && !p.rules.fixed_trial
            && !p.rules.rain
            && p.rules.class != RaceClass::Road
            && p.rules.race_laps >= p.rules.compound_threshold;
        let first_legal = p.rules.first.zip(p.rules.last).is_some_and(|(a, b)| {
            ctl.entry_lap(i).is_some_and(|lap| (a..=b).contains(&lap)) && ctl.stops(i) >= 1
        });
        p.rule_unmet =
            (p.rules.mandatory && !first_legal) || (needs_two && p.used_mask.count_ones() < 2);
        if p.rule_unmet {
            self.events.push(StrategyEvent {
                tick: world.sim_tick(),
                car: i as u32,
                kind: 6,
                compound_id: world.car_compound_id(VehicleId(i)).unwrap_or(0),
                stop_count: ctl.stops(i),
                other: p.used_mask,
            });
        }
    }
    pub(crate) fn status(&self, world: &World, ctl: &PitControl) -> Vec<StrategyCarStatus> {
        self.cars
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let id = VehicleId(i);
                let lap = world.vehicles()[i].laps_completed;
                let first = p.rules.first.unwrap_or(0);
                let last = p.rules.last.unwrap_or(0);
                StrategyCarStatus {
                    car: i as u32,
                    compound_id: world.car_compound_id(id).unwrap_or(0),
                    stint_laps: p.outlap.map_or(lap, |fit| lap.saturating_sub(fit)),
                    stops: ctl.stops(i),
                    used_mask: p.used_mask,
                    pace_mode: pace_number(p.pace),
                    first,
                    last,
                    window_state: if first == 0 {
                        0
                    } else if lap < first {
                        1
                    } else if lap <= last {
                        2
                    } else {
                        3
                    },
                    extra_stop_possible: first != 0
                        && p.rules.race_laps >= 10
                        && lap < p.rules.race_laps
                        && ctl.stops(i) < 3,
                    tick: world.sim_tick(),
                }
            })
            .collect()
    }
    pub(crate) fn events(&self) -> &[StrategyEvent] {
        &self.events
    }
    pub(crate) fn decisions(&self) -> Vec<Option<(u32, String)>> {
        self.cars
            .iter()
            .map(|p| {
                p.decision
                    .map(|d| (p.decision_lap, format!("{:?}", d.reason)))
            })
            .collect()
    }
    pub(crate) fn scores(&self) -> Vec<Option<(u32, String, f64, f64)>> {
        self.cars
            .iter()
            .map(|p| {
                p.decision.map(|d| {
                    (
                        p.decision_lap,
                        format!("{:?}", d.reason),
                        d.now_cost,
                        d.wait_cost,
                    )
                })
            })
            .collect()
    }
}
// One pass over the already-published rank order, no per-car allocation/filter.
// Missing (retired) cars stay None; a class boundary is an absent neighbour.
fn class_neighbours(
    rank: impl IntoIterator<Item = (VehicleId, RaceClass)>,
) -> [Option<(Option<VehicleId>, Option<VehicleId>)>; CARS] {
    let mut neighbours = [None; CARS];
    let mut last: [Option<VehicleId>; 4] = [None; 4];
    for (id, cls) in rank {
        let k = match cls {
            RaceClass::Gt3 => 0,
            RaceClass::Formula => 1,
            RaceClass::Road => 2,
            RaceClass::Mixed => 3,
        };
        let front = last[k];
        neighbours[id.0] = Some((front, None));
        if let Some(p) = front {
            neighbours[p.0].as_mut().expect("previous published rank").1 = Some(id);
        }
        last[k] = Some(id);
    }
    neighbours
}
// Coarse public timestamp gap, never the precise current actor separation.
/// A hard in-path bound or stand-off queue already demanding deceleration/lateral force:
/// neutralize tactical pace bias rather than ask for acceleration into the same hazard.
fn active_traffic_cap(
    restriction: sim_driver::TargetRestriction,
    brake: f64,
    observed_grip_usage: f64,
) -> bool {
    matches!(
        restriction,
        sim_driver::TargetRestriction::TrafficSafety | sim_driver::TargetRestriction::Queue
    ) && (brake > 0.05 || observed_grip_usage >= 0.90)
}
fn trusted_gap(g: f64, age: f64) -> Option<f64> {
    if !g.is_finite() || !age.is_finite() || age > 12.0 || age < 0.0 {
        return None;
    }
    let uncertainty = 0.10 + 0.04 * age;
    if (g - uncertainty < 1.0 && g + uncertainty > 1.0)
        || (g - uncertainty < 3.0 && g + uncertainty > 3.0)
    {
        None
    } else {
        Some(g)
    }
}
// The same one-lap/5% service reserve as 4b, with a separate delayed-arrival
// feasibility check for the next stop's actual 23.5 kg and tank limits.
fn safe_split_fuel(
    fuel: f64,
    p: f64,
    tank: f64,
    to_next: f64,
    remaining: f64,
    full: f64,
) -> Option<f64> {
    if ![fuel, p, tank, to_next, remaining, full]
        .iter()
        .all(|x| x.is_finite())
        || p <= 0.0
        || fuel < 0.0
        || tank < fuel
        || to_next <= 0.0
        || remaining <= to_next + 1.0
    {
        return None;
    }
    let burn = p * 1.05;
    let q = (burn * (to_next + 1.0) - fuel).max(0.0);
    if q >= full || q > 23.5 || fuel + q > tank {
        return None;
    }
    for delay in [0.0, 1.0] {
        let at_next = fuel + q - burn * (to_next + delay);
        if at_next < -1e-9 {
            return None;
        }
        let terminal = burn * (remaining - to_next - delay + 1.0);
        let q2 = (terminal - at_next.max(0.0)).max(0.0);
        if q2 > 23.5 || at_next + q2 > tank {
            return None;
        }
    }
    Some(q)
}
#[cfg(test)]
mod split_tests {
    use super::safe_split_fuel;
    #[test]
    fn class_neighbours_matches_previous_filter_in_mixed_and_retired_field() {
        use super::{class_neighbours, RaceClass, VehicleId, CARS};
        let rank = [
            (VehicleId(4), RaceClass::Formula),
            (VehicleId(1), RaceClass::Gt3),
            (VehicleId(0), RaceClass::Formula),
            (VehicleId(6), RaceClass::Road),
            (VehicleId(3), RaceClass::Gt3),
            (VehicleId(2), RaceClass::Formula),
        ];
        let actual = class_neighbours(rank);
        for i in 0..CARS {
            let expected = rank.iter().find(|(id, _)| id.0 == i).map(|(_, cls)| {
                let old: Vec<_> = rank
                    .iter()
                    .filter(|(_, c)| c == cls)
                    .map(|(id, _)| *id)
                    .collect();
                let pos = old.iter().position(|id| id.0 == i).unwrap();
                (
                    pos.checked_sub(1).map(|j| old[j]),
                    old.get(pos + 1).copied(),
                )
            });
            assert_eq!(actual[i], expected);
        }
    }
    #[test]
    fn stale_or_boundary_gap_is_unknown() {
        assert_eq!(super::trusted_gap(0.2, 2.0), Some(0.2));
        assert_eq!(super::trusted_gap(5.0, 2.0), Some(5.0));
        assert_eq!(super::trusted_gap(5.0, 13.0), None);
        assert_eq!(super::trusted_gap(0.95, 4.0), None);
        assert_eq!(super::trusted_gap(3.1, 4.0), None);
    }
    #[test]
    fn active_traffic_cap_preserves_open_and_ordinary_pace() {
        use sim_driver::TargetRestriction::*;
        assert!(super::active_traffic_cap(TrafficSafety, 0.423, 0.80));
        assert!(super::active_traffic_cap(Queue, 0.0, 0.96));
        assert!(!super::active_traffic_cap(TrafficSafety, 0.0, 0.60));
        assert!(!super::active_traffic_cap(FollowingGap, 0.42, 0.96));
        assert!(!super::active_traffic_cap(Pace, 0.42, 0.96));
        assert!(!super::active_traffic_cap(BrakingHorizon, 0.42, 0.96));
    }
    #[test]
    fn only_future_safe_split_and_no_short_fill() {
        assert_eq!(safe_split_fuel(7.0, 2.0, 90.0, 0.0, 20.0, 23.5), None);
        assert_eq!(safe_split_fuel(7.0, 2.0, 90.0, 3.0, 20.0, 23.5), None);
        let q = safe_split_fuel(7.0, 2.0, 90.0, 5.0, 12.0, 23.5).unwrap();
        assert!((q - 5.6).abs() < 1e-9);
    }
}
fn pace_number(m: PaceMode) -> u32 {
    match m {
        PaceMode::Normal => PACE_NORMAL,
        PaceMode::Push => PACE_PUSH,
        PaceMode::Save => PACE_SAVE,
    }
}
#[cfg(feature = "snapshot-tools")]
sim_snapshot::state_record!(FuelPlan{1=>per_lap,2=>laps,3=>rate});
#[cfg(feature = "snapshot-tools")]
sim_snapshot::state_record!(CarPlan{1=>rules,2=>pref,3=>wear_scale,4=>brief_extra,5=>fuel,6=>used_mask,7=>fit_count,8=>last_stops,9=>last_state,10=>pace,11=>decision_lap,12=>decision,13=>called_compound,14=>fuel_deadline,15=>outlap,16=>last_entry,17=>rule_unmet,18=>checked});
#[cfg(feature = "snapshot-tools")]
sim_snapshot::state_record!(StrategyEvent{1=>tick,2=>car,3=>kind,4=>compound_id,5=>stop_count,6=>other});
#[cfg(feature = "snapshot-tools")]
sim_snapshot::state_record!(TeamStrategyV2{1=>cars,2=>events,3=>fixed_lap,4=>timing}; course = Default::default());
#[cfg(feature = "snapshot-tools")]
sim_snapshot::state_record!(PublishedTiming{1=>sector,2=>lap,3=>recent,4=>prior});

#[cfg(test)]
mod actual_checker_tests {
    use super::*;
    #[test]
    fn strategy_obligation_only_at_actual_checker() {
        use crate::race_setup::{PitChoice, RaceSetup};
        let setup = RaceSetup {
            class: RaceClass::Formula,
            field_size: 1,
            laps: 15,
            pit: PitChoice::Mandatory,
            strategy_v2: true,
            ..RaceSetup::default()
        };
        let seed = 1812594769;
        let resolved = crate::race_setup::resolve(&setup, seed).unwrap();
        let mut race = RaceSession::new_from_resolved(
            include_str!("../../../assets/tracks/aoyama_ring.track.json"),
            include_str!("../../../assets/vehicles/formula_x.spec.json"),
            include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
            seed,
            &resolved,
        )
        .unwrap();
        race.configure_venue_walls(include_str!(
            "../../../assets/tracks/aoyama_ring.venue.json"
        ))
        .unwrap();
        for _ in 0..10000 {
            race.step(1);
            if race.world().vehicles()[0].laps_completed >= 2 {
                break;
            }
        }
        assert!(race.world().vehicles()[0].laps_completed >= 2);
        assert!(!race.pit.strategy_v2.as_ref().unwrap().cars[0].checked);
        assert!(!race.strategy_events().unwrap().iter().any(|e| e.kind == 6));
        for _ in 0..120000 {
            race.step(1);
            if race.results.seen[0] {
                break;
            }
        }
        let state = &race.pit.strategy_v2.as_ref().unwrap().cars[0];
        assert!(race.results.seen[0]);
        assert!(state.checked);
        assert!(race.checker_crossing(0).is_some());
        assert!(!state.rule_unmet);
        assert!(state.used_mask.count_ones() >= 2);
        assert_eq!(race.pit.ctl.stops(0), 1);
    }
}

#[cfg(test)]
mod economy_diagnostic {
    use super::*;
    use crate::race_setup::{PitChoice, RaceSetup};
    /// Forced schedule for measurement only: the product planner never receives this override.
    fn stint_case(
        class: RaceClass,
        ids: &[u32],
        planned: &[u32],
        laps: u32,
        light: bool,
    ) -> (f64, f64, Vec<u32>, Vec<u32>, Vec<f64>, Vec<f64>, usize) {
        let mut setup = RaceSetup {
            class,
            field_size: 1,
            laps,
            pit: PitChoice::Mandatory,
            strategy_v2: true,
            ..RaceSetup::default()
        };
        if class == RaceClass::Gt3 {
            setup.lineup = crate::race_setup::Lineup::Counts;
            setup.gt3_counts[0] = 1;
        }
        let seed = 1812594769;
        let mut resolved = crate::race_setup::resolve(&setup, seed).unwrap();
        if light {
            resolved.set_load(laps, 1.0);
        }
        let deadline = resolved.wear.as_ref().unwrap().last_lap[0];
        let mut stops = planned.to_vec();
        stops[0] = stops[0].min(deadline);
        assert!(resolved
            .config
            .pit_call_policy
            .window()
            .is_some_and(|(a, b)| (a..=b).contains(&stops[0])));
        let initial_fuel = resolved.start_fuel_kg[0];
        resolved.stop_lap = Some(stops[0]);
        resolved.set_initial_compounds(&[ids[0]]).unwrap();
        let spec = if class == RaceClass::Formula {
            include_str!("../../../assets/vehicles/formula_x.spec.json")
        } else {
            include_str!("../../../assets/vehicles/gt_proto_a.spec.json")
        };
        let mut race = RaceSession::new_from_resolved(
            include_str!("../../../assets/tracks/aoyama_ring.track.json"),
            spec,
            include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
            seed,
            &resolved,
        )
        .unwrap();
        race.configure_venue_walls(include_str!(
            "../../../assets/tracks/aoyama_ring.venue.json"
        ))
        .unwrap();
        let mut actual_stationary = Vec::new();
        let mut net_refuel = Vec::new();
        let mut service_start = None;
        let mut last_count = 0;
        let mut previous_fuel = initial_fuel;
        let mut positive_fill = 0.0;
        let mut measured_fill = Vec::new();
        for _ in 0..240000 {
            let k = race.pit.ctl.stops(0) as usize;
            let e = &race.world().vehicles()[0];
            let lap = e.laps_completed;
            let s = e.coord.s;
            if k > 0
                && k < stops.len()
                && lap == stops[k]
                && race.pit.ctl.state(0) == PitState::Done
                && race.pit.ctl.at_call_gate(s)
            {
                assert!(race.pit.ctl.begin_extra_cycle(0, lap, laps, s));
            }
            race.step(1);
            let k = race.pit.ctl.stops(0) as usize;
            if k < stops.len() && race.pit.ctl.state(0) == PitState::Called {
                let p = &mut race.pit.strategy_v2.as_mut().unwrap().cars[0];
                p.called_compound = Some(ids[k + 1]);
                p.decision = Some(Decision {
                    call: true,
                    compound: ids[k + 1],
                    reason: planner::Reason::FixedTrial,
                    now_cost: 0.0,
                    wait_cost: 0.0,
                    planned_stops: (stops.len() - k) as u32,
                    next_stop_lap: Some(stops[k]),
                    following_stop_lap: stops.get(k + 1).copied(),
                    refuel_kg: 0.0,
                });
            }
            let e = &race.world().vehicles()[0];
            let fuel = e
                .vehicle
                .state()
                .consumables
                .and_then(|c| c.fuel_kg)
                .unwrap_or(0.0);
            if e.vehicle.service_active() && service_start.is_none() {
                service_start = Some(fuel);
            }
            positive_fill += (fuel - previous_fuel).max(0.0);
            previous_fuel = fuel;
            if !e.vehicle.service_active() {
                if let Some(f) = service_start.take() {
                    net_refuel.push(fuel - f);
                }
            }
            if k > last_count {
                actual_stationary.push(race.pit_stationary_s(0));
                measured_fill.push(positive_fill);
                positive_fill = 0.0;
                last_count = k;
            }
            if race.results.seen[0] {
                break;
            }
        }
        let entry: Vec<_> = race
            .strategy_events()
            .unwrap()
            .iter()
            .filter(|e| e.kind == 8)
            .map(|e| e.other)
            .collect();
        let fit: Vec<_> = race
            .strategy_events()
            .unwrap()
            .iter()
            .filter(|e| e.kind == 3)
            .map(|e| e.compound_id)
            .collect();
        let final_fuel = race.world().vehicles()[0]
            .vehicle
            .state()
            .consumables
            .and_then(|c| c.fuel_kg)
            .unwrap_or(0.0);
        let time = race
            .checker_crossing(0)
            .map(|(_, tick)| (tick - race.green_tick().unwrap()) as f64 / TICKS_PER_S)
            .unwrap_or(f64::INFINITY);
        let violations = race.pit_violations().len();
        println!("ECONOMY30 class={class:?} planned={stops:?} deadline={deadline} recipe={ids:?} actual_entry={entry:?} actual_fit={fit:?} stationary={actual_stationary:?} fuel_start={initial_fuel:.6} fuel_finish={final_fuel:.6} net_refuel={net_refuel:?} positive_fill={measured_fill:?} time={time:.6} actual_stops={} violations={violations}",race.pit.ctl.stops(0));
        assert_eq!(entry, stops, "actual scheduled entries");
        assert_eq!(fit, ids[1..], "physical compound replacements");
        assert!(time.is_finite());
        assert_eq!(race.pit.ctl.stops(0) as usize, stops.len());
        assert!(final_fuel > 0.0);
        if light {
            assert!(measured_fill.iter().sum::<f64>() > 0.1);
            assert!(measured_fill.iter().all(|&q| q <= 23.5 + 1e-6));
        }
        (
            time,
            initial_fuel,
            entry,
            fit,
            actual_stationary,
            measured_fill,
            violations,
        )
    }
    #[test]
    fn strategy_thirty_lap_economics_diagnostic() {
        let cases = std::thread::scope(|scope| {
            let g1 = scope.spawn(|| stint_case(RaceClass::Gt3, &[4, 5], &[14], 30, false));
            let g2 = scope.spawn(|| stint_case(RaceClass::Gt3, &[5, 4, 4], &[11, 20], 30, false));
            let f1 = scope.spawn(|| stint_case(RaceClass::Formula, &[6, 8], &[13], 30, false));
            let f2 =
                scope.spawn(|| stint_case(RaceClass::Formula, &[8, 6, 6], &[12, 21], 30, false));
            (
                g1.join().unwrap(),
                g2.join().unwrap(),
                f1.join().unwrap(),
                f2.join().unwrap(),
            )
        });
        assert_eq!(cases.0 .1.to_bits(), cases.1 .1.to_bits());
        assert_eq!(cases.2 .1.to_bits(), cases.3 .1.to_bits());
        println!(
            "ECONOMY30_DELTA gt3={:.6} formula={:.6}",
            cases.1 .0 - cases.0 .0,
            cases.3 .0 - cases.2 .0
        );
    }
    #[test]
    fn strategy_actual_light_gt3_fuel_split() {
        let one = stint_case(RaceClass::Gt3, &[4, 5], &[6], 15, true);
        let two = stint_case(RaceClass::Gt3, &[5, 4, 4], &[6, 11], 15, true);
        assert_eq!(one.1.to_bits(), two.1.to_bits());
        println!("FUEL15 one_fill={:?} two_fill={:?}", one.5, two.5);
        assert!(two.5[1] > 0.1);
    }
}
