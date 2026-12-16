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

