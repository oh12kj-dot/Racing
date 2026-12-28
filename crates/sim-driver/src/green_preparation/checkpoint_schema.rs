use super::*;

sim_snapshot::state_record!(GreenPreparation { 1 => enabled, 2 => wet_return_room, 3 => active, 4 => matching, 5 => status, 6 => cooldown, 7 => next_scan }; knots = None);

sim_snapshot::state_record!(Attempt { 1 => id, 2 => offset, 3 => pace, 4 => peak, 5 => leader_v, 6 => start, 7 => clear, 8 => aborting, 9 => rolling });

sim_snapshot::state_record!(Matching { 1 => id, 2 => since, 3 => last, 4 => entry });
