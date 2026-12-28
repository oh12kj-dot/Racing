//! Deterministic, append-only contact episode grouping.
//!
//! This module is not yet wired to the session. It only supplies the contact
//! grouping primitive; the session integration must supply the full features,
//! non-contact incident types, and a safe capacity policy. A long open contact
//! can otherwise retain an unbounded number of later completed episodes.

use std::collections::BTreeMap;

/// One positive-force sample, in existing solver pair order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ContactSample {
    pub a: usize,
    pub b: usize,
    pub force_n: f64,
    pub closing_mps: f64,
}

/// One completed pair episode. `last_tick` is the final positive sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ContactEpisode {
    pub a: usize,
    pub b: usize,
    pub start_tick: u64,
    pub last_tick: u64,
    pub peak_force_n: f64,
    pub max_closing_mps: f64,
}

impl ContactEpisode {
    fn key(&self) -> (u64, usize, usize) {
        (self.start_tick, self.a, self.b)
    }
}

/// An invalid sample batch leaves the log unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ContactLogError {
    NonIncreasingTick,
    InvalidSample,
    PairOrder,
}

/// Completed episodes are published in start-tick, then pair order.
pub(crate) struct IncidentLog {
    car_count: usize,
    tick: Option<u64>,
    active: BTreeMap<(usize, usize), ContactEpisode>,
    ready: Vec<ContactEpisode>,
    published: Vec<ContactEpisode>,
}

impl IncidentLog {
    pub(crate) fn new(car_count: usize) -> Self {
        Self {
            car_count,
            tick: None,
            active: BTreeMap::new(),
            ready: Vec::new(),
            published: Vec::new(),
        }
    }

    /// Samples must have a < b, be strictly pair-sorted and have finite values.
    /// A gap of exactly 60 ticks joins; 61 ticks creates a new episode.
    pub(crate) fn observe(
        &mut self,
        tick: u64,
        samples: &[ContactSample],
    ) -> Result<(), ContactLogError> {
        if self.tick.is_some_and(|last| tick <= last) {
            return Err(ContactLogError::NonIncreasingTick);
        }
        let mut previous = None;
        for s in samples {
            if s.a >= s.b
                || s.b >= self.car_count
                || !s.force_n.is_finite()
                || s.force_n <= 0.0
                || !s.closing_mps.is_finite()
            {
                return Err(ContactLogError::InvalidSample);
            }
            let key = (s.a, s.b);
            if previous.is_some_and(|p| key <= p) {
                return Err(ContactLogError::PairOrder);
            }
            previous = Some(key);
        }

        self.tick = Some(tick);
        let expired: Vec<_> = self
            .active
            .iter()
            .filter_map(|(&key, v)| (tick - v.last_tick > 60).then_some(key))
            .collect();
        for key in expired {
            self.ready
                .push(self.active.remove(&key).expect("collected active key"));
        }
        for s in samples {
            let episode = self.active.entry((s.a, s.b)).or_insert(ContactEpisode {
                a: s.a,
                b: s.b,
                start_tick: tick,
                last_tick: tick,
                peak_force_n: s.force_n,
                max_closing_mps: s.closing_mps,
            });
            episode.last_tick = tick;
            episode.peak_force_n = episode.peak_force_n.max(s.force_n);
            episode.max_closing_mps = episode.max_closing_mps.max(s.closing_mps);
        }
        self.publish_ready();
        Ok(())
    }

    fn publish_ready(&mut self) {
        self.ready.sort_by_key(ContactEpisode::key);
        let first_open = self.active.values().map(ContactEpisode::key).min();
        let count = self
            .ready
            .iter()
            .take_while(|e| first_open.is_none_or(|open| e.key() < open))
            .count();
        self.published.extend(self.ready.drain(..count));
    }

    pub(crate) fn episodes(&self) -> &[ContactEpisode] {
        &self.published
    }

    pub(crate) fn active(&self) -> impl Iterator<Item = &ContactEpisode> {
        self.active.values()
    }

    /// Closed episodes held back by an earlier open episode remain observable.
    pub(crate) fn pending_completed(&self) -> &[ContactEpisode] {
        &self.ready
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(a: usize, b: usize, force_n: f64, closing_mps: f64) -> ContactSample {
        ContactSample {
            a,
            b,
            force_n,
            closing_mps,
        }
    }

    #[test]
    fn sixty_tick_gap_joins_and_sixty_one_splits() {
        let mut log = IncidentLog::new(4);
        log.observe(0, &[sample(0, 1, 20.0, 1.0)]).unwrap();
        log.observe(60, &[sample(0, 1, 30.0, 0.5)]).unwrap();
        log.observe(121, &[sample(0, 1, 10.0, 2.0)]).unwrap();
        assert_eq!(log.episodes().len(), 1);
        assert_eq!(
            (log.episodes()[0].start_tick, log.episodes()[0].last_tick),
            (0, 60)
        );
        assert_eq!(log.episodes()[0].peak_force_n, 30.0);
        assert_eq!(log.active().next().unwrap().start_tick, 121);
    }

    #[test]
    fn long_early_episode_delays_publishing_but_not_tracking_later_pair() {
        let mut log = IncidentLog::new(4);
        log.observe(0, &[sample(0, 1, 1.0, 0.0)]).unwrap();
        log.observe(10, &[sample(2, 3, 1.0, 0.0)]).unwrap();
        log.observe(60, &[sample(0, 1, 2.0, 1.0)]).unwrap();
        log.observe(71, &[]).unwrap();
        assert!(log.episodes().is_empty());
        assert_eq!(log.pending_completed().len(), 1);
        assert_eq!(log.pending_completed()[0].start_tick, 10);
        log.observe(121, &[]).unwrap();
        assert_eq!(
            log.episodes()
                .iter()
                .map(|e| e.start_tick)
                .collect::<Vec<_>>(),
            vec![0, 10]
        );
    }

    #[test]
    fn invalid_batches_are_transactional() {
        let mut log = IncidentLog::new(4);
        log.observe(10, &[sample(0, 1, 1.0, 0.0)]).unwrap();
        assert_eq!(
            log.observe(11, &[sample(0, 1, 2.0, 0.0), sample(0, 1, 3.0, 0.0)]),
            Err(ContactLogError::PairOrder)
        );
        assert_eq!(
            log.observe(11, &[sample(0, 1, f64::NAN, 0.0)]),
            Err(ContactLogError::InvalidSample)
        );
        assert_eq!(
            log.observe(11, &[sample(0, 4, 1.0, 0.0)]),
            Err(ContactLogError::InvalidSample)
        );
        assert_eq!(
            log.observe(10, &[]),
            Err(ContactLogError::NonIncreasingTick)
        );
        assert_eq!(log.active().next().unwrap().peak_force_n, 1.0);
        log.observe(11, &[]).unwrap();
    }
}
