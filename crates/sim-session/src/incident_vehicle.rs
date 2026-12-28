//! Read-only, single-tick vehicle evidence for the shared incident log.
//!
//! This is not a second event log and is not wired to RaceSession yet. It
//! retains three-valued evidence without inventing event start/end times or
//! control-loss decisions across unknown intervals. Duration, transitions,
//! history, and publication remain to be implemented in the shared log.

/// Three-valued evidence. Unknown must not be treated as false.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Evidence {
    Yes,
    No,
    Unknown,
}

impl Evidence {
    fn from_option(value: Option<bool>) -> Self {
        match value {
            Some(true) => Self::Yes,
            Some(false) => Self::No,
            None => Self::Unknown,
        }
    }

    fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::No, _) | (_, Self::No) => Self::No,
            (Self::Yes, Self::Yes) => Self::Yes,
            _ => Self::Unknown,
        }
    }
}

/// Identity-aware blue-flag yielding; absence of data is distinct from idle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlueYieldObservation {
    Unknown,
    NotYielding,
    YieldingTo(usize),
}

/// One tick of observations. Missing inputs use None, not NaN.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct VehicleObservation {
    pub tick: u64,
    pub car: usize,
    pub s: Option<f64>,
    pub t: Option<f64>,
    pub lap: u32,
    pub speed_mps: Option<f64>,
    /// Signed body-forward speed, kept separately for the braking window.
    pub forward_speed_mps: Option<f64>,
    /// Track-relative heading in [-pi, pi].
    pub heading_error: Option<f64>,
    pub yaw_rate: Option<f64>,
    /// Each checked wheel contact is inside (true), outside (false), or unknown.
    pub wheel_inside: [Option<bool>; 4],
    pub center_on_track: Option<bool>,
    pub rejoin_active: Option<bool>,
    pub blue_yield: BlueYieldObservation,
    pub rank: Option<u32>,
    pub first_corner: Option<bool>,
    pub contact_this_tick: Option<bool>,
    pub retired: Option<bool>,
}

/// An immutable input plus only instantaneous evidence, never inferred history.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct VehicleEvidence {
    pub observation: VehicleObservation,
    pub spin: Evidence,
    pub all_wheels_off: Evidence,
    pub all_wheels_inside: Evidence,
    /// Condition for a stop, before the required 45 consecutive ticks.
    pub stopped_candidate: Evidence,
    /// Condition for control recovery, before the required 30 ticks.
    pub recovery_candidate: Evidence,
    pub rejoin: Evidence,
    pub first_corner: Evidence,
    pub contact: Evidence,
    pub retired: Evidence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VehicleEvidenceError {
    InvalidCar,
    NonFinite,
    InvalidSpeed,
    InvalidHeading,
    InvalidRank,
    InvalidYieldTarget,
}

impl VehicleEvidence {
    /// Pure conversion. It performs no allocation and has no mutable state.
    pub(crate) fn from_observation(
        value: VehicleObservation,
        car_count: usize,
    ) -> Result<Self, VehicleEvidenceError> {
        if value.car >= car_count {
            return Err(VehicleEvidenceError::InvalidCar);
        }
        if [
            value.s,
            value.t,
            value.speed_mps,
            value.forward_speed_mps,
            value.heading_error,
            value.yaw_rate,
        ]
        .into_iter()
        .flatten()
        .any(|v| !v.is_finite())
        {
            return Err(VehicleEvidenceError::NonFinite);
        }
        if value.speed_mps.is_some_and(|v| v < 0.0) {
            return Err(VehicleEvidenceError::InvalidSpeed);
        }
        if value
            .heading_error
            .is_some_and(|v| v.abs() > std::f64::consts::PI)
        {
            return Err(VehicleEvidenceError::InvalidHeading);
        }
        if value
            .rank
            .is_some_and(|rank| rank == 0 || rank as usize > car_count)
        {
            return Err(VehicleEvidenceError::InvalidRank);
        }
        if matches!(value.blue_yield, BlueYieldObservation::YieldingTo(target) if target >= car_count || target == value.car)
        {
            return Err(VehicleEvidenceError::InvalidYieldTarget);
        }
        let spin = Evidence::from_option(
            value
                .heading_error
                .map(|v| v.abs() >= std::f64::consts::FRAC_PI_2),
        );
        let all_wheels_off = value.wheel_inside.iter().fold(Evidence::Yes, |out, wheel| {
            out.and(Evidence::from_option(wheel.map(|inside| !inside)))
        });
        let all_wheels_inside = value.wheel_inside.iter().fold(Evidence::Yes, |out, wheel| {
            out.and(Evidence::from_option(*wheel))
        });
        let speed_below_stop = Evidence::from_option(value.speed_mps.map(|v| v < 2.5));
        let stopped_candidate = speed_below_stop.and(Evidence::from_option(value.center_on_track));
        let heading_recovered = Evidence::from_option(
            value
                .heading_error
                .map(|v| v.abs() <= std::f64::consts::PI / 6.0),
        );
        let yaw_recovered = Evidence::from_option(value.yaw_rate.map(|v| v.abs() <= 0.5));
        let recovery_candidate = all_wheels_inside.and(heading_recovered).and(yaw_recovered);
        Ok(Self {
            observation: value,
            spin,
            all_wheels_off,
            all_wheels_inside,
            stopped_candidate,
            recovery_candidate,
            rejoin: Evidence::from_option(value.rejoin_active),
            first_corner: Evidence::from_option(value.first_corner),
            contact: Evidence::from_option(value.contact_this_tick),
            retired: Evidence::from_option(value.retired),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observation() -> VehicleObservation {
        VehicleObservation {
            tick: 0,
            car: 0,
            s: Some(100.0),
            t: Some(0.0),
            lap: 1,
            speed_mps: Some(10.0),
            forward_speed_mps: Some(10.0),
            heading_error: Some(0.0),
            yaw_rate: Some(0.0),
            wheel_inside: [Some(true); 4],
            center_on_track: Some(true),
            rejoin_active: Some(false),
            blue_yield: BlueYieldObservation::NotYielding,
            rank: Some(1),
            first_corner: Some(false),
            contact_this_tick: Some(false),
            retired: Some(false),
        }
    }

    #[test]
    fn spin_boundary_and_unknown_are_distinct() {
        let mut s = observation();
        s.heading_error = Some(std::f64::consts::FRAC_PI_2 - 1e-9);
        assert_eq!(
            VehicleEvidence::from_observation(s, 1).unwrap().spin,
            Evidence::No
        );
        s.heading_error = Some(std::f64::consts::FRAC_PI_2);
        assert_eq!(
            VehicleEvidence::from_observation(s, 1).unwrap().spin,
            Evidence::Yes
        );
        s.heading_error = Some(-std::f64::consts::FRAC_PI_2 + 1e-9);
        assert_eq!(
            VehicleEvidence::from_observation(s, 1).unwrap().spin,
            Evidence::No
        );
        s.heading_error = Some(-std::f64::consts::FRAC_PI_2);
        assert_eq!(
            VehicleEvidence::from_observation(s, 1).unwrap().spin,
            Evidence::Yes
        );
        s.heading_error = Some(-std::f64::consts::FRAC_PI_2 - 1e-9);
        assert_eq!(
            VehicleEvidence::from_observation(s, 1).unwrap().spin,
            Evidence::Yes
        );
        s.heading_error = None;
        assert_eq!(
            VehicleEvidence::from_observation(s, 1).unwrap().spin,
            Evidence::Unknown
        );
    }

    #[test]
    fn wheels_and_recovery_use_three_valued_logic() {
        let mut s = observation();
        s.wheel_inside = [Some(false); 4];
        let e = VehicleEvidence::from_observation(s, 1).unwrap();
        assert_eq!(
            (e.all_wheels_off, e.recovery_candidate),
            (Evidence::Yes, Evidence::No)
        );
        s.wheel_inside = [Some(true), Some(false), Some(false), Some(false)];
        assert_eq!(
            VehicleEvidence::from_observation(s, 1)
                .unwrap()
                .all_wheels_off,
            Evidence::No
        );
        s.wheel_inside = [None; 4];
        assert_eq!(
            VehicleEvidence::from_observation(s, 1)
                .unwrap()
                .recovery_candidate,
            Evidence::Unknown
        );
        s.wheel_inside = [Some(true), None, None, None];
        assert_eq!(
            VehicleEvidence::from_observation(s, 1)
                .unwrap()
                .all_wheels_off,
            Evidence::No
        );
        assert_eq!(
            VehicleEvidence::from_observation(s, 1)
                .unwrap()
                .recovery_candidate,
            Evidence::Unknown
        );
        assert_eq!(
            VehicleEvidence::from_observation(s, 1)
                .unwrap()
                .all_wheels_inside,
            Evidence::Unknown
        );
        s.heading_error = Some(0.7); // Definitely not recovered despite unknown wheels.
        assert_eq!(
            VehicleEvidence::from_observation(s, 1)
                .unwrap()
                .recovery_candidate,
            Evidence::No
        );
    }

    #[test]
    fn stop_condition_does_not_invent_position_or_duration() {
        let mut s = observation();
        s.center_on_track = None;
        assert_eq!(
            VehicleEvidence::from_observation(s, 1)
                .unwrap()
                .stopped_candidate,
            Evidence::No
        );
        s.speed_mps = Some(2.5);
        assert_eq!(
            VehicleEvidence::from_observation(s, 1)
                .unwrap()
                .stopped_candidate,
            Evidence::No
        );
        s.speed_mps = Some(2.5 - 1e-9);
        assert_eq!(
            VehicleEvidence::from_observation(s, 1)
                .unwrap()
                .stopped_candidate,
            Evidence::Unknown
        );
        s.center_on_track = Some(true);
        assert_eq!(
            VehicleEvidence::from_observation(s, 1)
                .unwrap()
                .stopped_candidate,
            Evidence::Yes
        );
        s.speed_mps = None;
        s.center_on_track = Some(false);
        assert_eq!(
            VehicleEvidence::from_observation(s, 1)
                .unwrap()
                .stopped_candidate,
            Evidence::No
        );
    }

    #[test]
    fn incomplete_contact_and_retirement_are_preserved_as_unknown() {
        let mut s = observation();
        s.contact_this_tick = None;
        s.retired = None;
        let e = VehicleEvidence::from_observation(s, 1).unwrap();
        assert_eq!(
            (e.contact, e.retired),
            (Evidence::Unknown, Evidence::Unknown)
        );
        assert_eq!(e.observation.tick, s.tick);
        assert_eq!(e, VehicleEvidence::from_observation(s, 1).unwrap());
    }

    #[test]
    fn recovery_inclusive_boundaries_and_context_are_preserved() {
        let mut s = observation();
        s.heading_error = Some(std::f64::consts::PI / 6.0);
        s.yaw_rate = Some(-0.5);
        s.forward_speed_mps = Some(-2.0);
        s.rejoin_active = None;
        s.first_corner = None;
        s.rank = Some(2);
        s.blue_yield = BlueYieldObservation::YieldingTo(1);
        let e = VehicleEvidence::from_observation(s, 2).unwrap();
        assert_eq!(e.recovery_candidate, Evidence::Yes);
        assert_eq!(
            (e.rejoin, e.first_corner),
            (Evidence::Unknown, Evidence::Unknown)
        );
        assert_eq!(e.observation.forward_speed_mps, Some(-2.0));
        assert_eq!(
            e.observation.blue_yield,
            BlueYieldObservation::YieldingTo(1)
        );
        s.heading_error = Some(std::f64::consts::PI / 6.0 + 1e-9);
        assert_eq!(
            VehicleEvidence::from_observation(s, 2)
                .unwrap()
                .recovery_candidate,
            Evidence::No
        );
        s.heading_error = Some(0.0);
        s.yaw_rate = Some(0.5 + 1e-9);
        assert_eq!(
            VehicleEvidence::from_observation(s, 2)
                .unwrap()
                .recovery_candidate,
            Evidence::No
        );
        s.blue_yield = BlueYieldObservation::Unknown;
        assert_eq!(
            VehicleEvidence::from_observation(s, 2)
                .unwrap()
                .observation
                .blue_yield,
            BlueYieldObservation::Unknown
        );
    }

    #[test]
    fn invalid_values_do_not_produce_evidence() {
        let mut s = observation();
        s.car = 1;
        assert_eq!(
            VehicleEvidence::from_observation(s, 1),
            Err(VehicleEvidenceError::InvalidCar)
        );
        s.car = 0;
        s.s = Some(f64::NAN);
        assert_eq!(
            VehicleEvidence::from_observation(s, 1),
            Err(VehicleEvidenceError::NonFinite)
        );
        s.s = None;
        s.speed_mps = Some(-0.1);
        assert_eq!(
            VehicleEvidence::from_observation(s, 1),
            Err(VehicleEvidenceError::InvalidSpeed)
        );
        s.speed_mps = None;
        s.heading_error = Some(std::f64::consts::PI + 0.01);
        assert_eq!(
            VehicleEvidence::from_observation(s, 1),
            Err(VehicleEvidenceError::InvalidHeading)
        );
        s.heading_error = Some(0.0);
        s.rank = Some(0);
        assert_eq!(
            VehicleEvidence::from_observation(s, 1),
            Err(VehicleEvidenceError::InvalidRank)
        );
        s.rank = None;
        s.blue_yield = BlueYieldObservation::YieldingTo(0);
        assert_eq!(
            VehicleEvidence::from_observation(s, 1),
            Err(VehicleEvidenceError::InvalidYieldTarget)
        );
    }

    #[test]
    fn context_boundaries_reject_invalid_values_without_conflating_unknown() {
        let mut s = observation();
        s.rank = Some(2);
        s.blue_yield = BlueYieldObservation::YieldingTo(1);
        assert!(VehicleEvidence::from_observation(s, 2).is_ok());
        s.rank = Some(3);
        assert_eq!(
            VehicleEvidence::from_observation(s, 2),
            Err(VehicleEvidenceError::InvalidRank)
        );
        s.rank = None;
        s.blue_yield = BlueYieldObservation::YieldingTo(2);
        assert_eq!(
            VehicleEvidence::from_observation(s, 2),
            Err(VehicleEvidenceError::InvalidYieldTarget)
        );
        s.blue_yield = BlueYieldObservation::Unknown;
        s.forward_speed_mps = Some(f64::NAN);
        assert_eq!(
            VehicleEvidence::from_observation(s, 2),
            Err(VehicleEvidenceError::NonFinite)
        );
        s.forward_speed_mps = None;
        let evidence = VehicleEvidence::from_observation(s, 2).unwrap();
        assert_eq!(
            evidence.observation.blue_yield,
            BlueYieldObservation::Unknown
        );
        assert_eq!(evidence.observation.rank, None);
    }
}

#[cfg(feature = "snapshot-tools")]
#[path = "incident_vehicle_checkpoint.rs"]
mod checkpoint_schema;
