# Correction to the W5/547197 GT3 wet opening comparison

On private branch lab/gt3-wet-reserve-1216, commit abdcd737,
the trace label exactLiveReserve does NOT mean production stock.
The engine included the e428f935 rollover commit, but its earlier
experimental ancestry unconditionally selected GridLane::Staggered
for GT3 and enabled GT3 base shoulder handovers. Unsetting the
additional RACING_TRY_CONTINUATION_RUNWAY does not undo those changes.
The +.0383 to zero native return is an observed alternate variant
control, not a production-native validation. The old 5.13 to 9.12
car-seconds is strictly an A/B between those two experimental
variants. The widened trial mechanism and same-pose peer ablation
remain useful diagnostics, not release behavior or standards.

This branch starts from literal e428f935; the diagnostic adds only
passive instrumentation to existing Paired GT3 dispatch before the
unchanged set_lane_release call. Git diff e428f935 master on crates
and Cargo.lock shows no solver difference at local master 5752a414.

