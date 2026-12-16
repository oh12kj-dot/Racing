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

## Literal stock first release: investigation

G5/40493, 24 native cars, green+24 s, 5 Hz full review export:
turning passive observer on or off yields all 2,880 byte-identical rows
(SHA256 bc260b4deda23fedd714592aefb30e310e2fafc045755a8f1d62aae000512510).
Absolute sim tick = CSV green-relative tick + 120. The user-visible
physical path check compares body footprints, not just centre-line or a
lateral distance. Driver-side pure control flow diff is 47 added
diagnostic lines in driver.rs, no changes to conditions/state/actuation.

21 first accepted releases from s280.07 to s474.06, median planned
zero-guide handoff s412.18. Joining actual car progress to its own native
reference, at s400 15/16 available cars are within ±1.5 m of guide
(median .02 m), at s500 16/17 (median .02 m). Not all 24 had reached both
stations during this timeline. Source: LanePath::paired_hold ends near
s280, Planner::lane_merge_wanted then enables an ordinary merge,
Driver::start_merge_clear retains the old lane if blocked, and
set_lane_release assigns exactly 0.0 in the production GT3 branch.
The nonzero stock handover logic is for ROAD or Formula only.

The smallest reachable experiment is C² interior reshaping inside
the same existing LaneMerge transaction; it is not a new shoulder
target. With quintic progress f and the same stock signed initial
offset g0, native zero-guide path plus g0*f*(1-f) keeps the interior
shoulder without changing the initial/final jets or stock handoff.
The retained legacy zero target is equally available when no
certificate grants this shape. A nonzero terminal cannot qualify as
this intervention: Planner::completed_offset would create a different
Offset owner and engagement lifecycle, re-entering the rejected P52
problem. A shape amendment still changes lateral yield forecasts,
especially if planner steering sticks to the curve but StartYield
forecasts the unmodified line; any trial must consume one route
generation in steering and pace forecasts.

## Same-state witness and controls

* At absolute tick 848, #1 s293.57 is authorized: zero-guide route
  is 147.37 m, .6 s observed ordinary reserve +.154 m, C² reshape
  +1.175 m. Actual stock runs past the endpoint at s456.56 with
  16 synchronized samples, no contact, min yawed paint +1.910 m and
  peer rectangle separation +9.529 m. Evaluating the reshape
  geometrically against those actual future peer poses and actual
  stock progress gives +1.946 m, +9.513 m and minimum lateral
  acceleration reserve +7.316 m/s². That is an offline existence
  demonstration only: no future rows go to live policy, no actual
  alternative car drove that path, no physical brake/steer closed
  loop, and no validated queue/pass gain. The lane was already clear;
  the near-term certificate alone is NOT the reason to enact it.
* At tick840, observed #2 triggers the existing static zero veto;
  even the alternative’s ordinary sweep fails #2 at +.783 s instead
  of +.567. Must preserve stock hold. At authorized tick935, #6 had
  genuine nearby #7 (0.80 m behind, 4.17 m laterally separated);
  the alternative worsens forecast onset .350→.317 s. Do not apply
  it to every qualifying start or reverse the track-safety gate.
* Among all earliest accepted G5/40493 releases, 2 have real side
  overlap within ±4.4 m longitudinal and 2.35–7m lateral; neither
  passes both observed ordinary shape and zero fallback through .6 s.
  The old experimental #9 overlap is not automatically present in
  a literal Paired source. Keep normal steering and brake choices.

Runnable tooling, off-path baseline evidence, and three frozen tests
are diagnostic only. No game binary or public branch is changed.

