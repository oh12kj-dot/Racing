# Wet GT3 start follow-through: architecture handoff (diagnostic only)

No race behaviour is proposed for release here. Releases e428f935 onward
include different already verified improvements; the one-grant GT3 opening
lab is not enabled on desktop. The counterexample is WHY that opening
variant cannot qualify, not a claim that its wet event is stock's root cause.

* At W5/547197 tick 3363 (absolute), car #23 accepts its ordinary braking
  setup behind #20, s=1638.486 m, offset 0→3.6057 m over 97.895 m. Stock
  admits almost the same setup later at s≈1638.671 m. Its drawn nominal
  track-relative hold consumes the protected corridor near +237 m.
* Same-tick geometric alternatives: follow +1.448 m protected minimum;
  current attack −0.704 m; same-side C² early retreat +2.292 m; partial
  side with return +2.035 m; opposite −1.878 m. Fixed-demand forecasts do
  not establish a fallback: measured #22 sweeps into each of the lawful
  alternatives, earlier for stronger braking. They are conservative
  checks, not predictions cars necessarily touch.
* 62 native delayed snapshots (0.2 s spacing) scan from s1644.328 to
  s2017.624. Earliest observable paint boundary s1748.021 at +123 m;
  measured-envelope stop crosses it at 98.7 km/h. A later geometric
  stop s1947.938 is screened by the observed rear-side car #22. Do not
  claim every unobserved steering/acceleration control impossible.
* Root differential: at s2004.901 local side protection is made durable
  Engagement target q3.606→4.7856, a new 83.2 m route; raw/actual
  independent clearance does not survive its horizon and the existing
  moving-path guard prevents rejoining at s2019. The stock same-area
  comparison has a different #22 and is NOT a same-pose alternative.
* Rolling finite checks, using the aged snapshot's exact time and green
  tick 120: delayed linear forecast error #22 p90 at 0.4 s 1.48 m
  longitudinal / .90 m lateral, at 2 s 11.92 / 8.66 m. The 1 s
  physical prefix at admission allows both plans but does not satisfy
  durable future or ordinary traffic authority. At 0.4 s 34/62
  measured same-state candidate origins fail; first s1854.942, before
  widening. Perturbation is not an actionable handoff (same 34/62).
  The offline empirical tube is data-limited; never replace native
  conservative exclusion with a same-run percentile.

## Viable architecture to implement only on affirmative native evidence

1. Split owner identity: existing maneuver intent (whose terminal offset
   and required brake regime have been accepted) vs short-lived
   side-clearance/recovery steering obligation. Temporary safety must
   still steer/brake immediately; it must neither overwrite the
   previous intent nor later resurrect an obsolete target.
2. Represent any new durable guide as one ordered steering+progress
   reservation. One time origin, Frenet station vs time, lateral
   position/heading/curvature, attainable speed/brake envelope, peer
   swept-body clearances, and a terminal authorized route or stopped
   pose. Represent available brake using combined lateral load, tyres,
   actuator build-up, delayed snapshot/ego clock, and track attitude;
   use brake resulting from the path instead of winning an apparent
   alternative with an unrelated hypothetical speed. Both planner
   and pedal/steering consumers must see the same version.
3. Before replacing an existing guide, evaluate two shared-prefix
   continuations: proposed same-pose approach plus exit, and an
   independently viable revert/follow. Recheck at actual delayed state
   using unchanged ordinary/physical gates. Positive short prefix
   simply allows maintaining local steering; it is not authorization
   to commit. Live side-clearance may interrupt but cannot invalidate
   its own safety protection or silently change terminal intent.
   If there is no certified stock-equivalent continuation, defer new
   authority while existing traffic/last-resort behavior remains;
   avoid blanket refusal of ordinary attacks.
4. Entry test is read-only shadow over measured same-state native
   counterexamples and genuine successful attacks. Only after a
   positive alternative whose actuator reaches its exact signed
   trajectory, match paired dry/wet 5/8 full races and compare launch
   latitude/pass opportunities, slow queues, true paint/road exits,
   and caused contacts. Do not use a new track/launch/brake threshold
   to rescue a negative test.

Tests in tools/test_gt3_wet_rolling_prefix.py and
tools/test_gt3_wet_route_contract_lab.py show native valid prefix but
unproved authorization, immediate newly occupied forward path rejected,
late peer unchanged under small inward perturbation, plus independent
positive straight analog through 37 timestamped checkpoints. The
synthetic peer is physically overtaken and the vehicle settles onto
line with >.99 m protected reserve, while its safe hold is verified
throughout. This is a minimal contract/fixture demonstration, not
proof of an e428 native controller or of the W5 fix. No runtime change.
