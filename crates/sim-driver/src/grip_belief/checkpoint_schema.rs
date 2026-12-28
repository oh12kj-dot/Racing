use super::*;

sim_snapshot::state_record!(CompoundBrief { 1 => mu_scale, 2 => t_opt_c, 3 => d_t_cold_c, 4 => d_t_hot_c, 5 => k_t, 6 => f_t_min, 7 => deg_per_lap_nominal });

sim_snapshot::state_record!(GripBelief { 1 => c_feel, 2 => slide_events, 3 => slide_run, 4 => fired, 5 => refractory });

sim_snapshot::state_record!(GripPlan { 1 => g_plan, 2 => m_plan });
