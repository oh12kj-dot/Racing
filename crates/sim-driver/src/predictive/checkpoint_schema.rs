use super::*;

sim_snapshot::state_record!(LeadModel { 1 => cars, 2 => onsets, 3 => onsets_by_reason, 4 => last_onset, 5 => slow_allowance, 6 => slow_accel_waiver, 7 => suspended, 8 => mistake_not_breakdown, 9 => running_not_broken, 10 => stood_is_obstacle, 11 => brakes });

sim_snapshot::state_record!(CarState { 1 => pace, 2 => prev_speed, 3 => decel_ticks, 4 => anomalous, 5 => clear_ticks, 6 => onset_reason, 7 => decel, 8 => speed_only, 9 => breakdown, 10 => ratio, 11 => forward, 12 => running, 13 => corner_ratio, 14 => normal_ticks, 15 => slow_ticks, 16 => stood_ticks });
