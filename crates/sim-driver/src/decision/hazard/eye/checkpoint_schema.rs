use super::*;

sim_snapshot::state_record!(EyePass { 1 => latch, 2 => back, 3 => converged_ticks, 4 => back_ticks, 5 => escape, 6 => attempted, 7 => standing_ticks, 8 => standing_sample, 9 => next_escape_probe, 10 => pull_away });

sim_snapshot::state_record!(EyeSteer { 1 => gain });

sim_snapshot::state_record!(EyeLatch { 1 => id, 2 => target });

sim_snapshot::state_record!(CrawlEscape { 1 => s, 2 => t, 3 => m, 4 => c3, 5 => c4, 6 => c5 });
