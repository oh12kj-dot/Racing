use super::*;

sim_snapshot::state_record!(ArcLengthSpline { 1 => spline, 2 => table_s, 3 => table_u, 4 => table_pos, 5 => total_length, 6 => avg_ds, 7 => samples_per_segment });

sim_snapshot::state_record!(CubicSpline { 1 => segments, 2 => total_knot, 3 => closed });

sim_snapshot::state_record!(Segment { 1 => p1, 2 => p2, 3 => m1, 4 => m2, 5 => span, 6 => cum });
