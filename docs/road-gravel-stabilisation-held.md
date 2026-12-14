# Held ROAD off-track free-roll candidate

On top of the native #12 post-contact witness, this opt-in experiment used
short-delay body-forward/right ground motion, yaw rate, actual front-axle
position and actual steering limit. With the whole body outside legal limits
on gravel and front wheels grounded, it disengaged the clutch and withheld
drive while the front tyre planes followed their local motion. Gate T and its
gravel traffic-overlap brake rule were untouched. It did not change
simulation shapes, classes, grip, force, or target speed.

```powershell
cargo build --release -p sim-session --features recovery-witness --example road_recovery_witness
$env:ROAD_RECOVERY_TICKS='3600'
.	argeteleaseexamplesoad_recovery_witness.exe isolate 2940
.	argeteleaseexamplesoad_recovery_witness.exe candidate 2940
$env:ROAD_RECOVERY_TICKS='900'
.	argeteleaseexamplesoad_recovery_witness.exe candidate 2940 14
.	argeteleaseexamplesoad_recovery_witness.exe candidate 2940 (1..24)
```

The normal driver defaults to the stock path. The diagnostic activates the
candidate for #12 alone immediately after printing the warmed tick-2940
record and does not override any control inputs from the harness. That baseline
record matched verbatim across executables before the actuation experiment.

| Clear traffic test | Final stop (s/t) | Whole body outside legal limit | Formal Crawl, sampled | Beached latch, sampled |
| --- | --- | --- | --- | --- |
| Stock control | 1049.58 / −21.19m | 11.69m | tick4260 | tick6060 |
| Free-roll stabilized | 1027.81 / −20.22m | 9.80m | tick3960 | tick5760 |

No full recovery in 60s. With only #14 retained, the candidate never crosses
the legal limit while blocked and does not touch #14. With all 24 retained,
the gate opens by tick3530 but the car is already stationary outside; it did
not cross the limit or contact another car. The candidate reduces travel,
but the secondary beach remains. This change is exploratory and unqualified.

At the stall, baseline and candidate attempt Crawl with .320 input and fully
engaged clutch at 750rpm. The Supra's configured engine outputs about 37Nm net
at those settings, an ideal 1.68kN axle tyre drive force in first. The default
gravel's .250 rolling coefficient is large (scale ~3.77kN across nominal
static load, not an observed net chassis force or an obstacle authorization).
In the pre-rejoin trace, #12 already lifts and uses full right lock while
swiping outward with all four wheels on gravel; see ticks2870–2920.
There is no basis to raise speed/torque or weaken the traffic gate globally.
A subsequent test needs to reduce the initial slide energy before it finds
deep gravel, or prevent the originating high-load contact. This should not
be presented as an acceleration or successful rejoin change.
