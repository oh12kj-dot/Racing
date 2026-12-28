use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::state_record!(YieldMachine { 1 => state, 2 => note, 3 => latch, 4 => cap_speed, 5 => v_sep, 6 => cap_started, 7 => hold_cap, 8 => hold_since, 9 => hold_released, 10 => past_window, 11 => window_remaining, 12 => hold_cap_releases, 13 => ended_since, 14 => waiting_episode, 15 => last_exempt, 16 => counters, 17 => table });

impl State for YieldState {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Idle => {
                out.u16(1);
            }
            Self::Pending(v0) => {
                out.u16(2);
                v0.write(out)?;
            }
            Self::Deferred(v0) => {
                out.u16(3);
                v0.write(out)?;
            }
            Self::Outward => {
                out.u16(4);
            }
            Self::Hold => {
                out.u16(5);
            }
            Self::Return => {
                out.u16(6);
            }
            Self::Interrupted => {
                out.u16(7);
            }
            Self::Settling => {
                out.u16(8);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Idle),
            2 => Ok(Self::Pending(State::read(input)?)),
            3 => Ok(Self::Deferred(State::read(input)?)),
            4 => Ok(Self::Outward),
            5 => Ok(Self::Hold),
            6 => Ok(Self::Return),
            7 => Ok(Self::Interrupted),
            8 => Ok(Self::Settling),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

impl State for YieldReason {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::PerceptionDelay => {
                out.u16(1);
            }
            Self::Stale => {
                out.u16(2);
            }
            Self::AvoidanceActive => {
                out.u16(3);
            }
            Self::Coverage => {
                out.u16(4);
            }
            Self::Blocked => {
                out.u16(5);
            }
            Self::Geometry => {
                out.u16(6);
            }
            Self::NoSide => {
                out.u16(7);
            }
            Self::PathBusy => {
                out.u16(8);
            }
            Self::PasserNotBehind => {
                out.u16(9);
            }
            Self::ReturnBlocked => {
                out.u16(10);
            }
            Self::HoldGeometryLimited => {
                out.u16(11);
            }
            Self::SettlingUnavailable => {
                out.u16(12);
            }
            Self::PasserNotClosing => {
                out.u16(13);
            }
            Self::LowSpeed => {
                out.u16(14);
            }
            Self::HoldBeyondWindow => {
                out.u16(15);
            }
            Self::LateReturnGeometry => {
                out.u16(16);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::PerceptionDelay),
            2 => Ok(Self::Stale),
            3 => Ok(Self::AvoidanceActive),
            4 => Ok(Self::Coverage),
            5 => Ok(Self::Blocked),
            6 => Ok(Self::Geometry),
            7 => Ok(Self::NoSide),
            8 => Ok(Self::PathBusy),
            9 => Ok(Self::PasserNotBehind),
            10 => Ok(Self::ReturnBlocked),
            11 => Ok(Self::HoldGeometryLimited),
            12 => Ok(Self::SettlingUnavailable),
            13 => Ok(Self::PasserNotClosing),
            14 => Ok(Self::LowSpeed),
            15 => Ok(Self::HoldBeyondWindow),
            16 => Ok(Self::LateReturnGeometry),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

sim_snapshot::state_record!(Latch { 1 => side, 2 => passer, 3 => episode, 4 => stations });

impl State for HoldCap {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Yield => {
                out.u16(1);
            }
            Self::Limited => {
                out.u16(2);
            }
            Self::Overlap => {
                out.u16(3);
            }
            Self::BeyondWindow => {
                out.u16(4);
            }
            Self::GeometryInfeasible => {
                out.u16(5);
            }
            Self::Released => {
                out.u16(6);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Yield),
            2 => Ok(Self::Limited),
            3 => Ok(Self::Overlap),
            4 => Ok(Self::BeyondWindow),
            5 => Ok(Self::GeometryInfeasible),
            6 => Ok(Self::Released),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

sim_snapshot::state_record!(YieldCounters { 1 => reasons, 2 => episodes_started, 3 => episodes_completed, 4 => episodes_missed, 5 => interrupts_avoidance, 6 => interrupts_traffic, 7 => settlings_installed, 8 => return_blocked_after_release, 9 => range_waits, 10 => slower_waits, 11 => deadline_returns, 12 => late_returns, 13 => late_return_geometry, 14 => hold_exempt_ticks, 15 => hold_not_exempt_ticks, 16 => hold_exempt_toggles });

sim_snapshot::state_record!(YieldStatus { 1 => state, 2 => note, 3 => side, 4 => passer, 5 => episode, 6 => cap_speed, 7 => v_sep, 8 => return_station, 9 => deadline_station, 10 => counters });

impl State for YieldSide {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Left => {
                out.u16(1);
            }
            Self::Right => {
                out.u16(2);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Left),
            2 => Ok(Self::Right),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

sim_snapshot::state_record!(Stations { 1 => s0, 2 => to_return, 3 => to_deadline, 4 => d_pass, 5 => d_clear, 6 => to_window_end, 7 => s_r, 8 => s_dead });
