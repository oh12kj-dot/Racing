# GT3 launch corridor experiment — gates before integration

Baseline: 948cdc75, including bounded off-track recovery. This is a separate
candidate, not a change to the deployed build.

1. Compare both routes at the same time, not the min/max over a complete
   merge against one snapshot. Sample our own proposed or active LaneMerge
   through its existing path function, anchored at the perceived position.
   Predict each neighbour only from the delayed TrafficView (signed speed,
   lateral drift, yaw, body dimensions) and the driver's observed deceleration.
   No future session data, opponent plan access, grid-side, ID or rank logic.
2. Use paired body extents in track coordinates. Test *simultaneous*
   longitudinal/lateral overlap, including intervals between sample times.
   Add clearance and uncertainty with time; retain closing from behind and
   a hard-braking lead. A closing rear car whose lane stays separate must
   not by itself block a merge. A third car in the swept path always wins.
3. Existing beside gate remains necessary. Deny a new merge for a predicted
   conflict. Once committed, do not snap back or ask for a second path.
   Continue the same forward sweep to authorize only coasting for a
   speculative crossing when the opening car is clear. Never override a
   stronger safety, bend, stale or real-overlap command. No stronger
   accelerator command. Preserve the conservative fallback for incomplete
   traffic; do not turn a missing observation into permission.
4. Verify reflected left/right cases, front crossing versus pulling away,
   rear closing versus safely separate, lateral overlap, a third car and
   different-time occupation. Compare controlled stock and candidate dry
   starts (3/8/11/42), dry 8-lap and wet 8-lap (1812594824 and 42).
   Observe per-row brake pulses, leader gap at 21 s, first contact times,
   elapsed slow time, veering, session passes and completed stops. Reject
   transfer of braking to a later row or curve, new pile-ups/queues, lost
   recovery and material degradation in normal racing. If that fails, leave
   the production rule intact and keep the evidence independent.

The held-up and hazard unit fixtures, the wet stall regression and full-race
checks are independent. Crossing projections use the same road coordinates
as the existing traffic gate; projected clearance is not physical mesh data.
