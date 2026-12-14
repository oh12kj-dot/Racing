# Candidate all-grid #8/#9 follow-up (seed 42)

In the first actual-checker run, the automatic policy entered #14's original
local strip at tick2708 and left at 2858 without that contact. However, the
full run failed qualification: 23/24 finished (1 DNF), 365 contact ticks,
79 at or above 1.2g, 27.21g peak, six pass completions, 1,383 train ticks.
The longest clear-strip slow spell was 240 ticks. Nominal measurements
for the paired branch are still being produced.

The new severe case was #8/#9 around s1532: planar route hold engaged on #8
at tick10940 (s1457.30, t−3.670), released 10988 (s1478.29, t−1.984),
then contact at 11169. The measured 1.69m of lateral drift during the
hold means a geometrically clear constant-t strip needs a dynamic
reachability test before it can be accepted on a loaded corner. No fix
is implied by these event log timestamps alone.

To capture the exact dynamic trace without changing gameplay:
```powershell
$env:ROAD_STRIP_TRACE='8,9,10890,11200'
.	argeteleaseexamplesoad_occupied_race_audit.exe 42 11200 strip
```
The optional audit rows include actual track-frame lateral velocity,
body yaw and rate, curvature-based absolute-strip lateral acceleration
at actual speed, current planned curvature demand, applied pedals,
tyre usage, and state/hold facts for the identified pair.
