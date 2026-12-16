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

## Genuine-overlap holdouts and StartYield causal branch

All three matched native opening replays completed (24 cars × 24 s,
5 Hz, 2,880 rows per case). Authorized release / truly parallel
eligible observations: G5/40493 21/2, G5/42 17/4, W5/547197 21/4.
The actual-bearing alternative improves and preserves the .6 s
ordinary reserve of both paths in only one genuine case: G5/42 #2,
absolute 834, delayed s280.120, #1 +3.511 m longitudinal and
+5.081 m lateral. In both arms terminal station and owner are
unchanged. Keeping signed g=+3.306 from solo moves toward the actual
car and reduces .6 s reserve .509→.122m; choosing by real peer
bearing moves away and increases it .509→.896m. The fixed-snapshot
ordinary screen still becomes unknown/overlapping at .967 s; no
end-to-end live proof yet. Independent actual-stated offline shadow
through 17 positions beyond original handoff gives 2.962→3.093 m
physical peer separation, +1.276 m min paint, +8.90m/s² min grip.

At this exact native instant, the legacy yield projects peer #1 from
t+2.394 toward SOLO at roughly -6.267 m. #2 does not occupy #1's
measured lateral envelope, but ego t-2.686 lies in the projected
strip [-8.617,+4.744]. There is nose/door overlap, signed bumper gap
-.898m, so gap law with legacy unconditional crossing=None produces
105.835 km/h. Ordinary cap is infinite. Actual logs next sample
at tick840 show target106.944. By tick900, #2 brakes at 66.49% even
though #1 is quicker and still 5.22m to the side; by tick924 it has
fallen from 157.60 to 131.77 km/h.

The paired steering change does not automatically update StartYield:
its closure describes a rival's supposed destination, not ego
geometry. Feeding own updated guide to that slot is a read-only
contrast, not correct semantics. The proof needs the two compatible
swept footprints on the same timestamp/pace, existing exclusion and
rival brake controls, and then a per-peer decision based on whether
the supposed crossing persists. Do not turn on crossing=Some or the
old broad coast exception merely because it hides this example.

## Same-clock speed-law evidence

G5/42 #2 absolute tick837: #1 is +3.541 m ahead by centre distance,
lateral body paths are opening slightly (signed relative motion
-.028 m/s) and the yawed footprints clear throughout measured
age + reaction response .628 s. Min combined separation including
required road coverage is +2.517 m existing and +2.780 m away
shape. The actual native cap is 106.431 km/h and normal traffic
safety cap is infinity; mere substitution of the ego steer guide
in the legacy rival-destination argument still returns exactly the
same cap. That substitution has the wrong semantics by design.

G5/547197 #2 tick942 actual #1 is +.675 m longitudinal while
closing laterally at +2.649 m/s. Both projections occupy the
body envelope within the .584 s response (−.393 m for active stock
guide, −.888 m for away-shape shadow). Ordinary cap is also
infinity at this instant; do not use that flag alone. Passing the
legacy crossing=Some branch rejects BOTH examples because the
rival's rear is not already longitudinally clear, thus loses
necessary brake authority. At the real tick933 precursor the
stock physical prefix clears by +.103 m but the alternative
overlaps −.540 m, showing why both routes must be evaluated
independently. Actual pedal samples: #2/42 brakes 66.49% at abs900;
#2/547197 brakes 64.89% at abs948. These are different physical
situations and brake observation alone cannot separate them.

The native cap-law shadow can now remove only the current selected
peer if both existing and alternative footprints, age, paint and
normal safety cap certify the complete response interval. The exact
gap law and unfiltered other candidates remain identical. This is
diagnostic only, and is deliberately not promoted to game logic:
retiring one current hypothesised interaction for a short window
does not prove a coherent safe route/brake schedule into the next
decision. A per-peer and shape versioned transaction is needed.

