use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

impl State for LengthRules {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Product58 => {
                out.u16(1);
            }
            Self::AnyLength => {
                out.u16(2);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Product58),
            2 => Ok(Self::AnyLength),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

impl State for RaceClass {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Gt3 => {
                out.u16(1);
            }
            Self::Formula => {
                out.u16(2);
            }
            Self::Road => {
                out.u16(3);
            }
            Self::Mixed => {
                out.u16(4);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Gt3),
            2 => Ok(Self::Formula),
            3 => Ok(Self::Road),
            4 => Ok(Self::Mixed),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

sim_snapshot::state_record!(Slot { 1 => class, 2 => model });

sim_snapshot::state_record!(Resolved {
    1 => class, 2 => config, 3 => field, 4 => parts, 5 => arm, 6 => start_fuel_kg,
    7 => wear, 8 => start_tyre_wear, 9 => skill, 10 => stop_lap, 11 => initial_compounds, 12 => strategy_catalog,
    13 => grid, 14 => attack_driver,
    // From the circuit rules, whose hash the inputs already compare.
}; course_strategy = Default::default());

sim_snapshot::state_record!(StrategyWear {
    1 => tyre_scale, 2 => brief_extra, 3 => burn_scale, 4 => last_lap,
    5 => refuel_per_lap_kg, 6 => refuel_s_per_kg, 7 => fuel_laps,
});
