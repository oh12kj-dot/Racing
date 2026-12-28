use super::*;

sim_snapshot::state_record!(RaceTiming { 1 => timers, 2 => fastest });

impl RaceTiming {
    /// Validate all car and sector references.
    #[doc(hidden)]
    pub fn snapshot_validate_structure(
        &self,
        n: usize,
        sectors: usize,
        tick: u64,
    ) -> Result<(), &'static str> {
        if self.timers.len() != n
            || self
                .fastest
                .as_ref()
                .is_some_and(|(i, lap)| *i >= n || lap.sectors.iter().any(|s| s.sector >= sectors))
        {
            return Err("RaceTiming car/sector reference");
        }
        for timer in &self.timers {
            timer.snapshot_validate_structure(sectors, tick)?;
        }
        Ok(())
    }
}
