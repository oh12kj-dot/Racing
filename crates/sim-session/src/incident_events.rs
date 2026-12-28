//! Offline extraction of certain and ambiguous vehicle-event starts.
//! This module is not yet wired into the session or published event queue.

use super::incident_vehicle::{Evidence, VehicleEvidence};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EventKind {
    Spin,
    FourWheelsOff,
    Stopped,
    Retired,
}

/// A definite start has equal bounds. `Possible` preserves an unknown gap,
/// including the possibility that an event was already active before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Certainty {
    Certain,
    Possible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Start {
    pub car: usize,
    pub kind: EventKind,
    /// Earliest possible detection tick; None means history starts too late.
    pub earliest: Option<u64>,
    /// Tick by which the condition is definitely observed.
    pub latest: u64,
    pub certainty: Certainty,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExtractError {
    NonIncreasingTick,
}

struct Transition {
    last: Evidence,
    last_no: Option<u64>,
}
impl Transition {
    fn new() -> Self {
        Self {
            last: Evidence::Unknown,
            last_no: None,
        }
    }
    fn gap(&mut self) {
        if self.last == Evidence::Yes {
            self.last_no = None;
        }
        self.last = Evidence::Unknown;
    }
    fn step(
        &mut self,
        tick: u64,
        state: Evidence,
        car: usize,
        kind: EventKind,
        out: &mut Vec<Start>,
    ) {
        match state {
            Evidence::No => {
                self.last_no = Some(tick);
            }
            Evidence::Unknown => {
                self.gap();
                return;
            }
            Evidence::Yes => {
                match self.last {
                    Evidence::No => out.push(Start {
                        car,
                        kind,
                        earliest: Some(tick),
                        latest: tick,
                        certainty: Certainty::Certain,
                    }),
                    Evidence::Unknown => out.push(Start {
                        car,
                        kind,
                        earliest: self.last_no.and_then(|t| t.checked_add(1)),
                        latest: tick,
                        certainty: Certainty::Possible,
                    }),
                    Evidence::Yes => {}
                }
                self.last_no = None;
            }
        }
        self.last = state;
    }
}

/// Extract one car's starts from tick-ordered evidence. Missing ticks are
/// unknown, not false. Stop detection requires 45 known consecutive ticks.
/// Results are ordered by detection tick, then kind. This does not infer
/// control-loss cause or recovery and does not publish a final incident.
pub(crate) fn extract(samples: &[VehicleEvidence], car: usize) -> Result<Vec<Start>, ExtractError> {
    let mut out = Vec::new();
    let (mut spin, mut off, mut retired) =
        (Transition::new(), Transition::new(), Transition::new());
    let mut last_tick: Option<u64> = None;
    let mut consecutive = 0u8;
    let mut last_stop_no: Option<u64> = None;
    let mut stop_gap = true;
    for e in samples.iter().filter(|e| e.observation.car == car) {
        let tick = e.observation.tick;
        if let Some(last) = last_tick {
            if tick <= last {
                return Err(ExtractError::NonIncreasingTick);
            }
            if last.checked_add(1) != Some(tick) {
                spin.gap();
                off.gap();
                retired.gap();
                consecutive = 0;
                stop_gap = true;
            }
        }
        spin.step(tick, e.spin, car, EventKind::Spin, &mut out);
        off.step(
            tick,
            e.all_wheels_off,
            car,
            EventKind::FourWheelsOff,
            &mut out,
        );
        match e.stopped_candidate {
            Evidence::No => {
                consecutive = 0;
                last_stop_no = Some(tick);
                stop_gap = false;
            }
            Evidence::Unknown => {
                consecutive = 0;
                stop_gap = true;
            }
            Evidence::Yes => {
                if consecutive < 45 {
                    consecutive += 1;
                }
                if consecutive == 45 {
                    let earliest = if stop_gap {
                        last_stop_no.and_then(|t| t.checked_add(45))
                    } else {
                        Some(tick)
                    };
                    out.push(Start {
                        car,
                        kind: EventKind::Stopped,
                        earliest,
                        latest: tick,
                        certainty: if stop_gap {
                            Certainty::Possible
                        } else {
                            Certainty::Certain
                        },
                    });
                    consecutive = 46;
                }
            }
        }
        retired.step(tick, e.retired, car, EventKind::Retired, &mut out);
        last_tick = Some(tick);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::incident_vehicle::{BlueYieldObservation, VehicleObservation};
    use super::*;

    fn sample(tick: u64) -> VehicleEvidence {
        VehicleEvidence::from_observation(
            VehicleObservation {
                tick,
                car: 0,
                s: Some(0.0),
                t: Some(0.0),
                lap: 1,
                speed_mps: Some(10.0),
                forward_speed_mps: Some(10.0),
                heading_error: Some(0.0),
                yaw_rate: Some(0.0),
                wheel_inside: [Some(true); 4],
                center_on_track: Some(true),
                rejoin_active: Some(false),
                blue_yield: BlueYieldObservation::Unknown,
                rank: Some(1),
                first_corner: None,
                contact_this_tick: Some(false),
                retired: Some(false),
            },
            1,
        )
        .unwrap()
    }
    #[test]
    fn unknown_and_missing_time_never_manufacture_certain_start() {
        let a = sample(0);
        let mut b = sample(1);
        b.spin = Evidence::Unknown;
        let mut c = sample(2);
        c.spin = Evidence::Yes;
        let starts = extract(&[a, b, c], 0).unwrap();
        assert_eq!(
            starts,
            vec![Start {
                car: 0,
                kind: EventKind::Spin,
                earliest: Some(1),
                latest: 2,
                certainty: Certainty::Possible
            }]
        );
        let starts = extract(&[a, c], 0).unwrap();
        assert_eq!(starts[0].certainty, Certainty::Possible);
        let starts = extract(&[c], 0).unwrap();
        assert_eq!(
            (starts[0].earliest, starts[0].certainty),
            (None, Certainty::Possible)
        );
    }
    #[test]
    fn stop_requires_45_known_ticks_and_does_not_repeat() {
        let mut samples = vec![sample(0)];
        for tick in 1..=47 {
            let mut e = sample(tick);
            e.stopped_candidate = Evidence::Yes;
            samples.push(e);
        }
        let starts = extract(&samples, 0).unwrap();
        assert_eq!(
            starts,
            vec![Start {
                car: 0,
                kind: EventKind::Stopped,
                earliest: Some(45),
                latest: 45,
                certainty: Certainty::Certain
            }]
        );
        samples[1].stopped_candidate = Evidence::Unknown;
        let starts = extract(&samples, 0).unwrap();
        assert_eq!(
            starts,
            vec![Start {
                car: 0,
                kind: EventKind::Stopped,
                earliest: Some(45),
                latest: 46,
                certainty: Certainty::Possible
            }]
        );
    }
    #[test]
    fn simultaneous_starts_are_in_stable_kind_order_and_bad_ticks_rejected() {
        let a = sample(0);
        let mut b = sample(1);
        b.spin = Evidence::Yes;
        b.all_wheels_off = Evidence::Yes;
        b.retired = Evidence::Yes;
        let kinds = extract(&[a, b], 0)
            .unwrap()
            .iter()
            .map(|v| v.kind)
            .collect::<Vec<_>>();
        assert_eq!(
            kinds,
            vec![
                EventKind::Spin,
                EventKind::FourWheelsOff,
                EventKind::Retired
            ]
        );
        assert_eq!(extract(&[b, b], 0), Err(ExtractError::NonIncreasingTick));
    }
}
