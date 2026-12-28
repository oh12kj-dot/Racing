use super::*;

sim_snapshot::state_record!(VenueWalls { 1 => faces, 2 => tree });

sim_snapshot::state_record!(Face { 1 => vertices, 2 => inward, 3 => two_sided, 4 => lo, 5 => hi });

sim_snapshot::state_record!(WallNode { 1 => lo, 2 => hi, 3 => range, 4 => children });
