use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::state_record!(TeamPit { 1 => def, 2 => first, 3 => min_stop, 4 => wet, 5 => tyre_optimum, 6 => defer_on_recovery, 7 => stint, 8 => cars, 9 => decisions });

sim_snapshot::state_record!(Stint { 1 => wear_scale, 2 => lap_scale, 3 => last, 4 => optional });

// Test-only cost diagnostics never change the production snapshot wire.
#[cfg(not(test))]
sim_snapshot::state_record!(Decision { 1 => lap, 2 => reason });
#[cfg(test)]
sim_snapshot::state_record!(Decision { 1 => lap, 2 => reason }; now_cost = 0.0, wait_cost = 0.0);

impl State for Reason {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::CleanRejoin => {
                out.u16(1);
            }
            Self::TyreBenefit => {
                out.u16(2);
            }
            Self::EscapeTraffic => {
                out.u16(3);
            }
            Self::Wait => {
                out.u16(4);
            }
            Self::Deadline => {
                out.u16(5);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::CleanRejoin),
            2 => Ok(Self::TyreBenefit),
            3 => Ok(Self::EscapeTraffic),
            4 => Ok(Self::Wait),
            5 => Ok(Self::Deadline),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

impl TeamPit {
    pub(crate) fn snapshot_validate_structure(&self, n: usize) -> Result<(), &'static str> {
        if self.cars.start > self.cars.end || self.cars.end > n {
            return Err("TeamPit car range");
        }
        Ok(())
    }
}
