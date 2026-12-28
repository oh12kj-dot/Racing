use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::state_record!(BackOff { 1 => stood, 2 => phase });

impl State for Phase {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Idle => {
                out.u16(1);
            }
            Self::Reversing(v0) => {
                out.u16(2);
                v0.write(out)?;
            }
            Self::Stopping(v0) => {
                out.u16(3);
                v0.write(out)?;
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Idle),
            2 => Ok(Self::Reversing(State::read(input)?)),
            3 => Ok(Self::Stopping(State::read(input)?)),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}
