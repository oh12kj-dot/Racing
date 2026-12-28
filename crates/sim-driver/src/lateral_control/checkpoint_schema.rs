use super::*;

sim_snapshot::state_record!(LateralGains { 1 => model, 2 => dt }; rows = (0..GRID_LEN).map(|_| std::sync::OnceLock::new()).collect());

sim_snapshot::state_record!(SingleTrack { 1 => mass, 2 => iz, 3 => a, 4 => b, 5 => dist_front, 6 => cl_a_front, 7 => cl_a_rear, 8 => mu0, 9 => load_sensitivity, 10 => fz_nominal, 11 => by_cy, 12 => sigma, 13 => tau_act });
