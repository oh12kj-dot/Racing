use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::state_record!(Powertrain { 1 => engine_omega, 2 => gear, 3 => shift_timer, 4 => limiter_active, 5 => speed_limiter_active, 6 => engine_power_w, 7 => launch });

impl State for Launch {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Off => {
                out.u16(1);
            }
            Self::Slipping => {
                out.u16(2);
            }
            Self::Coupled => {
                out.u16(3);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Off),
            2 => Ok(Self::Slipping),
            3 => Ok(Self::Coupled),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}
