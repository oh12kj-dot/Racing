use super::*;

sim_snapshot::state_record!(DashReading { 1 => tyre_temp_c, 2 => fuel_kg, 3 => stint_laps, 4 => compound_id });

sim_snapshot::state_record!(DashDelay { 1 => delay, 2 => queue });
