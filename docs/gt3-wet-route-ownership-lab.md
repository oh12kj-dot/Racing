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
  not establish a fallback: the measured #20 screens coasting at +4.350 s;
  #22 screens -2/-4 m/s² at +3.667/+2.933 s, earlier for stronger braking. They are conservative
  checks, not predictions cars necessarily touch.
* 62 native delayed snapshots (0.2 s spacing) scan from s1644.328 to
  s2017.624. Earliest observable paint boundary s1748.021 at +123 m;
  measured-envelope stop crosses it at 109.9 km/h. A later geometric
  stop s1947.938 is screened by the observed rear-side car #22 at +1.45 s. Do not
  claim every unobserved steering/acceleration control impossible.
* Root differential: at s2004.901 local side protection is made durable
  Engagement target q3.606→4.7856, a new 83.2 m route; raw/actual
  independent clearance does not survive its horizon and the existing
  moving-path guard prevents rejoining at s2019. The stock same-area
  comparison has a different #22 and is NOT a same-pose alternative.
* Rolling finite checks, using the aged snapshot's exact time and green
  tick 120: delayed linear forecast error #22 p90 at 0.4 s 1.48 m
  longitudinal / .90 m lateral, at 2 s 11.92 / 8.66 m. The 1 s
  physical prefix at admission allows both plans and the ordinary screen
  clears .6 s; it fails at .633/.650 s and does not authorize a durable
  guide. At 0.4 s 20/62 origins fail, first s1835.385 (grip), before the
  widening. At 0.6 s 37/62 fail, and an inward perturbation gives 20/36
  failures (same/one fewer). Earlier 34/62 and 38/62 numbers from a
  mixed clock are invalid: both perceived ego and peer observations use
  the same preview delay, so both must be advanced from that sample epoch.
  The offline empirical tube is data-limited; never replace native
  conservative exclusion with a same-run percentile.

## Native positive and same-pose peer ablation

At exact e428 runtime, W5/547197 #23 responds to nearby traffic, then
SideClearance→Scenario tick 4023, s2004.602, q+.0383→0 over 83.952 m.
Through the settled exit at tick 4179, same-tick native lateral position,
heading, speed, steering, and actual pedals were recorded together.
Fifteen 5 Hz vehicle samples show min actual yawed body-to-paint +.133 m,
min #22 rectangle separation +4.528 m, no own contact sample, speed
105.87–129.53 km/h. This is genuine observed safe motion, not same-pose
proof that the opening variant has the same option. The older stock
side-authority witness around s2057 is a different laboratory revision.

At stock tick 4020, s2003.601, unchanged pose and same steering/speed pair,
the physical forecast clears +.400 s at +2.941 m protected margin. Keeping
all else identical and substituting only actual #22 delayed data from the
nearby trial s2005.845 (same local road coordinates, anchor-relative
longitudinal gap), the hold fails at +.283 s. This is a conservative
same-pose ablation with a native measured peer state, not a physically
replayed transplant. The mixed-clock version falsely fails the *genuine
stock* case at +.267 s. Tests pin both outcomes, and preserve the stock
pre-existing safety margin without waiving it for any proposed route.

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
## Minimal native seams and active gates

* In Driver::step, keep the existing priority of rejoin, pit, retire,
  yellow/blue/avoidance and ordinary track/body protection. Do not
  alter their outputs or add extra authority outside a complete, fresh
  GT3 wet traffic view under green. Existing side_clamped tags only
  Scenario as SideClearance and retains Engagement; currently its
  modified target then reaches Planner::set_target_owner as durable.
  Split the clamp result into intent (offset, owner, route_epoch) and
  temporary obligation (bounded aim, binding peer IDs, age/expiry).
* Shadow only an already-owned ordinary wet Engagement on a needed
  return when the actual peer-created clamp changed its requested target.
  Preserve live limiting authority for a real side conflict even if a
  candidate cannot be proved; paint/room reversal at the current station
  can veto new durable intent but cannot bypass the room brake. Never
  resume a remembered offset without a C² handoff from the current
  position/tangent/curvature and re-certification on the shared epoch.
* Track path generation separately from the immediate safety authority
  generation. Both steering and speed forecast consume one resolved
  reservation containing station progress and lateral path. Require
  the contemporaneous body footprint and legal curvature, attainable
  grip-limited braking, same-age peer tube and no existing ordinary
  yield veto, plus a separately certified terminal continuation/fallback
  before promotion. A closed/corner gate or missing observation expires
  promotion only. Existing safety cannot be removed by expiry.
* The observed peer yaw and lateral speed do not reveal whether #22 will
  keep its route through the curve. The observed shape and corridor do
  not supply a jointly attainable brake/steer schedule or a lawful
  terminal route. Neither genuine example justifies runtime retargeting.

Clock sensitivity: giving ego the more optimistic residual delay (only
reaction time after decision, retaining age on both observed state
projections) still does not certify a stop at any of these origins.
At s1748.021 the crossing remains 98.7 km/h and #22 vetoes by +2.15 s;
at s1947.938 the geometrical stop is 43.05 m but #22 screens it by +1.53s.
Exact e428 runtime companion pair, W5/547197, 24 cars x 72 s,
5 Hz review export, 8,640 rows per arm:
stock 4c3342faa034f43410a37e382792a91f1bb71c580810aafc6c0da8162aabf2ca
opening trial 066bf5d1fbc7d9723535aad60868686cec6f3d76b1885ee6661f6fb1624456f7
Trial output is byte-identical to earlier native trial despite carrying
the production e428 rollover change. At exact replay tick 4080, widened
route reserve is -3.543 m, and the old intent is still not realized at
tick 4179. Native centre-off exposure 5.13→9.12 car-s by 72 s; no
contact in either short arm. This short diagnosis is not a full race
gate, and no runtime fix or deployment is asserted.
