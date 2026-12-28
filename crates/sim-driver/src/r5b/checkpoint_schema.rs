use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::state_record!(R5b { 1 => s0, 2 => h, 3 => side, 4 => p, 5 => outcome, 6 => j1, 7 => j2 });

impl State for R5bOutcome {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Pass => {
                out.u16(1);
            }
            Self::HandoffPass => {
                out.u16(2);
            }
            Self::PolygonReject => {
                out.u16(3);
            }
            Self::JumpReject => {
                out.u16(4);
            }
            Self::SpanInvalid => {
                out.u16(5);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Pass),
            2 => Ok(Self::HandoffPass),
            3 => Ok(Self::PolygonReject),
            4 => Ok(Self::JumpReject),
            5 => Ok(Self::SpanInvalid),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}
