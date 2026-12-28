use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

impl State for BarrierSide {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Left => {
                out.u16(1);
            }
            Self::Right => {
                out.u16(2);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Left),
            2 => Ok(Self::Right),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}
