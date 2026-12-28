use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

impl State for SurfaceCondition {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Dry => {
                out.u16(1);
            }
            Self::LightRainWithWets => {
                out.u16(2);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Dry),
            2 => Ok(Self::LightRainWithWets),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

impl State for SurfaceKind {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Asphalt => {
                out.u16(1);
            }
            Self::Kerb => {
                out.u16(2);
            }
            Self::Grass => {
                out.u16(3);
            }
            Self::Gravel => {
                out.u16(4);
            }
            Self::PitLane => {
                out.u16(5);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Asphalt),
            2 => Ok(Self::Kerb),
            3 => Ok(Self::Grass),
            4 => Ok(Self::Gravel),
            5 => Ok(Self::PitLane),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}
