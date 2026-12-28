use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::state_record!(PitRules { 1 => window_open_s, 2 => window_close_s, 3 => min_stationary_s, 4 => call_s, 5 => ticks_per_s });

impl State for PitCallPolicy {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Legacy => {
                out.u16(1);
            }
            Self::Disabled => {
                out.u16(2);
            }
            Self::Laps { first, last } => {
                out.u16(3);
                first.write(out)?;
                last.write(out)?;
            }
            Self::Optional { first, last } => {
                out.u16(4);
                first.write(out)?;
                last.write(out)?;
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Legacy),
            2 => Ok(Self::Disabled),
            3 => Ok(Self::Laps {
                first: State::read(input)?,
                last: State::read(input)?,
            }),
            4 => Ok(Self::Optional {
                first: State::read(input)?,
                last: State::read(input)?,
            }),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

sim_snapshot::owner_record!(pub PitControlCheckpointCodec for PitControl { 1 => def, 2 => rules, 3 => plan, 4 => policy, 5 => min_stationary_s, 6 => anticipate_fast_lane, 7 => swept_release_forecast, 8 => accelerating_pit_traffic, 9 => motion_sample, 10 => prior_motion, 11 => advanced_laps, 12 => length, 13 => cars, 14 => violations, 15 => paused, 16 => last_tick });

sim_snapshot::state_record!(PitPlan { 1 => stop_lap, 2 => tyre_time_s, 3 => box_index });

sim_snapshot::state_record!(PitCarInput { 1 => laps, 2 => s, 3 => t, 4 => speed, 5 => services_done, 6 => retired });

sim_snapshot::state_record!(Car { 1 => state, 2 => called_tick, 3 => stationary_from, 4 => stationary_ticks, 5 => released_tick, 6 => services_at_call, 7 => stopped_outside_ticks, 8 => stops, 9 => max_zone_speed, 10 => zone_entered, 11 => entry_lap, 12 => outcome, 13 => forced, 14 => progress_s, 15 => progress_tick, 16 => wants_retire, 17 => paused_at_call, 18 => paused_at_zone, 19 => paused_at_progress, 20 => unsafe_reported, 21 => first_entry_lap });

impl State for PitViolation {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Speeding => {
                out.u16(1);
            }
            Self::MissedWindow => {
                out.u16(2);
            }
            Self::UnsafeRelease => {
                out.u16(3);
            }
            Self::StoppedOutsideBox => {
                out.u16(4);
            }
            Self::StopUnserved => {
                out.u16(5);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Speeding),
            2 => Ok(Self::MissedWindow),
            3 => Ok(Self::UnsafeRelease),
            4 => Ok(Self::StoppedOutsideBox),
            5 => Ok(Self::StopUnserved),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

impl State for PitState {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Out => {
                out.u16(1);
            }
            Self::Called => {
                out.u16(2);
            }
            Self::Released => {
                out.u16(3);
            }
            Self::Done => {
                out.u16(4);
            }
            Self::Dnf => {
                out.u16(5);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Out),
            2 => Ok(Self::Called),
            3 => Ok(Self::Released),
            4 => Ok(Self::Done),
            5 => Ok(Self::Dnf),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

impl State for StopOutcome {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Served => {
                out.u16(1);
            }
            Self::ServedOffMark => {
                out.u16(2);
            }
            Self::Unserved => {
                out.u16(3);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Served),
            2 => Ok(Self::ServedOffMark),
            3 => Ok(Self::Unserved),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

impl PitControl {
    /// Validate plan/box indices and live state-machine metadata.
    #[doc(hidden)]
    pub fn snapshot_validate_structure(&self, n: usize, tick: u64) -> Result<(), &'static str> {
        if [
            self.plan.stop_lap.len(),
            self.plan.tyre_time_s.len(),
            self.plan.box_index.len(),
            self.policy.len(),
            self.min_stationary_s.len(),
            self.accelerating_pit_traffic.len(),
            self.cars.len(),
        ]
        .iter()
        .any(|&len| len != n)
            || [&self.motion_sample, &self.prior_motion]
                .iter()
                .any(|v| v.as_ref().is_some_and(|(t, a)| *t > tick || a.len() != n))
        {
            return Err("PitControl per-car arrays");
        }
        if self.plan.box_index.iter().any(|&i| i >= self.def.box_count)
            || self.violations.iter().any(|(t, i, _)| *i >= n || *t > tick)
        {
            return Err("PitControl box/car reference");
        }
        if self.last_tick.is_some_and(|t| t > tick)
            || self.cars.iter().any(|c| {
                (c.state == PitState::Called && c.called_tick.is_none())
                    || (c.state == PitState::Released
                        && (c.called_tick.is_none() || c.released_tick.is_none()))
                    || [
                        c.called_tick,
                        c.stationary_from,
                        c.released_tick,
                        c.zone_entered,
                    ]
                    .into_iter()
                    .flatten()
                    .any(|t| t > tick)
                    || c.progress_tick > tick
                    || matches!((c.called_tick, c.released_tick), (Some(a), Some(b)) if b < a)
            })
        {
            return Err("PitControl state/time combination");
        }
        Ok(())
    }
}
