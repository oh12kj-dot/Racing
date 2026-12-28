use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::state_record!(Racecraft { 1 => parts, 2 => commit, 3 => active, 4 => pace, 5 => accel, 6 => grip, 7 => accel_tick, 8 => zones, 9 => covered, 10 => line, 11 => prev_v, 12 => latched, 13 => beside_now, 14 => asked, 15 => leaving, 16 => own_accel, 17 => off, 18 => off_tick, 19 => counters, 20 => trace });

sim_snapshot::state_record!(Commit { 1 => to, 2 => kind, 3 => rival, 4 => losing, 5 => idle });

sim_snapshot::state_record!(Latch { 1 => id, 2 => side, 3 => until, 4 => beside });

sim_snapshot::state_record!(Off { 1 => by, 2 => rate });

sim_snapshot::state_record!(RacecraftCounters { 1 => evals, 2 => chosen, 3 => refused, 4 => ended, 5 => held_ticks });

sim_snapshot::state_record!(RacecraftTrace { 1 => kind, 2 => rival, 3 => side, 4 => chosen, 5 => asked, 6 => keep_time, 7 => keep_score, 8 => line_time, 9 => best_score, 10 => best_kind, 11 => hit, 12 => meets, 13 => gained, 14 => options, 15 => refused, 16 => why, 17 => beside, 18 => least_room, 19 => give_way, 20 => need, 21 => fear, 22 => unpaid, #[cfg(feature = "persona-battle-diagnostics")] 23 => cover_gate, #[cfg(feature = "persona-battle-diagnostics")] 24 => cover_score });

sim_snapshot::state_record!(Neighbour { 1 => ds, 2 => v, 3 => widths, 4 => rest, 5 => drift, 6 => reach, 7 => wide });

impl State for Option_ {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Line => {
                out.u16(1);
            }
            Self::Beside => {
                out.u16(2);
            }
            Self::BesideNext => {
                out.u16(3);
            }
            Self::Cover => {
                out.u16(4);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Line),
            2 => Ok(Self::Beside),
            3 => Ok(Self::BesideNext),
            4 => Ok(Self::Cover),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}
