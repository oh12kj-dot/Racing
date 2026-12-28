use super::*;

sim_snapshot::state_record!(LapTimer { 1 => n_sectors, 2 => sf_s, 3 => initialized, 4 => started, 5 => last_s, 6 => last_sector, 7 => sector_odometer, 8 => sector_high_water, 9 => sf_count, 10 => timing_valid, 11 => last_event_tick, 12 => laps_completed, 13 => current, 14 => last_lap, 15 => personal_best });

sim_snapshot::state_record!(LapTime { 1 => lap, 2 => ticks, 3 => sectors, 4 => is_timed });

sim_snapshot::state_record!(SectorTime { 1 => sector, 2 => ticks });

impl LapTimer {
    pub(crate) fn snapshot_validate_structure(
        &self,
        sectors: usize,
        tick: u64,
    ) -> Result<(), &'static str> {
        if self.n_sectors != sectors
            || sectors == 0
            || self.last_sector >= sectors
            || self.last_event_tick > tick
            || self.current.iter().any(|s| s.sector >= sectors)
            || [&self.last_lap, &self.personal_best].iter().any(|l| {
                l.as_ref()
                    .is_some_and(|l| l.sectors.iter().any(|s| s.sector >= sectors))
            })
        {
            return Err("LapTimer sector/time reference");
        }
        Ok(())
    }
}
