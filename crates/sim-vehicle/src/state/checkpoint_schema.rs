use super::*;

sim_snapshot::state_record!(VehicleState { 1 => position, 2 => orientation, 3 => velocity, 4 => angular_velocity, 5 => wheels, 6 => engine_rpm, 7 => gear, 8 => last_input, 9 => aero_downforce, 10 => recovered_steps, 11 => consumables });

sim_snapshot::state_record!(WheelState { 1 => compression, 2 => compression_velocity, 3 => spin, 4 => rotation, 5 => steer_angle, 6 => load, 7 => slip_ratio, 8 => slip_angle, 9 => grounded, 10 => force_long, 11 => force_lat, 12 => friction_limit, 13 => grip_usage });

sim_snapshot::state_record!(ConsumableState { 1 => tyres, 2 => fuel_kg, 3 => mass_kg });

sim_snapshot::state_record!(TyreThermalState { 1 => temp_c, 2 => wear, 3 => grip_factor, 4 => slip_energy_j });
