use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::state_record!(LineCounter { 1 => count, 2 => high_water });

impl State for LapCrossing {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::None => {
                out.u16(1);
            }
            Self::Forward => {
                out.u16(2);
            }
            Self::Backward => {
                out.u16(3);
            }
            Self::Suspect => {
                out.u16(4);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::None),
            2 => Ok(Self::Forward),
            3 => Ok(Self::Backward),
            4 => Ok(Self::Suspect),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}
