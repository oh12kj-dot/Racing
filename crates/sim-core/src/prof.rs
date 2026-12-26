//! Wall-clock profiling counters (`docs/sim-speedup.md`). Compiled only with the `sim-profile`
//! feature; without it every call is `f()` and nothing is recorded. Reads the clock only: no
//! simulation value depends on it (it is never an input to the step).
//!
//! The counters are per thread ([`snapshot`] returns the calling thread's). With a
//! [`StepPool`](crate::pool::StepPool) attached the profile is incomplete: the Driver slot
//! counts only the cars the calling thread ran (the workers' share stays in their own
//! thread-local counters), and the pooled physics path records neither `VehicleStep` nor
//! `Project`. Profile with a serial World.

/// Profile slots of the World step.
#[derive(Clone, Copy, Debug)]
pub enum Slot {
    /// `Driver::update` for every car (one sim tick; per car, on the thread that runs it).
    Driver = 0,
    /// `contact::compute_external_forces` (per physics tick).
    Contact = 1,
    /// `wake::compute_aero_wakes_masked` (per physics tick).
    Wake = 2,
    /// `Vehicle::step_with_constraint` for every car (per physics tick; serial path only).
    VehicleStep = 3,
    /// `world_to_track` + `sync_track_position` for every car (per physics tick; serial path
    /// only).
    Project = 4,
    /// The harness outside `World` (free for callers).
    Harness0 = 5,
    /// The harness outside `World` (free for callers).
    Harness1 = 6,
    /// The harness outside `World` (free for callers).
    Harness2 = 7,
    /// The harness outside `World` (free for callers).
    Harness3 = 8,
}

/// Number of slots.
pub const SLOTS: usize = 9;

/// Slot names in index order.
pub const NAMES: [&str; SLOTS] = [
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

/// `(name, total nanoseconds, calls)` per slot on this thread only (see the module doc for
/// what a pooled World leaves out); all zero without the feature.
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
