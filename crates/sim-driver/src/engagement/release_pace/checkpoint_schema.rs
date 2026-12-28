use super::*;

sim_snapshot::state_record!(Alignment { 1 => since, 2 => peer, 3 => trimmed });

sim_snapshot::state_record!(RearProof { 1 => since, 2 => peer, 3 => started, 4 => last, 5 => feedback, 6 => continuation, 7 => correction });
