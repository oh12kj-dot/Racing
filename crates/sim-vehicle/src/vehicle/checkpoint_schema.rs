use super::*;

sim_snapshot::owner_record!(pub VehicleCheckpointCodec for Vehicle { 1 => params, 2 => derived, 3 => state, 4 => tyre, 5 => powertrain, 6 => contact_power_loss, 7 => applied_power_loss, 8 => compound, 9 => tyre_size, 10 => slip_energy_split_j, 11 => initialized, 12 => service, 13 => services_done, 14 => tyre_fits, 15 => last_wheel_ground, 16 => snapshot_applied_chassis_constraint });

sim_snapshot::state_record!(ServiceProgress { 1 => tyre_left_s, 2 => fuel_left_kg, 3 => fit_temp_c, 4 => compound });
