use super::*;

sim_snapshot::state_record!(PerformanceEnvelope { 1 => mass_kg, 2 => mu, 3 => cd_a, 4 => cl_a_total, 5 => cl_a_front, 6 => cl_a_rear, 7 => max_brake_decel, 8 => max_power_w, 9 => v_max, 10 => distribution_front, 11 => cg_height, 12 => wheelbase, 13 => track_front, 14 => track_rear, 15 => load_sensitivity, 16 => fz_nominal_n, 17 => brake_bias_front, 18 => drive_layout });

sim_snapshot::state_record!(SpeedProfile { 1 => stations, 2 => closed, 3 => v_max, 4 => low });
