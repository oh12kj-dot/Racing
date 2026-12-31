//! Deterministic, append-only contact episode grouping.
//!
//! This module is not yet wired to the session. It only supplies the contact
//! grouping primitive; the session integration must supply the full features,
//! non-contact incident types, and call `prepare_tick` before advancing the
//! simulation. A failed reservation must stop advancement without losing data.
//! The raw positive-force samples are retained with their original ticks so
//! later rules cannot accidentally join evidence from different instants.
//! Per-tick vehicle evidence is retained here; duration, event transitions,
//! and the rest of the responsibility features are still supplied later.

#[path = "incident_csv.rs"]
pub(crate) mod incident_csv;
#[path = "incident_events.rs"]
mod incident_events;
#[path = "incident_history.rs"]
mod incident_history;
#[path = "incident_public.rs"]
mod incident_public;
#[path = "incident_vehicle.rs"]
mod incident_vehicle;
pub(crate) use incident_history::FirstCorner;
pub use incident_history::{ContactFeatures, IncidentCarFeatures};
pub use incident_public::{IncidentEvent, IncidentKind, IncidentView, ViewPhase};

pub(crate) use incident_vehicle::{
    BlueYieldObservation, Evidence, VehicleEvidence, VehicleObservation,
};

/// One positive-force sample, in existing solver pair order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ContactSample {
    pub a: usize,
    pub b: usize,
    /// Physics substep within the 60 Hz simulation tick, in 0..4.
    pub substep: u8,
    pub force_n: f64,
    pub closing_mps: f64,
    pub depth_m: f64,
    pub point: [f64; 3],
    pub normal: [f64; 3],
    pub force_a: [f64; 3],
    pub force_b: [f64; 3],
    /// Contact point's longitudinal coordinate relative to each box centre.
    pub local_x_a: f64,
    pub local_x_b: f64,
    pub length_a: f64,
    pub length_b: f64,
    /// Signed track distance from a to b; positive means b is ahead.
    pub signed_delta_s: Option<f64>,
}

/// One unmodified contact sample and the tick at which it occurred.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TimedContactSample {
    pub tick: u64,
    pub sample: ContactSample,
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
    /// Full same-tick samples: do not combine a point from one tick with
    /// a closing speed from a different tick when determining responsibility.
    pub initial: ContactSample,
    pub peak: ContactSample,
    pub peak_tick: u64,
    pub fastest: ContactSample,
    pub fastest_tick: u64,
    /// Highest closing speed among same-tick rear-contact samples for each car.
    /// Equal values retain the first sample. No 3 m/s threshold is applied here,
    /// so a later pure rejudge can change that threshold without a new race.
    pub rear_by_a: Option<TimedContactSample>,
    pub rear_by_b: Option<TimedContactSample>,
    pub rear_unknown_a: Option<f64>,
    pub rear_unknown_b: Option<f64>,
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
    Capacity,
    NotPrepared,
    InvalidVehicleBatch,
    MissingVehicleTick,
}

/// Completed episodes are published in start-tick, then pair order.
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub(crate) struct IncidentLog {
    car_count: usize,
    max_pairs: usize,
    tick: Option<u64>,
    prepared_tick: Option<u64>,
    active: Vec<Option<ContactEpisode>>,
    ready: Vec<ContactEpisode>,
    published: Vec<ContactEpisode>,
    samples: Vec<TimedContactSample>,
    vehicle_evidence: Vec<VehicleEvidence>,
    publication: incident_public::Publication,
}

impl IncidentLog {
    pub(crate) fn new(car_count: usize) -> Result<Self, ContactLogError> {
        let slots = car_count
            .checked_mul(car_count)
            .ok_or(ContactLogError::Capacity)?;
        let max_pairs = car_count
            .checked_mul(car_count.saturating_sub(1))
            .ok_or(ContactLogError::Capacity)?
            / 2;
        let mut active = Vec::new();
        active
            .try_reserve_exact(slots)
            .map_err(|_| ContactLogError::Capacity)?;
        active.resize(slots, None);
        Ok(Self {
            car_count,
            max_pairs,
            tick: None,
            prepared_tick: None,
            active,
            ready: Vec::new(),
            published: Vec::new(),
            samples: Vec::new(),
            vehicle_evidence: Vec::new(),
            publication: incident_public::Publication::new(car_count)?,
        })
    }

    /// Reserve the worst-case episode movement for one tick before the world
    /// advances. On failure, logical episode state and the tick stay unchanged.
    fn prepare_tick(&mut self, tick: u64) -> Result<(), ContactLogError> {
        if self.tick.is_some_and(|last| tick <= last) {
            return Err(ContactLogError::NonIncreasingTick);
        }
        if self.prepared_tick == Some(tick) {
            return Ok(());
        }
        let publish_extra = self
            .ready
            .len()
            .checked_add(self.max_pairs)
            .ok_or(ContactLogError::Capacity)?;
        self.ready
            .try_reserve(self.max_pairs)
            .map_err(|_| ContactLogError::Capacity)?;
        self.published
            .try_reserve(publish_extra)
            .map_err(|_| ContactLogError::Capacity)?;
        self.samples
            .try_reserve(
                self.max_pairs
                    .checked_mul(4)
                    .ok_or(ContactLogError::Capacity)?,
            )
            .map_err(|_| ContactLogError::Capacity)?;
        self.vehicle_evidence
            .try_reserve(self.car_count)
            .map_err(|_| ContactLogError::Capacity)?;
        self.publication.reserve(self.max_pairs)?;
        self.prepared_tick = Some(tick);
        Ok(())
    }

    /// Validate continuity and reserve all storage before advancing the world.
    pub(crate) fn prepare_vehicle_tick(&mut self, tick: u64) -> Result<(), ContactLogError> {
        if self.tick.is_some_and(|last| tick <= last) {
            return Err(ContactLogError::NonIncreasingTick);
        }
        if self
            .tick
            .is_some_and(|last| last.checked_add(1) != Some(tick))
        {
            return Err(ContactLogError::MissingVehicleTick);
        }
        self.prepare_tick(tick)
    }

    /// Atomically record one sorted sample per vehicle and the contact batch.
    /// All input is checked before a tick, an episode, or evidence is changed.
    /// The contact batch must include every positive-force pair. Missing vehicle
    /// contact observations remain unknown; explicit observations must agree.
    /// History before the first tick is unknown, never implicitly contact-free.
    pub(crate) fn observe_with_vehicles(
        &mut self,
        tick: u64,
        contacts: &[ContactSample],
        vehicles: &[VehicleObservation],
    ) -> Result<(), ContactLogError> {
        if self.tick.is_some_and(|last| tick <= last) {
            return Err(ContactLogError::NonIncreasingTick);
        }
        if self
            .tick
            .is_some_and(|last| last.checked_add(1) != Some(tick))
        {
            return Err(ContactLogError::MissingVehicleTick);
        }
        if self.prepared_tick != Some(tick) {
            return Err(ContactLogError::NotPrepared);
        }
        if vehicles.len() != self.car_count {
            return Err(ContactLogError::InvalidVehicleBatch);
        }
        for (car, observation) in vehicles.iter().enumerate() {
            if observation.tick != tick
                || observation.car != car
                || VehicleEvidence::from_observation(*observation, self.car_count).is_err()
                || observation.contact_this_tick.is_some_and(|observed| {
                    observed
                        != contacts
                            .iter()
                            .any(|sample| sample.a == car || sample.b == car)
                })
            {
                return Err(ContactLogError::InvalidVehicleBatch);
            }
        }
        self.observe(tick, contacts)?;
        let batch_start = self.vehicle_evidence.len();
        for observation in vehicles {
            self.vehicle_evidence.push(
                VehicleEvidence::from_observation(*observation, self.car_count)
                    .expect("vehicle batch already validated"),
            );
        }
        self.publication
            .contacts(tick, self.active.iter().flatten().copied());
        self.publication.vehicles(
            tick,
            &self.vehicle_evidence[batch_start..],
            &self.vehicle_evidence,
        );
        Ok(())
    }

    pub(crate) fn set_track_length(&mut self, length: f64) {
        self.publication.set_track_length(length);
    }
    pub(crate) fn incidents(&self) -> &[IncidentEvent] {
        self.publication.records()
    }
    pub(crate) fn incident_views(&self) -> &[IncidentView] {
        self.publication.views()
    }
    pub(crate) fn pending_vehicle_incident_count(&self) -> usize {
        self.publication.pending_vehicle_incident_count()
    }
    pub(crate) fn pending_ordered_incident_count(&self) -> usize {
        self.publication.pending_ordered_incident_count()
    }
    pub(crate) fn pending_contact_count(&self) -> usize {
        self.publication.pending_contact_count()
    }

    /// Samples must have a < b, be strictly sorted by pair then substep,
    /// and have finite values. Each pair may appear once per substep.
    /// A gap of exactly 60 ticks joins; 61 ticks creates a new episode.
    fn observe(&mut self, tick: u64, samples: &[ContactSample]) -> Result<(), ContactLogError> {
        if self.tick.is_some_and(|last| tick <= last) {
            return Err(ContactLogError::NonIncreasingTick);
        }
        if self.prepared_tick != Some(tick) {
            return Err(ContactLogError::NotPrepared);
        }
        let mut previous = None;
        for s in samples {
            if s.a >= s.b
                || s.b >= self.car_count
                || s.substep >= 4
                || !s.force_n.is_finite()
                || s.force_n <= 0.0
                || !s.closing_mps.is_finite()
                || !s.depth_m.is_finite()
                || s.depth_m <= 0.0
                || !s.local_x_a.is_finite()
                || !s.local_x_b.is_finite()
                || !s.length_a.is_finite()
                || s.length_a <= 0.0
                || !s.length_b.is_finite()
                || s.length_b <= 0.0
                || s.signed_delta_s.is_some_and(|x| !x.is_finite())
                || !s
                    .point
                    .iter()
                    .chain(&s.normal)
                    .chain(&s.force_a)
                    .chain(&s.force_b)
                    .all(|v| v.is_finite())
            {
                return Err(ContactLogError::InvalidSample);
            }
            let key = (s.a, s.b, s.substep);
            if previous.is_some_and(|p| key <= p) {
                return Err(ContactLogError::PairOrder);
            }
            previous = Some(key);
        }

        self.tick = Some(tick);
        self.prepared_tick = None;
        for slot in &mut self.active {
            if slot.as_ref().is_some_and(|v| tick - v.last_tick > 60) {
                self.ready.push(slot.take().expect("expired slot"));
            }
        }
        for s in samples {
            self.samples.push(TimedContactSample { tick, sample: *s });
            let episode = self.active[s.a * self.car_count + s.b].get_or_insert(ContactEpisode {
                a: s.a,
                b: s.b,
                start_tick: tick,
                last_tick: tick,
                peak_force_n: s.force_n,
                max_closing_mps: s.closing_mps,
                initial: *s,
                peak: *s,
                peak_tick: tick,
                fastest: *s,
                fastest_tick: tick,
                rear_by_a: None,
                rear_by_b: None,
                rear_unknown_a: None,
                rear_unknown_b: None,
            });
            episode.last_tick = tick;
            if s.force_n > episode.peak_force_n {
                episode.peak_force_n = s.force_n;
                episode.peak = *s;
                episode.peak_tick = tick;
            }
            if s.closing_mps > episode.max_closing_mps {
                episode.max_closing_mps = s.closing_mps;
                episode.fastest = *s;
                episode.fastest_tick = tick;
            }
            let a_front = s.local_x_a >= s.length_a / 6.0;
            let a_rear = s.local_x_a <= -s.length_a / 6.0;
            let b_front = s.local_x_b >= s.length_b / 6.0;
            let b_rear = s.local_x_b <= -s.length_b / 6.0;
            let candidate = TimedContactSample { tick, sample: *s };
            if s.signed_delta_s.is_none() {
                if a_front && b_rear {
                    episode.rear_unknown_a = Some(
                        episode
                            .rear_unknown_a
                            .map_or(s.closing_mps, |x| x.max(s.closing_mps)),
                    );
                }
                if b_front && a_rear {
                    episode.rear_unknown_b = Some(
                        episode
                            .rear_unknown_b
                            .map_or(s.closing_mps, |x| x.max(s.closing_mps)),
                    );
                }
            }
            if s.signed_delta_s.is_some_and(|x| x > 0.0)
                && a_front
                && b_rear
                && episode
                    .rear_by_a
                    .is_none_or(|prev| s.closing_mps > prev.sample.closing_mps)
            {
                episode.rear_by_a = Some(candidate);
            }
            if s.signed_delta_s.is_some_and(|x| x < 0.0)
                && b_front
                && a_rear
                && episode
                    .rear_by_b
                    .is_none_or(|prev| s.closing_mps > prev.sample.closing_mps)
            {
                episode.rear_by_b = Some(candidate);
            }
        }
        self.publish_ready();
        Ok(())
    }

    fn publish_ready(&mut self) {
        self.ready.sort_unstable_by_key(ContactEpisode::key);
        let first_open = self.active.iter().flatten().map(ContactEpisode::key).min();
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

    /// Original same-tick evidence, in tick and solver-pair order.
    pub(crate) fn samples(&self) -> &[TimedContactSample] {
        &self.samples
    }

    /// Per-car evidence in simulation-tick, then vehicle-ID order.
    pub(crate) fn vehicle_evidence(&self) -> &[VehicleEvidence] {
        &self.vehicle_evidence
    }

    /// Whether the 45-tick stopped condition is known to hold at `tick`.
    /// Missing history is unknown, and future samples are never consulted.
    /// This is a query of recorded evidence, not a published incident event.
    pub(crate) fn stopped_at(&self, tick: u64, car: usize) -> Evidence {
        if car >= self.car_count || self.tick.is_none_or(|last| tick > last) {
            return Evidence::Unknown;
        }
        let mut missing = false;
        for offset in 0..45 {
            let Some(t) = tick.checked_sub(offset) else {
                missing = true;
                continue;
            };
            match self
                .vehicle_evidence
                .binary_search_by_key(&(t, car), |e| (e.observation.tick, e.observation.car))
            {
                Ok(index) => match self.vehicle_evidence[index].stopped_candidate {
                    Evidence::No => return Evidence::No,
                    Evidence::Unknown => missing = true,
                    Evidence::Yes => {}
                },
                Err(_) => missing = true,
            }
        }
        if missing {
            Evidence::Unknown
        } else {
            Evidence::Yes
        }
    }

    pub(crate) fn active(&self) -> impl Iterator<Item = &ContactEpisode> {
        self.active.iter().flatten()
    }

    /// Closed episodes held back by an earlier open episode remain observable.
    pub(crate) fn pending_completed(&self) -> &[ContactEpisode] {
        &self.ready
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(
        log: &mut IncidentLog,
        tick: u64,
        samples: &[ContactSample],
    ) -> Result<(), ContactLogError> {
        log.prepare_tick(tick)?;
        log.observe(tick, samples)
    }

    fn sample(a: usize, b: usize, force_n: f64, closing_mps: f64) -> ContactSample {
        ContactSample {
            a,
            b,
            substep: 0,
            force_n,
            closing_mps,
            depth_m: 0.1,
            point: [1.0, 2.0, 3.0],
            normal: [1.0, 0.0, 0.0],
            force_a: [-force_n, 0.0, 0.0],
            force_b: [force_n, 0.0, 0.0],
            local_x_a: 0.0,
            local_x_b: 0.0,
            length_a: 6.0,
            length_b: 6.0,
            signed_delta_s: Some(0.0),
        }
    }

    fn vehicle(tick: u64, car: usize) -> VehicleObservation {
        VehicleObservation {
            tick,
            car,
            s: Some(100.0),
            t: Some(0.0),
            lap: 1,
            speed_mps: Some(10.0),
            forward_speed_mps: Some(10.0),
            heading_error: Some(0.0),
            yaw_rate: Some(0.0),
            wheel_inside: [None; 4],
            center_on_track: Some(true),
            rejoin_active: Some(false),
            blue_yield: BlueYieldObservation::Unknown,
            rank: Some((car + 1) as u32),
            first_corner: Some(false),
            contact_this_tick: None,
            retired: Some(false),
        }
    }

    #[test]
    fn incident_publication_uses_observation_time_and_shared_order() {
        use super::incident_public::{IncidentKind, ViewPhase};
        let mut log = IncidentLog::new(2).unwrap();
        log.set_track_length(4_139.0);
        // Contact reaches threshold on tick 2, closes at 63, and its features
        // become available at tick 601. A younger spin is visible immediately,
        // but waits in the final list until the contact completes.
        for tick in 0..=601 {
            let mut v = [vehicle(tick, 0), vehicle(tick, 1)];
            for car in &mut v {
                car.wheel_inside = [Some(true); 4];
            }
            if (3..=4).contains(&tick) {
                v[1].heading_error = Some(2.0);
            }
            let contacts = match tick {
                1 => vec![sample(0, 1, 10.0, 1.0)],
                2 => vec![sample(0, 1, 10.0, 3.0)],
                _ => vec![],
            };
            log.prepare_vehicle_tick(tick).unwrap();
            log.observe_with_vehicles(tick, &contacts, &v).unwrap();
            if tick == 63 {
                assert!(log.incidents().is_empty());
                assert_eq!(log.pending_ordered_incident_count(), 1);
                let views = log.incident_views();
                assert_eq!(
                    views
                        .iter()
                        .map(|v| (v.observed_tick, v.event.id, v.phase))
                        .collect::<Vec<_>>(),
                    vec![
                        (1, 1, ViewPhase::Open),
                        (2, 1, ViewPhase::Threshold),
                        (3, 2, ViewPhase::Open),
                        (5, 2, ViewPhase::Complete),
                        (63, 1, ViewPhase::Closed)
                    ]
                );
                assert!(views[0].event.threshold_tick.is_none());
                assert!(views[4].event.contact_features.is_none());
            }
        }
        let events = log.incidents();
        assert_eq!(events.len(), 2);
        assert_eq!(
            (events[0].kind, events[1].kind),
            (IncidentKind::Contact, IncidentKind::Spin)
        );
        assert_eq!(events[0].end_tick, Some(2));
        assert_eq!(events[0].threshold_tick, Some(2));
        assert_eq!(
            events[0].contact_features.unwrap().car[1].spin_in_window,
            Some(true)
        );
        assert_eq!(log.incident_views().last().unwrap().observed_tick, 601);
        assert_eq!(log.pending_contact_count(), 0);
    }

    #[test]
    fn incident_stopped_requires_45_known_samples_and_unknown_duration_is_retained() {
        use super::incident_public::IncidentKind;
        let mut log = IncidentLog::new(1).unwrap();
        for tick in 0..=49 {
            let mut v = vehicle(tick, 0);
            v.wheel_inside = [Some(true); 4];
            if (1..=45).contains(&tick) {
                v.speed_mps = Some(0.0);
            }
            if tick == 46 {
                v.speed_mps = None;
            }
            if tick == 47 {
                v.speed_mps = Some(0.0);
            }
            log.prepare_vehicle_tick(tick).unwrap();
            log.observe_with_vehicles(tick, &[], &[v]).unwrap();
        }
        let e = &log.incidents()[0];
        assert_eq!(e.kind, IncidentKind::Stopped);
        assert_eq!(e.start_tick, 45);
        assert_eq!(e.end_tick, Some(45));
        assert_eq!(e.latest_end_tick, Some(47));
        assert!(e.uncertain);
    }

    #[test]
    fn vehicle_and_contact_batches_are_atomic_and_preallocated() {
        let mut log = IncidentLog::new(2).unwrap();
        let contacts = [sample(0, 1, 10.0, 1.0)];
        let vehicles = [vehicle(0, 0), vehicle(0, 1)];
        log.prepare_vehicle_tick(0).unwrap();
        let capacity = log.vehicle_evidence.capacity();
        let mut invalid = vehicles;
        invalid[1].car = 0;
        assert_eq!(
            log.observe_with_vehicles(0, &contacts, &invalid),
            Err(ContactLogError::InvalidVehicleBatch)
        );
        assert!(log.samples().is_empty() && log.vehicle_evidence().is_empty());
        assert!(log.active().next().is_none() && log.tick.is_none());
        invalid = vehicles;
        invalid[0].contact_this_tick = Some(false);
        assert_eq!(
            log.observe_with_vehicles(0, &contacts, &invalid),
            Err(ContactLogError::InvalidVehicleBatch)
        );
        invalid[0].contact_this_tick = Some(true);
        assert_eq!(
            log.observe_with_vehicles(0, &[], &invalid),
            Err(ContactLogError::InvalidVehicleBatch)
        );
        log.observe_with_vehicles(0, &contacts, &vehicles).unwrap();
        assert_eq!(log.vehicle_evidence.capacity(), capacity);
        assert_eq!(log.vehicle_evidence().len(), 2);
        assert_eq!(
            log.vehicle_evidence()[0].all_wheels_off,
            incident_vehicle::Evidence::Unknown
        );
        assert_eq!(log.samples().len(), 1);
        log.prepare_vehicle_tick(1).unwrap();
        let next = [vehicle(1, 0), vehicle(1, 1)];
        assert_eq!(
            log.observe_with_vehicles(1, &[sample(0, 1, f64::NAN, 1.0)], &next),
            Err(ContactLogError::InvalidSample)
        );
        assert_eq!(
            (log.samples().len(), log.vehicle_evidence().len(), log.tick),
            (1, 2, Some(0))
        );
        log.observe_with_vehicles(1, &contacts, &next).unwrap();
        assert_eq!(
            log.vehicle_evidence()
                .iter()
                .map(|e| (e.observation.tick, e.observation.car))
                .collect::<Vec<_>>(),
            vec![(0, 0), (0, 1), (1, 0), (1, 1)]
        );
        assert_eq!(
            log.prepare_vehicle_tick(3),
            Err(ContactLogError::MissingVehicleTick)
        );
        assert_eq!(log.tick, Some(1));
        log.prepare_vehicle_tick(2).unwrap();
        log.observe_with_vehicles(2, &[], &[vehicle(2, 0), vehicle(2, 1)])
            .unwrap();
    }

    #[test]
    fn stopped_query_requires_45_known_ticks_without_future_information() {
        let mut log = IncidentLog::new(1).unwrap();
        for tick in 0..47 {
            let mut v = vehicle(tick, 0);
            v.speed_mps = if tick == 1 { None } else { Some(2.49) };
            log.prepare_vehicle_tick(tick).unwrap();
            log.observe_with_vehicles(tick, &[], &[v]).unwrap();
        }
        assert_eq!(log.stopped_at(43, 0), Evidence::Unknown);
        assert_eq!(log.stopped_at(44, 0), Evidence::Unknown);
        assert_eq!(log.stopped_at(45, 0), Evidence::Unknown);
        assert_eq!(log.stopped_at(46, 0), Evidence::Yes);
        assert_eq!(log.stopped_at(100, 0), Evidence::Unknown);
        assert_eq!(log.stopped_at(46, 1), Evidence::Unknown);
        let mut v = vehicle(47, 0);
        v.speed_mps = Some(2.5);
        log.prepare_vehicle_tick(47).unwrap();
        log.observe_with_vehicles(47, &[], &[v]).unwrap();
        assert_eq!(log.stopped_at(47, 0), Evidence::No);
        assert_eq!(log.stopped_at(46, 0), Evidence::Yes);
        assert_eq!(log.stopped_at(48, 0), Evidence::Unknown);
    }

    #[test]
    fn stopped_query_keeps_vehicle_histories_separate() {
        let mut log = IncidentLog::new(2).unwrap();
        for tick in 0..45 {
            let mut a = vehicle(tick, 0);
            let mut b = vehicle(tick, 1);
            a.speed_mps = Some(1.0);
            b.speed_mps = Some(3.0);
            log.prepare_vehicle_tick(tick).unwrap();
            log.observe_with_vehicles(tick, &[], &[a, b]).unwrap();
        }
        assert_eq!(log.stopped_at(44, 0), Evidence::Yes);
        assert_eq!(log.stopped_at(44, 1), Evidence::No);
    }

    #[test]
    fn csv_exports_raw_samples_and_preserves_unknown_fields() {
        let mut log = IncidentLog::new(2).unwrap();
        let a = vehicle(0, 0);
        let mut b = vehicle(0, 1);
        b.blue_yield = BlueYieldObservation::YieldingTo(0);
        log.prepare_vehicle_tick(0).unwrap();
        log.observe_with_vehicles(0, &[sample(0, 1, 10.0, 1.0)], &[a, b])
            .unwrap();
        let mut contacts = Vec::new();
        let mut vehicles = Vec::new();
        incident_csv::write_contacts(&mut contacts, &log).unwrap();
        incident_csv::write_vehicles(&mut vehicles, &log).unwrap();
        let contacts = String::from_utf8(contacts).unwrap();
        let vehicles = String::from_utf8(vehicles).unwrap();
        let rows: Vec<Vec<&str>> = vehicles.lines().map(|r| r.split(',').collect()).collect();
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|r| r.len() == 21));
        assert_eq!(&rows[1][9..13], &["", "", "", ""]);
        assert_eq!((&rows[1][15], &rows[1][16]), (&"unknown", &""));
        assert_eq!((&rows[2][15], &rows[2][16]), (&"yes", &"0"));
        assert!(contacts.lines().all(|r| r.split(',').count() == 24));
        assert!(contacts
            .lines()
            .nth(1)
            .unwrap()
            .starts_with("0,0,1,0,10,1,0.1,"));
    }

    #[test]
    fn event_candidates_export_in_tick_kind_and_car_order() {
        let mut log = IncidentLog::new(2).unwrap();
        log.prepare_vehicle_tick(0).unwrap();
        log.observe_with_vehicles(0, &[], &[vehicle(0, 0), vehicle(0, 1)])
            .unwrap();
        let mut a = vehicle(1, 0);
        let mut b = vehicle(1, 1);
        a.heading_error = Some(std::f64::consts::FRAC_PI_2);
        b.heading_error = Some(-std::f64::consts::FRAC_PI_2);
        a.retired = Some(true);
        log.prepare_vehicle_tick(1).unwrap();
        log.observe_with_vehicles(1, &[], &[a, b]).unwrap();
        let mut out = Vec::new();
        incident_csv::write_vehicle_event_candidates(&mut out, &log).unwrap();
        let csv = String::from_utf8(out).unwrap();
        let rows: Vec<_> = csv.lines().skip(1).collect();
        assert_eq!(
            rows,
            vec![
                "1,0,spin,1,certain",
                "1,1,spin,1,certain",
                "1,0,retired,1,certain"
            ]
        );
    }

    #[test]
    fn event_csv_keeps_unknown_start_and_propagates_write_failures() {
        let mut log = IncidentLog::new(1).unwrap();
        let mut v = vehicle(0, 0);
        v.heading_error = Some(std::f64::consts::FRAC_PI_2);
        log.prepare_vehicle_tick(0).unwrap();
        log.observe_with_vehicles(0, &[], &[v]).unwrap();
        let mut out = Vec::new();
        incident_csv::write_vehicle_event_candidates(&mut out, &log).unwrap();
        assert!(String::from_utf8(out)
            .unwrap()
            .contains("0,0,spin,,possible"));
        struct Limited(usize);
        impl std::io::Write for Limited {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                if self.0 == 0 {
                    return Err(std::io::Error::other("full"));
                }
                let n = bytes.len().min(self.0);
                self.0 -= n;
                Ok(n)
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        assert!(incident_csv::write_vehicle_event_candidates(Limited(60), &log).is_err());
    }

    #[test]
    fn csv_write_errors_are_not_suppressed() {
        struct Fails;
        impl std::io::Write for Fails {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("failure"))
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let log = IncidentLog::new(1).unwrap();
        assert!(incident_csv::write_contacts(Fails, &log).is_err());
        assert!(incident_csv::write_vehicles(Fails, &log).is_err());
    }

    #[test]
    fn contact_csv_round_trips_distinct_floats_and_late_errors() {
        let mut log = IncidentLog::new(2).unwrap();
        let mut s = sample(0, 1, 1.0, -0.0);
        s.point = [f64::MIN_POSITIVE, -0.0, f64::MAX];
        s.normal = [0.1, 0.2, 0.3];
        s.force_a = [1.1, 1.2, 1.3];
        s.force_b = [2.1, 2.2, 2.3];
        s.local_x_a = -3.1;
        s.local_x_b = 3.2;
        s.length_a = 4.1;
        s.length_b = 4.2;
        s.signed_delta_s = Some(-5.1);
        log.prepare_vehicle_tick(0).unwrap();
        log.observe_with_vehicles(0, &[s], &[vehicle(0, 0), vehicle(0, 1)])
            .unwrap();
        let mut bytes = Vec::new();
        incident_csv::write_contacts(&mut bytes, &log).unwrap();
        let text = String::from_utf8(bytes).unwrap();
        let row: Vec<_> = text.lines().nth(1).unwrap().split(',').collect();
        let expected = [
            s.force_n,
            s.closing_mps,
            s.depth_m,
            s.point[0],
            s.point[1],
            s.point[2],
            s.normal[0],
            s.normal[1],
            s.normal[2],
            s.force_a[0],
            s.force_a[1],
            s.force_a[2],
            s.force_b[0],
            s.force_b[1],
            s.force_b[2],
            s.local_x_a,
            s.local_x_b,
            s.length_a,
            s.length_b,
            s.signed_delta_s.unwrap(),
        ];
        for (cell, value) in row[4..].iter().zip(expected) {
            assert_eq!(cell.parse::<f64>().unwrap().to_bits(), value.to_bits());
        }
        struct Limited(usize);
        impl std::io::Write for Limited {
            fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
                if self.0 == 0 {
                    return Err(std::io::Error::other("full"));
                }
                let n = data.len().min(self.0);
                self.0 -= n;
                Ok(n)
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let header_len = text.lines().next().unwrap().len() + 1;
        assert!(incident_csv::write_contacts(Limited(header_len + 3), &log).is_err());
    }

    #[test]
    fn sixty_tick_gap_joins_and_sixty_one_splits() {
        let mut log = IncidentLog::new(4).unwrap();
        step(&mut log, 0, &[sample(0, 1, 20.0, 1.0)]).unwrap();
        step(&mut log, 60, &[sample(0, 1, 30.0, 0.5)]).unwrap();
        step(&mut log, 121, &[sample(0, 1, 10.0, 2.0)]).unwrap();
        assert_eq!(log.episodes().len(), 1);
        assert_eq!(
            (log.episodes()[0].start_tick, log.episodes()[0].last_tick),
            (0, 60)
        );
        assert_eq!(log.episodes()[0].peak_force_n, 30.0);
        assert_eq!(log.episodes()[0].initial.force_n, 20.0);
        assert_eq!(log.episodes()[0].peak_tick, 60);
        assert_eq!(log.episodes()[0].peak.closing_mps, 0.5);
        assert_eq!(log.episodes()[0].fastest_tick, 0);
        assert_eq!(log.episodes()[0].fastest.force_n, 20.0);
        assert_eq!(log.active().next().unwrap().start_tick, 121);
    }

    #[test]
    fn all_four_substeps_preserve_same_instant_and_episode_maxima() {
        let mut log = IncidentLog::new(2).unwrap();
        let mut contacts = [sample(0, 1, 10.0, 1.0); 4];
        for (i, s) in contacts.iter_mut().enumerate() {
            s.substep = i as u8;
            s.force_n = [10.0, 40.0, 20.0, 30.0][i];
            s.closing_mps = [1.0, 2.0, 5.0, 3.0][i];
            s.point[0] = i as f64;
        }
        step(&mut log, 0, &contacts).unwrap();
        assert_eq!(log.samples().len(), 4);
        let e = log.active().next().unwrap();
        assert_eq!(
            (e.peak.substep, e.peak.point[0], e.peak.closing_mps),
            (1, 1.0, 2.0)
        );
        assert_eq!(
            (e.fastest.substep, e.fastest.point[0], e.fastest.force_n),
            (2, 2.0, 20.0)
        );
        let mut duplicate = contacts;
        duplicate[1].substep = 0;
        assert_eq!(
            step(&mut log, 1, &duplicate),
            Err(ContactLogError::PairOrder)
        );
        let mut invalid = contacts;
        invalid[3].substep = 4;
        assert_eq!(
            step(&mut log, 1, &invalid),
            Err(ContactLogError::InvalidSample)
        );
        assert_eq!(log.samples().len(), 4);
        step(&mut log, 1, &contacts).unwrap();
    }

    #[test]
    fn long_early_episode_delays_publishing_but_not_tracking_later_pair() {
        let mut log = IncidentLog::new(4).unwrap();
        step(&mut log, 0, &[sample(0, 1, 1.0, 0.0)]).unwrap();
        step(&mut log, 10, &[sample(2, 3, 1.0, 0.0)]).unwrap();
        step(&mut log, 60, &[sample(0, 1, 2.0, 1.0)]).unwrap();
        step(&mut log, 71, &[]).unwrap();
        assert!(log.episodes().is_empty());
        assert_eq!(log.pending_completed().len(), 1);
        assert_eq!(log.pending_completed()[0].start_tick, 10);
        step(&mut log, 121, &[]).unwrap();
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
        let mut log = IncidentLog::new(4).unwrap();
        step(&mut log, 10, &[sample(0, 1, 1.0, 0.0)]).unwrap();
        assert_eq!(
            step(
                &mut log,
                11,
                &[sample(0, 1, 2.0, 0.0), sample(0, 1, 3.0, 0.0)]
            ),
            Err(ContactLogError::PairOrder)
        );
        assert_eq!(
            step(&mut log, 11, &[sample(0, 1, f64::NAN, 0.0)]),
            Err(ContactLogError::InvalidSample)
        );
        assert_eq!(
            step(&mut log, 11, &[sample(0, 4, 1.0, 0.0)]),
            Err(ContactLogError::InvalidSample)
        );
        let mut invalid_geometry = sample(0, 1, 1.0, 0.0);
        invalid_geometry.point[0] = f64::NAN;
        assert_eq!(
            step(&mut log, 11, &[invalid_geometry]),
            Err(ContactLogError::InvalidSample)
        );
        for invalid in [0.0, -1.0] {
            let mut sample = sample(0, 1, 1.0, 0.0);
            sample.depth_m = invalid;
            assert_eq!(
                step(&mut log, 11, &[sample]),
                Err(ContactLogError::InvalidSample)
            );
        }
        let mut invalid_normal = sample(0, 1, 1.0, 0.0);
        invalid_normal.normal[1] = f64::INFINITY;
        assert_eq!(
            step(&mut log, 11, &[invalid_normal]),
            Err(ContactLogError::InvalidSample)
        );
        let mut invalid_force = sample(0, 1, 1.0, 0.0);
        invalid_force.force_b[2] = f64::NAN;
        assert_eq!(
            step(&mut log, 11, &[invalid_force]),
            Err(ContactLogError::InvalidSample)
        );
        assert_eq!(
            step(&mut log, 10, &[]),
            Err(ContactLogError::NonIncreasingTick)
        );
        assert_eq!(log.active().next().unwrap().peak_force_n, 1.0);
        step(&mut log, 11, &[]).unwrap();
    }

    #[test]
    fn peak_and_fastest_keep_their_own_same_tick_geometry() {
        let mut log = IncidentLog::new(2).unwrap();
        let mut first = sample(0, 1, 10.0, 1.0);
        let mut fastest = sample(0, 1, 20.0, 3.0);
        let mut peak = sample(0, 1, 30.0, 2.0);
        first.point[0] = 1.0;
        fastest.point[0] = 2.0;
        peak.point[0] = 3.0;
        step(&mut log, 0, &[first]).unwrap();
        step(&mut log, 1, &[fastest]).unwrap();
        step(&mut log, 2, &[peak]).unwrap();
        step(&mut log, 63, &[]).unwrap();
        let event = log.episodes()[0];
        assert_eq!(event.peak_tick, 2);
        assert_eq!(event.peak.point[0], 3.0);
        assert_eq!(event.peak.closing_mps, 2.0);
        assert_eq!(event.fastest_tick, 1);
        assert_eq!(event.fastest.point[0], 2.0);
        assert_eq!(event.fastest.force_n, 20.0);
    }

    #[test]
    fn rear_evidence_does_not_convert_unprojectable_contact_into_fault() {
        let mut log = IncidentLog::new(2).unwrap();
        let mut s = sample(0, 1, 31_000.0, 5.0);
        s.local_x_a = 1.0;
        s.local_x_b = -1.0;
        s.signed_delta_s = None;
        step(&mut log, 0, &[s]).unwrap();
        step(&mut log, 61, &[]).unwrap();
        let e = log.episodes()[0];
        assert!(e.rear_by_a.is_none());
        assert_eq!(e.rear_unknown_a, Some(5.0));
    }

    #[test]
    fn rear_evidence_uses_a_qualifying_sample_not_independent_maxima() {
        let mut log = IncidentLog::new(2).unwrap();
        let peak = sample(0, 1, 30.0, 1.0);
        let fastest = sample(0, 1, 20.0, 9.0);
        let mut rear_a = sample(0, 1, 15.0, 4.0);
        rear_a.local_x_a = 1.0; // Inclusive front-third boundary.
        rear_a.local_x_b = -1.0; // Inclusive rear-third boundary.
        rear_a.signed_delta_s = Some(2.0);
        rear_a.point[0] = 2.0;
        let mut rear_a_tie = rear_a;
        rear_a_tie.point[0] = 3.0;
        let mut rear_b = sample(0, 1, 30.0, 9.0);
        rear_b.local_x_a = -1.0;
        rear_b.local_x_b = 1.0;
        rear_b.signed_delta_s = Some(-2.0);
        rear_b.point[0] = 4.0;
        for (tick, sample) in [peak, fastest, rear_a, rear_a_tie, rear_b]
            .iter()
            .enumerate()
        {
            step(&mut log, tick as u64, &[*sample]).unwrap();
        }
        step(&mut log, 65, &[]).unwrap();
        let event = log.episodes()[0];
        assert_eq!(event.peak_tick, 0); // Equal maxima keep the first sample.
        assert_eq!(event.fastest_tick, 1);
        assert_eq!(log.samples().len(), 5);
        assert_eq!(log.samples()[2].tick, 2);
        assert_eq!(log.samples()[2].sample, rear_a);
        let a = event.rear_by_a.unwrap();
        assert_eq!(
            (
                a.tick,
                a.sample.force_n,
                a.sample.closing_mps,
                a.sample.point[0]
            ),
            (2, 15.0, 4.0, 2.0)
        );
        let b = event.rear_by_b.unwrap();
        assert_eq!(
            (
                b.tick,
                b.sample.force_n,
                b.sample.closing_mps,
                b.sample.point[0]
            ),
            (4, 30.0, 9.0, 4.0)
        );
    }

    #[test]
    fn preflight_is_required_and_reserves_a_full_field_tick() {
        assert!(matches!(
            IncidentLog::new(usize::MAX),
            Err(ContactLogError::Capacity)
        ));
        let mut log = IncidentLog::new(24).unwrap();
        let samples: Vec<_> = (0..24)
            .flat_map(|a| ((a + 1)..24).map(move |b| sample(a, b, 1.0, 0.0)))
            .collect();
        assert_eq!(samples.len(), 276);
        assert_eq!(log.observe(0, &samples), Err(ContactLogError::NotPrepared));
        assert!(log.active().next().is_none());
        log.prepare_tick(0).unwrap();
        let capacities = (
            log.active.capacity(),
            log.ready.capacity(),
            log.published.capacity(),
            log.samples.capacity(),
        );
        log.observe(0, &samples).unwrap();
        assert_eq!(log.active().count(), 276);
        assert_eq!(log.samples().len(), 276);
        assert!(log
            .samples()
            .iter()
            .zip(&samples)
            .all(|(saved, source)| saved.tick == 0 && saved.sample == *source));
        assert_eq!(
            capacities,
            (
                log.active.capacity(),
                log.ready.capacity(),
                log.published.capacity(),
                log.samples.capacity()
            )
        );
        log.prepare_tick(61).unwrap();
        let capacities = (
            log.active.capacity(),
            log.ready.capacity(),
            log.published.capacity(),
            log.samples.capacity(),
        );
        log.observe(61, &samples).unwrap();
        assert_eq!(log.episodes().len(), 276);
        assert_eq!(log.active().count(), 276);
        assert_eq!(log.samples().len(), 552);
        assert!(log.samples()[276..]
            .iter()
            .zip(&samples)
            .all(|(saved, source)| saved.tick == 61 && saved.sample == *source));
        assert_eq!(
            capacities,
            (
                log.active.capacity(),
                log.ready.capacity(),
                log.published.capacity(),
                log.samples.capacity()
            )
        );
    }

    #[test]
    fn preflight_reserves_all_1104_physics_samples() {
        let mut log = IncidentLog::new(24).unwrap();
        let samples: Vec<_> = (0..24)
            .flat_map(|a| {
                ((a + 1)..24).flat_map(move |b| {
                    (0..4).map(move |substep| {
                        let mut s = sample(a, b, 1.0, 0.0);
                        s.substep = substep;
                        s
                    })
                })
            })
            .collect();
        assert_eq!(samples.len(), 1104);
        log.prepare_vehicle_tick(0).unwrap();
        let capacity = log.samples.capacity();
        let cars: Vec<_> = (0..24).map(|car| vehicle(0, car)).collect();
        log.observe_with_vehicles(0, &samples, &cars).unwrap();
        assert_eq!(log.samples.len(), 1104);
        assert_eq!(log.samples.capacity(), capacity);
        assert_eq!(log.active().count(), 276);
    }

    #[test]
    fn failed_preflight_preserves_existing_episode_and_allows_retry() {
        let mut log = IncidentLog::new(4).unwrap();
        step(&mut log, 0, &[sample(0, 1, 1.0, 0.0)]).unwrap();
        step(&mut log, 61, &[]).unwrap();
        step(&mut log, 62, &[sample(0, 1, 1.0, 0.0)]).unwrap();
        step(&mut log, 72, &[sample(2, 3, 1.0, 0.0)]).unwrap();
        step(&mut log, 122, &[sample(0, 1, 1.0, 0.0)]).unwrap();
        step(&mut log, 133, &[]).unwrap();
        assert_eq!(log.published.len(), 1);
        assert_eq!(log.ready.len(), 1);
        assert_eq!(log.active().count(), 1);
        let before = (
            log.tick,
            log.prepared_tick,
            log.active.clone(),
            log.ready.clone(),
            log.published.clone(),
            log.samples.clone(),
        );
        let max_pairs = log.max_pairs;
        log.max_pairs = usize::MAX; // Deterministic capacity overflow; no OOM experiment.
        assert_eq!(log.prepare_tick(134), Err(ContactLogError::Capacity));
        assert_eq!(
            before,
            (
                log.tick,
                log.prepared_tick,
                log.active.clone(),
                log.ready.clone(),
                log.published.clone(),
                log.samples.clone()
            )
        );
        log.max_pairs = max_pairs;
        step(&mut log, 134, &[sample(0, 1, 2.0, 1.0)]).unwrap();
        assert_eq!(log.active().next().unwrap().peak_force_n, 2.0);
    }
}

#[cfg(feature = "snapshot-tools")]
#[path = "incidents_checkpoint.rs"]
mod checkpoint_schema;
#[cfg(feature = "snapshot-tools")]
pub(crate) use checkpoint_schema::IncidentLogCheckpointCodec;
