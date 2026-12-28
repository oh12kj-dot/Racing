use super::*;

sim_snapshot::state_record!(History { 1 => samples, 2 => prior_samples, 3 => next, 4 => release });

sim_snapshot::state_record!(Sample { 1 => id, 2 => tick, 3 => ds, 4 => side, 5 => speed, 6 => lat, 7 => last_behind });

sim_snapshot::state_record!(Release { 1 => id, 2 => sign, 3 => start, 4 => last_seen, 5 => last_preferred });
