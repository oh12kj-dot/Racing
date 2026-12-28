use super::*;
impl sim_snapshot::State for IncidentKind {
    const KIND: sim_snapshot::Kind = sim_snapshot::Kind::Variant;
    fn write(&self, out: &mut sim_snapshot::Encoder<'_>) -> Result<(), sim_snapshot::Error> {
        out.u8(match self {
            Self::Contact => 1,
            Self::Spin => 2,
            Self::FourWheelsOff => 3,
            Self::Stopped => 4,
            Self::Retired => 5,
        });
        Ok(())
    }
    fn read(input: &mut sim_snapshot::Decoder<'_>) -> Result<Self, sim_snapshot::Error> {
        match input.u8()? {
            1 => Ok(Self::Contact),
            2 => Ok(Self::Spin),
            3 => Ok(Self::FourWheelsOff),
            4 => Ok(Self::Stopped),
            5 => Ok(Self::Retired),
            v => Err(sim_snapshot::Error::InvalidVariant(u16::from(v))),
        }
    }
}
impl sim_snapshot::State for ViewPhase {
    const KIND: sim_snapshot::Kind = sim_snapshot::Kind::Variant;
    fn write(&self, out: &mut sim_snapshot::Encoder<'_>) -> Result<(), sim_snapshot::Error> {
        out.u8(match self {
            Self::Open => 1,
            Self::Threshold => 2,
            Self::Closed => 3,
            Self::Complete => 4,
        });
        Ok(())
    }
    fn read(input: &mut sim_snapshot::Decoder<'_>) -> Result<Self, sim_snapshot::Error> {
        match input.u8()? {
            1 => Ok(Self::Open),
            2 => Ok(Self::Threshold),
            3 => Ok(Self::Closed),
            4 => Ok(Self::Complete),
            v => Err(sim_snapshot::Error::InvalidVariant(u16::from(v))),
        }
    }
}
sim_snapshot::state_record!(IncidentEvent { 1 => id, 2 => kind, 3 => car, 4 => opponent, 5 => start_tick, 6 => earliest_start_tick, 7 => end_tick, 8 => latest_end_tick, 9 => uncertain, 10 => peak_force_n, 11 => max_closing_mps, 12 => threshold_tick, 13 => initial_substep, 14 => peak_tick, 15 => peak_substep, 16 => fastest_tick, 17 => fastest_substep, 18 => contact_features });
sim_snapshot::state_record!(IncidentView { 1 => observed_tick, 2 => phase, 3 => event });
sim_snapshot::state_record!(VehicleTracker { 1 => active, 2 => last_yes, 3 => last_no, 4 => gap, 5 => streak });
sim_snapshot::state_record!(ContactTracker { 1 => event, 2 => closed });
sim_snapshot::owner_record!(pub(crate) PublicationCheckpointCodec for Publication { 1 => n, 2 => pair_slots, 3 => vehicle, 4 => waiting, 5 => ready, 6 => records, 7 => views, 8 => next_id, 9 => length });

impl IncidentEvent {
    fn snapshot_valid(&self, n: usize, observed: u64) -> bool {
        if self.id == 0
            || self.car >= n
            || self.start_tick > observed
            || self
                .earliest_start_tick
                .is_some_and(|t| t > self.start_tick)
            || [
                self.end_tick,
                self.latest_end_tick,
                self.threshold_tick,
                self.peak_tick,
                self.fastest_tick,
            ]
            .into_iter()
            .flatten()
            .any(|t| t < self.start_tick || t > observed)
            || [
                self.initial_substep,
                self.peak_substep,
                self.fastest_substep,
            ]
            .into_iter()
            .flatten()
            .any(|s| s >= 4)
            || [self.peak_force_n, self.max_closing_mps]
                .into_iter()
                .flatten()
                .any(|x| !x.is_finite())
            || self.peak_force_n.is_some_and(|x| x <= 0.0)
        {
            return false;
        }
        if self.kind == IncidentKind::Contact {
            let Some(b) = self.opponent else {
                return false;
            };
            if b <= self.car
                || b >= n
                || self.peak_force_n.is_none()
                || self.max_closing_mps.is_none()
                || self.initial_substep.is_none()
                || self.peak_tick.is_none()
                || self.peak_substep.is_none()
                || self.fastest_tick.is_none()
                || self.fastest_substep.is_none()
            {
                return false;
            }
            if let Some(f) = self.contact_features {
                if f.start_tick != self.start_tick
                    || f.damage_end_tick != f.start_tick.saturating_add(600)
                    || f.damage_end_tick > observed
                    || f.car[0].car != self.car
                    || f.car[1].car != b
                    || f.initial_signed_delta_s.is_some_and(|x| !x.is_finite())
                {
                    return false;
                }
                for c in &f.car {
                    if c.before_tick.is_some_and(|t| t >= self.start_tick)
                        || c.worst_rank_tick.is_some_and(|t| t > f.damage_end_tick)
                        || c.rear_contact_tick
                            .is_some_and(|t| t < self.start_tick || t > observed)
                        || c.rear_contact_substep.is_some_and(|s| s >= 4)
                        || [c.before_rank, c.worst_rank]
                            .into_iter()
                            .flatten()
                            .any(|r| r == 0 || r as usize > n)
                        || c.blue_yield_to.is_some_and(|b| b >= n || b == c.car)
                        || [
                            c.before_s,
                            c.before_t,
                            c.lateral_towards_m,
                            c.max_braking_drop_mps,
                            c.rear_unknown_closing_mps,
                            c.rear_closing_mps,
                        ]
                        .into_iter()
                        .flatten()
                        .any(|x| !x.is_finite())
                    {
                        return false;
                    }
                }
            }
        } else if self.opponent.is_some()
            || self.contact_features.is_some()
            || self.threshold_tick.is_some()
            || self.peak_force_n.is_some()
            || self.max_closing_mps.is_some()
            || self.initial_substep.is_some()
            || self.peak_tick.is_some()
            || self.fastest_tick.is_some()
            || self.peak_substep.is_some()
            || self.fastest_substep.is_some()
        {
            return false;
        }
        true
    }
}

impl Publication {
    pub(crate) fn snapshot_validate(
        &self,
        n: usize,
        tick: u64,
        length: f64,
        active: &[Option<ContactEpisode>],
    ) -> Result<(), &'static str> {
        use std::collections::{BTreeMap, BTreeSet};
        if self.n != n
            || self.pair_slots.len() != n * n
            || self.vehicle.len() != n
            || self.length.to_bits() != length.to_bits()
            || self.next_id == 0
        {
            return Err("incident publication shape");
        }
        let mut views = BTreeMap::<u64, IncidentView>::new();
        let mut opens = BTreeSet::new();
        for (i, v) in self.views.iter().enumerate() {
            if v.observed_tick >= tick
                || v.event.id >= self.next_id
                || !v.event.snapshot_valid(n, v.observed_tick)
                || i > 0
                    && (
                        self.views[i - 1].observed_tick,
                        self.views[i - 1].event.key(),
                        self.views[i - 1].phase as u32,
                    ) >= (v.observed_tick, v.event.key(), v.phase as u32)
            {
                return Err("incident view order or future evidence");
            }
            let prior = views.get(&v.event.id);
            let contact = v.event.kind == IncidentKind::Contact;
            let valid = match (prior.map(|x| x.phase), v.phase) {
                (None, ViewPhase::Open) => {
                    opens.insert(v.event.id)
                        && v.event.threshold_tick.is_none()
                        && v.event.end_tick.is_none()
                        && v.event.contact_features.is_none()
                }
                (Some(ViewPhase::Open), ViewPhase::Threshold) => {
                    contact
                        && v.event.threshold_tick == Some(v.observed_tick)
                        && v.event.end_tick.is_none()
                }
                (Some(ViewPhase::Open | ViewPhase::Threshold), ViewPhase::Closed) => {
                    contact && v.event.end_tick.is_some()
                }
                (Some(ViewPhase::Closed), ViewPhase::Complete) => {
                    contact && v.event.contact_features.is_some()
                }
                (Some(ViewPhase::Open), ViewPhase::Complete) => {
                    !contact && v.event.end_tick.is_some()
                }
                _ => false,
            };
            if !valid
                || prior.is_some_and(|p| {
                    p.event.key() != v.event.key()
                        || p.event.threshold_tick.is_some()
                            && p.event.threshold_tick != v.event.threshold_tick
                        || p.event.end_tick.is_some() && p.event.end_tick != v.event.end_tick
                })
            {
                return Err("incident publication phase or identity");
            }
            views.insert(v.event.id, *v);
        }
        if u64::try_from(opens.len())
            .ok()
            .and_then(|n| n.checked_add(1))
            != Some(self.next_id)
            || opens
                .iter()
                .copied()
                .enumerate()
                .any(|(i, id)| id != i as u64 + 1)
        {
            return Err("incident publication ID sequence");
        }

        let mut owned = BTreeSet::new();
        let mut check = |e: &IncidentEvent, phase: ViewPhase, exact: bool| {
            tick > 0
                && e.snapshot_valid(n, tick - 1)
                && owned.insert(e.id)
                && views.get(&e.id).is_some_and(|v| {
                    v.phase == phase
                        && v.event.key() == e.key()
                        && v.event.threshold_tick == e.threshold_tick
                        && (!exact || v.event == *e)
                })
        };
        for (i, slot) in self.pair_slots.iter().enumerate() {
            let Some(tr) = slot else {
                if active[i].is_some() {
                    return Err("missing pair tracker");
                }
                continue;
            };
            let Some(ep) = tr.closed else {
                return Err("active contact episode missing");
            };
            let phase = if tr.event.threshold_tick.is_some() {
                ViewPhase::Threshold
            } else {
                ViewPhase::Open
            };
            if tr.event.kind != IncidentKind::Contact
                || tr.event.opponent != Some(ep.b)
                || tr.event.car != ep.a
                || tr.event.start_tick != ep.start_tick
                || tr.event.end_tick.is_some()
                || ep.a * n + ep.b != i
                || active[i] != Some(ep)
                || !check(&tr.event, phase, false)
            {
                return Err("incident active contact tracker");
            }
        }
        for (car, tracks) in self.vehicle.iter().enumerate() {
            for (k, tr) in tracks.iter().enumerate() {
                if [tr.last_yes, tr.last_no]
                    .into_iter()
                    .flatten()
                    .any(|t| t >= tick)
                    || (tr.last_yes.is_some() && tr.last_no.is_some())
                {
                    return Err("incident vehicle tracker clock");
                }
                if let Some(e) = tr.active {
                    let kind = [
                        IncidentKind::Spin,
                        IncidentKind::FourWheelsOff,
                        IncidentKind::Stopped,
                        IncidentKind::Retired,
                    ][k];
                    if e.car != car || e.kind != kind || !check(&e, ViewPhase::Open, false) {
                        return Err("incident vehicle tracker");
                    }
                }
            }
        }
        for tr in &self.waiting {
            let Some(ep) = tr.closed else {
                return Err("incident waiting episode missing");
            };
            if !ep.snapshot_valid(n, tick.saturating_sub(1))
                || tr.event.car != ep.a
                || tr.event.opponent != Some(ep.b)
                || tr.event.start_tick != ep.start_tick
                || tr.event.end_tick != Some(ep.last_tick)
                || tr.event.start_tick.saturating_add(600) < tick
                || !check(&tr.event, ViewPhase::Closed, true)
            {
                return Err("incident waiting tracker");
            }
        }
        if self.ready.windows(2).any(|w| w[0].key() >= w[1].key())
            || self.records.windows(2).any(|w| w[0].key() >= w[1].key())
            || self
                .ready
                .iter()
                .chain(&self.records)
                .any(|e| !check(e, ViewPhase::Complete, true))
            || owned.len() != views.len()
        {
            return Err("incident complete record/order or unowned ID");
        }
        Ok(())
    }
}
