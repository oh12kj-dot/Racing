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

## First safe-zero admission: defer current side for one observed interval

This is a new branch, not a wider shoulder or a new grid geometry. At the
first fresh, complete, permitted native zero admission the shadow records
the actual accepted C² zero guide, the inherited native lane, and that same
lane easing to zero after one observation-plus-reaction interval with the
unchanged native transition policy. Rejecting the alternate leaves the
original admission/zero unmodified. Holding a prefix is **not** proof that
the later inherited zero has permission, and the alternative is never
submitted to the planner. We hold the same measured longitudinal speed
against all three paths to isolate geometry; we neither accelerate nor
remove any actual brake. Output applies a deliberately conservative body/centre-band check (the corridor white band is already narrowed), curve and stock-profile
capacity and relative traffic footprints on one common sampled clock.
Use the same heading transform atan(tan(reference heading) + offset slope).
Longer forecasts under the observed velocities and the 2m/s² bounding
allowance can reject a maneuver that becomes available later. This is a
screen, not a proof that no safe physical action exists. No hidden truth of
a peer's future steer/speed was used.

Dry 24-car stock 526a9c77 26s replays, 37,440 rows each. Known former probe
matches exact fields on all 3,120 overlapping seed42 decimated timestamps
and 2,160 independent seed547197 rows. SHA-256 on the full seed42 CSV is
38a461ab4d6a16c727ca563974c08b45f5980654455b152f6fb08d37c2bf1231;
seed547197 e84a0ad99a6a410196039bb1a3259575a5fd56ae79de5755246ada41518a11a0.

| Native case | Fresh admissions | Stock / defer prefix clears | Both full paths clear | Of full clears, genuine alongside gain |
|---|---:|---:|---:|---:|
| GT3 5L 42 | 20 | 8 / 9 | 3 | 0 |
| GT3 5L 547197 | 21 | 9 / 9 | 1 | 0 |
| GT3 5L 40493 | 24 | 14 / 13 | 2 | 0 |
| GT3 8L 66231 | 22 | 10 / 9 | 2 | 0 |

At seed42 #2, absolute 834, s280.120, actual 156.66km/h; the ordinary
first response yields equal 0.628s predicted protected side-by-side time
for both. The longer alternate would have more nominal side-by-side time
(1.342 to 1.642s), but on the same viewed #1 velocity and footprint it
fails both inherited terminal sweeps (physical-box margins -13.12m).
Independent seed547197 #2, abs827, s280.065, actual 159.13km/h gives
0.584s both, and a longer 1.557 to 1.624s conditional outcome with margin
-11.61m. They are not safe overtakes. Cleared controls (e.g. seed42 #3
abs856) preserve both full paths with +1.37m ordinary traffic margin, but
zero alongside time, and no material overtaking intent. The genuinely
occupied control seed547197 #4 abs902 keeps the same native brake (1.47%
at that instant; an active TrafficSafety target), and rejects the alternate
in its first prefix. Further true native braking exists in 27/87 accepted
samples at this exact merge decision above 12% brake, so “lane clear at
the origin” must not be confused with “hold/accelerate/no need to brake”.
Measured ego and peer clocks are advanced independently to the same
decision epoch (own preview delay is ceil(reaction / SIM_DT), peer age
comes from TrafficSnapshot). Start of future zero now truly follows the
proposed response interval measured at the decision epoch. This corrects
a provisional 10-dual-clear count to eight. All 149,760 CSV lines across
replays are byte-identical before vs after adding corrected diagnostics.
Old zero is never modified by a failed proposal.

The earliest branch therefore cannot be improved by a blind defer timer or
an unconditional zero-to-side substitution, even using actual observed
lateral directions. The actionable architecture is to reserve a short
observed trajectory and its controlling speed together; require the next
observation to authorize a still viable route or a genuinely controllable
escape/stop. The observed four-case screen establishes neither a persistent
two-side capacity nor a certified faster path to an overtake. Further shadow
work should validate this rolling control contract from measured prediction
errors and actual wheel/brake changes, not relax the whole-route guard just
for the affected car. No opt-in implementation or desktop changes.


### Peer forecast calibration, no changes to the guard

Raw trace `zeroClocks` is replayed with the peer age plus the future time
since decision. Actual CSV truth is used only offline to score residual,
never for a simulated driver's release authority. At each driver's own
reaction horizon, the observed-station/velocity predictor's longitudinal
median absolute error is .611–.679m by case, p90 1.31–1.76m. Lateral p90
.318–.387m. At decision +1s, longitudinal p90 is 5.32–6.85m and lateral
1.02–1.34m. The 2m/s²-only uncertainty term alone is not a coverage claim
(it omits deterministic pad and tracking tolerance; do not shrink it).
Transporting today's observed offset along the nominal solo trajectory
does not improve lateral p90 on the same eligible peers at reaction or
1s in any of the four cases. This rejects another universal reference-line
forecast, not physically observed braking or any known occupied corridor.

A next architecture cycle should compare actual observed recent speed
changes (already available via LeadModel) vs constant speed on the *same
decision clock*, and pass those reachable tubes to each admissible
steer/pace combination. Failed/expired combined proposals should preserve
native speed bounds and choose an already-proved non-increasing-risk path,
not restart a shaping sweep. With no independently verified useful native
candidate this remains a design requirement; do not steer or pre-empt
brake yet.

### Why no long-horizon painted side can certify a genuine fight here

The native TrackFrame mesh is 16.00 m paint-to-paint at s280..470.
(13.65 m is the already narrowed Corridor.white_bounds centre band, not
physical paint.) Two body half-widths sum to 2.05 m. Even the two outermost
lawful positions permit at most 13.95 m centre separation. Subtract both
footprints and the ordinary 1m reserve and the largest uncertainty possible
while still abreast is 10.90 m, independent of lane authoring.
At common source lead sqrt(10.90) = 3.302 s the uncertainty term
alone saturates it. The proposed full inherited zero is 3.53–3.73 s after
decision in these two witnesses; the true uncertainty term is 14.68–16.40 m.
A nominal alongside pair would therefore need to be separated
longitudinally by approximately 29.1–30.8 m at the terminal sweep. This
explains the failure even after measured brake/geometry improvements: the
long blind interval is structurally hostile to validating true battles.
It does not mean the next six frames are inherently dangerous and it does
not mean shortening the check grants a safe fallback. Robust change must
maintain a feasible continuation or risk-reducing braking branch at every
decision, with the current path and its pedal constraint committed together.

### Existing LeadModel is advisory, not a release certificate

`RACING_TRACE_ZERO_PREDICTORS=1` adds no simulation effect: four 26s
`zeroModel` driving CSVs match the previous 149,760 rows byte-for-byte.
Matched peer samples (up to 100 m away, 267–296 per case at reaction) compare
constant observed velocity, signed observed LeadModel trend with the
existing one-second hold, and existing stock normal lead predictor.
The signed trend improves median at reaction from .62–.73m to .26–.31m,
but worsens p90 in seeds 42 and 40493 (1.47→1.76m, 1.35→1.40m).
Among the close 15–19 peer samples per seed the reaction p90 also worsens
in 42 (1.66→2.05m) and 66231 (1.51→1.52m).
At decision+1s, the all-peer per-case p90 is 5.52–6.98m constant,
8.04–9.90m signed trend, and 8.25–9.60m stock normal lead trajectory.
At the eventual return horizon both alternative models worsen p90 in all
four cases. This comparison is on the same per-case matched sample set
and is not a claim to remove conservative existing brakes. The estimated
rolling speed trend provides an advisory cue before ordinary braking,
but does not establish a safe future merge or enable any actuator change.

### Rolling authority audit, using the actual controller's previous pedal/rate

Loop: same observer/view through same native interaction, three exact
guides (unchanged hold, immediate zero and one-response delayed zero),
stabilisation age and angular response for the driven footprint, and
optimistic fallback using the native deliverable brake ellipse and current
pedal rate without inventing an instant full brake. This is not a closed
physics rollout; only a mechanically plausible negative or local witness.
None of the four cases had a protected hold-brake branch that improved
projected alongside duration by >=.05s relative to the original zero/brake.
#2 G5/42 preserves .33s alongside during the first local interval under
both, but the proposed delayed return with optimistic later brake is
occupied by #1 at +1.267s (protected margin -.018m); the stock branch
remains +.424m locally. 547197 #2 clears the local fallback under both
(+.637/+ .140m for original/delayed) but both 1.18s aside, no improvement.
Observed occupied 547197 #4 gives current-alternative margin -.041m vs
stock +.060m immediate; keeping the normal brake and fallback is necessary.

Separate confirmed same-tick authority defect: 84/84 observed first
ordinary admissions produce exactly matched native caps if reassessed on
the inherited lane. 6/84 caps change under the exact chosen zero path.
Seed42 abs1067 #15 actual Scenario LaneMerge x400.486115/l112.553671/q0:
current road station and first derivative both agree (absolute q6.493337,
q'.013554), but at controller aim s302.477372 the new commanded q5.983333 vs
old q6.201944 materially differs. Actual native steer .036850, throttle
.745036, brake 0, applied safe/target 35.795772m/s from #13 on the old
path. Same observed frame with the actual commanded future path has
27.993301m/s (by #12). The ordinary cap adapts on subsequent frames:
t1070 target99.368km/h brake .2362, t1073 target97.102 brake .5906. In the
independent 547197 abs1151 #19 trace a similar actual aim change
(6.278273→6.093084m relative guide) paired with the old cap 33.408428m/s
instead of the new 25.881152; actual brake .22237 already active. Not an
argument that cap should be absent or that the nearest peer is omitted:
the steering route and the speed law referred to two different futures.

Candidate to validate separately: preserve the original safe grant and
exact merge curve. Reassess native Interaction and neutral following
law once against a frozen, source-identical chosen course. Use receipt
only if Planner still selected the identical path/owner, matching final
actuator and telemetry. Stale/wet/pit/yellow/side owner or scripted action
cannot use this substitution. No change to route widening, merge timing,
prior safety bounds for unchanged geometry, or startup throttle. Test
same-steer first branch and true closing, then native matched full dry
5/8-lap sets plus untouched wet/F/ROAD parity. Reject any repeated new
collision/queue and report distinct intended scope: matching steering
and pace at the first merge, not a promise of dynamically diverse lines.

### Ordinary authority prototype, guard outcomes (full A/B pending)

Trial code is isolated as 85b1ae9c with RACING_TRY_GT3_ATOMIC_ZERO=1.
The Planner's pure zero preview and committed LaneMerge now come from one
builder, and the route-specific assessment exists only after ordinary
native arbitration granted that merge. Full path equality and owner checks
before speed selection and after native Plan prevents a stale candidate
pace being used for another driver's active guide. Extra protection modes
(yellow/pit/side/rejoin/retire/flags/stale and non-dry class) remain in
original authority. It does not allow a new source/destination.

26s opening native dry G5/42 37,440 rows unchanged (genuinely competing
SideClearance on #15; see below). Dry G5/547197 37,439/37,440 rows identical;
#23 only cap/peer changed and actual pedals identical. Genuine ordinary #5
G5/40493 output at matched t981 has identical steering .0178, no brake,
throttle 1→.9029 and speed167.982→167.964km/h; target 201.784→172.530
committed concurrently with new steering, one tick before stock uses it.
G8/66231 ordinary #5 at t1033 same steer .0135, no brake, throttle
1→.9591, actual speed146.568→146.559km/h and target204.782→151.742.
Both actual speeds match to .001km/h by +2s; no contacts or centre-off on
either first 26s arm. These are verified timing changes, not a visible
pace or overtaking improvement. W5/547197, F5/42 and R5/42 controls all
37,440 rows exact on both arms (112,320 matched unaffected rows total).

Separate SideClearance veto diagnostic dc19d01c: seed42 #15 t1067 receives
a strong lateral protection q+4.937514m while actual stock Lane authors the
zero return. Only #14 met the observed ordinary side-look requirement:
ds12.724m, lateral -4.021m, closing4.315m/s, eligible reach about15.28m;
#12 later brakes on chosen path but wasn't the source of side protection.
At +40/+60m the zero path t=-1.374/-3.028m, held t=-.105/-.522m, while the
observed side request corresponds to t around -1.332m at the decision.
A true side protection issue is why this independent ordinary pace guard
must not take authority. It is not permission to retain longer: the short
rolling brake test already fails for the nearby #14 and any alternative
still must show actual progress and a feasible fallback with all peers.
