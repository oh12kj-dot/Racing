# Requiring measured alternating wrong-direction steering
Broad source b08f5111 was not deployed; matches local t735 causal proof and
helps complete 5x1 and 8x37, but materially breaks 8x181 race progression.
This separate narrowed runtime leaves normal asphalt recovery on its old
attitude until the driver has actually observed a sustained alternating
mismatch repeating in both directions. There must be four alternating
bouts while the geometric supported-asphalt and traffic conditions still
pass, each of seven consecutive observations with substantial opposite
error signs after comparing both angles in the *same* original target
frame. One-sided correction never qualifies. Losing close/edge/support
clears evidence and use; no exemption based on time since race start,
rank, station, car or a previous race. Neither speed nor steer gain nor
the original settle/exit gate is changed.
17 rejoin tests pass, including new controlled false-positive one-sided,
reset and positive 4-bout proof. Once the shape is clearly classified it
can use existing lawful recent attitude under its original traffic and
traction contract until ordinary exit. Full native candidate walks
exact shipped 5x1, 8x37 and 8x181 conditions; no desktop edits.

The original symmetric .10rad evidence test was too strict in measured
controller units. Across the exact #2 trace, old raw angle and current
short angle both exceed .10rad oppositely for at most five ticks, so
eight-lap visible failure persists even though negative parity is good.
Count only materially wrong existing steering, defined by >0.1 normalized
actuator = >0.05236rad with the existing full-lock mapping, while keeping
current short attitude clearly nonzero (>0.10rad). Direct causal archive
shows these unequal but dimensionally motivated thresholds persist for
seven ticks per sign and recur at 737.3,738.317,739.317,740.333. Still
all four alternating bouts, no changes to actual steer or speed gain;
fresh paired holdouts test the amended detector.

## Final narrow v2 experimental gates
Runtime source 81fce325 (4cfcb9f4 adds only tests/scripts), native
SHA256 101A77A1781C5BDCC9BF8A9D26604AB4FE84D42229270771F3F72C96F8544498.
No track/time/rank/car special case, diagnostic, or execution toggle.
All 17 focused unit tests passed; corrected wrong command scaling
now explicitly tested with moderate .06rad adverse old angle.

- 8x37 actual retained production terminal t823.60 instead of885.20:
  all 24 finishes with exactly one stop, eight completed setup markers
  preserved. First different at t738.35 #2; at t745 144.0 km/h instead
  of 34.3, still ordinary running ahead by ~82m, not a timer change.
  Read-only solver mirror t725–765.05 matches 19,248/19,248 production
  rows, and entire retained true force stream through 765.05 is
  byte identical to current stock (1866 lines). #2 no force on corrected
  segment. Much later s~1520 turn has modest transient projected body
  edge crossing at matched station in both, not a revived low-speed
  oscillation nor part of the handoff.
- 8x181 restores exact stock 89,640/89,640 native ABI through terminal,
  24/24 and every one valid stop, 7 pass markers, t836.70; no new queue.
- 5x1 705.30->702.25 with identical 14 finishes/same 10 DNF, two passes,
  zero stops. First different t600.95 after #2's checker and sustained
  oscillation. Physical mirror through t702.25 matches 58,704/58,704.
  In exposed affected t600.90–702.25, both exactly zero >1N solver
  samples and same active pair-seconds 1790.70, active-car-seconds
  508.55->508.50, mixed-exposure 3538.30->3537.60 pair-seconds.
- Warm native (simulation only, not rendering) ABBA around original
  seed1 t96–126: warm p95 B2C0 6.946/6.930ms, variant 6.656/7.314ms;
  later p95 stock 3.626/3.654ms and variant 3.655/3.641ms. Nearby cases
  remain on ordinary controller; no extra physics clones, branches or
  field surveys beyond existing TrafficView loop.

Entire final 8x37 late solver mirror is separate and still pending.

Final late 8x37 solver mirror t760 through candidate terminal t823.60
matches 30,552/30,552 production ABI rows. Equal physical window
t765.05–823.60: current stock one genuine mixed active/cooldown
#2/#8 encounter t810.358, peak 361.517kN, qualifying impulse 7.565kN-s
(13 raw samples); candidate zero >1N physical force samples. Active pair
seconds 1030.25 both, active-car s244.30->244.25, and mixed exposure
3558.40->3557.25. Paired baseline force mirror matches all 112,920 rows
of exact current 8x37 native run and same terminal. With prior t725–765
force stream and 5 mixed windows complete, no remaining qualification
blocker for the scoped oscillation change. Primary dot controls rollout.
