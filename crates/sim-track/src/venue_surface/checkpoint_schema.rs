use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

impl State for VenueSurfaces {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        let Self(v0) = self;
        v0.write(out)?;
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        Ok(Self(State::read(input)?))
    }
}

sim_snapshot::state_record!(SurfaceStripSpec { 1 => id, 2 => side, 3 => start_s, 4 => end_s, 5 => kerb_width_m, 6 => kerb_height_m, 7 => taper_m, 8 => gravel_outer_m, 9 => paved_outer_m });
