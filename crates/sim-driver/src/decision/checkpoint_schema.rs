use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::state_record!(Decision { 1 => mode, 2 => ticks_in_mode, 3 => latch, 4 => eye_id, 5 => path_interruptible });

sim_snapshot::state_record!(DriverIntent { 1 => mode, 2 => target_gap, 3 => avoidance });

impl State for DriverMode {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::FreeAir => {
                out.u16(1);
            }
            Self::Following => {
                out.u16(2);
            }
            Self::Avoiding => {
                out.u16(3);
            }
            Self::Recovering => {
                out.u16(4);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::FreeAir),
            2 => Ok(Self::Following),
            3 => Ok(Self::Avoiding),
            4 => Ok(Self::Recovering),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

sim_snapshot::state_record!(AvoidLatch { 1 => id, 2 => lateral_target });

sim_snapshot::state_record!(AvoidanceRequest { 1 => lateral_target });
