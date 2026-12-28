use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::state_record!(BlueFlagSignal { 1 => passer, 2 => episode, 3 => issue_tick, 4 => valid_tick });

sim_snapshot::state_record!(BlueFlagTransport { 1 => delay, 2 => queue, 3 => current, 4 => highest, 5 => last_tick, 6 => status });

sim_snapshot::state_record!(BlueFlagStatus { 1 => current, 2 => perceived, 3 => reason, 4 => yielding });

impl State for BlueFlagReason {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::None => {
                out.u16(1);
            }
            Self::PendingPerception => {
                out.u16(2);
            }
            Self::AwaitingBehavior => {
                out.u16(3);
            }
            Self::Expired => {
                out.u16(4);
            }
            Self::Invalidated => {
                out.u16(5);
            }
            Self::InvalidSignal => {
                out.u16(6);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::None),
            2 => Ok(Self::PendingPerception),
            3 => Ok(Self::AwaitingBehavior),
            4 => Ok(Self::Expired),
            5 => Ok(Self::Invalidated),
            6 => Ok(Self::InvalidSignal),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}
