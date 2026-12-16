# Rejected dry GT3 Paired StartYield occupancy test

This is an isolated 526a9c77 evaluation, not a change to master or
desktop. Active evaluation source is 8a5dc0a7, and only when
RACING_TRY_PAIRED_OCCUPIED is set. This never changed the planned
steering line, merge endpoint or engagement task. Frozen native
shadow tests are on lab/gt3-native-funnel-1216 b7aa9cbf.

## Opening matched controls, 24 cars ×18 s, 2,160 rows each

* Dry G5/42: first actuator difference #2 abs840, previously
  speculative speed target 106.944→184.910 km/h and throttle
  47.07→100%. Abs900 brake 66.49→.01%, velocity 143.153→170.731.
  Remaining real live brake is NOT suppressed: candidate at abs918
  reasserts the exact cap, abs924 cap 34.1263 m/s unchanged and
  actual braking 52.94%. Min observed speed in focused interval
  131.766→150.965. Native actual #1–#2 minimum yawed rectangle
  axis separation +2.980→+1.845m (5 Hz joined 11 samples).
* Dry G5/547197: frozen same-state control retains true
  convergence cap at abs933 and942. Closed-loop path history is
  DIFFERENT by this point, so do not report that the active run
  preserves that exact old event. With early cap exclusion #2 has
  already drawn ahead, #1's signed s gap +.270→−1.113m at abs900.
  Actual later minimum rectangle axis separation +.647m across the
  measured interval; no native vehicle contact in either opening.
* Wet W5/547197: exact non-activation, full bytes match, SHA256
  c89a1d7edfb99153154f4043989ff105295bf2fb610c23d849eccb0690de3135.
  No Formula or ROAD authority on this branch.

## Nonqualification: new downstream contact despite opening benefit

G5/42 matched full replay exposes new #9→#6 +28.017s 119.34kN and
+28.033s 59.10kN; also +80.417s (12/14, 60.60kN) and +83.400s
(13/15, 60.35kN). Stock has different major contacts and by +120s
8 vs 10 hard car-ticks and peak 119.34 vs157.56 favor the trial,
but it is NOT qualified. Stock / trial center paint time
12.87/10.52 car-s, protected edge 86.67/92.77 car-s.

At +27.8 #9 is 6.225m behind #6 centre and lateral difference
1.522m while #7 wins its recorded traffic cap. #6 is moving
laterally from t−5.866 at +27.4 to −5.097, −4.225, −3.223 at +28;
the rivals run nose/tail, not perfectly identical centreline.
At +28.0 #6 wins #9 cap (4.831m center distance, 18.136km/h speed
closure, 39.69% brake), too late for contact next tick. Winning
cap telemetry alone cannot tell whether #6 was previously included:
that is a separate nearest-peer trace.

Upstream near +24.0 #7 enters BrakingHorizon with generic traffic
safe infinity and a held moving path, own preview target drops
roughly 248 to162.5 then106.4 although solo profile is ~255km/h.
The same car speed goes 222.1 to110.4km/h by +26.4.
This is upstream of #9's obviously late peer switch; do not
treat the latter as the entire origin or independently loosen
re-entry/side protection. Stable source/diagnosis sought with a
passive route and exact winning horizon station in both arms.

## Confirmed upstream route and downstream selection distinction

The literal 526 postmortem trace adds passive probes only; both dry
29 s arms match the first 3,480 checked native full CSV rows exactly.

* Stock #7's lane releases at s444.951/tick1152 and becomes the
  solo line by s581.832. Trial at equivalent s445.591 stops
  release because actual #4 is alongside (ds −.337m, lateral
  −2.821m, opening rate ~1.65m/s), unlike stock #4 already
  −14.410m behind. That veto is real, so do not blindly move #7.
* Trial #7 remains Scenario's original unmerged Lane, not an
  Engagement owner. Its 2,000m debug span denotes unmerged, not
  requested longitudinal time. It does not authorize release to
  zero until s922.099/tick1698, after decelerating.
* Exact first sharp native horizon at tick1560: ego s813.520,
  v61.362m/s, expected free v68.990m/s. Winning wall at
  s953.520 (+140m) derived path curvature .017599 1/m versus
  reference .003219, with q″ .014358 and model deceleration
  floor 1m/s², cap34.988m/s. At tick1680 winning station
  s952.352 path curvature .025540 vs ref .003155, q″ .022363,
  cap27.197m/s. The 5m horizon sample phase drives further
  large oscillations. No nearby forward peer required this first
  brake. It is unsafe to raise the cap before proving the actual
  geometric guide and steering/braking continuation.
* Independent per-peer trace at #9→#6 (worker's read-only
  same 8a5dc0a7 replay): #6 already PRESENT as in-path Mirror
  and actually swept/body overlapping at +26.8. At +27.4
  #6 candidate cap36.30m/s despite measured braking13.13m/s²
  and adjusted bumper 4.92m; #7 31.97 wins. At +27.8 the
  respective bounds are 32.62/31.09; +28.0 #6 finally wins
  30.344m/s. The first adverse is not lookup omission or
  engagement release attributed to #7. There is a too-late
  restrictive bound relative to current gap and look-ahead,
  exacerbated by the independently observed upstream lane
  preview geometry. Do not loosen generic brake priority.


### Construct from native grid, not during the s813 emergency

The exact passive green-to-29s output remains byte-identical to the already
frozen no-probe rows for both stock 526a9c77 (3,480 rows, SHA-256
3013e669ba213e9cfdfd55fde01c34cfe43d84ce5b2a6a5103e15220cecfe3d7)
and the rejected opt-in (same rows, SHA-256
029dddc6f28b6390c7f2e388a7fe7b179a4045364e1c343272d92af9f724fd73).
The mesh comes from the native Paired grid slot stored in #7 before the
first bend; it unwraps the grid across s=0 and ends at s1085. This is not the
old staggered route. Both proposals keep the native row slot, the fixed hold
through s280, the same 180 m start easing, a no-op fallback, and apply only
the 5 m table delta through the native Catmull-Rom basis. They do not change
who may return nor suppress ordinary braking.

* Independent road-constrained smoothing for each side reproduces the
  local smoother curvature and paint margin, but compresses pair spacing
  from 4.236 to 3.649 m during blend, then as low as 2.990 m downstream.
  Do not treat the nominal footprints as independently occupyable.
* A common centre confined to the intersection of both centred white-body
  bounds preserves 4.236 m nominal spacing and initial hold exactly. Native
  G5/42 #7 at s344.63 has same-pose response margin -0.126 to +0.090 m;
  at s388.19 +0.457 to +1.010. However s304.56 remains independently occupied
  by #4 with -0.137 m protected margin; in the opt-in state s434.21 and
  s480.87 still fail the conservative physical screen (-0.220/-0.202 m even
  with ordinary buffers removed). These are predicted swept envelopes on
  common observed clocks, not actual future impacts.
* The constant common-centre smoothing budget must fit both lanes along
  the trajectory. Native headings and 5 m table resampling of the resulting
  rigid pair still give left peak curvature .01355 1/m at the former kink
  and right .03351 1/m, with yawed paint positive for the audited knot
  (+4.486/+0.231 m), not a license to run it at the existing speed. Starting
  from the last high-speed native #7 state at s813.52, the rightward/leftward
  pair-preserving correction recorded 13.41 m/s² equivalent brake demand
  on the actual left trajectory and an occupied #4 sweep by .983 s upon
  pairing that nominal speed schedule. The geometry certificate does not
  constitute achievable braking or certified avoidance. No threshold or
  actuator was changed.
* At the white-corridor clamp, the actual outer route changes .239 m over
  s950–955; it changes .146 m over s951–954. The hard shared centre switches
  from the width bound to the solo trajectory between s951 and s952; the
  actual geometry and the native path-curvature estimate agree. Keep the
  stock speed cap on that path. The operational brake issue (#9/#6) is not
  a missing nearest peer, and is outside this geometry shadow.
* In the full rejected trial finishers were 24/24 on each arm. Classified
  race time 467.70 to 466.13 s; passes 12 to 10; peak 157.56 to 119.34 kN and
  hard car-ticks remained 12. Fast-profile <60 exposure 82.6 to 65.6 car-s;
  opening connected <70 queue changed 14.2 to 13.2 s and longest 9.2 to
  7.0 s. Centre-off 40.75 to 44.20 car-s, protected-edge 209.92 to 230.67.
  A new 119.34 kN #9/#6 contact near +28.02 s is not acceptable just because
  aggregate exposure fell. Neither initial smoothing construction avoids
  exposing an unresolved positive/negative traffic certification tradeoff
  without changing the zero-merge owner. This remains diagnosis only.
