use super::*;
impl sim_snapshot::State for Rule {
    const KIND: sim_snapshot::Kind = sim_snapshot::Kind::Variant;
    fn write(&self, out: &mut sim_snapshot::Encoder<'_>) -> Result<(), sim_snapshot::Error> {
        out.u8(match self {
            Self::WeakContact => 1,
            Self::Rejoin => 2,
            Self::LossOfControl => 3,
            Self::Rear => 4,
            Self::Lateral => 5,
            Self::BlueFlag => 6,
            Self::RacingIncident => 7,
        });
        Ok(())
    }
    fn read(input: &mut sim_snapshot::Decoder<'_>) -> Result<Self, sim_snapshot::Error> {
        match input.u8()? {
            1 => Ok(Self::WeakContact),
            2 => Ok(Self::Rejoin),
            3 => Ok(Self::LossOfControl),
            4 => Ok(Self::Rear),
            5 => Ok(Self::Lateral),
            6 => Ok(Self::BlueFlag),
            7 => Ok(Self::RacingIncident),
            v => Err(sim_snapshot::Error::InvalidVariant(u16::from(v))),
        }
    }
}
impl sim_snapshot::State for Outcome {
    const KIND: sim_snapshot::Kind = sim_snapshot::Kind::Variant;
    fn write(&self, out: &mut sim_snapshot::Encoder<'_>) -> Result<(), sim_snapshot::Error> {
        out.u8(match self {
            Self::NoPenalty => 1,
            Self::Warning => 2,
            Self::FiveSeconds => 3,
            Self::TenSeconds => 4,
            Self::Unknown => 5,
        });
        Ok(())
    }
    fn read(input: &mut sim_snapshot::Decoder<'_>) -> Result<Self, sim_snapshot::Error> {
        match input.u8()? {
            1 => Ok(Self::NoPenalty),
            2 => Ok(Self::Warning),
            3 => Ok(Self::FiveSeconds),
            4 => Ok(Self::TenSeconds),
            5 => Ok(Self::Unknown),
            v => Err(sim_snapshot::Error::InvalidVariant(u16::from(v))),
        }
    }
}
impl sim_snapshot::State for PenaltyKind {
    const KIND: sim_snapshot::Kind = sim_snapshot::Kind::Variant;
    fn write(&self, out: &mut sim_snapshot::Encoder<'_>) -> Result<(), sim_snapshot::Error> {
        out.u8(match self {
            Self::Warning => 1,
            Self::FiveSeconds => 2,
            Self::TenSeconds => 3,
            Self::WarningAccumulation => 4,
        });
        Ok(())
    }
    fn read(input: &mut sim_snapshot::Decoder<'_>) -> Result<Self, sim_snapshot::Error> {
        match input.u8()? {
            1 => Ok(Self::Warning),
            2 => Ok(Self::FiveSeconds),
            3 => Ok(Self::TenSeconds),
            4 => Ok(Self::WarningAccumulation),
            v => Err(sim_snapshot::Error::InvalidVariant(u16::from(v))),
        }
    }
}
sim_snapshot::state_record!(Thresholds { 1 => force_n, 2 => closing_mps });
sim_snapshot::state_record!(Decision { 1 => rule, 2 => responsible, 3 => outcome });
sim_snapshot::state_record!(Ruling { 1 => decision_tick, 2 => incident_id, 3 => cars, 4 => start_tick, 5 => investigation_tick, 6 => decision });
sim_snapshot::state_record!(PenaltyEvent { 1 => decision_tick, 2 => car, 3 => opponent, 4 => incident_id, 5 => kind, 6 => seconds, 7 => rule, 8 => reason });
impl sim_snapshot::State for WarningCount {
    const KIND: sim_snapshot::Kind = sim_snapshot::Kind::Unsigned;
    fn write(&self, out: &mut sim_snapshot::Encoder<'_>) -> Result<(), sim_snapshot::Error> {
        if self.0 >= 3 {
            return Err(sim_snapshot::Error::InvalidText);
        }
        out.u8(self.0);
        Ok(())
    }
    fn read(input: &mut sim_snapshot::Decoder<'_>) -> Result<Self, sim_snapshot::Error> {
        let v = input.u8()?;
        if v >= 3 {
            return Err(sim_snapshot::Error::InvalidText);
        }
        Ok(Self(v))
    }
}
sim_snapshot::owner_record!(pub(crate) StewardBookCheckpointCodec for StewardBook { 1 => threshold, 2 => warnings, 3 => seconds, 4 => rulings, 5 => penalties, 6 => cursor, 7 => investigations });

impl StewardBook {
    pub(crate) fn snapshot_validate(
        &self,
        n: usize,
        views: &[IncidentView],
    ) -> Result<(), &'static str> {
        if self.warnings.len() != n
            || self.seconds.len() != n
            || self.cursor != views.len()
            || !self.threshold.force_n.is_finite()
            || self.threshold.force_n <= 0.0
            || !self.threshold.closing_mps.is_finite()
            || self.threshold.closing_mps <= 0.0
        {
            return Err("steward book shape or threshold");
        }
        // Publication has already checked all phases and referenced cars.
        // Replay ONLY the retained complete views, not live/future evidence.
        let mut actual =
            StewardBook::new(n, self.threshold).map_err(|_| "steward validation capacity")?;
        actual
            .reserve(views.len())
            .map_err(|_| "steward validation capacity")?;
        actual.observe(views);
        if self.warnings != actual.warnings
            || self.seconds != actual.seconds
            || self.rulings != actual.rulings
            || self.penalties != actual.penalties
            || self.cursor != actual.cursor
            || self.investigations != actual.investigations
        {
            return Err("steward book rulings/penalties/cursor diverge from observed views");
        }
        Ok(())
    }
}

#[cfg(test)]
impl StewardBook {
    pub(crate) fn snapshot_corrupt_cursor_for_test(&mut self) {
        self.cursor += 1;
    }
}
