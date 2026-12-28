use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::state_record!(Trajectory { 1 => kind, 2 => stations, 3 => closed, 4 => lateral, 5 => curvature });

impl State for TrajectoryKind {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Reference => {
                out.u16(1);
            }
            Self::PitIn => {
                out.u16(2);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Reference),
            2 => Ok(Self::PitIn),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}
