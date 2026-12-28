use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::state_record!(Rejoin { 1 => active, 2 => close_runoff_escape, 3 => standing_does_not_come, 4 => divider_flagged, 5 => divider_contact, 6 => overturn, 7 => divider_ticks, 8 => back_out, 9 => turn_origin, 10 => clear_ticks, 11 => attitude_cycle, 12 => turn, 13 => throttle_cap, 14 => blocked_ticks, 15 => commit_ticks, 16 => was_blocked, 17 => episodes, 18 => last_blocked, 19 => last_command_cap, 20 => age, 21 => hist, 22 => crawling, 23 => crawl_ticks, 24 => crawl_still_ticks, 25 => crawl_aid_ticks, 26 => crawl_from, 27 => crawls, 28 => first_crawl, 29 => beached });

sim_snapshot::state_record!(OverturnWatch { 1 => enabled, 2 => roof_ticks, 3 => parked_ticks, 4 => retire });

impl State for BackOut {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Ready => {
                out.u16(1);
            }
            Self::Moving {
                remaining,
                steer,
                space,
            } => {
                out.u16(2);
                remaining.write(out)?;
                steer.write(out)?;
                space.write(out)?;
            }
            Self::Arrest { remaining, divider } => {
                out.u16(3);
                remaining.write(out)?;
                divider.write(out)?;
            }
            Self::Done => {
                out.u16(4);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Ready),
            2 => Ok(Self::Moving {
                remaining: State::read(input)?,
                steer: State::read(input)?,
                space: State::read(input)?,
            }),
            3 => Ok(Self::Arrest {
                remaining: State::read(input)?,
                divider: State::read(input)?,
            }),
            4 => Ok(Self::Done),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

sim_snapshot::state_record!(AttitudeCycle { 1 => mismatch_sign, 2 => mismatch_ticks, 3 => last_sign, 4 => last_epoch, 5 => bouts, 6 => proven });

sim_snapshot::state_record!(BeachedInfo { 1 => tick, 2 => first_crawl_tick, 3 => grip_at_first_crawl });

impl State for ReverseSpace {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Runoff => {
                out.u16(1);
            }
            Self::Shoulder => {
                out.u16(2);
            }
            Self::Divider => {
                out.u16(3);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Runoff),
            2 => Ok(Self::Shoulder),
            3 => Ok(Self::Divider),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}
