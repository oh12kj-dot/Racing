//! World construction, hold rules and the trace digest of the B2 fixtures.
//!
//! This file uses only the World API that exists at the commit before the B2 state
//! machine, so that the flag-free baseline can be run unchanged on that commit to
//! record the bitwise reference digest (fixture 11).

use super::spec::{CarSpec, Fixture, Hold};
use sim_core::{ControlInput, DriverModel, RacingLine, VehicleId, World, STATIONARY_HOLD};
use sim_math::Rng;
use sim_track::load_track;
use sim_vehicle::VehicleParams;
use std::path::PathBuf;

pub fn params() -> VehicleParams {
    VehicleParams::from_json_str(include_str!(
        "../../../../assets/vehicles/gt_proto_a.spec.json"
    ))
    .expect("gt_proto_a loads")
}

pub fn model_of(car: &CarSpec) -> DriverModel {
    DriverModel {
        pace: car.skill.0,
        braking_skill: car.skill.1,
        cornering_skill: car.skill.2,
        error_rate: 0.0,
        ..DriverModel::balanced()
    }
}

/// The fixture's World: Aoyama, gt_proto_a, default wake and avoidance. Cars are
/// spawned in the order of `fixture.cars`, so the index is the `VehicleId`.
pub fn build_world(fixture: &Fixture) -> World {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads");
    let p = params();
    let mut world = World::new(track);
    world.attach_racing_line(RacingLine::generate(
        world.track(),
        &p,
        RacingLine::DEFAULT_STEP_M,
    ));
    let race = Rng::from_seed(fixture.race_seed);
    for (i, car) in fixture.cars.iter().enumerate() {
        let s = world
            .track()
            .wrap_s(world.track().start_finish_s() + car.s_from_sf_m);
        let t = world.racing_line().unwrap().trajectory().t_at(s) + car.dt_from_line_m;
        let id = world
            .spawn_with_driver(
                p.clone(),
                s,
                t,
                model_of(car),
                sim_core::rng::driver_rng(&race, VehicleId(i)),
            )
            .expect("spawn");
        assert_eq!(id, VehicleId(i));
        // The confirmed laps the authority wiring credits (Phase 5 Amendment 7).
        world.set_lap_credit(id, car.start_laps);
    }
    world
}

/// Release state of the held cars. A car with [`Hold::Forever`] is never released; one
/// with [`Hold::UntilTick`] runs its Driver from that decision tick on.
pub struct Holds;

impl Holds {
    pub fn new(_fixture: &Fixture) -> Holds {
        Holds
    }

    /// The override list for the decision tick `tick`.
    pub fn overrides(&mut self, fixture: &Fixture, world: &World) -> Vec<Option<ControlInput>> {
        let tick = world.sim_tick();
        fixture
            .cars
            .iter()
            .map(|c| {
                let held = match c.hold {
                    Hold::Free => false,
                    Hold::Forever => true,
                    Hold::UntilTick(n) => tick < n,
                };
                held.then_some(STATIONARY_HOLD)
            })
            .collect()
    }
}

/// FNV-1a fold of one tick of every car's full state and Driver outputs (the same
/// fields the B1 transport trace hashes; none of them involves the B2 telemetry).
/// FNV-1a over the bytes written to it: `write!(FnvSink(&mut h), ..)` folds exactly the bytes
/// `format!(..)` would produce, without building the `String` (docs/sim-speedup.md O2).
pub struct FnvSink<'a>(pub &'a mut u64);

impl std::fmt::Write for FnvSink<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let mut h = *self.0;
        for byte in s.bytes() {
            h = (h ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
        *self.0 = h;
        Ok(())
    }
}

pub fn fold_trace(world: &World, hash: &mut u64) {
    use std::fmt::Write as _;
    for (i, entry) in world.vehicles().iter().enumerate() {
        let driver = world.driver(VehicleId(i)).unwrap();
        write!(
            FnvSink(hash),
            "{:?}|{:?}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
            entry.vehicle.state(),
            entry.coord,
            entry.laps_completed,
            driver.last_input(),
            driver.intent(),
            driver.plan(),
            driver.perceived(),
            driver.traffic(),
            driver.driver_state(),
            driver.gap()
        )
        .expect("FnvSink never fails");
    }
}

/// One car's [`fold_trace`] text (the same bytes `fold_trace` hashes for car `i`).
pub fn trace_text(world: &World, i: usize, b: &mut String) {
    use std::fmt::Write as _;
    let entry = &world.vehicles()[i];
    let driver = world.driver(VehicleId(i)).unwrap();
    b.clear();
    write!(
        b,
        "{:?}|{:?}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
        entry.vehicle.state(),
        entry.coord,
        entry.laps_completed,
        driver.last_input(),
        driver.intent(),
        driver.plan(),
        driver.perceived(),
        driver.traffic(),
        driver.driver_state(),
        driver.gap()
    )
    .expect("String never fails");
}

/// FNV-1a of a sequence of texts on its own thread (docs/sim-speedup.md section 9): the texts
/// of each tick are handed over in tick order and folded in that order, so the result is the
/// hash of the same bytes in the same order as folding them inline.
pub struct PipedFnv {
    tx: Option<std::sync::mpsc::SyncSender<Vec<String>>>,
    back: std::sync::mpsc::Receiver<Vec<String>>,
    handle: Option<std::thread::JoinHandle<u64>>,
}

impl PipedFnv {
    pub fn new(start: u64) -> PipedFnv {
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<String>>(8);
        let (back_tx, back) = std::sync::mpsc::channel::<Vec<String>>();
        let handle = std::thread::Builder::new()
            .name("trace-fnv".into())
            .spawn(move || {
                let mut h = start;
                for bufs in rx {
                    let mut sink = FnvSink(&mut h);
                    for b in &bufs {
                        std::fmt::Write::write_str(&mut sink, b).expect("FnvSink never fails");
                    }
                    let _ = back_tx.send(bufs);
                }
                h
            })
            .expect("spawn trace hasher");
        PipedFnv {
            tx: Some(tx),
            back,
            handle: Some(handle),
        }
    }

    /// A recycled buffer set (empty when none has come back yet).
    pub fn buffers(&self) -> Vec<String> {
        self.back.try_recv().unwrap_or_default()
    }

    /// Hands over the texts of one tick (folded after every earlier tick's).
    pub fn push(&self, bufs: Vec<String>) {
        self.tx
            .as_ref()
            .unwrap()
            .send(bufs)
            .expect("trace hasher alive");
    }

    /// Waits for every handed-over text and returns the hash.
    pub fn finish(mut self) -> u64 {
        drop(self.tx.take());
        self.handle.take().unwrap().join().expect("trace hasher")
    }
}

pub const FNV_OFFSET: u64 = 0xcbf29ce484222325;

/// The flag-free run: no signal is ever delivered. Returns the digest of the whole
/// trace (fixture 11 compares it with the value recorded at the pre-B2 commit).
pub fn run_flag_free_digest(fixture: &Fixture) -> u64 {
    let mut world = build_world(fixture);
    let mut holds = Holds::new(fixture);
    let mut hash = FNV_OFFSET;
    let ticks = (fixture.duration_s * 60.0).round() as u64;
    for _ in 0..ticks {
        let overrides = holds.overrides(fixture, &world);
        world.step_sim_tick_with_overrides(&overrides);
        fold_trace(&world, &mut hash);
    }
    hash
}
