//! Persistent worker pool for the per-car phases of one World step (`docs/sim-speedup.md`
//! section 9).
//!
//! [`StepPool::run`] calls `f(j)` once for every `j` in `0..n`, spread over the caller and the
//! pool's workers, and returns when every call has returned. It never decides *what* is computed:
//! each `f(j)` must read only data that no other call writes and write only its own slot `j`, so
//! the result is the same bits whichever thread runs which `j` and in whatever order. The World
//! uses it only for phases with that shape (the Driver phase and the vehicle step of each car);
//! everything that combines cars (contact, wake, standings) stays serial and in index order.
//!
//! A pool of 1 thread runs `f(0), f(1), ...` on the caller, the serial order.

use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

type Job = dyn Fn(usize) + Sync;

/// Spin iterations before a waiting thread sleeps. The World dispatches five jobs per sim tick
/// a few microseconds apart (the Driver phase, then four physics steps), which spinning catches
/// without a sleep/wake round trip; between sim ticks the harness runs and the workers sleep.
/// Only how long a thread waits; it never changes what is computed. A benchmark that wants
/// another value passes it to [`StepPool::with_spin`] (the `tickrate` example reads it from
/// `SIM_POOL_SPIN`).
pub const SPIN_DEFAULT: u32 = 1000;

struct Shared {
    spin: u32,
    /// Bumped (Release) once the job fields below are written; workers wait for a new value.
    epoch: AtomicU64,
    /// Next `j` to claim.
    next: AtomicUsize,
    /// Workers that have not finished the current epoch.
    active: AtomicUsize,
    shutdown: AtomicBool,
    /// The current job and its length. Written only by the dispatcher while no worker is active
    /// (before the epoch bump), read by workers after they observe the bump.
    job: std::cell::UnsafeCell<(Option<*const Job>, usize)>,
    panic: Mutex<Option<Box<dyn std::any::Any + Send>>>,
    work_m: Mutex<()>,
    work_cv: Condvar,
    done_m: Mutex<()>,
    done_cv: Condvar,
}

// SAFETY: `job` is written only when `active == 0` and before the Release bump of `epoch`, and
// read only by workers after an Acquire load of that epoch and before they decrement `active`;
// the dispatcher does not return (and so the pointee outlives every read) until `active == 0`.
unsafe impl Sync for Shared {}
unsafe impl Send for Shared {}

/// A fixed set of worker threads. See the module documentation.
pub struct StepPool {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
    /// Workers started by a caller-supplied spawner ([`StepPool::with_spawner`]); they have no
    /// join handle and leave their loop on shutdown.
    spawned: usize,
    /// Serialises `run` calls from different threads.
    run_lock: Mutex<()>,
}

impl std::fmt::Debug for StepPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "StepPool({} threads)", self.threads())
    }
}

impl StepPool {
    #[cfg(feature = "snapshot-tools")]
    pub(crate) fn snapshot_settings(&self) -> Option<(usize, u32)> {
        (self.spawned == 0 && !cfg!(target_arch = "wasm32"))
            .then(|| (self.threads(), self.shared.spin))
    }

    /// A pool of `threads` threads in all (the caller counts as one; `threads - 1` workers).
    /// `threads <= 1` makes a pool without workers.
    pub fn new(threads: usize) -> StepPool {
        StepPool::with_spin(threads, SPIN_DEFAULT)
    }

    /// [`StepPool::new`] with `spin` spin iterations before a waiting thread sleeps instead of
    /// [`SPIN_DEFAULT`] (waiting only: the results are the same bits).
    pub fn with_spin(threads: usize, spin: u32) -> StepPool {
        let shared = Self::shared(spin);
        let workers = (1..threads.max(1))
            .map(|k| {
                let s = Arc::clone(&shared);
                std::thread::Builder::new()
                    .name(format!("sim-step-{k}"))
                    .spawn(move || worker(&s))
                    .expect("spawn sim step worker")
            })
            .collect();
        StepPool {
            shared,
            workers,
            spawned: 0,
            run_lock: Mutex::new(()),
        }
    }

    /// A pool of `threads` threads in all whose `threads - 1` workers are started by `spawn`,
    /// for targets where `std::thread::spawn` is unavailable (wasm32 with shared memory: the
    /// caller starts each worker on a Web Worker; docs/phase-6d-viewer-wiring.md section 8).
    /// `spawn` must run the given function on a thread of its own that shares this memory. The
    /// pool's scheduling is unchanged: what each `f(j)` computes does not depend on the thread
    /// that runs it. The caller must not dispatch a [`StepPool::run`] before every worker has
    /// started running (a dispatch waits for all workers).
    pub fn with_spawner(
        threads: usize,
        spawn: &dyn Fn(Box<dyn FnOnce() + Send + 'static>),
    ) -> StepPool {
        let shared = Self::shared(SPIN_DEFAULT);
        let n = threads.max(1) - 1;
        for _ in 0..n {
            let s = Arc::clone(&shared);
            spawn(Box::new(move || worker(&s)));
        }
        StepPool {
            shared,
            workers: Vec::new(),
            spawned: n,
            run_lock: Mutex::new(()),
        }
    }

    fn shared(spin: u32) -> Arc<Shared> {
        Arc::new(Shared {
            spin,
            epoch: AtomicU64::new(0),
            next: AtomicUsize::new(0),
            active: AtomicUsize::new(0),
            shutdown: AtomicBool::new(false),
            job: std::cell::UnsafeCell::new((None, 0)),
            panic: Mutex::new(None),
            work_m: Mutex::new(()),
            work_cv: Condvar::new(),
            done_m: Mutex::new(()),
            done_cv: Condvar::new(),
        })
    }

    /// Workers (threads besides the caller).
    fn worker_count(&self) -> usize {
        self.workers.len() + self.spawned
    }

    /// Threads in all, the caller included.
    pub fn threads(&self) -> usize {
        self.worker_count() + 1
    }

    /// Calls `f(j)` for every `j` in `0..n` and returns when all have returned. A panic in any
    /// call is re-raised here after every call has finished.
    pub fn run(&self, n: usize, f: &(dyn Fn(usize) + Sync)) {
        if self.worker_count() == 0 || n <= 1 {
            for j in 0..n {
                f(j);
            }
            return;
        }
        let _serial = self.run_lock.lock().unwrap_or_else(|e| e.into_inner());
        let s = &*self.shared;
        // SAFETY: lifetime erasure only; this function does not return before every worker has
        // finished with the pointer (`active == 0` below), so the borrow outlives every use.
        let job: *const Job =
            unsafe { std::mem::transmute::<&(dyn Fn(usize) + Sync), &'static Job>(f) };
        // SAFETY: no worker is active (the previous `run` waited for `active == 0`).
        unsafe {
            *s.job.get() = (Some(job), n);
        }
        s.next.store(0, Ordering::Relaxed);
        s.active.store(self.worker_count(), Ordering::Relaxed);
        {
            let _g = s.work_m.lock().unwrap_or_else(|e| e.into_inner());
            s.epoch.fetch_add(1, Ordering::Release);
            s.work_cv.notify_all();
        }
        claim(s, f, n);
        // Wait for the workers.
        let mut spins = 0;
        while s.active.load(Ordering::Acquire) != 0 && spins < s.spin {
            std::hint::spin_loop();
            spins += 1;
        }
        if s.active.load(Ordering::Acquire) != 0 {
            let mut g = s.done_m.lock().unwrap_or_else(|e| e.into_inner());
            while s.active.load(Ordering::Acquire) != 0 {
                g = s.done_cv.wait(g).unwrap_or_else(|e| e.into_inner());
            }
        }
        // SAFETY: no worker is active.
        unsafe {
            *s.job.get() = (None, 0);
        }
        let p = s.panic.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(p) = p {
            resume_unwind(p);
        }
    }
}

/// Claims and runs `j`s until none is left. A panic is stored and the remaining `j`s still run
/// (so every call has returned when `run` re-raises).
fn claim(s: &Shared, f: &(dyn Fn(usize) + Sync), n: usize) {
    loop {
        let j = s.next.fetch_add(1, Ordering::Relaxed);
        if j >= n {
            return;
        }
        if let Err(p) = catch_unwind(AssertUnwindSafe(|| f(j))) {
            let mut slot = s.panic.lock().unwrap_or_else(|e| e.into_inner());
            if slot.is_none() {
                *slot = Some(p);
            }
        }
    }
}

fn worker(s: &Shared) {
    let mut seen = 0u64;
    loop {
        // Wait for a new epoch: spin, then sleep.
        let mut spins = 0;
        let mut e = s.epoch.load(Ordering::Acquire);
        while e == seen && !s.shutdown.load(Ordering::Acquire) && spins < s.spin {
            std::hint::spin_loop();
            spins += 1;
            e = s.epoch.load(Ordering::Acquire);
        }
        if e == seen && !s.shutdown.load(Ordering::Acquire) {
            let mut g = s.work_m.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                e = s.epoch.load(Ordering::Acquire);
                if e != seen || s.shutdown.load(Ordering::Acquire) {
                    break;
                }
                g = s.work_cv.wait(g).unwrap_or_else(|e| e.into_inner());
            }
        }
        if s.shutdown.load(Ordering::Acquire) {
            return;
        }
        seen = e;
        // SAFETY: read after the Acquire load of the bumped epoch; the dispatcher keeps the job
        // alive until this worker decrements `active`.
        let (job, n) = unsafe { *s.job.get() };
        if let Some(job) = job {
            // SAFETY: as above.
            claim(s, unsafe { &*job }, n);
        }
        if s.active.fetch_sub(1, Ordering::AcqRel) == 1 {
            let _g = s.done_m.lock().unwrap_or_else(|e| e.into_inner());
            s.done_cv.notify_all();
        }
    }
}

impl Drop for StepPool {
    fn drop(&mut self) {
        {
            let _g = self.shared.work_m.lock().unwrap_or_else(|e| e.into_inner());
            self.shared.shutdown.store(true, Ordering::Release);
            self.shared.work_cv.notify_all();
        }
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
    }
}

/// A raw pointer that may cross threads, for writing disjoint slots of one slice from
/// [`StepPool::run`] jobs. Private: slot `j` is touched only by call `j` of one `run`.
#[derive(Clone, Copy)]
struct SlotPtr<T>(*mut T);
// SAFETY: see the type documentation; the pointee type is itself Send.
unsafe impl<T: Send> Send for SlotPtr<T> {}
unsafe impl<T: Send> Sync for SlotPtr<T> {}

impl<T> SlotPtr<T> {
    fn of(v: &mut [T]) -> SlotPtr<T> {
        SlotPtr(v.as_mut_ptr())
    }

    /// # Safety
    /// `j` is in bounds of the slice and no other live reference to slot `j` exists.
    #[allow(clippy::mut_from_ref)]
    unsafe fn slot(&self, j: usize) -> &mut T {
        unsafe { &mut *self.0.add(j) }
    }
}

impl StepPool {
    /// Calls `f(j, &mut a[j])` for every `j` in `0..a.len()` (see [`StepPool::run`]).
    pub fn run_slots<A: Send>(&self, a: &mut [A], f: &(dyn Fn(usize, &mut A) + Sync)) {
        let n = a.len();
        let pa = SlotPtr::of(a);
        // SAFETY: `run` calls each `j < n` exactly once, so slot `j` has one reference.
        self.run(n, &|j| f(j, unsafe { pa.slot(j) }));
    }

    /// Calls `f(j, &mut a[j], &mut b[j])` for every `j` in `0..a.len()`; `b` must be as long.
    pub fn run_slots2<A: Send, B: Send>(
        &self,
        a: &mut [A],
        b: &mut [B],
        f: &(dyn Fn(usize, &mut A, &mut B) + Sync),
    ) {
        assert_eq!(a.len(), b.len(), "run_slots2 needs slices of one length");
        let n = a.len();
        let (pa, pb) = (SlotPtr::of(a), SlotPtr::of(b));
        // SAFETY: `run` calls each `j < n` exactly once, so slots `j` have one reference each.
        self.run(n, &|j| f(j, unsafe { pa.slot(j) }, unsafe { pb.slot(j) }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_index_once_and_slots_disjoint() {
        for threads in [1, 2, 4, 7] {
            let pool = StepPool::new(threads);
            for n in [0, 1, 2, 5, 24, 100] {
                for _ in 0..200 {
                    let mut out = vec![0u64; n];
                    pool.run_slots(&mut out, &|j, v| *v += j as u64 * 3 + 1);
                    assert!(out.iter().enumerate().all(|(j, &v)| v == j as u64 * 3 + 1));
                }
            }
        }
    }

    #[test]
    fn spin_count_does_not_change_the_slots() {
        for spin in [0, 1, SPIN_DEFAULT, 100_000] {
            let pool = StepPool::with_spin(4, spin);
            let mut out = vec![0u64; 24];
            pool.run_slots(&mut out, &|j, v| *v += j as u64 * 5 + 2);
            assert!(out.iter().enumerate().all(|(j, &v)| v == j as u64 * 5 + 2));
        }
    }

    #[test]
    fn spawner_pool_runs_every_index_once() {
        let pool = StepPool::with_spawner(4, &|f| {
            std::thread::spawn(f);
        });
        assert_eq!(pool.threads(), 4);
        for n in [0, 1, 5, 24] {
            for _ in 0..100 {
                let mut out = vec![0u64; n];
                pool.run_slots(&mut out, &|j, v| *v += j as u64 + 7);
                assert!(out.iter().enumerate().all(|(j, &v)| v == j as u64 + 7));
            }
        }
    }

    #[test]
    fn panic_is_reraised_after_all_calls() {
        let pool = StepPool::new(4);
        let done = AtomicUsize::new(0);
        let r = catch_unwind(AssertUnwindSafe(|| {
            pool.run(24, &|j| {
                done.fetch_add(1, Ordering::Relaxed);
                if j == 5 {
                    panic!("job 5");
                }
            })
        }));
        assert!(r.is_err());
        assert_eq!(done.load(Ordering::Relaxed), 24);
        // The pool still works.
        let mut out = vec![0u8; 24];
        pool.run_slots(&mut out, &|_, v| *v = 1);
        assert!(out.iter().all(|&v| v == 1));
    }
}
