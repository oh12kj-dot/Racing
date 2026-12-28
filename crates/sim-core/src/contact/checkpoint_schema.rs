use super::*;
sim_snapshot::state_record!(ContactPair { 1 => a, 2 => b, 3 => force_n, 4 => closing_mps, 5 => depth_m, 6 => point, 7 => normal, 8 => wrench_a, 9 => wrench_b, 10 => local_x_a, 11 => local_x_b, 12 => length_a, 13 => length_b, 14 => signed_delta_s });
sim_snapshot::state_record!(ContactSubstep { 1 => substep, 2 => pair });
