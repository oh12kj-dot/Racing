use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::owner_record!(pub RaceControlCheckpointCodec for RaceControl { 1 => state, 2 => cfg, 3 => reaction_times_s, 4 => current_sim_tick, 5 => countdown_start_tick, 6 => green_sim_tick, 7 => release_sim_tick, 8 => retired, 9 => last_progress_s, 10 => last_progress_tick });

impl State for RaceState {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Formation => {
                out.u16(1);
            }
            Self::Gridded => {
                out.u16(2);
            }
            Self::Countdown => {
                out.u16(3);
            }
            Self::Green => {
                out.u16(4);
            }
            Self::Finished => {
                out.u16(5);
            }
            Self::Aborted => {
                out.u16(6);
            }
            Self::SafetyCar => {
                out.u16(7);
            }
            Self::RedFlag => {
                out.u16(8);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Formation),
            2 => Ok(Self::Gridded),
            3 => Ok(Self::Countdown),
            4 => Ok(Self::Green),
            5 => Ok(Self::Finished),
            6 => Ok(Self::Aborted),
            7 => Ok(Self::SafetyCar),
            8 => Ok(Self::RedFlag),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

sim_snapshot::state_record!(RaceConfig { 1 => sim_dt, 2 => countdown_ticks, 3 => total_laps, 4 => retire_stall_ticks, 5 => retire_stall_ds });

#[cfg(test)]
mod tests {
    use super::*;
    use sim_snapshot::OwnerCodec;

    #[test]
    fn checkpoint_sensitivity_race_clock() {
        fn bytes(control: &RaceControl) -> Vec<u8> {
            let mut bytes = Vec::new();
            RaceControlCheckpointCodec::write(control, &mut Encoder::new(&mut bytes)).unwrap();
            bytes
        }

        let mut live = RaceControl::new(
            &[0.2],
            RaceConfig {
                sim_dt: 1.0 / 60.0,
                countdown_ticks: 120,
                total_laps: 5,
                retire_stall_ticks: 1200,
                retire_stall_ds: 0.1,
            },
        );
        let initial = live.current_sim_tick;
        live.update(75, &[CarSnapshot { laps: 0, s: 0.0 }]);
        let checkpoint = bytes(&live);
        let mut decoder = Decoder::new(&checkpoint);
        let mut restored = RaceControlCheckpointCodec::read(&mut decoder).unwrap();
        decoder.finish().unwrap();
        assert_eq!(bytes(&restored), checkpoint);
        assert_eq!(restored.current_sim_tick, 75);
        assert_ne!(restored.current_sim_tick, initial);
        restored.current_sim_tick = initial;
        assert_ne!(
            bytes(&restored),
            checkpoint,
            "race-clock reset escaped the fingerprint"
        );
    }
}

impl RaceControl {
    /// Validation of the control's per-car vectors and time references.
    #[doc(hidden)]
    pub fn snapshot_validate_structure(&self, n: usize, tick: u64) -> Result<(), &'static str> {
        if [
            self.reaction_times_s.len(),
            self.release_sim_tick.len(),
            self.retired.len(),
            self.last_progress_s.len(),
            self.last_progress_tick.len(),
        ]
        .iter()
        .any(|&len| len != n)
        {
            return Err("RaceControl per-car arrays");
        }
        if self.current_sim_tick > tick
            || self.countdown_start_tick.is_some_and(|t| t > tick)
            || self.green_sim_tick.is_some_and(|t| t > tick)
            || self.last_progress_tick.iter().any(|&t| t > tick)
        {
            return Err("RaceControl time reference");
        }
        if let Some(green) = self.green_sim_tick {
            if self
                .release_sim_tick
                .iter()
                .any(|t| t.is_none_or(|r| r < green))
            {
                return Err("RaceControl green/release state");
            }
        } else if self.release_sim_tick.iter().any(Option::is_some) {
            return Err("RaceControl release before green");
        }
        Ok(())
    }
}
