use super::*;

sim_snapshot::state_record!(TyreCompoundParams { 1 => mu_scale, 2 => c_th_j_per_k, 3 => h0_w_per_k, 4 => h1_w_per_k_per_mps, 5 => c_flex, 6 => eta_heat, 7 => t_env_c, 8 => t_opt_c, 9 => d_t_cold_c, 10 => d_t_hot_c, 11 => k_t, 12 => f_t_min, 13 => k_wear_per_j, 14 => k_hot_per_c, 15 => d_w, 16 => w_cliff, 17 => d_cliff });

sim_snapshot::state_record!(FuelParams { 1 => capacity_kg, 2 => lhv_j_per_kg, 3 => thermal_efficiency, 4 => idle_flow_kg_s, 5 => density_kg_per_l, 6 => tank_gyration_m });
