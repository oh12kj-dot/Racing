use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::state_record!(KnotTable { 1 => station_step, 2 => knots });

sim_snapshot::state_record!(LanePath { 1 => s0, 2 => t_lane, 3 => length, 4 => lapped, 5 => paired_start, 6 => extended, 7 => samples, 8 => gs, 9 => merge });

impl State for GridLane {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Reference => {
                out.u16(1);
            }
            Self::Paired => {
                out.u16(2);
            }
            Self::CentrePaired => {
                out.u16(3);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Reference),
            2 => Ok(Self::Paired),
            3 => Ok(Self::CentrePaired),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

impl State for LateralPath {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Offset(v0) => {
                out.u16(1);
                v0.write(out)?;
            }
            Self::Settling(v0) => {
                out.u16(2);
                v0.write(out)?;
            }
            Self::Lane(v0) => {
                out.u16(3);
                v0.write(out)?;
            }
            Self::Share(v0) => {
                out.u16(4);
                v0.write(out)?;
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Offset(State::read(input)?)),
            2 => Ok(Self::Settling(State::read(input)?)),
            3 => Ok(Self::Lane(State::read(input)?)),
            4 => Ok(Self::Share(State::read(input)?)),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

impl State for PathOwner {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Scenario => {
                out.u16(1);
            }
            Self::Avoidance => {
                out.u16(2);
            }
            Self::BlueFlag => {
                out.u16(3);
            }
            Self::Engagement => {
                out.u16(4);
            }
            Self::SideClearance => {
                out.u16(5);
            }
            Self::Defence => {
                out.u16(6);
            }
            Self::Racecraft => {
                out.u16(7);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Scenario),
            2 => Ok(Self::Avoidance),
            3 => Ok(Self::BlueFlag),
            4 => Ok(Self::Engagement),
            5 => Ok(Self::SideClearance),
            6 => Ok(Self::Defence),
            7 => Ok(Self::Racecraft),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

sim_snapshot::state_record!(LaneMerge { 1 => x_m, 2 => l_m, 3 => target });

sim_snapshot::state_record!(SettlingPath { 1 => start_s, 2 => r5b });
