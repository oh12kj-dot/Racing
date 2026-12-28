use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::state_record!(PitInstruction { 1 => box_s, 2 => box_offset_m, 3 => released });

sim_snapshot::state_record!(PitMachine { 1 => brisk_service, 2 => phase, 3 => steer_gain, 4 => slow_ticks, 5 => converged_ticks, 6 => handed_back, 7 => bypass_wait, 8 => bypass_on, 9 => bypass_below, 10 => bypass_left, 11 => bypass_back, 12 => last_aim, 13 => give_way_held, 14 => after_call_ticks, 15 => last_give_way_offset });

impl State for PitPhase {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Approach => {
                out.u16(1);
            }
            Self::Hold => {
                out.u16(2);
            }
            Self::Leave => {
                out.u16(3);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Approach),
            2 => Ok(Self::Hold),
            3 => Ok(Self::Leave),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

sim_snapshot::state_record!(BayAim { 1 => lane_t, 2 => offset, 3 => d, 4 => leaving });
