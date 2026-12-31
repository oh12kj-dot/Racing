use super::*;
sim_snapshot::state_record!(ContactSample { 1 => a, 2 => b, 3 => substep, 4 => force_n, 5 => closing_mps, 6 => depth_m, 7 => point, 8 => normal, 9 => force_a, 10 => force_b, 11 => local_x_a, 12 => local_x_b, 13 => length_a, 14 => length_b, 15 => signed_delta_s });
sim_snapshot::state_record!(TimedContactSample { 1 => tick, 2 => sample });
sim_snapshot::state_record!(ContactEpisode { 1 => a, 2 => b, 3 => start_tick, 4 => last_tick, 5 => peak_force_n, 6 => max_closing_mps, 7 => initial, 8 => peak, 9 => peak_tick, 10 => fastest, 11 => fastest_tick, 12 => rear_by_a, 13 => rear_by_b, 14 => rear_unknown_a, 15 => rear_unknown_b });
sim_snapshot::owner_record!(pub(crate) IncidentLogCheckpointCodec for IncidentLog { 1 => car_count, 2 => max_pairs, 3 => tick, 4 => prepared_tick, 5 => active, 6 => ready, 7 => published, 8 => samples, 9 => vehicle_evidence, 10 => publication: incident_public::PublicationCheckpointCodec });

impl ContactSample {
    pub(crate) fn snapshot_valid(&self, n: usize) -> bool {
        self.a < self.b
            && self.b < n
            && self.substep < 4
            && self.force_n.is_finite()
            && self.force_n > 0.0
            && self.closing_mps.is_finite()
            && self.depth_m.is_finite()
            && self.depth_m > 0.0
            && self.local_x_a.is_finite()
            && self.local_x_b.is_finite()
            && self.length_a.is_finite()
            && self.length_a > 0.0
            && self.length_b.is_finite()
            && self.length_b > 0.0
            && self.signed_delta_s.is_none_or(f64::is_finite)
            && self
                .point
                .iter()
                .chain(&self.normal)
                .chain(&self.force_a)
                .chain(&self.force_b)
                .all(|v| v.is_finite())
    }
}

impl ContactEpisode {
    pub(crate) fn snapshot_valid(&self, n: usize, last: u64) -> bool {
        let valid_sample =
            |s: &ContactSample| s.snapshot_valid(n) && s.a == self.a && s.b == self.b;
        self.a < self.b
            && self.b < n
            && self.start_tick <= self.last_tick
            && self.last_tick <= last
            && (self.start_tick..=self.last_tick).contains(&self.peak_tick)
            && (self.start_tick..=self.last_tick).contains(&self.fastest_tick)
            && valid_sample(&self.initial)
            && valid_sample(&self.peak)
            && valid_sample(&self.fastest)
            && self.peak_force_n.to_bits() == self.peak.force_n.to_bits()
            && self.max_closing_mps.to_bits() == self.fastest.closing_mps.to_bits()
            && [self.rear_by_a, self.rear_by_b]
                .into_iter()
                .flatten()
                .all(|r| {
                    (self.start_tick..=self.last_tick).contains(&r.tick) && valid_sample(&r.sample)
                })
            && [self.rear_unknown_a, self.rear_unknown_b]
                .into_iter()
                .flatten()
                .all(f64::is_finite)
    }
}

impl IncidentLog {
    pub(crate) fn snapshot_boundary(&self, n: usize, tick: u64) -> bool {
        self.car_count == n
            && self.tick == tick.checked_sub(1)
            && self.prepared_tick.is_none()
            && usize::try_from(tick).ok().and_then(|t| t.checked_mul(n))
                == Some(self.vehicle_evidence.len())
    }

    pub(crate) fn snapshot_latest_batch(
        &self,
        contacts: &[ContactSample],
        vehicles: &[VehicleObservation],
    ) -> bool {
        let Some(tick) = self.tick else {
            return contacts.is_empty() && vehicles.is_empty();
        };
        let from = self.samples.partition_point(|s| s.tick < tick);
        let final_samples = &self.samples[from..];
        let Some(final_vehicles) = self
            .vehicle_evidence
            .get(self.vehicle_evidence.len().saturating_sub(self.car_count)..)
        else {
            return false;
        };
        final_samples.len() == contacts.len()
            && final_samples
                .iter()
                .zip(contacts)
                .all(|(a, b)| a.sample == *b)
            && final_vehicles.len() == vehicles.len()
            && final_vehicles
                .iter()
                .zip(vehicles)
                .all(|(a, b)| a.observation == *b)
    }

    pub(crate) fn snapshot_validate(
        &self,
        n: usize,
        tick: u64,
        length: f64,
    ) -> Result<(), &'static str> {
        if !self.snapshot_boundary(n, tick)
            || n == 0
            || n > 24
            || self.max_pairs != n * (n - 1) / 2
            || self.active.len() != n * n
        {
            return Err("incident log clock or shape");
        }
        if self.vehicle_evidence.iter().enumerate().any(|(i, v)| {
            v.observation.tick != (i / n) as u64
                || v.observation.car != i % n
                || VehicleEvidence::from_observation(v.observation, n)
                    .ok()
                    .as_ref()
                    != Some(v)
        }) {
            return Err("incident history car/tick/evidence");
        }
        let key = |s: &TimedContactSample| (s.tick, s.sample.a, s.sample.b, s.sample.substep);
        if self
            .samples
            .iter()
            .any(|s| s.tick >= tick || !s.sample.snapshot_valid(n))
            || self.samples.windows(2).any(|w| key(&w[0]) >= key(&w[1]))
        {
            return Err("incident raw sample references/order");
        }
        let last = tick.saturating_sub(1);
        for (slot, e) in self
            .active
            .iter()
            .enumerate()
            .filter_map(|(i, x)| x.as_ref().map(|e| (i, e)))
        {
            if !e.snapshot_valid(n, last)
                || tick == 0
                || slot != e.a * n + e.b
                || last - e.last_tick > 60
            {
                return Err("incident active pair");
            }
        }
        if self
            .ready
            .iter()
            .chain(&self.published)
            .any(|e| !e.snapshot_valid(n, last) || tick == 0 || last - e.last_tick <= 60)
            || self.ready.windows(2).any(|w| w[0].key() >= w[1].key())
            || self.published.windows(2).any(|w| w[0].key() >= w[1].key())
        {
            return Err("incident episode clock/order");
        }
        self.publication
            .snapshot_validate(n, tick, length, &self.active)
    }
}

#[cfg(test)]
impl IncidentLog {
    pub(crate) fn snapshot_corrupt_future_for_test(&mut self) {
        self.vehicle_evidence[0].observation.tick = u64::MAX;
    }
}
