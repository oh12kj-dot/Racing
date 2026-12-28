use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::state_record!(BlueFlagAuthority { 1 => length, 2 => sf, 3 => config, 4 => last_tick, 5 => observations, 6 => active, 7 => flags, 8 => completed, 9 => episode, 10 => class_pace, 11 => between_classes });

impl State for BlueFlagError {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Configuration => {
                out.u16(1);
            }
            Self::Count => {
                out.u16(2);
            }
            Self::Tick => {
                out.u16(3);
            }
            Self::Coordinate(v0) => {
                out.u16(4);
                v0.write(out)?;
            }
            Self::LapRollback(v0) => {
                out.u16(5);
                v0.write(out)?;
            }
            Self::LapIncrement(v0) => {
                out.u16(6);
                v0.write(out)?;
            }
            Self::TimingProvenance(v0) => {
                out.u16(7);
                v0.write(out)?;
            }
            Self::Progress(v0) => {
                out.u16(8);
                v0.write(out)?;
            }
            Self::Arithmetic => {
                out.u16(9);
            }
            Self::EpisodeOverflow => {
                out.u16(10);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Configuration),
            2 => Ok(Self::Count),
            3 => Ok(Self::Tick),
            4 => Ok(Self::Coordinate(State::read(input)?)),
            5 => Ok(Self::LapRollback(State::read(input)?)),
            6 => Ok(Self::LapIncrement(State::read(input)?)),
            7 => Ok(Self::TimingProvenance(State::read(input)?)),
            8 => Ok(Self::Progress(State::read(input)?)),
            9 => Ok(Self::Arithmetic),
            10 => Ok(Self::EpisodeOverflow),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

sim_snapshot::state_record!(BlueFlagConfig { 1 => approach_m, 2 => retention_m, 3 => release_clearance_m, 4 => max_progress_m });

sim_snapshot::state_record!(Observation { 1 => car, 2 => travel, 3 => highwater });

sim_snapshot::state_record!(Active { 1 => flag, 2 => k, 3 => q });

sim_snapshot::state_record!(BlueFlag { 1 => passer, 2 => episode, 3 => issue_tick });

sim_snapshot::state_record!(BlueFlagCar { 1 => confirmed_laps, 2 => timing_started, 3 => s, 4 => eligible });

impl BlueFlagAuthority {
    /// Validate authoritative parallel arrays and active flag references.
    #[doc(hidden)]
    pub fn snapshot_validate_structure(&self, n: usize, tick: u64) -> Result<(), &'static str> {
        if [
            self.observations.len(),
            self.active.len(),
            self.flags.len(),
            self.class_pace.len(),
        ]
        .iter()
        .any(|&len| len != n)
            || self.completed.len() != n * n
        {
            return Err("BlueFlagAuthority per-car arrays");
        }
        if self.last_tick.is_some_and(|t| t > tick)
            || self
                .active
                .iter()
                .zip(&self.flags)
                .enumerate()
                .any(|(i, (a, f))| {
                    a.map(|a| a.flag) != *f
                        || f.is_some_and(|flag| {
                            flag.passer >= n
                                || flag.passer == i
                                || flag.issue_tick > tick
                                || flag.episode > self.episode
                        })
                })
        {
            return Err("BlueFlagAuthority active reference");
        }
        Ok(())
    }
}
