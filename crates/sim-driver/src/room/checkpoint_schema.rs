use super::*;

sim_snapshot::state_record!(RoomTracker { 1 => entries, 2 => mirror_rule, 3 => g1, 4 => calls, 5 => g1_cache, 6 => g1_counted, 7 => counts });

sim_snapshot::state_record!(Entry { 1 => id, 2 => sigma, 3 => remaining, 4 => last_s, 5 => done, 6 => seen, 7 => bounds, 8 => g1, 9 => kept, 10 => passed });

sim_snapshot::state_record!(G1Counts { 1 => concede, 2 => released, 3 => no_concede });
