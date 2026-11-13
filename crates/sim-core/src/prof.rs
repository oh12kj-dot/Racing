//! Wall-clock profiling counters (`docs/sim-speedup.md`). Compiled only with the `sim-profile`
//! feature; without it every call is `f()` and nothing is recorded. Reads the clock only: no
//! simulation value depends on it (it is never an input to the step).

/// Profile slots of the World step.
#[derive(Clone, Copy, Debug)]
pub enum Slot {
    /// Building `NeighbourTruth` and the dash sensor before the Driver phase.
    PreDriver = 0,
    /// `Driver::update` for every car (one sim tick).
    Driver = 1,
    /// `contact::compute_external_forces` (per physics tick).
    Contact = 2,
    /// `wake::compute_aero_wakes_masked` (per physics tick).
    Wake = 3,
    /// `Vehicle::step_with_wake` for every car (per physics tick).
    VehicleStep = 4,
    /// `world_to_track` + `sync_track_position` for every car (per physics tick).
    Project = 5,
    /// The harness outside `World` (free for callers).
    Harness0 = 6,
    /// The harness outside `World` (free for callers).
    Harness1 = 7,
    /// The harness outside `World` (free for callers).
    Harness2 = 8,
    /// The harness outside `World` (free for callers).
    Harness3 = 9,
}

/// Number of slots.
pub const SLOTS: usize = 10;

/// Slot names in index order.
pub const NAMES: [&str; SLOTS] = [
    "pre_driver",
    "driver",
    "contact",
    "wake",
    "vehicle_step",
    "project",
    "harness0",
    "harness1",
    "harness2",
    "harness3",
];

#[cfg(feature = "sim-profile")]
mod imp {
    use std::cell::RefCell;
    thread_local! {
        pub static ACC: RefCell<[(u128, u64); super::SLOTS]> =
            const { RefCell::new([(0, 0); super::SLOTS]) };
    }
}

/// Runs `f`, adding its wall time to `slot` when profiling is compiled in.
#[inline(always)]
pub fn time<R>(slot: Slot, f: impl FnOnce() -> R) -> R {
    #[cfg(feature = "sim-profile")]
    {
        let t0 = std::time::Instant::now();
        let r = f();
        let ns = t0.elapsed().as_nanos();
        imp::ACC.with(|a| {
            let mut a = a.borrow_mut();
            a[slot as usize].0 += ns;
            a[slot as usize].1 += 1;
        });
        r
    }
    #[cfg(not(feature = "sim-profile"))]
    {
        let _ = slot;
        f()
    }
}

/// `(name, total nanoseconds, calls)` per slot on this thread; all zero without the feature.
pub fn snapshot() -> Vec<(&'static str, u128, u64)> {
    #[cfg(feature = "sim-profile")]
    {
        imp::ACC.with(|a| {
            let a = a.borrow();
            (0..SLOTS).map(|i| (NAMES[i], a[i].0, a[i].1)).collect()
        })
    }
    #[cfg(not(feature = "sim-profile"))]
    {
        NAMES.iter().map(|n| (*n, 0, 0)).collect()
    }
}

/// True when the `sim-profile` feature is compiled in.
pub const ENABLED: bool = cfg!(feature = "sim-profile");
