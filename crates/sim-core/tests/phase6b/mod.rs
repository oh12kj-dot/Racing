//! Phase 6B wiring and helpers (`docs/phase-6b-pits.md`): connects sim-race's `PitControl` to
//! the World, as `StageCWiring` does for blue flags. sim-race and sim-core know nothing of
//! each other; this layer does.
#![allow(dead_code)]

use sim_core::{VehicleEntry, VehicleId, World};
use sim_driver::PitInstruction;
use sim_race::{
    OwnReading, PaceMode, PitCarInput, PitControl, PitPlan, PitRules, PitState, PublicCar,
    RaceControl, StrategyAi,
};
use sim_track::{PitLaneDef, Track};
use sim_vehicle::{ServiceRequest, WheelIndex};

/// The bundled pit lane.
pub fn pit_def() -> PitLaneDef {
    PitLaneDef::from_json_str(include_str!(
        "../../../../assets/tracks/aoyama_ring.pit.json"
    ))
    .expect("bundled pit lane is valid")
}

/// The race rules of the contract (section 6).
pub fn race_rules() -> PitRules {
    PitRules {
        window_open_s: 1500.0,
        window_close_s: 2100.0,
        min_stationary_s: 25.0,
        call_s: 3300.0,
        ticks_per_s: 60.0,
    }
}

/// Fixture rules: the window is always open.
pub fn fixture_rules() -> PitRules {
    PitRules {
        window_open_s: 0.0,
        window_close_s: 1.0e9,
        ..race_rules()
    }
}

/// Laps of the race window: called from the lap the window opens, by lap time about 92 s.
pub const RACE_STOP_LAPS: (u32, u32) = (16, 20);

/// Translates race control's decisions into World calls.
pub struct PitWiring {
    pub ctl: PitControl,
    pub fit_temp_c: f64,
    pub refuel_kg: f64,
    held_call: Vec<bool>,
    requested: Vec<bool>,
    retired_on_pit: Vec<u32>,
    /// Whether the race runs (cars not held by the race state; 6B Open 10). Set by the caller
    /// before `update`; true by default.
    pub race_running: bool,
}

impl PitWiring {
    pub fn new(world: &World, def: PitLaneDef, rules: PitRules, plan: PitPlan) -> PitWiring {
        let n = plan.stop_lap.len();
        PitWiring {
            ctl: PitControl::new(def, rules, plan, world.track().length()),
            fit_temp_c: 60.0,
            refuel_kg: 0.0,
            held_call: vec![false; n],
            requested: vec![false; n],
            retired_on_pit: vec![0; n],
            race_running: true,
        }
    }

    /// One tick, before the World steps.
    pub fn update(
        &mut self,
        world: &mut World,
        green: Option<u64>,
        retired: &dyn Fn(usize) -> bool,
    ) {
        let tick = world.sim_tick();
        let inputs: Vec<PitCarInput> = world
            .vehicles()
            .iter()
            .enumerate()
            .map(|(i, e)| PitCarInput {
                laps: e.laps_completed,
                s: e.coord.s,
                t: e.coord.t,
                speed: e.vehicle.state().forward_speed().abs(),
                services_done: e.vehicle.services_done(),
                retired: retired(i),
            })
            .collect();
        self.ctl
            .update_running(tick, green, self.race_running, &inputs);
        for i in 0..inputs.len() {
            let id = VehicleId(i);
            let called = self.ctl.is_called(i);
            if called {
                let (box_s, box_offset_m) = self.ctl.box_of(i);
                world.set_pit_call(
                    id,
                    Some(PitInstruction {
                        box_s,
                        box_offset_m,
                        released: self.ctl.is_released(i),
                    }),
                );
                if !self.requested[i] && self.ctl.stationary_s(i) > 0.0 {
                    self.requested[i] = true;
                    world.request_service(
                        id,
                        ServiceRequest {
                            tyre_time_s: Some(self.ctl.tyre_time_s(i)),
                            refuel_kg: self.refuel_kg,
                            fit_temp_c: self.fit_temp_c,
                            compound: None,
                        },
                    );
                }
            } else if self.held_call[i] {
                world.set_pit_call(id, None);
            }
            self.held_call[i] = called;
        }
    }

    /// Race-control duties of the procedure (contract 5, 7.2, 8), after [`PitWiring::update`]: a
    /// car holding a call is under race control's deadlines, not the stall rule; a stuck car is
    /// retired; a retired car on the pit surface is withdrawn after 60 s. Returns what happened.
    pub fn race_control(
        &mut self,
        world: &mut World,
        rc: &mut RaceControl,
        tick: u64,
    ) -> Vec<(usize, &'static str)> {
        let mut log = Vec::new();
        for i in 0..self.held_call.len() {
            let id = VehicleId(i);
            if self.held_call[i] && !rc.is_retired(i) {
                rc.hold_progress(i, world.vehicles()[i].coord.s, tick);
            }
            if self.ctl.wants_retire(i) && !rc.is_retired(i) {
                rc.retire(i);
                log.push((i, "retired"));
            }
            let on_pit = world.track().surface_at(world.vehicles()[i].coord)
                == sim_track::SurfaceKind::PitLane;
            if rc.is_retired(i) && on_pit && !world.is_withdrawn(id) {
                self.retired_on_pit[i] += 1;
                if self.retired_on_pit[i] >= 3600 {
                    world.withdraw(id);
                    log.push((i, "withdrawn"));
                }
            }
        }
        log
    }

    /// Cars holding a pit call, for filtering blue flags.
    pub fn holds_call(&self, i: usize) -> bool {
        self.held_call[i]
    }
}

/// Which cars have a strategist (Phase 6C).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyArm {
    /// Nobody: the random plan, as 6B.
    None,
    /// Every car.
    All,
    /// Odd cars; even cars keep the random plan.
    Odd,
    /// Even cars; odd cars keep the random plan.
    Even,
}

impl StrategyArm {
    /// Whether car `i` has a strategist.
    pub fn has(self, i: usize) -> bool {
        match self {
            StrategyArm::None => false,
            StrategyArm::All => true,
            StrategyArm::Odd => i % 2 == 1,
            StrategyArm::Even => i % 2 == 0,
        }
    }
}

/// The driver's pace bias of each mode (contract section 10).
pub const PACE_BIAS_PUSH: f64 = 0.10;
pub const PACE_BIAS_SAVE: f64 = -0.10;

/// Connects the strategists to the timing they may see and to the calls they may make.
pub struct StrategyWiring {
    pub ai: StrategyAi,
    pub mode_laps: Vec<[u32; 3]>,
    mode: Vec<PaceMode>,
}

impl StrategyWiring {
    pub fn new(ai: StrategyAi, n: usize) -> StrategyWiring {
        StrategyWiring {
            ai,
            mode_laps: vec![[0; 3]; n],
            mode: vec![PaceMode::Normal; n],
        }
    }

    /// One tick, before the pit wiring's update, which then acts on a box call the same tick.
    pub fn update(
        &mut self,
        world: &mut World,
        pit: &mut PitWiring,
        green: Option<u64>,
        retired: &dyn Fn(usize) -> bool,
    ) {
        let tick = world.sim_tick();
        let field: Vec<PublicCar> = world
            .vehicles()
            .iter()
            .enumerate()
            .map(|(i, e)| PublicCar {
                laps: e.laps_completed,
                on_pit: world.track().surface_at(e.coord) == sim_track::SurfaceKind::PitLane,
                stopped: matches!(pit.ctl.state(i), PitState::Released | PitState::Done),
                retired: retired(i),
            })
            .collect();
        let own: Vec<Option<OwnReading>> = (0..field.len())
            .map(|i| {
                world.dash(VehicleId(i)).map(|d| OwnReading {
                    stint_laps: d.stint_laps,
                    tyre_min_c: d.tyre_temp_c[0].min(d.tyre_temp_c[1]),
                })
            })
            .collect();
        for (i, call) in self.ai.update(tick, green, &field, &own) {
            if call.box_this_lap {
                pit.ctl.set_stop_lap(i, field[i].laps);
            }
            if call.pace_mode != self.mode[i] {
                self.mode[i] = call.pace_mode;
                let bias = match call.pace_mode {
                    PaceMode::Push => PACE_BIAS_PUSH,
                    PaceMode::Normal => 0.0,
                    PaceMode::Save => PACE_BIAS_SAVE,
                };
                world.set_pace_bias(VehicleId(i), bias);
            }
            let slot = match call.pace_mode {
                PaceMode::Push => 0,
                PaceMode::Normal => 1,
                PaceMode::Save => 2,
            };
            self.mode_laps[i][slot] += 1;
        }
    }
}

/// Whether two cars' bodies overlap in the horizontal plane (separating axes).
pub fn bodies_overlap(a: &VehicleEntry, b: &VehicleEntry) -> bool {
    let rect = |e: &VehicleEntry| {
        let st = e.vehicle.state();
        let d = e.vehicle.params().dimensions;
        let f = st.forward();
        let r = st.right();
        (
            (st.position.x, st.position.z),
            (f.x, f.z),
            (r.x, r.z),
            0.5 * d.length,
            0.5 * d.width,
        )
    };
    let (pa, fa, ra, la, wa) = rect(a);
    let (pb, fb, rb, lb, wb) = rect(b);
    let d = (pb.0 - pa.0, pb.1 - pa.1);
    if d.0 * d.0 + d.1 * d.1 > 64.0 {
        return false;
    }
    let dot = |x: (f64, f64), y: (f64, f64)| x.0 * y.0 + x.1 * y.1;
    for axis in [fa, ra, fb, rb] {
        let ra_ext = la * dot(fa, axis).abs() + wa * dot(ra, axis).abs();
        let rb_ext = lb * dot(fb, axis).abs() + wb * dot(rb, axis).abs();
        if dot(d, axis).abs() > ra_ext + rb_ext {
            return false;
        }
    }
    true
}

/// Wheel contact points of a car against the limits: `(any outside, any > 1 m beyond)`.
pub fn wheels_vs_limits(track: &Track, e: &VehicleEntry) -> (bool, bool) {
    let st = e.vehicle.state();
    let params = e.vehicle.params();
    let mut outside = false;
    let mut beyond = false;
    for w in WheelIndex::ALL {
        let (center, _) = e.vehicle.wheel_world_transform(w);
        let contact = center - st.up() * params.tyre_radius(w);
        let (coord, _, _) = track.world_to_track_checked(contact, Some(e.coord.s));
        if !track.is_within_limits(coord) {
            outside = true;
            let (w_left, w_right) = {
                let f = track.frame_at(coord.s);
                (f.width_left, f.width_right)
            };
            // Kerbs are within the limits, so this is at least the kerb's width short of the
            // white line; 1 m beyond the limits is judged from the kerb edge's overlay-free
            // equivalent: the distance past the track's white line less the 1.5 m kerb.
            let past = (coord.t - w_left).max(-coord.t - w_right) - 1.5;
            if past > 1.0 {
                beyond = true;
            }
        }
    }
    (outside, beyond)
}

/// The excursion episodes of criterion 1b for one car.
#[derive(Default, Clone, Debug)]
pub struct Episodes {
    open: Option<u64>,
    last_outside: u64,
    streak: u32,
    pub done: Vec<(u64, u64)>,
}

impl Episodes {
    pub fn update(&mut self, tick: u64, outside: bool, beyond: bool) {
        if outside {
            self.last_outside = tick;
            self.streak = 0;
        } else {
            self.streak += 1;
        }
        match self.open {
            None => {
                if beyond {
                    match self.done.last().copied() {
                        Some((st, end)) if tick - end < 300 => {
                            self.done.pop();
                            self.open = Some(st);
                        }
                        _ => self.open = Some(tick),
                    }
                }
            }
            Some(st) => {
                if self.streak >= 60 {
                    self.done.push((st, self.last_outside));
                    self.open = None;
                }
            }
        }
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn count(&self) -> usize {
        self.done.len() + usize::from(self.open.is_some())
    }

    pub fn longest_ticks(&self) -> u64 {
        self.done.iter().map(|(a, b)| b - a + 1).max().unwrap_or(0)
    }
}
