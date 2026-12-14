# Held ROAD absolute-strip qualification

The simulation's already chosen nominal route is tested against predicted
vehicle footprints in the same track frame. When SideClearance owns that
route and it would overlap another car early enough to respond, the planner
can opt temporarily for a fixed track-relative strip anchored in its short
perception. A strip is not accepted unless its complete projected footprint
stays inside the track limits and clear of all traffic in the delayed view.
The short horizon is sampled every 75ms through 1.5s, deducts the sensor
timestamp offset, and includes other cars' longitudinal and lateral motion.
New entry needs at least .225s before the first predicted overlap; pressure
from a mere nearby car or an outside edge is not authorization to switch.
Neither speed target nor pedal authority is independently changed: the
chosen path is shared by the Planner's constraints and Controller feedback.

During the hold, the planner retains the independent baseline path, rather
than dropping its hold merely because its own chosen path is now clear. It
checks the hold again every tick; a new conflict/authority removes the hold;
a nominal path clear for ten ticks also ends it. This is one bounded
experiment, not a general claim of optimal multi-car motion.

Turned on only by the `side-strip-witness` diagnostic feature and a fixture
request. The normal build and non-ROAD modes are excluded. Running on
`impl/road-side-strip-probe` is not permission to merge or publish: it
inherits the held brake reach branch and is independent of the larger
road-car roster. The fixed tick/vehicle route demonstrations are test
fixtures, not part of the automatic policy.

```powershell
cargo build --release -p sim-session --features side-strip-witness --example road_recovery_witness --example road_occupied_race_audit
.	argeteleaseexamplesoad_recovery_witness.exe stock_pair 2720
.	argeteleaseexamplesoad_recovery_witness.exe held_pair 2720
.	argeteleaseexamplesoad_recovery_witness.exe guard_pair 2690
.	argeteleaseexamplesoad_occupied_race_audit.exe 42 46500 stock
.	argeteleaseexamplesoad_occupied_race_audit.exe 42 46500 strip
```

Exact local witness: original pair stock has seven contact samples (both
cars report the same episode), 137.47kN peak and −8.47cm minimum SAT
margin. Explicit strip provided only to #14 at tick2720, through the
ordinary actuator and with all 24 cars still present: zero contacts for
either #12 or #14, +16.72cm minimum margin. The automatic same-state
comparison enters at tick2708 and exits 2858, with zero contacts and
+16.34cm minimum margin. Neither test overrode a pedal, the physical
state or the other cars. Local proof is insufficient for rollout;
three matched actual-checker seed pairs need their entire severity,
pass and slow-train comparisons.
