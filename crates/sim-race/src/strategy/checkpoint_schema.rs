use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::owner_record!(pub StrategyAiCheckpointCodec for StrategyAi { 1 => cfg, 2 => rules, 3 => call_fraction, 4 => cars, 5 => decisions });

impl State for PaceMode {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Push => {
                out.u16(1);
            }
            Self::Normal => {
                out.u16(2);
            }
            Self::Save => {
                out.u16(3);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Push),
            2 => Ok(Self::Normal),
            3 => Ok(Self::Save),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

sim_snapshot::state_record!(StrategyConfig { 1 => race_s, 2 => lap_prior_s, 3 => pit_loss_s, 4 => warm, 5 => undercut_laps, 6 => exit_margin_s, 7 => min_fade_s, 8 => aggression, 9 => forward_laps, 10 => attack_laps, 11 => attack_rest_laps, 12 => traffic_gap_s, 13 => max_delays, 14 => plan_weights, 15 => push_close_s, 16 => push_end_s, 17 => save_gap_s, 18 => save_min_stint, 19 => end_laps, 20 => push_min_tyre_c });

sim_snapshot::state_record!(Car { 1 => active, 2 => planned_lap, 3 => aggression, 4 => forward, 5 => attack_run, 6 => attack_rest, 7 => crossings, 8 => pit_seen_tick, 9 => pit_seen_lap, 10 => boxed, 11 => delays });

sim_snapshot::state_record!(BoxDecision { 1 => tick, 2 => car, 3 => lap, 4 => reason, 5 => gap_s, 6 => delays });

impl State for BoxReason {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Plan => {
                out.u16(1);
            }
            Self::Undercut(v0) => {
                out.u16(2);
                v0.write(out)?;
            }
            Self::Cover(v0) => {
                out.u16(3);
                v0.write(out)?;
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Plan),
            2 => Ok(Self::Undercut(State::read(input)?)),
            3 => Ok(Self::Cover(State::read(input)?)),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

impl StrategyAi {
    /// Validate car-indexed strategy and recorded opponents.
    #[doc(hidden)]
    pub fn snapshot_validate_structure(&self, n: usize, tick: u64) -> Result<(), &'static str> {
        if self.cars.len() != n
            || self.decisions.iter().any(|d| {
                d.car >= n
                    || d.tick > tick
                    || match d.reason {
                        BoxReason::Plan => false,
                        BoxReason::Undercut(i) | BoxReason::Cover(i) => i >= n,
                    }
            })
        {
            return Err("Strategy car/decision reference");
        }
        Ok(())
    }
}
