use super::*;

sim_snapshot::state_record!(OwnTelemetry { 1 => tick, 2 => opponent, 3 => normal, 4 => dive, 5 => full, 6 => cf });

sim_snapshot::state_record!(Ownership { 1 => m_meet, 2 => m_apex, 3 => sigma, 4 => entry_in_path, 5 => dbg });

sim_snapshot::state_record!(G1Eval { 1 => candidate, 2 => give, 3 => release });

sim_snapshot::state_record!(MeetDbg { 1 => k_entry, 2 => k_meet, 3 => k_apex, 4 => sep, 5 => reach, 6 => x_ego, 7 => x_opp, 8 => t_e, 9 => t_o, 10 => clamped, 11 => x1, 12 => s_entry, 13 => xe_k, 14 => xo_k, 15 => terms, 16 => xo_fix, 17 => ext_dds, 18 => ds_raw });
