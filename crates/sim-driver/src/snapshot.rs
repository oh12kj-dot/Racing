//! Full delayed all-car traffic snapshot (TASK-4-8 B2-2,
//! `docs/phase-4-blue-flag-b2-hybrid.md` gate T input).
//!
//! This is a path **separate** from the avoidance perception ([`crate::Perception`],
//! [`crate::TrafficPerception`]): it never changes their candidates, ordering, noise
//! or RNG, and it draws no random numbers at all. Each tick the Driver stores the
//! same-tick truth list the World already supplies ([`crate::DriverObservation`]);
//! a snapshot is the stored sample of exactly `preview_delay` ticks earlier (the
//! delay of the existing perception), with that sample tick recorded.
//!
//! The snapshot lists every **other** car (the ego is excluded by identity) and is
//! bounded by the race car count. Coverage is explicit: a missing sample, a
//! missing, duplicate, invalid or non-finite car, or more cars than the race has
//! all make the snapshot *incomplete*, and an incomplete snapshot exposes no cars.
//! Values are the delayed truth without perception noise (noise would need RNG);
//! the age of the data is exposed so predictions can account for it.

use crate::perception::NeighbourTruth;
use std::collections::VecDeque;

/// Why a snapshot is incomplete. The checks run in this order, so the reported
/// issue is the first one that applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapshotIssue {
    /// No stored sample has exactly the requested tick (startup, a skipped tick, or
    /// a sample older than the buffer).
    SampleMissing,
    /// The race car count is zero or the ego id is not a car of the race.
    InvalidEgo,
    /// More cars than the race has.
    Overflow,
    /// A car id is not below the race car count.
    InvalidId,
    /// A position, speed, rate or yaw is not finite, or a half dimension is not
    /// finite and positive.
    InvalidCar,
    /// The same id appears twice among the others, or the ego appears twice.
    Duplicate,
    /// Fewer other cars than the race has.
    Missing,
}

/// One delayed, bounded, self-excluding view of all other cars.
#[derive(Clone, Debug, PartialEq)]
pub struct TrafficSnapshot {
    now_tick: u64,
    sample_tick: Option<u64>,
    ego_id: u32,
    race_car_count: u32,
    issue: Option<SnapshotIssue>,
    cars: Vec<NeighbourTruth>,
}

impl TrafficSnapshot {
    /// A snapshot that has no data and reports `issue`.
    pub(crate) fn incomplete(now_tick: u64, issue: SnapshotIssue) -> Self {
        Self {
            now_tick,
            sample_tick: None,
            ego_id: 0,
            race_car_count: 0,
            issue: Some(issue),
            cars: Vec::new(),
        }
    }

    /// Decision tick the snapshot was requested for.
    pub fn now_tick(&self) -> u64 {
        self.now_tick
    }

    /// Exact simulation tick the data was sampled at, if a sample was found.
    pub fn sample_tick(&self) -> Option<u64> {
        self.sample_tick
    }

    /// Age of the data in ticks (`now_tick - sample_tick`), if a sample was found.
    pub fn age_ticks(&self) -> Option<u64> {
        self.sample_tick.map(|t| self.now_tick.saturating_sub(t))
    }

    pub(crate) fn audit_with_extra_age(&self, ticks: u64) -> Self {
        let mut out = self.clone();
        out.now_tick = out.now_tick.saturating_add(ticks);
        out
    }

    /// Identity of the ego, which is excluded from [`TrafficSnapshot::cars`].
    pub fn ego_id(&self) -> u32 {
        self.ego_id
    }

    /// Number of cars in the race that the coverage check used.
    pub fn race_car_count(&self) -> u32 {
        self.race_car_count
    }

    /// Every other car is present exactly once and valid.
    pub fn is_complete(&self) -> bool {
        self.issue.is_none()
    }

    /// The first coverage problem, or `None` when complete.
    pub fn issue(&self) -> Option<SnapshotIssue> {
        self.issue
    }

    /// The other cars sorted by id. Empty unless the snapshot is complete.
    pub fn cars(&self) -> &[NeighbourTruth] {
        &self.cars
    }

    /// A copy without the car `id` (same completeness, issue and age). Gate T of an
    /// attack leaves out the latched lead, which side clearance governs instead.
    pub(crate) fn without_car(&self, id: u32) -> TrafficSnapshot {
        let mut out = self.clone();
        out.cars.retain(|c| c.id != id);
        out
    }

    /// A copy without the cars for which `drop` is true (same completeness, issue and age).
    /// The engagement's checked return leaves out the cars entirely ahead of the ego.
    pub(crate) fn without_cars_where(
        &self,
        mut drop: impl FnMut(&NeighbourTruth) -> bool,
    ) -> TrafficSnapshot {
        let mut out = self.clone();
        out.cars.retain(|c| !drop(c));
        out
    }

    /// [`TrafficSnapshot::map_cars`] for data held for `ticks` more ticks: `now_tick` and
    /// the sample tick advance together, so the snapshot's age is unchanged (the cars
    /// themselves are moved on by `f`).
    pub(crate) fn advanced(
        &self,
        ticks: u64,
        f: impl FnMut(&NeighbourTruth) -> NeighbourTruth,
    ) -> TrafficSnapshot {
        let mut out = self.map_cars(f);
        out.now_tick = out.now_tick.saturating_add(ticks);
        out.sample_tick = out.sample_tick.map(|t| t.saturating_add(ticks));
        out
    }

    /// A copy whose cars are `f` of the originals (same order, completeness and issue).
    /// Used to build the noisy [`crate::TrafficView`].
    pub(crate) fn map_cars(
        &self,
        f: impl FnMut(&NeighbourTruth) -> NeighbourTruth,
    ) -> TrafficSnapshot {
        TrafficSnapshot {
            now_tick: self.now_tick,
            sample_tick: self.sample_tick,
            ego_id: self.ego_id,
            race_car_count: self.race_car_count,
            issue: self.issue,
            cars: self.cars.iter().map(f).collect(),
        }
    }
}

/// One stored sample: the truth list of one decision tick, bounded by the race
/// car count.
struct Frame {
    tick: u64,
    ego_id: u32,
    race_car_count: u32,
    /// Entries beyond the race car count were dropped (recorded, not stored).
    overflow: bool,
    cars: Vec<NeighbourTruth>,
}

/// Ring of the last `delay + 1` samples. Pushing never allocates once warm: the
/// evicted frame's storage is reused.
pub(crate) struct SnapshotBuffer {
    delay: u64,
    capacity: usize,
    frames: VecDeque<Frame>,
}

impl SnapshotBuffer {
    /// `delay_ticks` is the existing perception preview delay.
    pub(crate) fn new(delay_ticks: usize) -> Self {
        let capacity = delay_ticks + 1;
        Self {
            delay: delay_ticks as u64,
            capacity,
            frames: VecDeque::with_capacity(capacity),
        }
    }

    /// Stores the truth list of decision tick `tick`. A tick that does not advance
    /// restarts the history (the clock is no longer trustworthy).
    pub(crate) fn push(
        &mut self,
        tick: u64,
        ego_id: u32,
        race_car_count: u32,
        truth: &[NeighbourTruth],
    ) {
        if self.frames.front().is_some_and(|f| tick <= f.tick) {
            self.frames.clear();
        }
        let mut frame = if self.frames.len() >= self.capacity {
            self.frames.pop_back().expect("capacity is at least one")
        } else {
            Frame {
                tick,
                ego_id,
                race_car_count,
                overflow: false,
                cars: Vec::new(),
            }
        };
        let keep = truth.len().min(race_car_count as usize);
        frame.tick = tick;
        frame.ego_id = ego_id;
        frame.race_car_count = race_car_count;
        frame.overflow = truth.len() > race_car_count as usize;
        frame.cars.clear();
        frame.cars.extend_from_slice(&truth[..keep]);
        self.frames.push_front(frame);
    }

    /// The snapshot for decision tick `now_tick`: the sample taken exactly
    /// `delay` ticks earlier. `now_tick` must be the latest stored tick; asking for
    /// any other tick finds nothing rather than a mislabeled age.
    pub(crate) fn snapshot(&self, now_tick: u64) -> TrafficSnapshot {
        if self.frames.front().is_none_or(|f| f.tick != now_tick) {
            return TrafficSnapshot::incomplete(now_tick, SnapshotIssue::SampleMissing);
        }
        let Some(want) = now_tick.checked_sub(self.delay) else {
            return TrafficSnapshot::incomplete(now_tick, SnapshotIssue::SampleMissing);
        };
        let Some(frame) = self.frames.iter().find(|f| f.tick == want) else {
            return TrafficSnapshot::incomplete(now_tick, SnapshotIssue::SampleMissing);
        };
        let mut snap = build(now_tick, frame);
        // Coverage is judged first: a withdrawn car is present, and then nobody sees it.
        snap.cars.retain(|c| !c.withdrawn);
        snap
    }
}

fn valid_car(c: &NeighbourTruth) -> bool {
    [c.s, c.t, c.speed, c.s_dot, c.t_dot, c.yaw_rel]
        .iter()
        .all(|x| x.is_finite())
        && c.half_length.is_finite()
        && c.half_length > 0.0
        && c.half_width.is_finite()
        && c.half_width > 0.0
}

fn build(now_tick: u64, frame: &Frame) -> TrafficSnapshot {
    let count = frame.race_car_count as usize;
    let mut snap = TrafficSnapshot {
        now_tick,
        sample_tick: Some(frame.tick),
        ego_id: frame.ego_id,
        race_car_count: frame.race_car_count,
        issue: None,
        cars: Vec::new(),
    };
    let fail = |mut snap: TrafficSnapshot, issue| {
        snap.issue = Some(issue);
        snap.cars.clear();
        snap
    };
    if count == 0 || frame.ego_id >= frame.race_car_count {
        return fail(snap, SnapshotIssue::InvalidEgo);
    }
    if frame.overflow {
        return fail(snap, SnapshotIssue::Overflow);
    }
    let mut seen = vec![false; count];
    let mut ego_seen = false;
    let mut others = 0usize;
    for c in &frame.cars {
        if c.id as usize >= count {
            return fail(snap, SnapshotIssue::InvalidId);
        }
        if !valid_car(c) {
            return fail(snap, SnapshotIssue::InvalidCar);
        }
        if c.id == frame.ego_id {
            if ego_seen {
                return fail(snap, SnapshotIssue::Duplicate);
            }
            ego_seen = true;
            continue;
        }
        if seen[c.id as usize] {
            return fail(snap, SnapshotIssue::Duplicate);
        }
        seen[c.id as usize] = true;
        others += 1;
        snap.cars.push(*c);
    }
    if others > count - 1 {
        return fail(snap, SnapshotIssue::Overflow);
    }
    if others < count - 1 {
        return fail(snap, SnapshotIssue::Missing);
    }
    snap.cars.sort_by_key(|c| c.id);
    snap
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car(id: u32, s: f64) -> NeighbourTruth {
        NeighbourTruth {
            withdrawn: false,
            s,
            t: 0.5 * id as f64,
            speed: 30.0 + id as f64,
            id,
            s_dot: 30.0 + id as f64,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.4,
            half_width: 0.95,
        }
    }

    fn roster(n: u32, tick: u64) -> Vec<NeighbourTruth> {
        (0..n)
            .map(|i| car(i, 100.0 + i as f64 * 7.0 + tick as f64))
            .collect()
    }

    fn filled(delay: usize, ticks: u64, ego: u32, n: u32) -> SnapshotBuffer {
        let mut b = SnapshotBuffer::new(delay);
        for t in 0..ticks {
            b.push(t, ego, n, &roster(n, t));
        }
        b
    }

    #[test]
    fn complete_snapshot_excludes_self_and_is_sorted_by_id() {
        let b = filled(0, 3, 2, 5);
        let snap = b.snapshot(2);
        assert!(snap.is_complete(), "{:?}", snap.issue());
        assert_eq!(snap.cars().len(), 4);
        assert!(snap.cars().iter().all(|c| c.id != 2));
        assert_eq!(
            snap.cars().iter().map(|c| c.id).collect::<Vec<_>>(),
            vec![0, 1, 3, 4]
        );
        assert_eq!((snap.ego_id(), snap.race_car_count()), (2, 5));
        assert_eq!(snap.sample_tick(), Some(2));
        assert_eq!(snap.age_ticks(), Some(0));
        // A lone car has nobody to see, and that is complete.
        let solo = filled(0, 2, 0, 1).snapshot(1);
        assert!(solo.is_complete() && solo.cars().is_empty());
    }

    #[test]
    fn ego_may_be_absent_from_the_input_list() {
        let mut b = SnapshotBuffer::new(0);
        let others: Vec<_> = roster(4, 0).into_iter().filter(|c| c.id != 1).collect();
        b.push(0, 1, 4, &others);
        let snap = b.snapshot(0);
        assert!(snap.is_complete());
        assert_eq!(snap.cars().len(), 3);
    }

    #[test]
    fn sample_tick_is_exact_for_every_delay() {
        for delay in [0usize, 1, 5, 12] {
            let mut b = SnapshotBuffer::new(delay);
            for now in 0..40u64 {
                b.push(now, 0, 4, &roster(4, now));
                let snap = b.snapshot(now);
                if now < delay as u64 {
                    assert_eq!(snap.issue(), Some(SnapshotIssue::SampleMissing));
                    assert_eq!(snap.sample_tick(), None);
                    assert!(snap.cars().is_empty());
                } else {
                    assert!(snap.is_complete());
                    let want = now - delay as u64;
                    assert_eq!(snap.sample_tick(), Some(want));
                    assert_eq!(snap.age_ticks(), Some(delay as u64));
                    // The data is the truth of exactly the sample tick.
                    for c in snap.cars() {
                        let truth = car(c.id, 100.0 + c.id as f64 * 7.0 + want as f64);
                        assert_eq!(c.s.to_bits(), truth.s.to_bits());
                    }
                }
                // Only the latest tick can be asked for.
                assert_eq!(
                    b.snapshot(now + 1).issue(),
                    Some(SnapshotIssue::SampleMissing)
                );
            }
        }
    }

    #[test]
    fn skipped_and_replayed_ticks_never_serve_a_wrong_sample() {
        let mut b = SnapshotBuffer::new(2);
        for t in [0u64, 1, 2, 4] {
            b.push(t, 0, 3, &roster(3, t));
        }
        // Tick 4 needs tick 2 (present).
        assert_eq!(b.snapshot(4).sample_tick(), Some(2));
        // Tick 5 needs tick 3, which was never stored.
        b.push(5, 0, 3, &roster(3, 5));
        assert_eq!(b.snapshot(5).issue(), Some(SnapshotIssue::SampleMissing));
        // A non-advancing tick restarts the history.
        b.push(5, 0, 3, &roster(3, 5));
        assert_eq!(b.snapshot(5).issue(), Some(SnapshotIssue::SampleMissing));
        assert_eq!(b.snapshot(7).issue(), Some(SnapshotIssue::SampleMissing));
        b.push(6, 0, 3, &roster(3, 6));
        b.push(7, 0, 3, &roster(3, 7));
        assert_eq!(b.snapshot(7).sample_tick(), Some(5));
        // Asking for any tick but the latest finds nothing, not an old sample.
        assert_eq!(b.snapshot(100).issue(), Some(SnapshotIssue::SampleMissing));
        assert_eq!(b.snapshot(6).issue(), Some(SnapshotIssue::SampleMissing));
    }

    fn one_frame(ego: u32, n: u32, list: &[NeighbourTruth]) -> TrafficSnapshot {
        let mut b = SnapshotBuffer::new(0);
        b.push(0, ego, n, list);
        b.snapshot(0)
    }

    #[test]
    fn each_failure_kind_makes_the_snapshot_incomplete() {
        let ok = roster(5, 0);
        assert!(one_frame(0, 5, &ok).is_complete());

        // Missing: one other car absent.
        let mut l = ok.clone();
        l.remove(3);
        let s = one_frame(0, 5, &l);
        assert_eq!(s.issue(), Some(SnapshotIssue::Missing));
        assert!(s.cars().is_empty());

        // Duplicate: the same id twice (count stays right through the replacement).
        let mut l = ok.clone();
        l[3] = car(2, 55.0);
        assert_eq!(one_frame(0, 5, &l).issue(), Some(SnapshotIssue::Duplicate));
        // Duplicate ego.
        let mut l = ok.clone();
        l.push(car(0, 9.0));
        l.pop();
        l[4] = car(0, 9.0);
        assert_eq!(one_frame(0, 5, &l).issue(), Some(SnapshotIssue::Duplicate));

        // Invalid id.
        let mut l = ok.clone();
        l[4] = car(9, 1.0);
        assert_eq!(one_frame(0, 5, &l).issue(), Some(SnapshotIssue::InvalidId));

        // Non-finite fields and non-positive dimensions.
        for edit in [
            (|c: &mut NeighbourTruth| c.s = f64::NAN) as fn(&mut NeighbourTruth),
            |c| c.t = f64::INFINITY,
            |c| c.speed = f64::NAN,
            |c| c.s_dot = f64::NEG_INFINITY,
            |c| c.t_dot = f64::NAN,
            |c| c.yaw_rel = f64::NAN,
            |c| c.half_length = 0.0,
            |c| c.half_width = -1.0,
            |c| c.half_width = f64::NAN,
        ] {
            let mut l = ok.clone();
            edit(&mut l[2]);
            assert_eq!(one_frame(0, 5, &l).issue(), Some(SnapshotIssue::InvalidCar));
        }

        // Overflow: more cars than the race has (stored bounded, flagged).
        let mut l = ok.clone();
        l.push(car(4, 3.0));
        l.push(car(3, 3.0));
        let s = one_frame(0, 5, &l);
        assert_eq!(s.issue(), Some(SnapshotIssue::Overflow));
        let mut b = SnapshotBuffer::new(0);
        b.push(
            0,
            0,
            5,
            &(0..500).map(|i| car(i % 5, 1.0)).collect::<Vec<_>>(),
        );
        assert!(
            b.frames[0].cars.len() <= 5,
            "storage is bounded by the car count"
        );
        assert_eq!(b.snapshot(0).issue(), Some(SnapshotIssue::Overflow));
        // Overflow from an ego-less list that is one car too long.
        let mut l: Vec<_> = roster(5, 0).into_iter().filter(|c| c.id != 0).collect();
        l.push(car(1, 9.0));
        assert_ne!(one_frame(0, 5, &l).issue(), None);

        // Invalid ego / zero cars.
        assert_eq!(
            one_frame(5, 5, &ok).issue(),
            Some(SnapshotIssue::InvalidEgo)
        );
        assert_eq!(
            one_frame(0, 0, &[]).issue(),
            Some(SnapshotIssue::InvalidEgo)
        );
    }

    #[test]
    fn warm_buffer_reuses_frame_storage() {
        let mut b = SnapshotBuffer::new(3);
        for t in 0..10 {
            b.push(t, 0, 6, &roster(6, t));
        }
        assert_eq!(b.frames.len(), 4);
        let caps: Vec<_> = b.frames.iter().map(|f| f.cars.capacity()).collect();
        for t in 10..60 {
            b.push(t, 0, 6, &roster(6, t));
        }
        assert_eq!(b.frames.len(), 4);
        assert!(b
            .frames
            .iter()
            .zip(caps)
            .all(|(f, c)| f.cars.capacity() == c));
    }
}
