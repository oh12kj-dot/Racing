use super::*;
sim_snapshot::state_record!(IncidentCarFeatures { 1 => car, 2 => before_tick, 3 => before_s, 4 => before_t, 5 => before_rank, 6 => rejoin, 7 => center_on_track, 8 => blue_yield_to, 9 => blue_yield_known, 10 => first_corner, 11 => lateral_towards_m, 12 => max_braking_drop_mps, 13 => hard_brake, 14 => rear_contact_tick, 15 => rear_contact_substep, 16 => rear_unknown_closing_mps, 17 => rear_closing_mps, 18 => recent_self_loss, 19 => spin_in_window, 20 => wheels_off_in_window, 21 => retired_in_window, 22 => worst_rank, 23 => worst_rank_tick, 24 => rank_loss_two });
sim_snapshot::state_record!(ContactFeatures { 1 => car, 2 => start_tick, 3 => damage_end_tick, 4 => alongside_30, 5 => initial_signed_delta_s });
sim_snapshot::state_record!(FirstCorner { 1 => previous_s, 2 => started, 3 => done, 4 => gap });

impl FirstCorner {
    pub(crate) fn snapshot_valid(&self) -> bool {
        self.previous_s.is_none_or(f64::is_finite)
    }
}
