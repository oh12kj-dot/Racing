//! One shared incident-ID namespace and append-only observed-time updates.
//!
//! Contact grouping remains owned by IncidentLog. This module is only the
//! publication boundary; no state used by the physics or AI is changed.
use super::incident_history::{features, ContactFeatures};
use super::{ContactEpisode, Evidence, VehicleEvidence};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u32)]
pub enum IncidentKind {
    Contact = 0,
    Spin = 1,
    FourWheelsOff = 2,
    Stopped = 3,
    Retired = 4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum ViewPhase {
    Open = 1,
    Threshold = 2,
    Closed = 3,
    Complete = 4,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IncidentEvent {
    pub id: u64,
    pub kind: IncidentKind,
    pub car: usize,
    pub opponent: Option<usize>,
    /// Detection tick. Earliest possible actual onset is separately preserved.
    pub start_tick: u64,
    pub earliest_start_tick: Option<u64>,
    pub end_tick: Option<u64>,
    pub latest_end_tick: Option<u64>,
    pub uncertain: bool,
    pub peak_force_n: Option<f64>,
    pub max_closing_mps: Option<f64>,
    pub threshold_tick: Option<u64>,
    pub initial_substep: Option<u8>,
    pub peak_tick: Option<u64>,
    pub peak_substep: Option<u8>,
    pub fastest_tick: Option<u64>,
    pub fastest_substep: Option<u8>,
    pub contact_features: Option<ContactFeatures>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IncidentView {
    pub observed_tick: u64,
    pub phase: ViewPhase,
    pub event: IncidentEvent,
}

impl IncidentEvent {
    fn vehicle(
        id: u64,
        kind: IncidentKind,
        car: usize,
        tick: u64,
        earliest: Option<u64>,
        uncertain: bool,
    ) -> Self {
        Self {
            id,
            kind,
            car,
            opponent: None,
            start_tick: tick,
            earliest_start_tick: earliest,
            end_tick: None,
            latest_end_tick: None,
            uncertain,
            peak_force_n: None,
            max_closing_mps: None,
            threshold_tick: None,
            initial_substep: None,
            peak_tick: None,
            peak_substep: None,
            fastest_tick: None,
            fastest_substep: None,
            contact_features: None,
        }
    }
    fn contact(id: u64, e: &ContactEpisode) -> Self {
        Self {
            id,
            kind: IncidentKind::Contact,
            car: e.a,
            opponent: Some(e.b),
            start_tick: e.start_tick,
            earliest_start_tick: Some(e.start_tick),
            end_tick: None,
            latest_end_tick: None,
            uncertain: false,
            peak_force_n: Some(e.peak_force_n),
            max_closing_mps: Some(e.max_closing_mps),
            threshold_tick: None,
            initial_substep: Some(e.initial.substep),
            peak_tick: Some(e.peak_tick),
            peak_substep: Some(e.peak.substep),
            fastest_tick: Some(e.fastest_tick),
            fastest_substep: Some(e.fastest.substep),
            contact_features: None,
        }
    }
    fn key(&self) -> (u64, IncidentKind, usize, Option<usize>) {
        (self.start_tick, self.kind, self.car, self.opponent)
    }
}

#[derive(Clone, Copy, Default)]
struct VehicleTracker {
    active: Option<IncidentEvent>,
    last_yes: Option<u64>,
    last_no: Option<u64>,
    gap: bool,
    streak: u8,
}
#[derive(Clone, Copy)]
struct ContactTracker {
    event: IncidentEvent,
    closed: Option<ContactEpisode>,
}

#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub(super) struct Publication {
    n: usize,
    pair_slots: Vec<Option<ContactTracker>>,
    vehicle: Vec<[VehicleTracker; 4]>,
    waiting: Vec<ContactTracker>,
    ready: Vec<IncidentEvent>,
    records: Vec<IncidentEvent>,
    views: Vec<IncidentView>,
    next_id: u64,
    length: f64,
}

impl Publication {
    pub(super) fn new(n: usize) -> Result<Self, super::ContactLogError> {
        let err = |_| super::ContactLogError::Capacity;
        let slots = n.checked_mul(n).ok_or(super::ContactLogError::Capacity)?;
        let mut pair_slots = Vec::new();
        pair_slots.try_reserve_exact(slots).map_err(err)?;
        pair_slots.resize(slots, None);
        let mut vehicle = Vec::new();
        vehicle.try_reserve_exact(n).map_err(err)?;
        vehicle.resize(n, [VehicleTracker::default(); 4]);
        Ok(Self {
            n,
            pair_slots,
            vehicle,
            waiting: Vec::new(),
            ready: Vec::new(),
            records: Vec::new(),
            views: Vec::new(),
            next_id: 1,
            length: f64::NAN,
        })
    }
    pub(super) fn set_track_length(&mut self, length: f64) {
        self.length = length;
    }
    pub(super) fn reserve(&mut self, pairs: usize) -> Result<(), super::ContactLogError> {
        let capacity = super::ContactLogError::Capacity;
        let vehicles = self.n.checked_mul(4).ok_or(capacity)?;
        let base = pairs.checked_add(vehicles).ok_or(capacity)?;
        // A prior closed incident may be finalized this tick as well as a
        // newly closed incident. Both can have views, even if blocked by an old open.
        let extra = base.checked_add(self.waiting.len()).ok_or(capacity)?;
        let updates = base
            .checked_mul(3)
            .and_then(|x| x.checked_add(extra))
            .ok_or(capacity)?;
        if self.next_id.checked_add(base as u64).is_none() {
            return Err(capacity);
        }
        self.waiting.try_reserve(pairs).map_err(|_| capacity)?;
        self.ready.try_reserve(extra).map_err(|_| capacity)?;
        self.records
            .try_reserve(self.ready.len().checked_add(extra).ok_or(capacity)?)
            .map_err(|_| capacity)?;
        self.views.try_reserve(updates).map_err(|_| capacity)?;
        Ok(())
    }

    fn new_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
    fn view(&mut self, tick: u64, phase: ViewPhase, event: IncidentEvent) {
        self.views.push(IncidentView {
            observed_tick: tick,
            phase,
            event,
        });
    }
    /// Only called once, after the contact input batch is accepted. Expiry is
    /// processed first, then all active pairs (including new starts) in pair order.
    pub(super) fn contacts(&mut self, tick: u64, sequence: impl Iterator<Item = ContactEpisode>) {
        for slot in self.pair_slots.iter_mut() {
            if slot.is_some_and(|x| tick - x.closed.expect("active episode").last_tick > 60) {
                let mut x = slot.take().expect("expired episode");
                let e = x.closed.expect("last episode");
                x.event.end_tick = Some(e.last_tick);
                x.event.latest_end_tick = Some(e.last_tick);
                self.views.push(IncidentView {
                    observed_tick: tick,
                    phase: ViewPhase::Closed,
                    event: x.event,
                });
                self.waiting.push(x);
            }
        }
        for e in sequence {
            let j = e.a * self.n + e.b;
            if self.pair_slots[j].is_none() {
                let id = self.new_id();
                let event = IncidentEvent::contact(id, &e);
                self.view(tick, ViewPhase::Open, event);
                self.pair_slots[j] = Some(ContactTracker {
                    event,
                    closed: Some(e),
                });
            }
            let tr = self.pair_slots[j].as_mut().unwrap();
            tr.closed = Some(e);
            tr.event.peak_force_n = Some(e.peak_force_n);
            tr.event.max_closing_mps = Some(e.max_closing_mps);
            tr.event.peak_tick = Some(e.peak_tick);
            tr.event.peak_substep = Some(e.peak.substep);
            tr.event.fastest_tick = Some(e.fastest_tick);
            tr.event.fastest_substep = Some(e.fastest.substep);
            if tr.event.threshold_tick.is_none()
                && (e.peak_force_n >= 30_000.0 || e.max_closing_mps >= 3.0)
            {
                tr.event.threshold_tick = Some(tick);
                self.views.push(IncidentView {
                    observed_tick: tick,
                    phase: ViewPhase::Threshold,
                    event: tr.event,
                });
            }
        }
    }
    /// The 60 Hz vehicle data is already validated; the event update has no
    /// further fallible inputs and uses only preflight-reserved storage.
    pub(super) fn vehicles(
        &mut self,
        tick: u64,
        batch: &[VehicleEvidence],
        history: &[VehicleEvidence],
    ) {
        for (k, kind) in [
            IncidentKind::Spin,
            IncidentKind::FourWheelsOff,
            IncidentKind::Stopped,
            IncidentKind::Retired,
        ]
        .into_iter()
        .enumerate()
        {
            for v in batch {
                let car = v.observation.car;
                let mut tr = self.vehicle[car][k];
                let raw = match kind {
                    IncidentKind::Spin => v.spin,
                    IncidentKind::FourWheelsOff => v.all_wheels_off,
                    IncidentKind::Stopped => v.stopped_candidate,
                    IncidentKind::Retired => v.retired,
                    _ => unreachable!(),
                };
                let state = if kind == IncidentKind::Stopped {
                    match raw {
                        Evidence::Yes => {
                            tr.streak = tr.streak.saturating_add(1);
                            if tr.streak >= 45 {
                                Evidence::Yes
                            } else {
                                continue_streak(&mut self.vehicle[car][k], tr);
                                continue;
                            }
                        }
                        Evidence::No => {
                            tr.streak = 0;
                            Evidence::No
                        }
                        Evidence::Unknown => {
                            tr.streak = 0;
                            Evidence::Unknown
                        }
                    }
                } else {
                    raw
                };
                match state {
                    Evidence::Yes => {
                        if tr.active.is_none()
                            && (kind != IncidentKind::Retired || tr.last_yes.is_none())
                        {
                            let certain = tr.last_no.is_some()
                                && !tr.gap
                                && if kind == IncidentKind::Stopped {
                                    tr.last_no.and_then(|x| x.checked_add(45)) == Some(tick)
                                } else {
                                    tr.last_no.and_then(|x| x.checked_add(1)) == Some(tick)
                                };
                            let earliest = tr.last_no.and_then(|x| {
                                x.checked_add(if kind == IncidentKind::Stopped { 45 } else { 1 })
                            });
                            let id = self.new_id();
                            let mut ev =
                                IncidentEvent::vehicle(id, kind, car, tick, earliest, !certain);
                            self.view(tick, ViewPhase::Open, ev);
                            if kind == IncidentKind::Retired {
                                ev.end_tick = Some(tick);
                                ev.latest_end_tick = Some(tick);
                                self.view(tick, ViewPhase::Complete, ev);
                                self.ready.push(ev);
                            } else {
                                tr.active = Some(ev);
                            }
                        }
                        tr.last_yes = Some(tick);
                        tr.last_no = None;
                    }
                    Evidence::No => {
                        if let Some(mut ev) = tr.active.take() {
                            // The exact duration is bounded if any intervening
                            // sample was unknown; retain the last confirmed Yes.
                            ev.end_tick = tr.last_yes;
                            ev.latest_end_tick = Some(tick.saturating_sub(1));
                            ev.uncertain |= tr.gap || ev.end_tick != ev.latest_end_tick;
                            self.view(tick, ViewPhase::Complete, ev);
                            self.ready.push(ev);
                        }
                        tr.last_no = Some(tick);
                        tr.last_yes = None;
                        tr.gap = false;
                    }
                    Evidence::Unknown => {
                        tr.gap = true;
                        if let Some(ev) = tr.active.as_mut() {
                            ev.uncertain = true;
                        }
                    }
                }
                self.vehicle[car][k] = tr;
            }
        }
        // Close the feature window at its fixed tick; do not use any future
        // evidence even if the contact itself lasted longer than ten seconds.
        let mut i = 0;
        while i < self.waiting.len() {
            if tick >= self.waiting[i].event.start_tick.saturating_add(600) {
                let x = self.waiting.swap_remove(i);
                let mut ev = x.event;
                ev.contact_features =
                    Some(features(history, &x.closed.expect("closed"), self.length));
                self.view(tick, ViewPhase::Complete, ev);
                self.ready.push(ev);
            } else {
                i += 1;
            }
        }
        // Complete events must be ordered by actual observed start, not by
        // closure/damage-window end. Views are never blocked by this queue.
        let first = self
            .pair_slots
            .iter()
            .flatten()
            .map(|v| v.event.key())
            .chain(
                self.vehicle
                    .iter()
                    .flatten()
                    .filter_map(|v| v.active.map(|e| e.key())),
            )
            .chain(self.waiting.iter().map(|v| v.event.key()))
            .min();
        self.ready.sort_unstable_by_key(IncidentEvent::key);
        let count = self
            .ready
            .iter()
            .take_while(|v| first.is_none_or(|a| v.key() < a))
            .count();
        self.records.extend(self.ready.drain(..count));
        let start = self.views.partition_point(|v| v.observed_tick < tick);
        self.views[start..].sort_unstable_by_key(|v| (v.event.key(), v.phase as u32));
    }
    pub(super) fn records(&self) -> &[IncidentEvent] {
        &self.records
    }
    pub(super) fn views(&self) -> &[IncidentView] {
        &self.views
    }
    pub(super) fn pending_vehicle_incident_count(&self) -> usize {
        self.vehicle
            .iter()
            .flatten()
            .filter(|x| x.active.is_some())
            .count()
    }
    pub(super) fn pending_ordered_incident_count(&self) -> usize {
        self.ready.len()
    }
    pub(super) fn pending_contact_count(&self) -> usize {
        self.pair_slots.iter().flatten().count() + self.waiting.len()
    }
}
fn continue_streak(target: &mut VehicleTracker, value: VehicleTracker) {
    *target = value;
}

#[cfg(feature = "snapshot-tools")]
#[path = "incident_public_checkpoint.rs"]
mod checkpoint_schema;
#[cfg(feature = "snapshot-tools")]
pub(crate) use checkpoint_schema::PublicationCheckpointCodec;
