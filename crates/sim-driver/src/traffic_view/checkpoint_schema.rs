use super::*;

sim_snapshot::state_record!(TrafficView { 1 => snapshot, 2 => ego_s });

sim_snapshot::state_record!(TrafficNoise { 1 => sigma, 2 => state });
