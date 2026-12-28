use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::state_record!(SnapshotBuffer { 1 => delay, 2 => capacity, 3 => frames });

sim_snapshot::state_record!(Frame { 1 => tick, 2 => ego_id, 3 => race_car_count, 4 => overflow, 5 => cars });

sim_snapshot::state_record!(TrafficSnapshot { 1 => now_tick, 2 => sample_tick, 3 => ego_id, 4 => race_car_count, 5 => issue, 6 => cars });

impl State for SnapshotIssue {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::SampleMissing => {
                out.u16(1);
            }
            Self::InvalidEgo => {
                out.u16(2);
            }
            Self::Overflow => {
                out.u16(3);
            }
            Self::InvalidId => {
                out.u16(4);
            }
            Self::InvalidCar => {
                out.u16(5);
            }
            Self::Duplicate => {
                out.u16(6);
            }
            Self::Missing => {
                out.u16(7);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::SampleMissing),
            2 => Ok(Self::InvalidEgo),
            3 => Ok(Self::Overflow),
            4 => Ok(Self::InvalidId),
            5 => Ok(Self::InvalidCar),
            6 => Ok(Self::Duplicate),
            7 => Ok(Self::Missing),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

impl SnapshotBuffer {
    pub(crate) fn snapshot_validate_structure(
        &self,
        ego: usize,
        n: usize,
        tick: u64,
    ) -> Result<(), &'static str> {
        if self.delay.checked_add(1) != Some(self.capacity as u64)
            || self.frames.len() > self.capacity
        {
            return Err("Driver delayed-frame capacity");
        }
        let mut newer = None;
        for frame in &self.frames {
            if frame.tick > tick
                || newer.is_some_and(|t| frame.tick >= t)
                || frame.ego_id as usize != ego
                || frame.race_car_count as usize != n
                || frame.cars.len() > n
            {
                return Err("Driver delayed-frame tick/roster");
            }
            let mut seen = [false; 24];
            for car in &frame.cars {
                let id = car.id as usize;
                if id >= n || id >= seen.len() || seen[id] {
                    return Err("Driver delayed-frame car reference");
                }
                seen[id] = true;
            }
            newer = Some(frame.tick);
        }
        Ok(())
    }
}
