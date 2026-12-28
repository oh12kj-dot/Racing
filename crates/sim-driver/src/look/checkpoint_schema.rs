use super::*;

sim_snapshot::state_record!(Look { 1 => mode, 2 => active, 3 => done_key, 4 => wake_ticks, 5 => wake_opp, 6 => tactical_done, 7 => counters });

sim_snapshot::state_record!(Active { 1 => opponent, 2 => offset, 3 => s_ret, 4 => l_out, 5 => travelled, 6 => brake_s });

sim_snapshot::state_record!(LookCounters { 1 => started, 2 => returned, 3 => released_early, 4 => late_return, 5 => refused, 6 => events });

sim_snapshot::state_record!(LookEvent { 1 => kind, 2 => tick, 3 => opponent, 4 => s, 5 => v, 6 => offset, 7 => d_brake });
