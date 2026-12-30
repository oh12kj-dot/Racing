//! Evidence-only per-incident features (penalty contract §§2–3).
use super::{BlueYieldObservation, ContactEpisode, Evidence, VehicleEvidence};
use sim_math::signed_delta_periodic;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IncidentCarFeatures {
    pub car: usize,
    /// Last observed state strictly before the first contact tick.
    pub before_tick: Option<u64>,
    pub before_s: Option<f64>,
    pub before_t: Option<f64>,
    pub before_rank: Option<u32>,
    pub rejoin: Option<bool>,
    pub center_on_track: Option<bool>,
    pub blue_yield_to: Option<usize>,
    pub blue_yield_known: bool,
    pub first_corner: Option<bool>,
    pub lateral_towards_m: Option<f64>,
    pub max_braking_drop_mps: Option<f64>,
    pub hard_brake: Option<bool>,
    pub rear_contact_tick: Option<u64>,
    pub rear_contact_substep: Option<u8>,
    pub rear_unknown_closing_mps: Option<f64>,
    pub rear_closing_mps: Option<f64>,
    pub recent_self_loss: Option<bool>,
    pub spin_in_window: Option<bool>,
    pub wheels_off_in_window: Option<bool>,
    pub retired_in_window: Option<bool>,
    pub worst_rank: Option<u32>,
    pub worst_rank_tick: Option<u64>,
    pub rank_loss_two: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactFeatures {
    pub car: [IncidentCarFeatures; 2],
    pub start_tick: u64,
    pub damage_end_tick: u64,
    pub alongside_30: Option<bool>,
    pub initial_signed_delta_s: Option<f64>,
}

fn tri(e: Evidence) -> Option<bool> {
    match e {
        Evidence::Yes => Some(true),
        Evidence::No => Some(false),
        Evidence::Unknown => None,
    }
}

fn at(rows: &[VehicleEvidence], tick: u64, car: usize) -> Option<&VehicleEvidence> {
    rows.binary_search_by_key(&(tick, car), |e| (e.observation.tick, e.observation.car))
        .ok()
        .map(|i| &rows[i])
}

fn negative_window(rows: &[VehicleEvidence], car: usize, end: u64, count: u64) -> Option<bool> {
    let begin = end.checked_sub(count)?;
    let mut unknown = false;
    for tick in begin..end {
        match at(rows, tick, car).and_then(|e| tri(e.contact)) {
            Some(true) => return Some(false),
            Some(false) => {}
            None => unknown = true,
        }
    }
    (!unknown).then_some(true)
}

/// Was there a known, self-induced loss onset in the preceding 120 ticks
/// whose 30-tick recovery had not been satisfied at the contact? No future row
/// is ever consulted. Unknown onset/history is not manufactured into a fault.
fn recent_self_loss(rows: &[VehicleEvidence], car: usize, t0: u64) -> Option<bool> {
    let start = t0.saturating_sub(120);
    let mut possible = t0 < 120;
    let mut unresolved = false;
    let mut recovery = 0u8;
    for tick in start..=t0 {
        let row = at(rows, tick, car);
        if tick < t0 {
            let prev = tick.checked_sub(1).and_then(|p| at(rows, p, car));
            let classify = |x: Option<&VehicleEvidence>, spin: bool| {
                x.and_then(|r| tri(if spin { r.spin } else { r.all_wheels_off }))
            };
            let onset = [true, false].into_iter().any(|spin| {
                classify(prev, spin) == Some(false) && classify(row, spin) == Some(true)
            });
            let uncertain = [true, false].into_iter().any(|spin| {
                let p = classify(prev, spin);
                let n = classify(row, spin);
                p != Some(true) && n != Some(false) && (p.is_none() || n.is_none())
            });
            if onset {
                match negative_window(rows, car, tick, 120) {
                    Some(true) => {
                        unresolved = true;
                        recovery = 0;
                    }
                    Some(false) => {}
                    None => {
                        possible = true;
                        recovery = 0;
                    }
                }
            } else if uncertain {
                possible = true;
                recovery = 0;
            }
        }
        if unresolved || possible {
            if row.and_then(|r| tri(r.recovery_candidate)) == Some(true) {
                recovery = recovery.saturating_add(1);
                if recovery >= 30 {
                    unresolved = false;
                    possible = false;
                }
            } else {
                recovery = 0;
            }
        }
    }
    if unresolved {
        Some(true)
    } else if possible {
        None
    } else {
        Some(false)
    }
}

fn outcome_window(
    rows: &[VehicleEvidence],
    car: usize,
    t0: u64,
    end: u64,
    get: impl Fn(&VehicleEvidence) -> Evidence,
) -> Option<bool> {
    // Outcome must start inside the window, rather than counting an opponent
    // already in that condition before contact. Unknown prior/interval cannot
    // manufacture an onset.
    let mut prev = t0
        .checked_sub(1)
        .and_then(|t| at(rows, t, car))
        .and_then(|r| tri(get(r)));
    let mut unknown = false;
    for tick in t0..=end {
        let now = at(rows, tick, car).and_then(|r| tri(get(r)));
        if now == Some(true) && prev == Some(false) {
            return Some(true);
        }
        if now.is_none() || (now == Some(true) && prev.is_none()) {
            unknown = true;
        }
        prev = now;
    }
    (!unknown).then_some(false)
}

/// Largest ordered loss of forward speed while on the track in the 60 ticks
/// preceding contact. Missing possible qualifying samples prevent exoneration;
/// a known >=6 m/s witness still suffices.
fn braking(rows: &[VehicleEvidence], car: usize, t0: u64) -> (Option<f64>, Option<bool>) {
    let Some(begin) = t0.checked_sub(60) else {
        return (None, None);
    };
    let mut high: Option<f64> = None;
    let mut worst = 0.0f64;
    let mut unknown = false;
    for tick in begin..t0 {
        let r = at(rows, tick, car).map(|e| &e.observation);
        match (
            r.and_then(|v| v.center_on_track),
            r.and_then(|v| v.forward_speed_mps),
        ) {
            (Some(true), Some(speed)) => {
                if let Some(top) = high {
                    worst = worst.max(top - speed);
                }
                high = Some(high.map_or(speed, |x| x.max(speed)));
            }
            (Some(false), _) => {
                high = None;
            }
            _ => {
                unknown = true;
                high = None;
            }
        }
    }
    (
        if unknown { None } else { Some(worst) },
        if worst >= 6.0 {
            Some(true)
        } else if unknown {
            None
        } else {
            Some(false)
        },
    )
}

fn towards(rows: &[VehicleEvidence], car: usize, opponent: usize, t0: u64) -> Option<f64> {
    let begin = t0.checked_sub(60)?;
    let end = t0.checked_sub(1)?;
    let side = |tick| {
        let a = at(rows, tick, car)?.observation.t?;
        let b = at(rows, tick, opponent)?.observation.t?;
        let d = b - a;
        (d != 0.0).then_some((a, d.signum()))
    };
    let (initial, sign) = side(begin)?;
    let mut final_t = initial;
    for tick in begin..=end {
        let (t, s) = side(tick)?;
        if s != sign {
            return None;
        }
        final_t = t;
    }
    Some((final_t - initial) * sign)
}

fn alongside(
    rows: &[VehicleEvidence],
    a: usize,
    b: usize,
    t0: u64,
    length: f64,
    half: f64,
) -> Option<bool> {
    let begin = t0.checked_sub(30)?;
    if !length.is_finite() || length <= 0.0 {
        return None;
    }
    let mut unknown = false;
    for t in begin..t0 {
        match (
            at(rows, t, a).and_then(|r| r.observation.s),
            at(rows, t, b).and_then(|r| r.observation.s),
        ) {
            (Some(sa), Some(sb)) if signed_delta_periodic(sa, sb, length).abs() > half => {
                return Some(false)
            }
            (Some(_), Some(_)) => {}
            _ => unknown = true,
        }
    }
    (!unknown).then_some(true)
}

pub(super) fn features(
    rows: &[VehicleEvidence],
    e: &ContactEpisode,
    length: f64,
) -> ContactFeatures {
    let t0 = e.start_tick;
    let end = t0.saturating_add(600);
    let cars = [e.a, e.b];
    let car = std::array::from_fn(|i| {
        let car = cars[i];
        let opponent = cars[1 - i];
        let before = t0
            .checked_sub(1)
            .and_then(|t| at(rows, t, car))
            .map(|r| &r.observation);
        let initial = at(rows, t0, car).map(|r| &r.observation);
        let before_rank = before.and_then(|r| r.rank);
        let mut worst_rank = None;
        let mut worst_rank_tick = None;
        let mut missing = false;
        for tick in t0..=end {
            match at(rows, tick, car).and_then(|r| r.observation.rank) {
                Some(rank) if worst_rank.is_none_or(|x| rank > x) => {
                    worst_rank = Some(rank);
                    worst_rank_tick = Some(tick);
                }
                Some(_) => {}
                None => missing = true,
            }
        }
        let rank_loss_two = match (before_rank, worst_rank) {
            (Some(rank), Some(worst)) if worst >= rank.saturating_add(2) => Some(true),
            (Some(_), Some(_)) if !missing => Some(false),
            _ => None,
        };
        let (max_braking_drop_mps, hard_brake) = braking(rows, car, t0);
        let (blue_yield_to, blue_yield_known) = match initial.map(|r| r.blue_yield) {
            Some(BlueYieldObservation::YieldingTo(id)) => (Some(id), true),
            Some(BlueYieldObservation::NotYielding) => (None, true),
            _ => (None, false),
        };
        let rear = if i == 0 { e.rear_by_a } else { e.rear_by_b };
        IncidentCarFeatures {
            car,
            before_tick: before.map(|r| r.tick),
            before_s: before.and_then(|r| r.s),
            before_t: before.and_then(|r| r.t),
            before_rank,
            rejoin: initial.and_then(|r| r.rejoin_active),
            center_on_track: initial.and_then(|r| r.center_on_track),
            first_corner: initial.and_then(|r| r.first_corner),
            blue_yield_to,
            blue_yield_known,
            lateral_towards_m: towards(rows, car, opponent, t0),
            max_braking_drop_mps,
            hard_brake,
            rear_contact_tick: rear.map(|r| r.tick),
            rear_contact_substep: rear.map(|r| r.sample.substep),
            rear_unknown_closing_mps: if i == 0 {
                e.rear_unknown_a
            } else {
                e.rear_unknown_b
            },
            rear_closing_mps: rear.map(|r| r.sample.closing_mps),
            recent_self_loss: recent_self_loss(rows, car, t0),
            spin_in_window: outcome_window(rows, car, t0, end, |r| r.spin),
            wheels_off_in_window: outcome_window(rows, car, t0, end, |r| r.all_wheels_off),
            retired_in_window: outcome_window(rows, car, t0, end, |r| r.retired),
            worst_rank,
            worst_rank_tick,
            rank_loss_two,
        }
    });
    ContactFeatures {
        car,
        start_tick: t0,
        damage_end_tick: end,
        alongside_30: alongside(
            rows,
            e.a,
            e.b,
            t0,
            length,
            (e.initial.length_a + e.initial.length_b) / 4.0,
        ),
        initial_signed_delta_s: e.initial.signed_delta_s,
    }
}

/// Keep protection for the circuit's first-corner region
/// latched after the FIRST forward start crossing until the first forward
/// exit crossing; reverse movement cannot clear or re-arm it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FirstCorner {
    previous_s: Option<f64>,
    started: bool,
    done: bool,
    gap: bool,
}
impl FirstCorner {
    pub(crate) fn update(
        &mut self,
        s: Option<f64>,
        length: f64,
        start_s: f64,
        exit_s: f64,
    ) -> Option<bool> {
        if self.done {
            return Some(false);
        }
        let Some(s) = s.filter(|v| v.is_finite()) else {
            self.previous_s = None;
            self.gap = true;
            return None;
        };
        if let Some(previous) = self.previous_s {
            let step = signed_delta_periodic(previous, s, length);
            // Use the same circular signed distance as Track. A valid forward
            // exit can follow the start crossing in one step (e.g. fixture).
            let crossing = |line| {
                let d = signed_delta_periodic(previous, line, length);
                (step > 0.0 && d > 0.0 && d <= step).then_some(d)
            };
            let start = crossing(start_s);
            if let Some(exit) = crossing(exit_s) {
                self.done = self.started || start.is_some_and(|start| start < exit);
            }
            self.started |= start.is_some();
        } else if s == start_s {
            self.started = true;
        }
        self.previous_s = Some(s);
        if self.done {
            Some(false)
        } else if self.gap {
            None
        } else {
            Some(true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::VehicleObservation;
    use super::*;
    fn row(tick: u64, car: usize) -> VehicleEvidence {
        VehicleEvidence::from_observation(
            VehicleObservation {
                tick,
                car,
                s: Some(100.0 + car as f64),
                t: Some(car as f64 * 2.0),
                lap: 1,
                speed_mps: Some(10.0),
                forward_speed_mps: Some(10.0),
                heading_error: Some(0.0),
                yaw_rate: Some(0.0),
                wheel_inside: [Some(true); 4],
                center_on_track: Some(true),
                rejoin_active: Some(false),
                blue_yield: BlueYieldObservation::NotYielding,
                rank: Some((car + 1) as u32),
                first_corner: Some(false),
                contact_this_tick: Some(false),
                retired: Some(false),
            },
            2,
        )
        .unwrap()
    }
    #[test]
    fn first_corner_forward_only_and_latched() {
        let mut c = FirstCorner::default();
        for s in [3900.0, 3890.0, 3999.0, 0.0, 275.0] {
            let got = c.update(Some(s), 4000.0, 0.0, 273.0);
            assert_eq!(got, Some(s != 275.0));
        }
        assert_eq!(c.update(Some(260.0), 4000.0, 0.0, 273.0), Some(false));
        let mut c = FirstCorner::default();
        assert_eq!(c.update(Some(0.0), 4000.0, 0.0, 273.0), Some(true));
        assert_eq!(c.update(Some(273.0), 4000.0, 0.0, 273.0), Some(false));
        let mut c = FirstCorner::default();
        assert_eq!(c.update(Some(274.0), 4000.0, 0.0, 273.0), Some(true));
        assert_eq!(c.update(Some(272.0), 4000.0, 0.0, 273.0), Some(true));
        assert_eq!(c.update(Some(274.0), 4000.0, 0.0, 273.0), Some(true)); // no start yet
    }
    #[test]
    fn first_corner_uses_authored_lines_in_crossing_order() {
        let mut corner = FirstCorner::default();
        for s in [60.0, 150.0, 5_190.0] {
            assert_eq!(corner.update(Some(s), 5_200.0, 130.0, 90.0), Some(true));
        }
        assert_eq!(corner.update(Some(95.0), 5_200.0, 130.0, 90.0), Some(false));

        let mut corner = FirstCorner::default();
        assert_eq!(
            corner.update(Some(5_180.0), 5_200.0, 5_190.0, 40.0),
            Some(true)
        );
        assert_eq!(
            corner.update(Some(42.0), 5_200.0, 5_190.0, 40.0),
            Some(false)
        );
    }

    #[test]
    fn loss_requires_120_contact_free_and_30_recovery() {
        let mut rows = (0..=360).map(|t| row(t, 0)).collect::<Vec<_>>();
        for r in &mut rows[250..=360] {
            r.spin = Evidence::Yes;
            r.recovery_candidate = Evidence::No;
        }
        assert_eq!(recent_self_loss(&rows, 0, 280), Some(true));
        rows[200].contact = Evidence::Yes;
        assert_eq!(recent_self_loss(&rows, 0, 280), Some(false));
        rows[200].contact = Evidence::Unknown;
        assert_eq!(recent_self_loss(&rows, 0, 280), None);
        rows[200].contact = Evidence::No;
        for r in &mut rows[260..=289] {
            r.spin = Evidence::No;
            r.recovery_candidate = Evidence::Yes;
        }
        assert_eq!(recent_self_loss(&rows, 0, 288), Some(true));
        assert_eq!(recent_self_loss(&rows, 0, 289), Some(false));
    }
    #[test]
    fn harm_requires_a_new_onset_and_braking_order() {
        let mut rows = (0..=120).map(|t| row(t, 0)).collect::<Vec<_>>();
        for r in &mut rows[..=80] {
            r.spin = Evidence::Yes;
        }
        assert_eq!(outcome_window(&rows, 0, 70, 100, |r| r.spin), Some(false));
        rows[90].spin = Evidence::Yes;
        assert_eq!(outcome_window(&rows, 0, 70, 100, |r| r.spin), Some(true));
        rows[12].observation.forward_speed_mps = Some(20.0);
        rows[15].observation.forward_speed_mps = Some(13.0);
        assert_eq!(braking(&rows, 0, 70), (Some(10.0), Some(true)));
        rows[30].observation.forward_speed_mps = None;
        assert_eq!(braking(&rows, 0, 70), (None, Some(true)));
    }
}

#[cfg(feature = "snapshot-tools")]
#[path = "incident_history_checkpoint.rs"]
mod checkpoint_schema;
